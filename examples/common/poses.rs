//! The poses of a contact sheet, reached the way the plugin reaches them:
//! by inputs, over time.

#![allow(dead_code, reason = "each example takes what it needs")]

use openrecord_mascot::input::{Act, Side};
use openrecord_mascot::motion::{Habits, Mascot, Pose};
use openrecord_mascot::rig::Rig;
use tiny_skia::{Color, Pixmap, PixmapPaint, Transform};

pub const NAMES: [&str; 12] = [
    "rest",
    "left key",
    "right key",
    "both",
    "mouse left",
    "right click",
    "wheel",
    "gamepad",
    "gamepad, sticks",
    "very busy",
    "blink",
    "asleep",
];

const FRAME: u64 = 16_667;

/// A mascot led through `acts`, each at its time in milliseconds, and its
/// pose at `end`.
pub fn after(habits: Habits, acts: &[(u64, Act)], end: u64) -> Pose {
    let mut mascot = Mascot::new(habits, 0);
    let (mut now, mut next, mut pose) = (0, 0, Pose::default());
    while now <= end * 1000 {
        while let Some((at, act)) = acts.get(next).filter(|(at, _)| at * 1000 <= now) {
            mascot.told(at * 1000, *act);
            next += 1;
        }
        pose = mascot.at(now);
        now += FRAME;
    }
    pose
}

pub fn key(side: Side) -> Act {
    Act::Key {
        side: Some(side),
        down: true,
    }
}

pub fn stick(side: Side, across: bool, value: f32) -> Act {
    Act::Stick {
        side,
        across,
        value,
    }
}

pub fn pose(name: &str) -> Pose {
    let awake = Habits {
        blinks: false,
        sleep_after: 0.0,
        ..Habits::default()
    };
    let (left, right) = (key(Side::Left), key(Side::Right));
    let click = |side| Act::Click { side, down: true };
    let shift = |dx, dy| Act::Move { dx, dy };
    match name {
        "left key" => after(awake, &[(0, left)], 140),
        "right key" => after(awake, &[(0, right)], 140),
        "both" => after(awake, &[(0, left), (40, right)], 200),
        "mouse left" => after(awake, &[(0, shift(-300.0, -100.0))], 500),
        "right click" => after(
            awake,
            &[(0, shift(200.0, 100.0)), (400, click(Side::Right))],
            520,
        ),
        "wheel" => after(
            awake,
            &[(0, shift(30.0, 0.0)), (400, Act::Wheel { steps: 1.0 })],
            500,
        ),
        "gamepad" => after(awake, &[(0, stick(Side::Left, true, 0.2))], 900),
        "gamepad, sticks" => after(
            awake,
            &[
                (0, stick(Side::Left, true, 1.0)),
                (10, stick(Side::Right, false, -0.8)),
                (
                    600,
                    Act::PadButton {
                        side: Side::Right,
                        down: true,
                    },
                ),
            ],
            700,
        ),
        "very busy" => {
            let acts: Vec<_> = (0..30)
                .map(|n| (n * 60, if n % 2 == 0 { left } else { right }))
                .collect();
            after(awake, &acts, 1800)
        }
        "blink" => {
            let mut pose = Pose::default();
            pose[openrecord_mascot::motion::Signal::Blink] = 1.0;
            pose
        }
        "asleep" => after(
            Habits {
                sleep_after: 0.1,
                ..awake
            },
            &[],
            5000,
        ),
        _ => Pose::default(),
    }
}

/// Every pose of `NAMES`, `across` in a row.
pub fn sheet(rig: &Rig, across: u32) -> Pixmap {
    let (width, height) = rig.size();
    let down = (NAMES.len() as u32).div_ceil(across);
    let mut sheet = Pixmap::new(width * across, height * down).expect("a size");
    sheet.fill(Color::from_rgba8(86, 92, 110, 255));
    let mut canvas = Pixmap::new(width, height).expect("a size");
    for (n, name) in (0..).zip(NAMES) {
        rig.draw(&pose(name), &mut canvas);
        let (x, y) = (n % across * width, n / across * height);
        sheet.draw_pixmap(
            x as i32,
            y as i32,
            canvas.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    }
    sheet
}
