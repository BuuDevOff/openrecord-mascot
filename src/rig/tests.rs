use super::*;
use crate::motion::SIGNALS;
use crate::skin::{BuiltIn, MANIFEST};

const NONE: Chosen = [None; 3];

fn skin(layers: &str, files: &[(&str, &[u8])]) -> Skin {
    let text = format!(
        r##"{{"format":"openrecord.mascot-skin","version":1,"name":"Test","size":[64,48],
        "colors":{{"body":["#ff0000","#800000"]}},
        "groups":[{{"name":"g","moves":{{"hit":{{"x":20}}}}}},{{"name":"h","in":"g","moves":{{"hit":{{"y":20}}}}}}],
        "layers":[{layers}]}}"##
    );
    let mut all = vec![(MANIFEST, text.as_bytes())];
    all.extend_from_slice(files);
    Skin::built_in(&all).unwrap()
}

fn svg(body: &str) -> String {
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="48">{body}</svg>"#)
}

fn drawn(rig: &Rig, pose: &Pose) -> Pixmap {
    let (width, height) = rig.size();
    let mut canvas = Pixmap::new(width, height).unwrap();
    rig.draw(pose, &mut canvas);
    canvas
}

fn at(canvas: &Pixmap, x: u32, y: u32) -> [u8; 4] {
    let pixel = canvas.pixel(x, y).unwrap();
    [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()]
}

const RED: [u8; 4] = [255, 0, 0, 255];
const EMPTY: [u8; 4] = [0; 4];

#[test]
fn a_group_moves_with_its_parent_and_a_layer_shows_with_its_signal() {
    let square = svg(r##"<rect id="a" x="4" y="4" width="10" height="10" fill="#ff0000"/>"##);
    let files: [(&str, &[u8]); 1] = [("a.svg", square.as_bytes())];
    let rig = Rig::new(
        &skin(r#"{"picture":"a.svg#a","in":"h"}"#, &files),
        48,
        &NONE,
    )
    .unwrap();
    let rest = drawn(&rig, &Pose::default());
    assert_eq!((at(&rest, 9, 9), at(&rest, 29, 29)), (RED, EMPTY));
    let hit = drawn(&rig, &Pose::with(&[(Signal::Hit, 1.0)]));
    assert_eq!((at(&hit, 9, 9), at(&hit, 29, 29)), (EMPTY, RED));

    let layers = r#"{"picture":"a.svg","show":{"busy":[0.5,1]}}"#;
    let rig = Rig::new(&skin(layers, &files), 48, &NONE).unwrap();
    assert_eq!(at(&drawn(&rig, &Pose::default()), 9, 9), EMPTY);
    let busy = |value| drawn(&rig, &Pose::with(&[(Signal::Busy, value)]));
    assert_eq!(at(&busy(1.0), 9, 9), RED);
    let half = at(&busy(0.75), 9, 9)[3];
    assert!((120..136).contains(&half), "{half}");
}

#[test]
fn a_limb_joins_two_groups() {
    let limb = r##"{"limb":{"from":{"at":[10,10]},"to":{"in":"g","at":[10,40]},"width":6,"color":"#ff0000"}}"##;
    let rig = Rig::new(&skin(limb, &[]), 48, &NONE).unwrap();
    let rest = drawn(&rig, &Pose::default());
    assert_eq!((at(&rest, 10, 25), at(&rest, 20, 25)), (RED, EMPTY));
    let hit = drawn(&rig, &Pose::with(&[(Signal::Hit, 1.0)]));
    assert_eq!((at(&hit, 10, 25), at(&hit, 20, 25)), (EMPTY, RED));
}

#[test]
fn the_colours_of_the_user_replace_those_of_the_skin() {
    let two = svg(
        r##"<rect width="10" height="10" fill="#FF0000"/><rect x="20" width="10" height="10" fill="#800000"/><rect x="40" width="10" height="10" fill="#00f"/>"##,
    );
    let skin = skin(r#"{"picture":"a.svg"}"#, &[("a.svg", two.as_bytes())]);
    let rig = Rig::new(&skin, 48, &[Some([0, 255, 0]), None, None]).unwrap();
    let picture = drawn(&rig, &Pose::default());
    assert_eq!(at(&picture, 5, 5), [0, 255, 0, 255]);
    let dark = at(&picture, 25, 5);
    assert!(dark[0] == 0 && (120..136).contains(&dark[1]), "{dark:?}");
    assert_eq!(at(&picture, 45, 5), [0, 0, 255, 255]);
}

#[test]
fn a_png_is_drawn_at_the_size_of_the_source() {
    let mut whole = Pixmap::new(64, 48).unwrap();
    whole.fill(Color::from_rgba8(255, 0, 0, 255));
    let png = whole.encode_png().unwrap();
    let skin = skin(r#"{"picture":"a.png"}"#, &[("a.png", &png)]);
    for (height, width) in [(48, 64), (96, 128), (12, 16)] {
        let rig = Rig::new(&skin, height, &NONE).unwrap();
        assert_eq!(rig.size(), (width, height));
        assert_eq!(
            at(&drawn(&rig, &Pose::default()), width / 2, height / 2),
            RED
        );
    }
}

#[test]
fn pictures_that_cost_too_much_are_refused() {
    let refused = |name: &str, bytes: &[u8]| {
        let skin = skin(&format!(r#"{{"picture":"{name}"}}"#), &[(name, bytes)]);
        let refused = Rig::new(&skin, 48, &NONE).err().expect("a refusal");
        refused.to_string()
    };
    // A PNG that says it is 60,000 pixels wide, in a few bytes.
    let mut png = Pixmap::new(1, 1).unwrap().encode_png().unwrap();
    png[16..20].copy_from_slice(&60_000_u32.to_be_bytes());
    assert!(refused("a.png", &png).contains("larger than 2048"));
    assert!(refused("a.png", b"GIF89a").contains("not a PNG"));
    let again = svg(r##"<g id="a"><path d="M0 0"/></g><use href="#a"/>"##);
    assert!(refused("a.svg", again.as_bytes()).contains("<use>"));
    let wide = r#"<svg xmlns="http://www.w3.org/2000/svg" width="9000" height="10"/>"#;
    assert!(refused("a.svg", wide.as_bytes()).contains("too large"));
    let open = r##"<g opacity="0.9">"##.repeat(40);
    let deep = svg(&format!(
        r##"{open}<rect width="5" height="5"/><rect width="5" height="5"/>{}"##,
        "</g>".repeat(40)
    ));
    assert!(refused("a.svg", deep.as_bytes()).contains("too large"));
    assert!(refused("a.svg", b"<svg").contains("not an SVG"));
}

#[test]
fn a_picture_inside_an_svg_is_not_read() {
    let secret = std::env::temp_dir().join(format!("{}-secret.png", std::process::id()));
    let mut red = Pixmap::new(8, 8).unwrap();
    red.fill(Color::from_rgba8(255, 0, 0, 255));
    red.save_png(&secret).unwrap();
    let path = secret.to_str().unwrap().replace('\\', "/");
    let body = svg(&format!(r#"<image width="64" height="48" href="{path}"/>"#));
    let skin = skin(r#"{"picture":"a.svg"}"#, &[("a.svg", body.as_bytes())]);
    let rig = Rig::new(&skin, 48, &NONE).unwrap();
    std::fs::remove_file(secret).unwrap();
    assert_eq!(rig.bytes(), 0, "nothing to draw");
}

#[test]
fn alpha_is_straight_and_a_mirror_flips() {
    let mut canvas = Pixmap::new(2, 1).unwrap();
    canvas
        .data_mut()
        .copy_from_slice(&[64, 0, 0, 128, 0, 0, 0, 0]);
    let mut out = Vec::new();
    straight(&canvas, false, &mut out);
    assert_eq!(out, [128, 0, 0, 128, 0, 0, 0, 0]);
    straight(&canvas, true, &mut out);
    assert_eq!(out, [0, 0, 0, 0, 128, 0, 0, 128]);
}

/// Every signal moves something in the skins of the plugin, and nothing
/// touches the edge of the picture.
#[test]
fn the_skins_of_the_plugin_show_every_movement() {
    for one in BuiltIn::ALL {
        let rig = Rig::new(&one.skin(), 300, &NONE).unwrap();
        assert_eq!(rig.size(), (400, 300));
        let rest = drawn(&rig, &Pose::default());
        for &signal in SIGNALS {
            let held = match signal {
                // Seen only with something in the hands, or with a key.
                Signal::StickRightX | Signal::StickRightY => Some(Signal::OnPad),
                Signal::Spin if one == BuiltIn::Flicker => continue,
                _ => None,
            };
            let with = |value| {
                let mut pose = Pose::with(&[(signal, value)]);
                if let Some(held) = held {
                    pose[held] = 1.0;
                }
                drawn(&rig, &pose)
            };
            let before = if held.is_some() {
                with(0.0)
            } else {
                rest.clone()
            };
            let value = if signal == Signal::Spin { 0.1 } else { 1.0 };
            let moved = with(value);
            assert!(
                moved != before,
                "{one:?} does nothing for {}",
                signal.name()
            );
            let (width, height) = rig.size();
            for y in 0..height {
                let sides = [at(&moved, 0, y)[3], at(&moved, width - 1, y)[3]];
                assert_eq!(sides, [0, 0], "{one:?} is cut by {}", signal.name());
            }
            assert!((0..width).all(|x| at(&moved, x, 0)[3] == 0));
        }
    }
}

#[test]
fn a_movement_the_skin_does_not_use_changes_nothing() {
    let square = svg(r##"<rect width="10" height="10" fill="#ff0000"/>"##);
    let layer = r#"{"picture":"a.svg","show":{"busy":[1,0]}}"#;
    let rig = Rig::new(&skin(layer, &[("a.svg", square.as_bytes())]), 48, &NONE).unwrap();
    let seen = rig.seen(&Pose::with(&[(Signal::Busy, 0.5), (Signal::Spin, 0.5)]));
    assert_eq!(seen, Pose::with(&[(Signal::Busy, 0.5)]));
}
