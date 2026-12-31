use super::*;

/// 60 pictures a second.
const FRAME: u64 = 16_667;

fn quiet() -> Habits {
    Habits {
        blinks: false,
        sleep_after: 0.0,
        ..Habits::default()
    }
}

fn key(side: Side, down: bool) -> Act {
    Act::Key {
        side: Some(side),
        down,
    }
}

/// A mascot and the time of its last picture.
struct Watched {
    mascot: Mascot,
    now: u64,
}

impl Watched {
    fn new(habits: Habits) -> Self {
        Self {
            mascot: Mascot::new(habits, 0),
            now: 0,
        }
    }

    fn tell(&mut self, act: Act) {
        self.mascot.told(self.now, act);
    }

    /// The poses of the next `ms` milliseconds.
    fn poses(&mut self, ms: u64) -> Vec<Pose> {
        let frames = ms * 1000 / FRAME;
        let poses = (0..frames).map(|_| {
            self.now += FRAME;
            self.mascot.at(self.now)
        });
        poses.collect()
    }

    fn after(&mut self, ms: u64) -> Pose {
        *self.poses(ms).last().expect("a pose")
    }
}

/// How many poses differ from the one before.
fn changes(poses: &[Pose]) -> usize {
    poses.windows(2).filter(|pair| pair[0] != pair[1]).count()
}

#[test]
fn a_key_moves_the_hand_of_its_side_and_everything_is_still_again() {
    let mut one = Watched::new(quiet());
    one.tell(key(Side::Left, true));
    let down = one.after(120);
    assert!(down[Signal::LeftKey] > 0.9, "{down:?}");
    assert_eq!(down[Signal::RightKey], 0.0);
    one.tell(key(Side::Left, false));
    one.after(6000);
    let rest = one.poses(5000);
    assert_eq!(changes(&rest), 0, "still once at rest");
    assert_eq!(rest[0][Signal::LeftKey], 0.0);
}

#[test]
fn nothing_moves_when_nothing_happens() {
    let mut one = Watched::new(quiet());
    assert_eq!(changes(&one.poses(60_000)), 0);
    // Blinks are the only movement of a mascot that waits.
    let mut one = Watched::new(Habits {
        blinks: true,
        ..quiet()
    });
    let moved = changes(&one.poses(60_000));
    assert!((60..400).contains(&moved), "{moved} pictures of 3600");
}

#[test]
fn a_mascot_asleep_is_still_even_with_its_blinks() {
    let mut one = Watched::new(Habits {
        sleep_after: 5.0,
        ..Habits::default()
    });
    assert_eq!(one.after(4000)[Signal::Sleep], 0.0);
    one.after(8000);
    let asleep = one.poses(60_000);
    assert_eq!(asleep[0][Signal::Sleep], 1.0);
    assert_eq!(changes(&asleep), 0);
    // A key wakes it up.
    one.tell(key(Side::Right, true));
    assert!(one.after(700)[Signal::Sleep] < 0.05);
}

#[test]
fn the_shortest_press_is_seen_and_a_second_one_too() {
    let mut one = Watched::new(quiet());
    one.tell(key(Side::Left, true));
    one.tell(key(Side::Left, false));
    let top = |poses: &[Pose]| {
        let presses = poses.iter().map(|pose| pose[Signal::LeftKey]);
        presses.fold(0.0, f32::max)
    };
    assert!(top(&one.poses(120)) > 0.9);
    // Another key while the first is held: the hand goes up in between.
    let mut one = Watched::new(quiet());
    one.tell(key(Side::Left, true));
    one.after(200);
    one.tell(key(Side::Left, true));
    let poses = one.poses(200);
    let least = poses.iter().map(|pose| pose[Signal::LeftKey]);
    assert!(least.fold(1.0, f32::min) < 0.5);
    assert!(poses.last().unwrap()[Signal::LeftKey] > 0.9);
}

#[test]
fn a_movement_never_jumps() {
    let mut one = Watched::new(quiet());
    let mut poses = vec![Pose::default()];
    for n in 0..60 {
        let side = if n % 3 == 0 { Side::Right } else { Side::Left };
        one.tell(key(side, true));
        poses.extend(one.poses(60));
        one.tell(key(side, false));
        if n % 7 == 0 {
            one.tell(Act::Move {
                dx: 900.0,
                dy: -300.0,
            });
        }
    }
    for pair in poses.windows(2) {
        for signal in [Signal::OnMouse, Signal::OnPad, Signal::LookX, Signal::Sway] {
            let step = (pair[0][signal] - pair[1][signal]).abs();
            assert!(step < 0.25, "{signal:?} moved by {step} in one picture");
        }
    }
    for pose in &poses {
        for &signal in SIGNALS {
            assert!(pose[signal].abs() < 1.6, "{signal:?} {}", pose[signal]);
        }
    }
}

#[test]
fn the_user_chooses_which_hand_answers() {
    let pressed = |hands, side| {
        let mut one = Watched::new(Habits { hands, ..quiet() });
        one.tell(key(side, true));
        let pose = one.after(120);
        (pose[Signal::LeftKey] > 0.5, pose[Signal::RightKey] > 0.5)
    };
    assert_eq!(pressed(Hands::Sides, Side::Left), (true, false));
    assert_eq!(pressed(Hands::Sides, Side::Right), (false, true));
    assert_eq!(pressed(Hands::Crossed, Side::Left), (false, true));
    assert_eq!(pressed(Hands::Left, Side::Right), (true, false));
    assert_eq!(pressed(Hands::Right, Side::Left), (false, true));
    let mut one = Watched::new(Habits {
        hands: Hands::Turns,
        ..quiet()
    });
    let mut left = 0;
    for _ in 0..10 {
        one.tell(key(Side::Left, true));
        let pose = one.after(120);
        left += u32::from(pose[Signal::LeftKey] > 0.5);
        one.tell(key(Side::Left, false));
        one.after(400);
    }
    assert_eq!(left, 5);
    let rest = one.after(5000);
    assert_eq!((rest[Signal::LeftKey], rest[Signal::RightKey]), (0.0, 0.0));
}

#[test]
fn the_right_hand_goes_to_the_mouse_and_comes_back() {
    let mut one = Watched::new(quiet());
    // The desk shook: not a move.
    one.tell(Act::Move { dx: 3.0, dy: 0.0 });
    assert_eq!(one.after(300)[Signal::OnMouse], 0.0);
    one.tell(Act::Move { dx: 200.0, dy: 0.0 });
    let there = one.after(500);
    assert!(there[Signal::OnMouse] > 0.95 && there[Signal::MouseX] > 0.5);
    // The left hand types: the right one stays.
    one.tell(key(Side::Left, true));
    assert!(one.after(500)[Signal::OnMouse] > 0.95);
    one.tell(key(Side::Right, true));
    assert!(one.after(700)[Signal::OnMouse] < 0.05);
}

#[test]
fn a_gamepad_is_taken_in_both_hands_and_a_trembling_stick_is_still() {
    let mut one = Watched::new(quiet());
    let stick = |value| Act::Stick {
        side: Side::Left,
        across: true,
        value,
    };
    // At rest a stick is never quite at 0.
    one.tell(stick(0.06));
    assert_eq!(one.after(500)[Signal::OnPad], 0.0);
    one.tell(stick(1.0));
    let held = one.after(1500);
    assert!(held[Signal::OnPad] > 0.98 && held[Signal::StickLeftX] > 0.98);
    one.after(5000);
    let still: Vec<Pose> = (0..100)
        .flat_map(|n| {
            one.tell(stick(if n % 2 == 0 { 0.999 } else { 0.99 }));
            one.poses(34)
        })
        .collect();
    assert_eq!(changes(&still), 0);
    let trigger = |value| Act::Trigger {
        side: Side::Right,
        value,
    };
    one.tell(trigger(0.9));
    assert!(one.after(120)[Signal::PadRight] > 0.9);
    one.tell(trigger(0.0));
    assert!(one.after(500)[Signal::PadRight] < 0.05);
    one.tell(key(Side::Left, true));
    assert!(one.after(900)[Signal::OnPad] < 0.05);
}

#[test]
fn a_pause_lets_go_of_everything_and_tells_nothing_more() {
    let mut one = Watched::new(quiet());
    one.tell(key(Side::Left, true));
    one.tell(Act::Click {
        side: Side::Right,
        down: true,
    });
    one.after(300);
    one.mascot.pause(true);
    // What comes anyway is left aside.
    one.tell(key(Side::Right, true));
    let mut rest = one.after(6000);
    rest[Signal::Spin] = 0.0;
    assert_eq!(rest, Pose::default());
    assert_eq!(changes(&one.poses(3000)), 0);
    one.mascot.pause(false);
    // The key held before the pause goes up: nothing to let go of.
    one.tell(key(Side::Left, false));
    one.tell(key(Side::Left, true));
    assert!(one.after(120)[Signal::LeftKey] > 0.9);
}

#[test]
fn a_key_whose_release_was_missed_does_not_hold_the_hand_for_ever() {
    let mut one = Watched::new(quiet());
    for _ in 0..40 {
        one.tell(key(Side::Left, true));
    }
    assert!(one.after(20_000)[Signal::LeftKey] > 0.99);
    assert_eq!(one.after(12_000)[Signal::LeftKey], 0.0);
}

#[test]
fn what_is_not_followed_does_nothing() {
    let mut one = Watched::new(Habits {
        keyboard: false,
        mouse: false,
        gamepads: false,
        ..quiet()
    });
    one.tell(key(Side::Left, true));
    one.tell(Act::Move { dx: 900.0, dy: 0.0 });
    one.tell(Act::Wheel { steps: 1.0 });
    one.tell(Act::PadButton {
        side: Side::Left,
        down: true,
    });
    assert_eq!(changes(&one.poses(2000)), 0);
}

#[test]
fn a_faster_mascot_is_there_sooner() {
    let at = |speed| {
        let mut one = Watched::new(Habits { speed, ..quiet() });
        one.tell(Act::Move { dx: 100.0, dy: 0.0 });
        one.after(100)[Signal::OnMouse]
    };
    assert!(at(2.0) > at(1.0) && at(1.0) > at(0.5));
}
