//! From what the user does to a pose. A pose is one number for each
//! [`Signal`], and each follows its target like a spring: the mascot never
//! jumps, and once every spring is at rest the pose is still.

use std::ops::{Index, IndexMut};

use crate::input::{Act, Side};

macro_rules! signals {
    ($($(#[$doc:meta])* $name:ident = $text:literal,)*) => {
        /// What a pose is made of, and what a skin may move with.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
        pub enum Signal { $($(#[$doc])* $name,)* }

        /// Every signal, in order.
        pub const SIGNALS: &[Signal] = &[$(Signal::$name,)*];

        impl Signal {
            /// Its name in a skin.
            #[must_use]
            pub const fn name(self) -> &'static str {
                match self { $(Self::$name => $text,)* }
            }
        }
    };
}

signals! {
    /// The left hand presses a key, 0 to 1.
    LeftKey = "left-key",
    /// The right hand presses a key.
    RightKey = "right-key",
    /// Where the left hand types on its side, -1 to 1: another place at each
    /// key, which says nothing of the key.
    LeftSpot = "left-spot",
    /// Where the right hand types.
    RightSpot = "right-spot",
    /// The right hand is on the mouse, 0 to 1.
    OnMouse = "on-mouse",
    /// Where the mouse is around its place, -1 to 1.
    MouseX = "mouse-x",
    /// The same, down is more.
    MouseY = "mouse-y",
    /// The left button of the mouse.
    ClickLeft = "click-left",
    /// The right button.
    ClickRight = "click-right",
    /// The wheel turns, -1 to 1, down is more.
    Wheel = "wheel",
    /// Both hands hold the gamepad, 0 to 1.
    OnPad = "on-pad",
    /// The left hand presses something on the gamepad.
    PadLeft = "pad-left",
    /// The right hand does.
    PadRight = "pad-right",
    /// The left stick, -1 to 1.
    StickLeftX = "stick-left-x",
    /// Down is more.
    StickLeftY = "stick-left-y",
    /// The right stick.
    StickRightX = "stick-right-x",
    /// Down is more.
    StickRightY = "stick-right-y",
    /// Where it looks, -1 to 1.
    LookX = "look-x",
    /// Down is more.
    LookY = "look-y",
    /// The eyes are closed by a blink, 0 to 1.
    Blink = "blink",
    /// It sleeps, 0 to 1.
    Sleep = "sleep",
    /// How busy the user is, 0 to 1.
    Busy = "busy",
    /// A short push down at each key, click or button.
    Hit = "hit",
    /// What hangs swings behind the rest, about -1 to 1.
    Sway = "sway",
    /// Turns while the user is busy: 1 is a whole turn.
    Spin = "spin",
}

const COUNT: usize = SIGNALS.len();

/// One number for each signal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose([f32; COUNT]);

impl Default for Pose {
    fn default() -> Self {
        Self([0.0; COUNT])
    }
}

impl Index<Signal> for Pose {
    type Output = f32;
    fn index(&self, signal: Signal) -> &f32 {
        &self.0[signal as usize]
    }
}

impl IndexMut<Signal> for Pose {
    fn index_mut(&mut self, signal: Signal) -> &mut f32 {
        &mut self.0[signal as usize]
    }
}

impl Pose {
    /// The rest pose with `values` in it, for a picture of a given moment.
    #[must_use]
    pub fn with(values: &[(Signal, f32)]) -> Self {
        let mut pose = Self::default();
        for &(signal, value) in values {
            pose[signal] = value;
        }
        pose
    }
}

/// Which hand answers which side of the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Hands {
    /// The left hand for the left side, the right one for the right side.
    #[default]
    Sides,
    /// The other way round.
    Crossed,
    /// Each in turn, whatever the side.
    Turns,
    /// The left hand only: the right one stays on the mouse.
    Left,
    /// The right hand only.
    Right,
}

/// How the mascot of one source behaves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Habits {
    pub hands: Hands,
    /// 1 is the normal speed.
    pub speed: f32,
    /// Seconds without anything before it sleeps; 0 for never.
    pub sleep_after: f32,
    pub blinks: bool,
    pub keyboard: bool,
    pub mouse: bool,
    pub gamepads: bool,
}

impl Default for Habits {
    fn default() -> Self {
        Self {
            hands: Hands::default(),
            speed: 1.0,
            sleep_after: 60.0,
            blinks: true,
            keyboard: true,
            mouse: true,
            gamepads: true,
        }
    }
}

const fn seconds(us: u64) -> f32 {
    us as f32 / 1_000_000.0
}

/// How many keys of a side may count as held. Ten fingers.
const MOST_HELD: u8 = 10;
/// Without any key for this long, the held ones are let go of: OpenRecord
/// cannot see one that goes up while a program of an administrator is in front.
const FORGET_HELD_US: u64 = 30_000_000;

/// Something pressed by a hand: how many times, never what.
#[derive(Debug, Clone, Copy, Default)]
struct Press {
    held: u8,
    /// Stays down until then, so that the shortest press is seen.
    down_until: u64,
    /// Goes up until then, so that a second press is seen as one.
    up_until: u64,
}

impl Press {
    fn press(&mut self, now: u64, value: f32, speed: f32) {
        self.held = (self.held + 1).min(MOST_HELD);
        let last = |ms: f32| (ms * 1000.0 / speed) as u64;
        if now < self.up_until {
            return;
        }
        if value > 0.5 {
            self.up_until = now + last(45.0);
        }
        self.down_until = now.max(self.up_until) + last(85.0);
    }

    fn release(&mut self) {
        self.held = self.held.saturating_sub(1);
    }

    fn target(&self, now: u64) -> f32 {
        let down = now >= self.up_until && (self.held > 0 || now < self.down_until);
        f32::from(u8::from(down))
    }
}

/// What the hands hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tool {
    Keys,
    Mouse,
    Pad,
}

/// How far the mouse has to move, in its own counts, before the hand leaves
/// the keyboard for it.
const MOUSE_NUDGE: f32 = 24.0;
/// Counts of the mouse from the middle of its place to the edge.
const MOUSE_REACH: f32 = 260.0;
/// A stick nearer to its middle than this is at rest.
const DEAD_ZONE: f32 = 0.15;

/// One mascot: what it was told, and how it stands.
#[derive(Debug, Clone)]
pub struct Mascot {
    habits: Habits,
    now: u64,
    pose: Pose,
    speed_of: Pose,
    left: Press,
    right: Press,
    click_left: Press,
    click_right: Press,
    pad_left: Press,
    pad_right: Press,
    triggers: [bool; 2],
    sticks: Pose,
    tool: Tool,
    /// Moves of the mouse since the last key.
    nudge: f32,
    mouse: (f32, f32),
    mouse_at: u64,
    wheel: f32,
    wheel_until: u64,
    /// When the last thing happened, or when it began to wait.
    last: u64,
    /// Whether something happened since it began to wait.
    follows: bool,
    last_key: u64,
    last_side: Side,
    busy: f32,
    /// How many presses, for what changes from one to the next.
    count: u32,
    blink_at: u64,
    paused: bool,
}

impl Mascot {
    #[must_use]
    pub fn new(habits: Habits, now: u64) -> Self {
        let mut mascot = Self {
            habits,
            now,
            pose: Pose::default(),
            speed_of: Pose::default(),
            left: Press::default(),
            right: Press::default(),
            click_left: Press::default(),
            click_right: Press::default(),
            pad_left: Press::default(),
            pad_right: Press::default(),
            triggers: [false; 2],
            sticks: Pose::default(),
            tool: Tool::Keys,
            nudge: 0.0,
            mouse: (0.0, 0.0),
            mouse_at: 0,
            wheel: 0.0,
            wheel_until: 0,
            last: now,
            follows: false,
            last_key: now,
            last_side: Side::Left,
            busy: 0.0,
            count: 0,
            blink_at: 0,
            paused: false,
        };
        mascot.plan_blink();
        mascot
    }

    /// Change how it behaves, and keep how it stands.
    pub fn set_habits(&mut self, habits: Habits) {
        self.habits = habits;
        self.let_go();
    }

    /// Everything held is let go of, and what moved comes to rest.
    fn let_go(&mut self) {
        for press in [
            &mut self.left,
            &mut self.right,
            &mut self.click_left,
            &mut self.click_right,
            &mut self.pad_left,
            &mut self.pad_right,
        ] {
            *press = Press::default();
        }
        self.triggers = [false; 2];
        self.sticks = Pose::default();
        self.mouse = (0.0, 0.0);
        self.wheel_until = 0;
        self.nudge = 0.0;
    }

    /// OpenRecord tells nothing until it is called again with `false`.
    pub fn pause(&mut self, paused: bool) {
        self.paused = paused;
        self.let_go();
        self.tool = Tool::Keys;
        self.busy = 0.0;
        self.last = self.last.max(self.now);
        self.follows = false;
    }

    /// Something was done at `time_us`.
    pub fn told(&mut self, time_us: u64, act: Act) {
        let habits = self.habits;
        let heard = match act {
            Act::Key { .. } => habits.keyboard,
            Act::Click { .. } | Act::Move { .. } | Act::Wheel { .. } => habits.mouse,
            Act::PadButton { .. } | Act::Stick { .. } | Act::Trigger { .. } => habits.gamepads,
        };
        if self.paused || !heard {
            return;
        }
        let now = time_us.max(self.now);
        match act {
            Act::Key { side, down } => self.key(now, side, down),
            Act::Click { side, down } => {
                let (press, signal) = match side {
                    Side::Left => (&mut self.click_left, Signal::ClickLeft),
                    Side::Right => (&mut self.click_right, Signal::ClickRight),
                };
                if down {
                    press.press(now, self.pose[signal], habits.speed);
                    self.tool = Tool::Mouse;
                    self.hit(now, 0.6);
                } else {
                    press.release();
                }
            }
            Act::Move { dx, dy } => {
                self.nudge += dx.abs() + dy.abs();
                if self.nudge < MOUSE_NUDGE {
                    return;
                }
                self.tool = Tool::Mouse;
                self.mouse_at = now;
                let along = |at: f32, d: f32| (at + d / MOUSE_REACH).clamp(-1.0, 1.0);
                self.mouse = (along(self.mouse.0, dx), along(self.mouse.1, dy));
                self.notice(now);
            }
            Act::Wheel { steps } => {
                self.tool = Tool::Mouse;
                self.wheel = steps.clamp(-1.0, 1.0);
                self.wheel_until = now + 140_000;
                self.notice(now);
            }
            Act::PadButton { side, down } => self.pad(now, side, down),
            Act::Trigger { side, value } => {
                let held = &mut self.triggers[usize::from(side == Side::Right)];
                // Two levels, so that a trigger held at the edge is steady.
                let down = value > if *held { 0.2 } else { 0.35 };
                if down != *held {
                    *held = down;
                    self.pad(now, side, down);
                }
            }
            Act::Stick {
                side,
                across,
                value,
            } => {
                let signal = match (side, across) {
                    (Side::Left, true) => Signal::StickLeftX,
                    (Side::Left, false) => Signal::StickLeftY,
                    (Side::Right, true) => Signal::StickRightX,
                    (Side::Right, false) => Signal::StickRightY,
                };
                // In steps: a stick held aside trembles.
                let value = if value.abs() < DEAD_ZONE {
                    0.0
                } else {
                    (value * 24.0).round() / 24.0
                };
                if value != self.sticks[signal] {
                    self.sticks[signal] = value;
                    self.tool = Tool::Pad;
                    self.notice(now);
                }
            }
        }
    }

    fn notice(&mut self, now: u64) {
        self.last = now;
        self.follows = true;
    }

    fn key(&mut self, now: u64, side: Option<Side>, down: bool) {
        self.last_key = now;
        let turn = if self.count.is_multiple_of(2) {
            Side::Left
        } else {
            Side::Right
        };
        let hand = match (self.habits.hands, side) {
            (Hands::Left, _) => Side::Left,
            (Hands::Right, _) => Side::Right,
            (Hands::Turns, _) | (_, None) => turn,
            (Hands::Sides, Some(side)) => side,
            (Hands::Crossed, Some(Side::Left)) => Side::Right,
            (Hands::Crossed, Some(Side::Right)) => Side::Left,
        };
        if !down {
            // Where hands take turns, the one that pressed is not known any
            // more: the one that holds the most lets go.
            let by_turns = self.habits.hands == Hands::Turns || side.is_none();
            let left = if by_turns {
                self.left.held > self.right.held
                    || (self.left.held == self.right.held && self.last_side == Side::Left)
            } else {
                hand == Side::Left
            };
            if left {
                self.left.release();
            } else {
                self.right.release();
            }
            return;
        }
        let (press, signal, spot) = match hand {
            Side::Left => (&mut self.left, Signal::LeftKey, Signal::LeftSpot),
            Side::Right => (&mut self.right, Signal::RightKey, Signal::RightSpot),
        };
        press.press(now, self.pose[signal], self.habits.speed);
        // Another place each time: from the count alone.
        self.sticks[spot] = f32::from(chance(self.count) % 9) / 4.0 - 1.0;
        self.last_side = hand;
        // A hand on the mouse stays there while the other one types.
        if hand == Side::Right || self.tool == Tool::Pad {
            self.tool = Tool::Keys;
            self.nudge = 0.0;
        }
        self.hit(now, 1.0);
    }

    fn pad(&mut self, now: u64, side: Side, down: bool) {
        let (press, signal) = match side {
            Side::Left => (&mut self.pad_left, Signal::PadLeft),
            Side::Right => (&mut self.pad_right, Signal::PadRight),
        };
        if down {
            press.press(now, self.pose[signal], self.habits.speed);
            self.tool = Tool::Pad;
            self.last_side = side;
            self.hit(now, 0.7);
        } else {
            press.release();
        }
    }

    /// A press of strength `force`: the body feels it.
    fn hit(&mut self, now: u64, force: f32) {
        self.count = self.count.wrapping_add(1);
        self.notice(now);
        self.busy = (self.busy + 0.09).min(1.0);
        let side = match self.last_side {
            Side::Left => -1.0,
            Side::Right => 1.0,
        };
        let push = |speed: &mut f32, by: f32, most: f32| *speed = (*speed + by).clamp(-most, most);
        push(&mut self.speed_of[Signal::Hit], 14.0 * force, 26.0);
        push(&mut self.speed_of[Signal::Sway], 4.5 * force * side, 9.0);
    }

    fn plan_blink(&mut self) {
        let wait = 2_600_000 + u64::from(chance(self.count ^ (self.now >> 10) as u32)) * 14_000;
        self.blink_at = self.now + wait;
    }

    fn asleep(&self) -> bool {
        self.habits.sleep_after > 0.0
            && seconds(self.now.saturating_sub(self.last)) >= self.habits.sleep_after
    }

    /// Where each signal goes from here.
    fn targets(&self) -> Pose {
        let now = self.now;
        let asleep = self.asleep();
        let quiet = seconds(now.saturating_sub(self.last));
        let on_pad = self.tool == Tool::Pad;
        // The hand stays on the mouse when the other one types alone.
        let on_mouse = !on_pad
            && self.habits.mouse
            && self.habits.hands != Hands::Right
            && (self.tool == Tool::Mouse || self.habits.hands == Hands::Left);
        let on = |yes: bool| f32::from(u8::from(yes));
        let mut to = self.sticks;
        to[Signal::LeftKey] = self.left.target(now);
        to[Signal::RightKey] = self.right.target(now);
        to[Signal::ClickLeft] = self.click_left.target(now);
        to[Signal::ClickRight] = self.click_right.target(now);
        to[Signal::PadLeft] = self.pad_left.target(now);
        to[Signal::PadRight] = self.pad_right.target(now);
        to[Signal::OnMouse] = on(on_mouse);
        to[Signal::OnPad] = on(on_pad);
        to[Signal::MouseX] = self.mouse.0;
        to[Signal::MouseY] = self.mouse.1;
        to[Signal::Wheel] = if now < self.wheel_until {
            self.wheel
        } else {
            0.0
        };
        to[Signal::Sleep] = on(asleep);
        to[Signal::Busy] = self.busy;
        to[Signal::Blink] = on(self.habits.blinks && !asleep && now >= self.blink_at);
        if self.follows && quiet < 1.6 {
            let (x, y) = match self.tool {
                Tool::Keys if self.last_side == Side::Left => (-0.45, 0.7),
                Tool::Keys => (0.45, 0.7),
                Tool::Mouse => (0.35 + 0.65 * self.mouse.0, 0.25 + 0.5 * self.mouse.1),
                Tool::Pad => {
                    let sticks = self.sticks[Signal::StickLeftX] + self.sticks[Signal::StickRightX];
                    (sticks.clamp(-1.0, 1.0), 0.1)
                }
            };
            to[Signal::LookX] = x;
            to[Signal::LookY] = y;
        } else {
            to[Signal::LeftSpot] = 0.0;
            to[Signal::RightSpot] = 0.0;
        }
        to
    }

    /// The pose at `time_us`.
    pub fn at(&mut self, time_us: u64) -> Pose {
        let from = self.now;
        self.now = time_us.max(from);
        // After a long time without a picture there is nothing to catch up.
        let mut left = seconds(self.now - from).min(0.25);
        if self.now.saturating_sub(self.last_key) > FORGET_HELD_US {
            self.left.held = 0;
            self.right.held = 0;
        }
        if self.now.saturating_sub(self.mouse_at) > 900_000 {
            self.mouse = (0.0, 0.0);
        }
        self.busy = (self.busy - left * 0.45).max(0.0);
        // Past the end of a blink, the next one.
        if self.now >= self.blink_at + 110_000 {
            self.plan_blink();
        }
        let to = self.targets();
        while left > 0.0 {
            let step = left.min(0.004);
            left -= step;
            for &signal in SIGNALS {
                self.step(signal, to[signal], step * self.habits.speed);
            }
        }
        for &signal in SIGNALS {
            self.settle(signal, to[signal]);
        }
        self.pose
    }

    fn step(&mut self, signal: Signal, to: f32, dt: f32) {
        let (value, speed) = (&mut self.pose[signal], &mut self.speed_of[signal]);
        if signal == Signal::Spin {
            // It is pushed by how busy the user is, and slows down alone.
            *speed += (self.busy * 0.9 - *speed) * (dt * 3.0).min(1.0);
            *value = (*value + *speed * dt).fract();
            return;
        }
        let (pull, damping) = spring(signal, to);
        *speed += ((to - *value) * pull * pull - *speed * 2.0 * damping * pull) * dt;
        *value += *speed * dt;
    }

    /// Stop what is as good as there: the pose is then still.
    fn settle(&mut self, signal: Signal, to: f32) {
        let (value, speed) = (&mut self.pose[signal], &mut self.speed_of[signal]);
        if signal == Signal::Spin {
            if self.busy == 0.0 && *speed < 0.02 {
                *speed = 0.0;
            }
        } else if (*value - to).abs() < 0.0015 && speed.abs() < 0.03 {
            (*value, *speed) = (to, 0.0);
        }
    }
}

/// How hard a signal is pulled to its target, and how much it is held back:
/// under 1 it goes past and comes back.
fn spring(signal: Signal, to: f32) -> (f32, f32) {
    match signal {
        Signal::LeftKey | Signal::RightKey | Signal::PadLeft | Signal::PadRight => (62.0, 0.8),
        Signal::ClickLeft | Signal::ClickRight | Signal::Blink => (62.0, 1.0),
        Signal::LeftSpot | Signal::RightSpot | Signal::Wheel => (30.0, 0.9),
        Signal::MouseX | Signal::MouseY => (24.0, 0.95),
        Signal::OnMouse => (19.0, 0.85),
        Signal::OnPad => (13.0, 0.78),
        Signal::Hit => (24.0, 0.5),
        Signal::Sway => (13.0, 0.28),
        Signal::Sleep if to > 0.5 => (3.0, 1.0),
        Signal::Sleep => (16.0, 0.65),
        Signal::Busy => (8.0, 1.0),
        _ => (15.0, 0.9),
    }
}

/// A number from 0 to 255 that looks picked at random, always the same for
/// the same `seed`.
fn chance(seed: u32) -> u8 {
    let mut mixed = seed.wrapping_add(0x9e37_79b9);
    mixed = (mixed ^ (mixed >> 16)).wrapping_mul(0x85eb_ca6b);
    mixed = (mixed ^ (mixed >> 13)).wrapping_mul(0xc2b2_ae35);
    (mixed >> 24) as u8
}

#[cfg(test)]
mod tests;
