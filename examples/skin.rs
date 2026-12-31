//! Draws a skin in every pose, to look at it while it is made:
//!
//! ```sh
//! cargo run --release --example skin -- skins/flicker sheet.png
//! ```
//!
//! The first argument is a folder or a zip file. It says why a skin would be
//! refused.

use std::path::Path;
use std::process::ExitCode;

#[path = "common/poses.rs"]
mod poses;

use openrecord_mascot::rig::Rig;
use openrecord_mascot::skin::Skin;

fn main() -> ExitCode {
    let mut arguments = std::env::args().skip(1);
    let (Some(skin), Some(out)) = (arguments.next(), arguments.next()) else {
        eprintln!("skin <folder or zip> <sheet.png>");
        return ExitCode::FAILURE;
    };
    let rig = Skin::open(Path::new(&skin)).and_then(|skin| Rig::new(&skin, 300, &[None; 3]));
    match rig {
        Ok(rig) => {
            let sheet = poses::sheet(&rig, 4);
            sheet.save_png(&out).expect("a file to write");
            println!("{out}: {}", poses::NAMES.join(", "));
            ExitCode::SUCCESS
        }
        Err(refused) => {
            eprintln!("{skin}: {refused}");
            ExitCode::FAILURE
        }
    }
}
