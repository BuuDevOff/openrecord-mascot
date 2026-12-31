//! What the mascot is told of the keyboard, the mouse and the gamepads: a
//! side, never a key.

use openrecord_plugin_kit::protocol::Input;

/// A side of the keyboard, of the mouse or of a gamepad, as the user sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// What is left of an input once it is read.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Act {
    /// A key of this side; `None` for the space bar, which is on both.
    Key { side: Option<Side>, down: bool },
    /// A button of the mouse.
    Click { side: Side, down: bool },
    /// The mouse moved.
    Move { dx: f32, dy: f32 },
    /// The wheel turned: steps, down is more.
    Wheel { steps: f32 },
    /// A button of a gamepad, by the thumb or finger that presses it.
    PadButton { side: Side, down: bool },
    /// A stick, from -1 to 1.
    Stick {
        side: Side,
        across: bool,
        value: f32,
    },
    /// A trigger, from 0 to 1.
    Trigger { side: Side, value: f32 },
}

/// The keys under the left hand, by their places. The others are under the
/// right one.
const LEFT_KEYS: [&str; 34] = [
    "Escape",
    "F1",
    "F2",
    "F3",
    "F4",
    "F5",
    "Backquote",
    "Digit1",
    "Digit2",
    "Digit3",
    "Digit4",
    "Digit5",
    "Tab",
    "KeyQ",
    "KeyW",
    "KeyE",
    "KeyR",
    "KeyT",
    "CapsLock",
    "KeyA",
    "KeyS",
    "KeyD",
    "KeyF",
    "KeyG",
    "ShiftLeft",
    "IntlBackslash",
    "KeyZ",
    "KeyX",
    "KeyC",
    "KeyV",
    "KeyB",
    "ControlLeft",
    "MetaLeft",
    "AltLeft",
];

fn side_of_key(code: &str) -> Option<Side> {
    match code {
        "Space" => None,
        code if LEFT_KEYS.contains(&code) => Some(Side::Left),
        _ => Some(Side::Right),
    }
}

fn share(value: i16) -> f32 {
    (f32::from(value) / 32_767.0).clamp(-1.0, 1.0)
}

/// Read `input`. This is the only place that sees which key it was.
/// `None` for what the mascot has no gesture for.
#[must_use]
pub fn read(input: &Input) -> Option<Act> {
    Some(match input {
        Input::Key { code, down } => Act::Key {
            side: side_of_key(code),
            down: *down,
        },
        Input::Button { button, down } => Act::Click {
            // 2 is the right button; the others are under the first finger.
            side: if *button == 2 {
                Side::Right
            } else {
                Side::Left
            },
            down: *down,
        },
        Input::Move { dx, dy } => Act::Move {
            dx: *dx as f32,
            dy: *dy as f32,
        },
        Input::Wheel { dy } => Act::Wheel {
            steps: *dy as f32 / 120.0,
        },
        Input::PadButton { button, down, .. } => Act::PadButton {
            side: match button.as_str() {
                "up" | "down" | "left" | "right" | "l1" | "l3" | "select" => Side::Left,
                _ => Side::Right,
            },
            down: *down,
        },
        Input::PadAxis { axis, value, .. } => {
            let value = share(*value);
            let stick = |side, across| Act::Stick {
                side,
                across,
                value,
            };
            match axis.as_str() {
                "lx" => stick(Side::Left, true),
                "ly" => stick(Side::Left, false),
                "rx" => stick(Side::Right, true),
                "ry" => stick(Side::Right, false),
                "l2" => Act::Trigger {
                    side: Side::Left,
                    value,
                },
                "r2" => Act::Trigger {
                    side: Side::Right,
                    value,
                },
                _ => return None,
            }
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(code: &str) -> Act {
        let input = Input::Key {
            code: code.into(),
            down: true,
        };
        read(&input).expect("an act")
    }

    #[test]
    fn a_key_is_only_a_side() {
        for code in ["KeyA", "Digit5", "ShiftLeft", "KeyB"] {
            let left = Act::Key {
                side: Some(Side::Left),
                down: true,
            };
            assert_eq!(key(code), left, "{code}");
        }
        for code in ["KeyY", "Digit6", "Enter", "ArrowUp", "Numpad4", "Unknown"] {
            let right = Act::Key {
                side: Some(Side::Right),
                down: true,
            };
            assert_eq!(key(code), right, "{code}");
        }
        assert_eq!(
            key("Space"),
            Act::Key {
                side: None,
                down: true
            }
        );
        // Two keys of one side cannot be told apart any more.
        assert_eq!(key("KeyA"), key("KeyS"));
    }

    #[test]
    fn a_gamepad_has_two_sides_and_an_unknown_axis_is_left_aside() {
        let axis = |axis: &str, value| {
            read(&Input::PadAxis {
                pad: 0,
                axis: axis.into(),
                value,
            })
        };
        let full = Act::Stick {
            side: Side::Right,
            across: true,
            value: -1.0,
        };
        assert_eq!(axis("rx", i16::MIN), Some(full));
        assert_eq!(axis("gyro", 3), None);
    }
}
