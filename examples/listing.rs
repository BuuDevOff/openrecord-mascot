//! Draws the pictures of the listing: `cargo run --release --example listing`.
//! The mascots come from the plugin's own code, led by made-up inputs, over a
//! plain background in place of a scene.

use openrecord_mascot::color;
use openrecord_mascot::motion::Pose;
use openrecord_mascot::rig::{Chosen, Rig};
use openrecord_mascot::skin::BuiltIn;
use tiny_skia::{
    Color, FillRule, GradientStop, LinearGradient, Paint, PathBuilder, Pixmap, PixmapPaint, Point,
    RadialGradient, Rect, SpreadMode, Transform,
};

#[path = "common/poses.rs"]
mod poses;

const NONE: Chosen = [None; 3];

fn stop(at: f32, [r, g, b, a]: [u8; 4]) -> GradientStop {
    GradientStop::new(at, Color::from_rgba8(r, g, b, a))
}

/// A page of 1600 x 900 from `one` to `other`.
fn page(one: [u8; 4], other: [u8; 4]) -> Pixmap {
    let mut page = Pixmap::new(1600, 900).expect("a size");
    let shader = LinearGradient::new(
        Point::from_xy(0.0, 0.0),
        Point::from_xy(1600.0, 900.0),
        vec![stop(0.0, one), stop(1.0, other)],
        SpreadMode::Pad,
        Transform::identity(),
    );
    fill(&mut page, shader.expect("a gradient"));
    page
}

fn fill(page: &mut Pixmap, shader: tiny_skia::Shader) {
    let paint = Paint {
        shader,
        ..Paint::default()
    };
    let all = Rect::from_xywh(0.0, 0.0, page.width() as f32, page.height() as f32);
    page.fill_rect(all.expect("a page"), &paint, Transform::identity(), None);
}

/// A soft light around (`x`, `y`).
fn light(page: &mut Pixmap, x: f32, y: f32, radius: f32, [r, g, b, a]: [u8; 4]) {
    let at = Point::from_xy(x, y);
    let shader = RadialGradient::new(
        at,
        0.0,
        at,
        radius,
        vec![stop(0.0, [r, g, b, a]), stop(1.0, [r, g, b, 0])],
        SpreadMode::Pad,
        Transform::identity(),
    );
    fill(page, shader.expect("a gradient"));
}

/// A mascot `height` pixels high, its corner at (`x`, `y`).
fn put(page: &mut Pixmap, one: BuiltIn, pose: &Pose, chosen: &Chosen, height: u32, x: i32, y: i32) {
    let rig = Rig::new(&one.skin(), height, chosen).expect("a skin of the plugin's own");
    let (width, height) = rig.size();
    let mut canvas = Pixmap::new(width, height).expect("a size");
    rig.draw(pose, &mut canvas);
    let plain = PixmapPaint::default();
    page.draw_pixmap(x, y, canvas.as_ref(), &plain, Transform::identity(), None);
}

fn save(page: &Pixmap, name: &str) {
    page.save_png(format!("listing/{name}.png"))
        .expect("a file to write");
}

/// The twelve poses of a mascot, on rounded cards.
fn poses_of(one: BuiltIn, back: [[u8; 4]; 2], card: [u8; 4]) -> Pixmap {
    let mut sheet = page(back[0], back[1]);
    let rig = Rig::new(&one.skin(), 270, &NONE).expect("a skin of the plugin's own");
    let (width, height) = rig.size();
    let mut canvas = Pixmap::new(width, height).expect("a size");
    for (n, name) in (0..).zip(poses::NAMES) {
        let (x, y) = (20 + n % 4 * 393, 18 + n / 4 * 291);
        let mut paint = Paint::default();
        paint.set_color_rgba8(card[0], card[1], card[2], card[3]);
        let path = rounded(x as f32, y as f32, 381.0, 282.0, 26.0);
        sheet.fill_path(
            &path,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
        rig.draw(&poses::pose(name), &mut canvas);
        let plain = PixmapPaint::default();
        let left = x + (381 - width as i32) / 2;
        sheet.draw_pixmap(
            left,
            y + 5,
            canvas.as_ref(),
            &plain,
            Transform::identity(),
            None,
        );
    }
    sheet
}

fn rounded(x: f32, y: f32, width: f32, height: f32, r: f32) -> tiny_skia::Path {
    let mut path = PathBuilder::new();
    let (right, bottom) = (x + width, y + height);
    path.move_to(x + r, y);
    path.line_to(right - r, y);
    path.quad_to(right, y, right, y + r);
    path.line_to(right, bottom - r);
    path.quad_to(right, bottom, right - r, bottom);
    path.line_to(x + r, bottom);
    path.quad_to(x, bottom, x, bottom - r);
    path.line_to(x, y + r);
    path.quad_to(x, y, x + r, y);
    path.close();
    path.finish().expect("a path")
}

fn main() {
    let night = [[20, 14, 36, 255], [52, 28, 104, 255]];
    let mut banner = page(night[0], night[1]);
    light(&mut banner, 560.0, 380.0, 620.0, [124, 58, 237, 130]);
    light(&mut banner, 1290.0, 520.0, 420.0, [45, 199, 182, 70]);
    let (busy, playing) = (poses::pose("very busy"), poses::pose("gamepad, sticks"));
    put(&mut banner, BuiltIn::Reel, &playing, &NONE, 510, 900, 330);
    put(&mut banner, BuiltIn::Flicker, &busy, &NONE, 800, 20, 60);
    save(&banner, "banner");

    save(
        &poses_of(BuiltIn::Flicker, night, [255, 255, 255, 20]),
        "flicker",
    );
    let sea = [[10, 24, 36, 255], [20, 66, 82, 255]];
    save(&poses_of(BuiltIn::Reel, sea, [255, 255, 255, 20]), "reel");

    let mut colors = page([30, 24, 44, 255], [66, 52, 92, 255]);
    let looks = [
        (
            BuiltIn::Flicker,
            "#f472b6",
            "#22d3ee",
            "#5b2b52",
            "left key",
        ),
        (BuiltIn::Reel, "#f5c542", "#e2445c", "#5a4632", "very busy"),
        (
            BuiltIn::Flicker,
            "#e8e4f2",
            "#7c3aed",
            "#2b2838",
            "right click",
        ),
        (BuiltIn::Reel, "#ef5da8", "#7c5cff", "#3a2f5c", "asleep"),
        (BuiltIn::Flicker, "#4cc38a", "#ffb020", "#6b4a34", "gamepad"),
        (BuiltIn::Reel, "#6f8cff", "#ffd166", "#26324f", "right key"),
    ];
    for (n, (one, body, accent, desk, pose)) in (0..).zip(looks) {
        let chosen = [body, accent, desk].map(color::read);
        let (x, y) = (8 + n % 3 * 528, 30 + n / 3 * 430);
        put(&mut colors, one, &poses::pose(pose), &chosen, 396, x, y);
    }
    save(&colors, "colors");

    let text = std::fs::read_to_string("listing/logo.svg").expect("the logo");
    let tree = resvg::usvg::Tree::from_str(&text, &resvg::usvg::Options::default());
    let mut logo = Pixmap::new(512, 512).expect("a size");
    resvg::render(
        &tree.expect("an SVG"),
        Transform::identity(),
        &mut logo.as_mut(),
    );
    save(&logo, "logo");
}
