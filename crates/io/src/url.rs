//! Percent-encoding for URLs and IRIs: one copy for the OSM API, OAuth,
//! Nominatim, the wikis, remote control and ontology exports. Works on
//! bytes, so any text (accents, `%` before a non-ASCII letter) is safe.

/// Every byte but the unreserved ones (`A–Z a–z 0–9 - _ . ~`) as `%XX`:
/// for a query value or a path part.
pub fn encode(s: &str) -> String {
    encode_with(s, false)
}

/// As [`encode`], with spaces as `+` (form encoding).
pub fn encode_form(s: &str) -> String {
    encode_with(s, true)
}

fn encode_with(s: &str, plus: bool) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' if plus => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// `%XX` back to bytes (an IRI, a path); `+` stays. A `%` without two hex
/// digits after it stays as it is; bytes that aren't UTF-8 become `�`.
pub fn decode(s: &str) -> String {
    decode_with(s, false)
}

/// As [`decode`], with `+` as a space (a query string, a form).
pub fn decode_form(s: &str) -> String {
    decode_with(s, true)
}

fn decode_with(s: &str, plus: bool) -> String {
    let b = s.as_bytes();
    let hex = |c: u8| (c as char).to_digit(16);
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' if i + 2 < b.len() => match (hex(b[i + 1]), hex(b[i + 2])) {
                (Some(h), Some(l)) => {
                    out.push((h * 16 + l) as u8);
                    i += 3;
                    continue;
                }
                _ => out.push(b'%'),
            },
            b'+' if plus => out.push(b' '),
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A user's page on an OSM site (`web`: "https://www.openstreetmap.org",
/// a trailing slash or not).
pub fn user_page(web: &str, user: &str) -> String {
    format!("{}/user/{}", web.trim_end_matches('/'), encode(user))
}

/// A changeset's page on an OSM site.
pub fn changeset_page(web: &str, id: impl std::fmt::Display) -> String {
    format!("{}/changeset/{id}", web.trim_end_matches('/'))
}

/// A note's page on an OSM site.
pub fn note_page(web: &str, id: impl std::fmt::Display) -> String {
    format!("{}/note/{id}", web.trim_end_matches('/'))
}

/// An object's page on an OSM site ("…/way/12").
pub fn object_page(web: &str, id: mapache_core::OsmId) -> String {
    format!("{}/{}/{}", web.trim_end_matches('/'), id.kind.name(), id.id)
}

/// The last part of an address or a path (its file name), without its
/// `?query` or `#fragment`; "" for none.
pub fn file_name(s: &str) -> &str {
    let s = s.split(['?', '#']).next().unwrap_or(s);
    s.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or("")
}

/// `s` made safe to name a file: folded (`core::text::fold`: lower case,
/// without accents), ASCII letters, digits, `-` and `_` kept, each run of
/// anything else one `-`, none at the ends ("" when nothing is left).
pub fn slug(s: &str) -> String {
    let mut out = String::new();
    for c in mapache_core::text::fold(s).chars() {
        if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
            out.push(c);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').to_string()
}

/// `s` without `suffix` at its end, any ASCII case (`x.OSM` → `x`).
pub fn strip_suffix_ci<'a>(s: &'a str, suffix: &str) -> Option<&'a str> {
    let i = s.len().checked_sub(suffix.len())?;
    (s.is_char_boundary(i) && s[i..].eq_ignore_ascii_case(suffix)).then(|| &s[..i])
}

/// A name for what came in a file (an address or a path): its file name
/// without any of `exts` at its end, as a [`slug`]; `fallback` when
/// nothing is left.
pub fn file_slug(name: &str, exts: &[&str], fallback: &str) -> String {
    let mut stem = file_name(name);
    while let Some(s) = exts.iter().find_map(|e| strip_suffix_ci(stem, e)) {
        stem = s;
    }
    match slug(stem) {
        s if s.is_empty() => fallback.to_string(),
        s => s,
    }
}

/// Whether an id can name a file or a folder of its own: ASCII letters,
/// digits, `-`, `_` and `.` (not first), at most 100. An id read from a
/// file (`../settings`, an absolute path) would otherwise write and
/// delete files anywhere.
pub fn safe_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 100 && !id.starts_with('.') && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names_and_slugs() {
        assert_eq!(file_name("https://x.org/a/Rules.mapcss?v=2#top"), "Rules.mapcss");
        assert_eq!(file_name("C:\\packs\\mis presets.xml"), "mis presets.xml");
        assert_eq!(file_name("https://x.org/dir/"), "dir");
        assert_eq!(slug("mis presets (v2)"), "mis-presets-v2");
        assert_eq!(slug("my_rules"), "my_rules");
        assert_eq!(slug("¿?"), "");
        assert_eq!(file_slug("https://x.org/Café Norte.MAPCSS.zip?v=1", &[".zip", ".mapcss"], "style"), "cafe-norte");
        assert_eq!(file_slug("/tmp/.json", &[".json"], "presets"), "presets");
        assert!(safe_id("oswm.walk-1") && !safe_id("../settings") && !safe_id(".hidden") && !safe_id("a/b"));
    }

    #[test]
    fn round_trips() {
        assert_eq!(encode("Zócalo CDMX/1"), "Z%C3%B3calo%20CDMX%2F1");
        assert_eq!(encode_form("Zócalo CDMX"), "Z%C3%B3calo+CDMX");
        for s in ["Zócalo CDMX", "a+b=c&d", "amenity/restaurant", "sidewalk:left", ""] {
            assert_eq!(decode(&encode(s)), s);
            assert_eq!(decode_form(&encode_form(s)), s);
        }
    }

    #[test]
    fn pages() {
        let id = mapache_core::OsmId { kind: mapache_core::OsmType::Way, id: 12 };
        for web in ["https://www.openstreetmap.org", "https://www.openstreetmap.org/"] {
            assert_eq!(user_page(web, "Ana María"), "https://www.openstreetmap.org/user/Ana%20Mar%C3%ADa");
            assert_eq!(changeset_page(web, 7), "https://www.openstreetmap.org/changeset/7");
            assert_eq!(object_page(web, id), "https://www.openstreetmap.org/way/12");
        }
    }

    #[test]
    fn decoding_never_panics() {
        assert_eq!(decode_form("a%2Cb+c%"), "a,b c%");
        assert_eq!(decode("a+b"), "a+b", "an IRI keeps its plus");
        // A `%` before a letter that isn't ASCII, or at the very end.
        assert_eq!(decode("%aé"), "%aé");
        assert_eq!(decode("x%a€"), "x%a€");
        assert_eq!(decode("%"), "%");
        assert_eq!(decode("%4"), "%4");
        assert_eq!(decode("%41"), "A");
        assert_eq!(decode("%zz"), "%zz");
    }
}
