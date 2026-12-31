//! Puts a drawn part on the picture, moved and turned. Most of a part is
//! empty or opaque, and this passes over both quickly: a picture of a scene
//! has a few milliseconds.
//!
//! A pixel is four bytes in one number, its colours multiplied by its alpha,
//! and two of its channels are worked out at a time.

use tiny_skia::{Pixmap, Transform};

const PAIR: u32 = 0x00ff_00ff;

/// `from` on its way to `to`, `far` out of 256.
fn between(from: u32, to: u32, far: u32) -> u32 {
    let near = 256 - far;
    let low = ((from & PAIR) * near + (to & PAIR) * far) >> 8;
    let high = ((from >> 8) & PAIR) * near + ((to >> 8) & PAIR) * far;
    (low & PAIR) | (high & !PAIR)
}

/// `pixel` times `by`, out of 256.
fn faded(pixel: u32, by: u32) -> u32 {
    let low = ((pixel & PAIR) * by) >> 8;
    let high = ((pixel >> 8) & PAIR) * by;
    (low & PAIR) | (high & !PAIR)
}

/// Put `pixel` over `under`.
fn over(pixel: u32, under: &mut [u8; 4]) {
    let left = 255 - (pixel >> 24);
    let mixed = if left == 0 {
        pixel
    } else {
        // Out of 255 and rounded: what is opaque stays so.
        let kept = |pair: u32| {
            let pair = pair * left + 0x0080_0080;
            ((pair + ((pair >> 8) & PAIR)) >> 8) & PAIR
        };
        let under = u32::from_le_bytes(*under);
        pixel + (kept(under & PAIR) | kept((under >> 8) & PAIR) << 8)
    };
    *under = mixed.to_le_bytes();
}

/// Put `part` on `canvas`, its corner at (`x`, `y`), `opacity` out of 256.
fn put_still(part: &Pixmap, x: i32, y: i32, opacity: u32, canvas: &mut Pixmap) {
    let (width, height) = (canvas.width() as i32, canvas.height() as i32);
    let (left, right) = (x.max(0), (x + part.width() as i32).min(width));
    let (top, bottom) = (y.max(0), (y + part.height() as i32).min(height));
    if left >= right || top >= bottom {
        return;
    }
    let source = part.data().as_chunks::<4>().0;
    let target = canvas.data_mut().as_chunks_mut::<4>().0;
    let long = (right - left) as usize;
    for row in top..bottom {
        let from = (row - y) as usize * part.width() as usize + (left - x) as usize;
        let to = row as usize * width as usize + left as usize;
        for (pixel, under) in source[from..from + long].iter().zip(&mut target[to..]) {
            let pixel = u32::from_le_bytes(*pixel);
            if pixel != 0 {
                let pixel = if opacity == 256 {
                    pixel
                } else {
                    faded(pixel, opacity)
                };
                over(pixel, under);
            }
        }
    }
}

/// The part of `0..=last` where `start + n * step` stays in `0..most`, the
/// three in 65,536ths.
fn inside(start: i64, step: i64, most: i64, span: &mut (i64, i64)) {
    let (first, last) = match step {
        0 if (0..most).contains(&start) => return,
        0 => (1, 0),
        1.. => (
            (-start).div_euclid(step) + i64::from((-start).rem_euclid(step) != 0),
            (most - 1 - start).div_euclid(step),
        ),
        _ => (
            (start - most + 1).div_euclid(-step)
                + i64::from((start - most + 1).rem_euclid(-step) != 0),
            start.div_euclid(-step),
        ),
    };
    *span = (span.0.max(first), span.1.min(last));
}

/// Put `part`, whose corner is at (`x`, `y`) before `place` moves it, on
/// `canvas`. A part has an empty margin, which nothing is read past.
pub fn put(part: &Pixmap, x: i32, y: i32, place: Transform, seen: f32, canvas: &mut Pixmap) {
    let opacity = (seen * 256.0).round().clamp(0.0, 256.0) as u32;
    if place.is_identity() {
        put_still(part, x, y, opacity, canvas);
        return;
    }
    let place = place.pre_translate(x as f32, y as f32);
    let Some(back) = place.invert() else { return };
    let (width, height) = (part.width() as f32, part.height() as f32);
    let corners = [(0.0, 0.0), (width, 0.0), (0.0, height), (width, height)]
        .map(|(x, y)| place.ky * x + place.sy * y + place.ty);
    let top = corners.iter().copied().fold(f32::MAX, f32::min).floor();
    let bottom = corners.iter().copied().fold(f32::MIN, f32::max).ceil();
    let top = top.clamp(0.0, canvas.height() as f32) as usize;
    let bottom = bottom.clamp(0.0, canvas.height() as f32) as usize;

    let fixed = |value: f32| (f64::from(value) * 65_536.0) as i64;
    let (across, down) = (fixed(back.sx), fixed(back.ky));
    let line = part.width() as usize;
    // One less: each pixel is read with the ones after it.
    let most = (
        i64::from(part.width() - 1) << 16,
        i64::from(part.height() - 1) << 16,
    );
    let source = part.data().as_chunks::<4>().0;
    let wide = canvas.width() as usize;
    let target = canvas.data_mut().as_chunks_mut::<4>().0;
    for row in top..bottom {
        // From the middle of a pixel to the middle of a pixel.
        let at = row as f32 + 0.5;
        let start_x = fixed(back.sx * 0.5 + back.kx * at + back.tx - 0.5);
        let start_y = fixed(back.ky * 0.5 + back.sy * at + back.ty - 0.5);
        let mut span = (0, wide as i64 - 1);
        inside(start_x, across, most.0, &mut span);
        inside(start_y, down, most.1, &mut span);
        if span.0 > span.1 {
            continue;
        }
        let (mut from_x, mut from_y) = (start_x + span.0 * across, start_y + span.0 * down);
        let row = &mut target[row * wide..][span.0 as usize..=span.1 as usize];
        for under in row {
            let at = (from_y >> 16) as usize * line + (from_x >> 16) as usize;
            let (far_x, far_y) = ((from_x >> 8) as u32 & 255, (from_y >> 8) as u32 & 255);
            from_x += across;
            from_y += down;
            let read = |at: usize| u32::from_le_bytes(source[at]);
            let four = [read(at), read(at + 1), read(at + line), read(at + line + 1)];
            if four == [0; 4] {
                continue;
            }
            let mut pixel = if four == [four[0]; 4] {
                four[0]
            } else {
                between(
                    between(four[0], four[1], far_x),
                    between(four[2], four[3], far_x),
                    far_y,
                )
            };
            if opacity != 256 {
                pixel = faded(pixel, opacity);
            }
            over(pixel, under);
        }
    }
}

#[cfg(test)]
mod tests {
    use tiny_skia::{Color, FilterQuality, PixmapPaint, PremultipliedColorU8};

    use super::*;

    /// A part with edges, a hole, half-seen pixels and an empty margin.
    fn part() -> Pixmap {
        let mut part = Pixmap::new(40, 30).unwrap();
        for y in 3..27_usize {
            for x in 3..37_usize {
                let alpha = match (x / 5 + y / 5) % 4 {
                    0 => 0,
                    1 => 128,
                    _ => 255,
                };
                let red = (x * 6).min(alpha) as u8;
                let blue = (y * 8).min(alpha) as u8;
                part.pixels_mut()[y * 40 + x] =
                    PremultipliedColorU8::from_rgba(red, 0, blue, alpha as u8).unwrap();
            }
        }
        part
    }

    /// The same as tiny-skia draws, which is slower, to a few levels.
    #[test]
    fn a_part_is_put_as_tiny_skia_puts_it() {
        let part = part();
        // tiny-skia rounds a move to whole pixels unless it turns a little.
        let shift = |x, y| Transform::from_row(1.0, 0.0001, 0.0, 1.0, x, y);
        let places = [
            Transform::identity(),
            shift(7.25, -4.5),
            Transform::from_rotate(33.0).post_translate(30.0, 5.0),
            Transform::from_rotate(-100.0).post_translate(20.0, 70.0),
            Transform::from_scale(1.0, 0.4).post_translate(3.0, 20.0),
            // Half of it, or all of it, outside.
            shift(-25.0, -15.0),
            shift(60.5, 40.0),
            shift(500.0, 0.0),
        ];
        for place in places {
            for seen in [1.0, 0.5] {
                let mut mine = Pixmap::new(80, 60).unwrap();
                mine.fill(Color::from_rgba8(20, 90, 30, 200));
                let mut other = mine.clone();
                put(&part, 5, 6, place, seen, &mut mine);
                let paint = PixmapPaint {
                    opacity: seen,
                    quality: if place.is_identity() {
                        FilterQuality::Nearest
                    } else {
                        FilterQuality::Bilinear
                    },
                    ..PixmapPaint::default()
                };
                other.draw_pixmap(5, 6, part.as_ref(), &paint, place, None);
                let pairs = mine.data().iter().zip(other.data());
                let far = pairs.clone().filter(|(a, b)| a.abs_diff(**b) > 6).count();
                assert!(far == 0, "{place:?} {seen}: {far} bytes differ");
            }
        }
    }

    #[test]
    fn an_opaque_pixel_stays_opaque_and_no_colour_goes_past_its_alpha() {
        let mut canvas = Pixmap::new(80, 60).unwrap();
        canvas.fill(Color::WHITE);
        for turn in 0..40_u8 {
            let place = Transform::from_rotate(f32::from(turn) * 9.0).post_translate(40.0, 30.0);
            put(&part(), -20, -15, place, 0.7, &mut canvas);
        }
        for pixel in canvas.data().as_chunks::<4>().0 {
            assert!(pixel[3] == 255, "{pixel:?}");
            assert!(pixel[..3].iter().all(|part| *part <= pixel[3]), "{pixel:?}");
        }
    }
}
