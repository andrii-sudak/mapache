//! OSM timestamps ("2024-05-01T12:34:56Z") <-> seconds since the Unix epoch.
//! Stored as `i64` instead of strings to keep primitives small.

/// Seconds since 1970 now (0 if the clock is before it).
pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// Parses `YYYY-MM-DDTHH:MM:SSZ`. Returns `None` for anything else.
pub fn parse(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() < 19 || b[4] != b'-' || b[7] != b'-' || b[10] != b'T' || b[13] != b':' || b[16] != b':' {
        return None;
    }
    let num = |r: std::ops::Range<usize>| -> Option<i64> { s.get(r)?.parse().ok() };
    let (y, mo, d) = (num(0..4)?, num(5..7)?, num(8..10)?);
    let (h, mi, se) = (num(11..13)?, num(14..16)?, num(17..19)?);
    Some(days_from_civil(y, mo, d) * 86_400 + h * 3600 + mi * 60 + se)
}

pub fn format(t: i64) -> String {
    let days = t.div_euclid(86_400);
    let secs = t.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        secs / 3600,
        secs % 3600 / 60,
        secs % 60
    )
}

/// For people: "2024-03-05 14:20" (UTC).
pub fn minutes(t: i64) -> String {
    format(t)[..16].replace('T', " ")
}

/// For people: "2024-03-05" (UTC).
pub fn day(t: i64) -> String {
    format(t)[..10].to_string()
}

// Howard Hinnant's civil calendar algorithms.
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    #[test]
    fn for_people() {
        use super::{day, minutes};
        assert_eq!(minutes(0), "1970-01-01 00:00");
        assert_eq!(minutes(1_709_648_400), "2024-03-05 14:20");
        assert_eq!(day(1_709_648_400), "2024-03-05");
        assert_eq!(minutes(-60), "1969-12-31 23:59");
    }

    #[test]
    fn roundtrip() {
        for s in ["1970-01-01T00:00:00Z", "2024-02-29T23:59:59Z", "2012-09-12T08:05:01Z"] {
            assert_eq!(super::format(super::parse(s).unwrap()), s);
        }
        assert_eq!(super::parse("1970-01-02T00:00:00Z"), Some(86_400));
        assert_eq!(super::parse("garbage"), None);
    }
}
