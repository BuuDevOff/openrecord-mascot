//! Measures what a skin takes to prepare and to draw:
//! `cargo run --release --example measure`.

use std::time::Instant;

use openrecord_mascot::input::{Act, Side};
use openrecord_mascot::motion::{Habits, Mascot};
use openrecord_mascot::rig::{straight, Rig};
use openrecord_mascot::skin::BuiltIn;
use tiny_skia::Pixmap;

const PICTURES: u64 = 1200;

fn main() {
    println!("skin, size, prepare ms, parts MiB, mean ms, 95 % under ms, longest ms");
    for one in BuiltIn::ALL {
        for height in [300, 450, 900] {
            let start = Instant::now();
            let rig = Rig::new(&one.skin(), height, &[None; 3]).expect("a skin");
            let prepared = start.elapsed().as_secs_f64() * 1000.0;
            let (width, height) = rig.size();
            let mut canvas = Pixmap::new(width, height).expect("a size");
            let mut pixels = Vec::new();
            let mut mascot = Mascot::new(Habits::default(), 0);
            let mut times = Vec::new();
            for n in 1..=PICTURES {
                // Someone who types and moves the mouse all the time.
                let side = if n % 14 == 0 { Side::Right } else { Side::Left };
                if n % 7 == 0 {
                    let key = |down| Act::Key {
                        side: Some(side),
                        down,
                    };
                    mascot.told(n * 16_667, key(true));
                    mascot.told(n * 16_667, key(false));
                }
                let dx = if n % 80 < 40 { 9.0 } else { -9.0 };
                mascot.told(n * 16_667, Act::Move { dx, dy: 2.0 });
                let start = Instant::now();
                let pose = mascot.at(n * 16_667);
                rig.draw(&pose, &mut canvas);
                straight(&canvas, false, &mut pixels);
                times.push(start.elapsed().as_secs_f64() * 1000.0);
            }
            times.sort_by(f64::total_cmp);
            let mean = times.iter().sum::<f64>() / times.len() as f64;
            println!(
                "{one:?}, {width}x{height}, {prepared:.1}, {:.1}, {mean:.2}, {:.2}, {:.2}",
                rig.bytes() as f64 / 1_048_576.0,
                times[times.len() * 95 / 100],
                times[times.len() - 1],
            );
        }
    }
}
