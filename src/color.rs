//! The colours of the user in place of those of a skin.

/// Red, green and blue.
pub type Rgb = [u8; 3];

/// Read `#rrggbb`, or `#rrggbbaa` whose opacity is left aside.
#[must_use]
pub fn read(text: &str) -> Option<Rgb> {
    let digits = text.strip_prefix('#')?;
    if !matches!(digits.len(), 6 | 8) || !digits.is_ascii() {
        return None;
    }
    let part = |at: usize| u8::from_str_radix(&digits[at..at + 2], 16).ok();
    Some([part(0)?, part(2)?, part(4)?])
}

/// Write `#rrggbb`.
#[must_use]
pub fn write([r, g, b]: Rgb) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// How light a colour looks, 0 to 255.
fn light([r, g, b]: Rgb) -> f32 {
    f32::from(r) * 0.299 + f32::from(g) * 0.587 + f32::from(b) * 0.114
}

/// `shade`, a shade of `main` in the skin, as the same shade of `chosen`:
/// as much darker, or as much nearer to white.
#[must_use]
pub fn shade(main: Rgb, shade: Rgb, chosen: Rgb) -> Rgb {
    if chosen == main {
        return shade;
    }
    let (from, to) = (light(main), light(shade));
    if to <= from {
        let left = if from > 0.0 { to / from } else { 1.0 };
        chosen.map(|part| (f32::from(part) * left).round() as u8)
    } else {
        let far = (to - from) / (255.0 - from);
        chosen.map(|part| (f32::from(part) + f32::from(255 - part) * far).round() as u8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_is_read_and_written() {
        assert_eq!(read("#7c3aed"), Some([0x7c, 0x3a, 0xed]));
        assert_eq!(read("#7C3AED80"), Some([0x7c, 0x3a, 0xed]));
        for wrong in ["7c3aed", "#7c3ae", "#zzzzzz", "", "#éééé"] {
            assert_eq!(read(wrong), None, "{wrong}");
        }
        assert_eq!(write([1, 2, 255]), "#0102ff");
    }

    #[test]
    fn shades_follow_the_colour_chosen() {
        let (violet, dark, light) = ([139, 92, 246], [109, 63, 216], [183, 155, 255]);
        // The skin's own colour gives the skin's own shades.
        assert_eq!(shade(violet, dark, violet), dark);
        let green = [40, 180, 90];
        assert_eq!(shade(violet, violet, green), green);
        let (darker, lighter) = (shade(violet, dark, green), shade(violet, light, green));
        assert!(darker[1] < green[1] && lighter[1] > green[1]);
        // Nothing is darker than black, nor lighter than white.
        assert_eq!(shade(violet, dark, [0, 0, 0]), [0, 0, 0]);
        assert_eq!(shade(violet, light, [255, 255, 255]), [255, 255, 255]);
    }
}
