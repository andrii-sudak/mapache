//! Colours written as text: one reading of hex colours for map styles,
//! the settings, building colours and ontology packs.

/// `#rgb`, `#rrggbb` or `#rrggbbaa` (either case) as red, green, blue and
/// alpha; anything else (no `#`, another length, a sign) is None.
pub fn hex(s: &str) -> Option<[u8; 4]> {
    let h = s.trim().strip_prefix('#')?;
    if !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let n = u32::from_str_radix(h, 16).ok()?;
    match h.len() {
        3 => Some([((n >> 8) & 0xf) as u8 * 17, ((n >> 4) & 0xf) as u8 * 17, (n & 0xf) as u8 * 17, 255]),
        6 => Some([(n >> 16) as u8, (n >> 8) as u8, n as u8, 255]),
        8 => Some([(n >> 24) as u8, (n >> 16) as u8, (n >> 8) as u8, n as u8]),
        _ => None,
    }
}

/// An sRGB byte as linear light (0…1).
pub fn linear(c: u8) -> f32 {
    let c = c as f32 / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

#[cfg(test)]
mod tests {
    use super::hex;

    #[test]
    fn the_three_lengths_and_nothing_else() {
        assert_eq!(hex("#abc"), Some([0xaa, 0xbb, 0xcc, 255]));
        assert_eq!(hex(" #A0B1C2 "), Some([0xa0, 0xb1, 0xc2, 255]));
        assert_eq!(hex("#a0b1c280"), Some([0xa0, 0xb1, 0xc2, 0x80]));
        for bad in ["abc", "#abcd", "#+abcde", "#ggg", "#", ""] {
            assert_eq!(hex(bad), None, "{bad}");
        }
    }
}
