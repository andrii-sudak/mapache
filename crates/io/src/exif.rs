//! Just enough EXIF to place a photo: its GPS position, the direction the
//! camera faced, when it was taken and how it is turned, from a JPEG's
//! APP1 segment (TIFF tags, both byte orders).

/// What a photo's EXIF says about where and when.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PhotoInfo {
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    /// Degrees clockwise from north (true or magnetic, as the camera says).
    pub direction: Option<f32>,
    /// "2026-11-20 14:05:31" (the camera's clock, no time zone).
    pub taken: Option<String>,
    /// EXIF orientation (1 upright; 3, 6, 8 turned; 2, 4, 5, 7 mirrored).
    pub orientation: u16,
}

struct Tiff<'a> {
    d: &'a [u8],
    le: bool,
}

impl Tiff<'_> {
    fn u16(&self, at: usize) -> Option<u16> {
        let b = self.d.get(at..at + 2)?;
        Some(if self.le { u16::from_le_bytes([b[0], b[1]]) } else { u16::from_be_bytes([b[0], b[1]]) })
    }
    fn u32(&self, at: usize) -> Option<u32> {
        let b = self.d.get(at..at + 4)?;
        let a = [b[0], b[1], b[2], b[3]];
        Some(if self.le { u32::from_le_bytes(a) } else { u32::from_be_bytes(a) })
    }
    /// The entries of the directory at `at`: (tag, type, count, value
    /// field's offset).
    fn ifd(&self, at: usize) -> Vec<(u16, u16, u32, usize)> {
        let Some(n) = self.u16(at) else { return Vec::new() };
        (0..n as usize)
            .filter_map(|i| {
                let e = at + 2 + i * 12;
                Some((self.u16(e)?, self.u16(e + 2)?, self.u32(e + 4)?, e + 8))
            })
            .collect()
    }
    /// Where an entry's data is: in the field when it fits in 4 bytes,
    /// else at the offset written there.
    fn data(&self, typ: u16, count: u32, field: usize) -> Option<usize> {
        let size = match typ {
            1 | 2 | 7 => 1,
            3 => 2,
            4 | 9 => 4,
            5 | 10 => 8,
            _ => return None,
        } * count as usize;
        if size <= 4 { Some(field) } else { self.u32(field).map(|o| o as usize) }
    }
    fn rational(&self, at: usize) -> Option<f64> {
        let (n, d) = (self.u32(at)?, self.u32(at + 4)?);
        (d != 0).then(|| n as f64 / d as f64)
    }
    fn text(&self, at: usize, count: u32) -> Option<String> {
        let b = self.d.get(at..at + count as usize)?;
        Some(String::from_utf8_lossy(b).trim_end_matches('\0').trim().to_string())
    }
}

/// The TIFF block of a JPEG's EXIF (APP1 "Exif\0\0").
fn exif_block(jpeg: &[u8]) -> Option<&[u8]> {
    if jpeg.get(0..2)? != [0xFF, 0xD8] {
        return None;
    }
    let mut i = 2;
    while i + 4 <= jpeg.len() {
        if jpeg[i] != 0xFF {
            return None;
        }
        let marker = jpeg[i + 1];
        let len = u16::from_be_bytes([jpeg[i + 2], jpeg[i + 3]]) as usize;
        if marker == 0xE1 && jpeg.get(i + 4..i + 10) == Some(b"Exif\0\0") {
            return jpeg.get(i + 10..(i + 2 + len).min(jpeg.len()));
        }
        // Image data starts: no EXIF before it.
        if marker == 0xDA {
            return None;
        }
        i += 2 + len;
    }
    None
}

/// Read a JPEG's position, direction, time and orientation (its start is
/// enough: EXIF comes first).
pub fn read(jpeg: &[u8]) -> Option<PhotoInfo> {
    let d = exif_block(jpeg)?;
    let le = match d.get(0..2)? {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    let t = Tiff { d, le };
    let ifd0 = t.u32(4)? as usize;
    let mut info = PhotoInfo { orientation: 1, ..Default::default() };
    let (mut gps, mut exif) = (None, None);
    for (tag, typ, count, field) in t.ifd(ifd0) {
        match tag {
            0x0112 => info.orientation = t.u16(field).unwrap_or(1),
            0x8825 => gps = t.u32(field).map(|o| o as usize),
            0x8769 => exif = t.u32(field).map(|o| o as usize),
            0x0132 if info.taken.is_none() => info.taken = t.data(typ, count, field).and_then(|a| t.text(a, count)),
            _ => {}
        }
    }
    if let Some(e) = exif {
        for (tag, typ, count, field) in t.ifd(e) {
            if tag == 0x9003 {
                info.taken = t.data(typ, count, field).and_then(|a| t.text(a, count)).or(info.taken.take());
            }
        }
    }
    // "2026:11:20 14:05:31" → "2026-11-20 14:05:31".
    info.taken = info.taken.map(|s| s.replacen(':', "-", 2));
    if let Some(g) = gps {
        let (mut lat_ref, mut lon_ref, mut lat, mut lon) = ('N', 'E', None, None);
        for (tag, typ, count, field) in t.ifd(g) {
            let at = t.data(typ, count, field);
            match tag {
                1 => lat_ref = t.d.get(field).map(|&c| c as char).unwrap_or('N'),
                3 => lon_ref = t.d.get(field).map(|&c| c as char).unwrap_or('E'),
                2 | 4 if count == 3 => {
                    let a = at?;
                    let dms = (t.rational(a)?, t.rational(a + 8)?, t.rational(a + 16)?);
                    let deg = dms.0 + dms.1 / 60.0 + dms.2 / 3600.0;
                    if tag == 2 { lat = Some(deg) } else { lon = Some(deg) }
                }
                17 => info.direction = at.and_then(|a| t.rational(a)).map(|v| v as f32),
                _ => {}
            }
        }
        info.lat = lat.map(|v| if lat_ref == 'S' { -v } else { v });
        info.lon = lon.map(|v| if lon_ref == 'W' { -v } else { v });
    }
    Some(info)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A tiny JPEG (no picture) with EXIF: big-endian, orientation 6,
    /// DateTimeOriginal, and GPS 19°25'57.36"N 99°7'59.52"W facing 270°.
    pub fn sample_jpeg() -> Vec<u8> {
        let mut t: Vec<u8> = Vec::new();
        let u16b = |v: u16| v.to_be_bytes();
        let u32b = |v: u32| v.to_be_bytes();
        // Header: MM, 42, IFD0 at 8.
        t.extend(b"MM");
        t.extend(u16b(42));
        t.extend(u32b(8));
        // IFD0 at 8: 3 entries (orientation, ExifIFD, GPSIFD).
        let ifd0_len = 2 + 3 * 12 + 4;
        let exif_at = 8 + ifd0_len;
        let exif_len = 2 + 12 + 4;
        let date_at = exif_at + exif_len;
        let date = b"2026:11:20 14:05:31\0";
        let gps_at = date_at + date.len();
        t.extend(u16b(3));
        t.extend(u16b(0x0112)); t.extend(u16b(3)); t.extend(u32b(1)); t.extend(u16b(6)); t.extend(u16b(0));
        t.extend(u16b(0x8769)); t.extend(u16b(4)); t.extend(u32b(1)); t.extend(u32b(exif_at as u32));
        t.extend(u16b(0x8825)); t.extend(u16b(4)); t.extend(u32b(1)); t.extend(u32b(gps_at as u32));
        t.extend(u32b(0));
        // Exif IFD: DateTimeOriginal.
        t.extend(u16b(1));
        t.extend(u16b(0x9003)); t.extend(u16b(2)); t.extend(u32b(date.len() as u32)); t.extend(u32b(date_at as u32));
        t.extend(u32b(0));
        t.extend(date);
        // GPS IFD: 6 entries, rationals after it.
        let gps_len = 2 + 6 * 12 + 4;
        let lat_at = gps_at + gps_len;
        let lon_at = lat_at + 24;
        let dir_at = lon_at + 24;
        t.extend(u16b(6));
        t.extend(u16b(1)); t.extend(u16b(2)); t.extend(u32b(2)); t.extend(b"N\0\0\0");
        t.extend(u16b(2)); t.extend(u16b(5)); t.extend(u32b(3)); t.extend(u32b(lat_at as u32));
        t.extend(u16b(3)); t.extend(u16b(2)); t.extend(u32b(2)); t.extend(b"W\0\0\0");
        t.extend(u16b(4)); t.extend(u16b(5)); t.extend(u32b(3)); t.extend(u32b(lon_at as u32));
        t.extend(u16b(16)); t.extend(u16b(2)); t.extend(u32b(2)); t.extend(b"T\0\0\0");
        t.extend(u16b(17)); t.extend(u16b(5)); t.extend(u32b(1)); t.extend(u32b(dir_at as u32));
        t.extend(u32b(0));
        for (n, d) in [(19, 1), (25, 1), (5736, 100), (99, 1), (7, 1), (5952, 100), (270, 1)] {
            t.extend(u32b(n));
            t.extend(u32b(d));
        }
        let mut j = vec![0xFF, 0xD8, 0xFF, 0xE1];
        j.extend(((t.len() + 8) as u16).to_be_bytes());
        j.extend(b"Exif\0\0");
        j.extend(t);
        j.extend([0xFF, 0xD9]);
        j
    }

    #[test]
    fn reads_position_direction_time_and_orientation() {
        let info = read(&sample_jpeg()).unwrap();
        assert!((info.lat.unwrap() - 19.432_6).abs() < 1e-6, "{info:?}");
        assert!((info.lon.unwrap() + 99.133_2).abs() < 1e-6, "{info:?}");
        assert_eq!(info.direction, Some(270.0));
        assert_eq!(info.taken.as_deref(), Some("2026-11-20 14:05:31"));
        assert_eq!(info.orientation, 6);
        assert!(read(b"not a jpeg").is_none());
    }
}
