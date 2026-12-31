//! Draws a skin in a pose. Each part is drawn once, at the size of the
//! source; a picture is then those parts put together, moved and turned.

use std::collections::BTreeMap;

use resvg::usvg::{self, ImageHrefResolver, Node, Options, Tree};
use tiny_skia::{
    Color, FilterQuality, LineCap, Paint, PathBuilder, Pixmap, PixmapPaint, Point, Stroke,
    Transform,
};

use crate::blit;
use crate::color::{self, Rgb};
use crate::motion::{Pose, Signal};
use crate::skin::{extension, Content, Group, Limb, Refused, Skin, MAX_SIDE};

/// Most bytes the parts of one skin may take, once drawn.
pub const MAX_PARTS_BYTES: usize = 64 * 1024 * 1024;
/// Deepest nesting and most elements of an SVG.
const MAX_DEPTH: usize = 24;
const MAX_NODES: usize = 20_000;

/// The colours of the user, for those of `COLOR_NAMES` they chose.
pub type Chosen = [Option<Rgb>; 3];

/// A part, drawn.
struct Sprite {
    pixels: Pixmap,
    /// Its corner in the picture, in pixels.
    x: i32,
    y: i32,
}

enum Part {
    Sprite(Sprite),
    Limb(Limb),
}

struct Drawn {
    part: Part,
    group: Option<usize>,
    show: Vec<(Signal, [f32; 2])>,
}

/// A skin ready to be drawn at one size, with one set of colours.
pub struct Rig {
    width: u32,
    height: u32,
    scale: f32,
    groups: Vec<Group>,
    layers: Vec<Drawn>,
    /// The movements the skin uses.
    follows: Vec<Signal>,
}

impl Rig {
    /// Draw the parts of `skin` for pictures `height` pixels high.
    pub fn new(skin: &Skin, height: u32, chosen: &Chosen) -> Result<Self, Refused> {
        let [skin_width, skin_height] = skin.size;
        let scale = height as f32 / skin_height as f32;
        let width = ((skin_width as f32 * scale).round() as u32).max(1);
        let swaps = swaps(skin, chosen);
        let mut trees = BTreeMap::new();
        for (name, bytes) in &skin.files {
            if extension(name) == "svg" {
                trees.insert(name.as_str(), read_svg(name, bytes, &swaps)?);
            }
        }
        let mut layers: Vec<Drawn> = Vec::new();
        let mut taken = 0;
        for layer in &skin.layers {
            let part = match &layer.content {
                Content::Limb(limb) => Part::Limb(recolored(limb, &swaps)),
                Content::Picture { file, element, at } => {
                    let sprite = match trees.get(file.as_str()) {
                        Some(tree) => draw_svg(tree, file, element.as_deref(), *at, scale)?,
                        None => draw_png(&skin.files[file], file, *at, scale)?,
                    };
                    let Some(sprite) = sprite else { continue };
                    taken += sprite.pixels.data().len();
                    if taken > MAX_PARTS_BYTES {
                        return Err(Refused::because("the pictures of the skin are too large"));
                    }
                    Part::Sprite(sprite)
                }
            };
            layers.push(Drawn {
                part,
                group: layer.group,
                show: layer.show.clone(),
            });
        }
        let mut follows: Vec<Signal> = Vec::new();
        for group in &skin.groups {
            follows.extend(group.moves.iter().map(|(signal, _)| *signal));
        }
        for layer in &layers {
            follows.extend(layer.show.iter().map(|(signal, _)| *signal));
        }
        follows.sort_unstable();
        follows.dedup();
        Ok(Self {
            width,
            height,
            scale,
            groups: skin.groups.clone(),
            layers,
            follows,
        })
    }

    #[must_use]
    pub const fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// `pose` without the movements this skin does not use: two poses that
    /// are then the same are the same picture.
    #[must_use]
    pub fn seen(&self, pose: &Pose) -> Pose {
        let mut seen = Pose::default();
        for &signal in &self.follows {
            seen[signal] = pose[signal];
        }
        seen
    }

    /// What the drawn parts take, in bytes.
    #[must_use]
    pub fn bytes(&self) -> usize {
        let sizes = self.layers.iter().map(|layer| match &layer.part {
            Part::Sprite(sprite) => sprite.pixels.data().len(),
            Part::Limb(_) => 0,
        });
        sizes.sum()
    }

    /// Draw `pose` on `canvas`, of the size of the rig.
    pub fn draw(&self, pose: &Pose, canvas: &mut Pixmap) {
        canvas.fill(Color::TRANSPARENT);
        let mut places: Vec<Transform> = Vec::with_capacity(self.groups.len());
        for group in &self.groups {
            let own = moved(group, pose);
            places.push(match group.parent {
                Some(parent) => places[parent].pre_concat(own),
                None => own,
            });
        }
        let place = |group: Option<usize>| group.map_or(Transform::identity(), |n| places[n]);
        for layer in &self.layers {
            let seen: f32 = layer
                .show
                .iter()
                .map(|&(signal, [from, to])| seen(pose[signal], from, to))
                .product();
            if seen < 0.004 {
                continue;
            }
            match &layer.part {
                Part::Sprite(sprite) => self.put(sprite, place(layer.group), seen, canvas),
                Part::Limb(limb) => {
                    let end = |(group, [x, y]): (Option<usize>, [f32; 2])| {
                        let mut at = Point::from_xy(x, y);
                        place(group).map_point(&mut at);
                        at
                    };
                    self.stroke(limb, end(limb.from), end(limb.to), seen, canvas);
                }
            }
        }
    }

    fn put(&self, sprite: &Sprite, place: Transform, seen: f32, canvas: &mut Pixmap) {
        // The places are in the skin's own units.
        let place = if place.is_identity() {
            place
        } else {
            place
                .post_scale(self.scale, self.scale)
                .pre_scale(1.0 / self.scale, 1.0 / self.scale)
        };
        blit::put(&sprite.pixels, sprite.x, sprite.y, place, seen, canvas);
    }

    fn stroke(&self, limb: &Limb, from: Point, to: Point, seen: f32, canvas: &mut Pixmap) {
        let middle = (
            f32::midpoint(from.x, to.x) + limb.bend[0],
            f32::midpoint(from.y, to.y) + limb.bend[1],
        );
        let mut path = PathBuilder::new();
        path.move_to(from.x, from.y);
        path.quad_to(middle.0, middle.1, to.x, to.y);
        let Some(path) = path.finish() else { return };
        let outline = limb
            .outline
            .map(|(color, width)| (color, limb.width + 2.0 * width));
        for (color, width) in outline.into_iter().chain([(limb.color, limb.width)]) {
            let [r, g, b] = color;
            let mut paint = Paint::default();
            paint.set_color_rgba8(r, g, b, (seen * 255.0) as u8);
            let stroke = Stroke {
                width,
                line_cap: LineCap::Round,
                ..Stroke::default()
            };
            let scale = Transform::from_scale(self.scale, self.scale);
            canvas.stroke_path(&path, &paint, &stroke, scale, None);
        }
    }
}

/// How far `value` went from `from` to `to`, 0 to 1.
fn seen(value: f32, from: f32, to: f32) -> f32 {
    if from == to {
        return f32::from(u8::from(value >= from));
    }
    ((value - from) / (to - from)).clamp(0.0, 1.0)
}

/// Where `group` is in `pose`, from its parent.
fn moved(group: &Group, pose: &Pose) -> Transform {
    let (mut x, mut y, mut turn, mut wide, mut tall) = (0.0, 0.0, 0.0, 1.0_f32, 1.0_f32);
    for (signal, by) in &group.moves {
        let far = pose[*signal];
        x += by.x * far;
        y += by.y * far;
        turn += by.turn * far;
        wide += by.wide * far;
        tall += by.tall * far;
    }
    if (x, y, turn, wide, tall) == (0.0, 0.0, 0.0, 1.0, 1.0) {
        return Transform::identity();
    }
    let [px, py] = group.pivot;
    Transform::from_translate(px + x, py + y)
        .pre_concat(Transform::from_rotate(turn))
        .pre_scale(wide.clamp(0.02, 8.0), tall.clamp(0.02, 8.0))
        .pre_translate(-px, -py)
}

/// Each colour of the skin that changes, and the one it becomes.
fn swaps(skin: &Skin, chosen: &Chosen) -> Vec<(Rgb, Rgb)> {
    let mut swaps = Vec::new();
    for (shades, chosen) in skin.colors.iter().zip(chosen) {
        if let (Some(&main), Some(chosen)) = (shades.first(), chosen) {
            let shades = shades.iter();
            swaps.extend(shades.map(|&one| (one, color::shade(main, one, *chosen))));
        }
    }
    swaps
}

fn swapped(color: Rgb, swaps: &[(Rgb, Rgb)]) -> Rgb {
    let mut swaps = swaps.iter();
    swaps
        .find(|(from, _)| *from == color)
        .map_or(color, |(_, to)| *to)
}

fn recolored(limb: &Limb, swaps: &[(Rgb, Rgb)]) -> Limb {
    Limb {
        color: swapped(limb.color, swaps),
        outline: limb
            .outline
            .map(|(color, width)| (swapped(color, swaps), width)),
        ..limb.clone()
    }
}

/// `text` with each `#rrggbb` of `swaps` replaced.
fn recolor(text: &str, swaps: &[(Rgb, Rgb)]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('#') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        match rest.get(..7).and_then(color::read) {
            Some(color) => {
                out.push_str(&color::write(swapped(color, swaps)));
                rest = &rest[7..];
            }
            None => {
                out.push('#');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn read_svg(name: &str, bytes: &[u8], swaps: &[(Rgb, Rgb)]) -> Result<Tree, Refused> {
    let text = std::str::from_utf8(bytes)
        .map_err(|_| Refused::because(format!("{name} is not a text in UTF-8")))?;
    // What repeats itself can grow without end once read.
    if ["<use", "<!ENTITY", "<!DOCTYPE"]
        .iter()
        .any(|word| text.contains(word))
    {
        return Err(Refused::because(format!(
            "{name} holds <use> or a DOCTYPE: expand it first"
        )));
    }
    let options = Options {
        // Nothing is read from outside, nor from a picture inside.
        image_href_resolver: ImageHrefResolver {
            resolve_data: Box::new(|_, _, _| None),
            resolve_string: Box::new(|_, _| None),
        },
        ..Options::default()
    };
    let text = recolor(text, swaps);
    let tree = Tree::from_str(&text, &options)
        .map_err(|_| Refused::because(format!("{name} is not an SVG")))?;
    let size = tree.size();
    let most = MAX_SIDE as f32;
    let mut nodes = 0;
    if size.width() > most || size.height() > most || !is_simple(tree.root(), 0, &mut nodes) {
        return Err(Refused::because(format!("{name} is too large")));
    }
    Ok(tree)
}

fn is_simple(group: &usvg::Group, depth: usize, nodes: &mut usize) -> bool {
    *nodes += group.children().len();
    depth <= MAX_DEPTH
        && *nodes <= MAX_NODES
        && group.children().iter().all(|node| match node {
            Node::Group(inner) => is_simple(inner, depth + 1, nodes),
            _ => true,
        })
}

/// A canvas for what is at (`x`, `y`) of the skin and `width` by `height`,
/// with a margin that keeps its edges smooth when it turns; and its corner.
fn canvas_for(
    [x, y]: [f32; 2],
    [width, height]: [f32; 2],
    scale: f32,
) -> Option<(Pixmap, i32, i32)> {
    let (left, top) = ((x * scale).floor() - 2.0, (y * scale).floor() - 2.0);
    let right = ((x + width) * scale).ceil() + 2.0;
    let bottom = ((y + height) * scale).ceil() + 2.0;
    let (width, height) = (right - left, bottom - top);
    if width * height * 4.0 > MAX_PARTS_BYTES as f32 {
        return None;
    }
    let pixels = Pixmap::new(width as u32, height as u32)?;
    Some((pixels, left as i32, top as i32))
}

fn draw_svg(
    tree: &Tree,
    file: &str,
    element: Option<&str>,
    at: [f32; 2],
    scale: f32,
) -> Result<Option<Sprite>, Refused> {
    let too_large = || Refused::because(format!("{file} is too large"));
    let Some(id) = element else {
        let size = [tree.size().width(), tree.size().height()];
        let (mut pixels, x, y) = canvas_for(at, size, scale).ok_or_else(too_large)?;
        let place = Transform::from_translate(at[0] * scale - x as f32, at[1] * scale - y as f32)
            .pre_scale(scale, scale);
        resvg::render(tree, place, &mut pixels.as_mut());
        return Ok(trimmed(Sprite { pixels, x, y }));
    };
    let node = tree
        .node_by_id(id)
        .ok_or_else(|| Refused::because(format!("{file} has no element \"{id}\"")))?;
    let Some(bounds) = node.abs_layer_bounding_box() else {
        return Ok(None);
    };
    let corner = [bounds.x() + at[0], bounds.y() + at[1]];
    let size = [bounds.width(), bounds.height()];
    let (mut pixels, x, y) = canvas_for(corner, size, scale).ok_or_else(too_large)?;
    let place =
        Transform::from_translate(corner[0] * scale - x as f32, corner[1] * scale - y as f32)
            .pre_scale(scale, scale);
    resvg::render_node(node, place, &mut pixels.as_mut());
    Ok(trimmed(Sprite { pixels, x, y }))
}

/// The width and height a PNG says it has, before it is decoded.
fn png_size(bytes: &[u8]) -> Option<[u32; 2]> {
    let header = bytes.get(..24)?;
    if !header.starts_with(b"\x89PNG\r\n\x1a\n") || &header[12..16] != b"IHDR" {
        return None;
    }
    let number = |at: usize| Some(u32::from_be_bytes(header[at..at + 4].try_into().ok()?));
    Some([number(16)?, number(20)?])
}

fn draw_png(bytes: &[u8], file: &str, at: [f32; 2], scale: f32) -> Result<Option<Sprite>, Refused> {
    let not_png = || Refused::because(format!("{file} is not a PNG"));
    let too_large = || Refused::because(format!("{file} is larger than {MAX_SIDE} pixels"));
    let [width, height] = png_size(bytes).ok_or_else(not_png)?;
    if width > MAX_SIDE || height > MAX_SIDE {
        return Err(too_large());
    }
    let mut whole = Pixmap::decode_png(bytes).map_err(|_| not_png())?;
    let size = [width as f32, height as f32];
    let (mut pixels, x, y) = canvas_for(at, size, scale).ok_or_else(too_large)?;
    // By halves first: one step down to a small size would skip pixels.
    let mut left = [scale, scale];
    while left[0] < 0.5 && whole.width() > 1 && whole.height() > 1 {
        let before = [whole.width(), whole.height()];
        whole = halved(&whole).ok_or_else(too_large)?;
        left[0] *= before[0] as f32 / whole.width() as f32;
        left[1] *= before[1] as f32 / whole.height() as f32;
    }
    let paint = PixmapPaint {
        quality: FilterQuality::Bilinear,
        ..PixmapPaint::default()
    };
    let place = Transform::from_translate(at[0] * scale - x as f32, at[1] * scale - y as f32)
        .pre_scale(left[0], left[1]);
    pixels.draw_pixmap(0, 0, whole.as_ref(), &paint, place, None);
    Ok(trimmed(Sprite { pixels, x, y }))
}

/// Half the size, each pixel the mean of four.
fn halved(from: &Pixmap) -> Option<Pixmap> {
    let (width, height) = (from.width() / 2, from.height() / 2);
    let mut to = Pixmap::new(width, height)?;
    let line = from.width() as usize * 4;
    let source = from.data();
    for (n, part) in to.data_mut().iter_mut().enumerate() {
        let (pixel, channel) = (n / 4, n % 4);
        let (x, y) = (pixel % width as usize, pixel / width as usize);
        let at = y * 2 * line + x * 8 + channel;
        let sum = [at, at + 4, at + line, at + line + 4].map(|at| u16::from(source[at]));
        *part = ((sum.iter().sum::<u16>() + 2) / 4) as u8;
    }
    Some(to)
}

/// `sprite` without its empty edges but for a margin; `None` when all of it
/// is empty.
fn trimmed(sprite: Sprite) -> Option<Sprite> {
    let (width, height) = (sprite.pixels.width(), sprite.pixels.height());
    let (mut left, mut top, mut right, mut bottom) = (width, height, 0, 0);
    let line = width as usize * 4;
    for (y, row) in (0..height).zip(sprite.pixels.data().chunks_exact(line)) {
        let filled = |pixel: &[u8; 4]| pixel[3] != 0;
        let Some(first) = row.as_chunks::<4>().0.iter().position(filled) else {
            continue;
        };
        let last = row
            .as_chunks::<4>()
            .0
            .iter()
            .rposition(filled)
            .unwrap_or(first);
        (left, right) = (left.min(first as u32), right.max(last as u32 + 1));
        (top, bottom) = (top.min(y), y + 1);
    }
    if right == 0 {
        return None;
    }
    let (left, top) = (left.saturating_sub(2), top.saturating_sub(2));
    let (right, bottom) = ((right + 2).min(width), (bottom + 2).min(height));
    let area = tiny_skia::IntRect::from_xywh(left as i32, top as i32, right - left, bottom - top)?;
    Some(Sprite {
        pixels: sprite.pixels.clone_rect(area)?,
        x: sprite.x + left as i32,
        y: sprite.y + top as i32,
    })
}

/// The pixels of `canvas` with straight alpha in `out`, flipped from left to
/// right when `mirror`.
pub fn straight(canvas: &Pixmap, mirror: bool, out: &mut Vec<u8>) {
    out.clear();
    out.extend_from_slice(canvas.data());
    for pixel in out.as_chunks_mut::<4>().0 {
        let alpha = u32::from(pixel[3]);
        if alpha != 0 && alpha != 255 {
            for part in &mut pixel[..3] {
                *part = ((u32::from(*part) * 255 + alpha / 2) / alpha).min(255) as u8;
            }
        }
    }
    if mirror {
        for row in out.chunks_exact_mut(canvas.width() as usize * 4) {
            row.as_chunks_mut::<4>().0.reverse();
        }
    }
}

#[cfg(test)]
mod tests;
