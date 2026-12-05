//! Text as compared and searched: one folding for preset search, the
//! command palette, panel filters, brand names and file names; words
//! with quotes, and quoting for the languages Mapache writes.

/// Lowercase and without the accents of the Latin alphabets (Spanish,
/// Portuguese, French, Catalan, German, the Nordic and Central European
/// ones), ligatures spelt out (ß ss, æ ae, œ oe), for searching.
pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars().flat_map(char::to_lowercase) {
        let plain = match c {
            'á' | 'à' | 'ä' | 'â' | 'ã' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
            'ç' | 'ć' | 'č' => 'c',
            'ď' | 'đ' => 'd',
            'é' | 'è' | 'ë' | 'ê' | 'ē' | 'ė' | 'ę' | 'ě' => 'e',
            'ğ' => 'g',
            'í' | 'ì' | 'ï' | 'î' | 'ī' | 'į' | 'ı' => 'i',
            'ł' | 'ľ' | 'ĺ' => 'l',
            'ñ' | 'ń' | 'ň' => 'n',
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' | 'ø' | 'ō' | 'ő' => 'o',
            'ř' | 'ŕ' => 'r',
            'ś' | 'š' | 'ş' | 'ș' => 's',
            'ť' | 'ţ' | 'ț' => 't',
            'ú' | 'ù' | 'ü' | 'û' | 'ū' | 'ů' | 'ű' | 'ų' => 'u',
            'ý' | 'ÿ' => 'y',
            'ź' | 'ż' | 'ž' => 'z',
            'ß' => {
                out.push_str("ss");
                continue;
            }
            'æ' => {
                out.push_str("ae");
                continue;
            }
            'œ' => {
                out.push_str("oe");
                continue;
            }
            c => c,
        };
        out.push(plain);
    }
    out
}

/// `s` split at spaces, but not those between double quotes (the quotes
/// go): `name="A B" x` → `name=A B`, `x`.
pub fn words(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    for c in s.chars() {
        match c {
            '"' => quoted = !quoted,
            c if c.is_whitespace() && !quoted => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// `s` with its first letter in upper case (any alphabet).
pub fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// `s` for inside double quotes (Overpass QL, MapCSS): `\` and `"`
/// escaped with a backslash.
pub fn escape_quotes(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

/// A count in English, for texts made outside the app (core, tools, the
/// editor, modules): `one` for 1, `other` for any other number, `{n}` the
/// number. The template takes the pair as one plural entry, and the app's
/// `i18n::tr_msg` turns the result into the language's own form for that
/// number; so counts never go `if n == 1` nor `object(s)`, which only
/// English and a few others follow.
pub fn trn(one: &str, other: &str, n: usize) -> String {
    trnf(one, other, n, &[])
}

/// [`trn`] with more placeholders to fill (`{len}`, …).
pub fn trnf(one: &str, other: &str, n: usize, args: &[(&str, &dyn std::fmt::Display)]) -> String {
    let mut out = if n == 1 { one } else { other }.replace("{n}", &n.to_string());
    for (k, v) in args {
        out = out.replace(&format!("{{{k}}}"), &v.to_string());
    }
    out
}

/// `%XX` back to bytes, and with `plus` `+` as a space (a query string, a
/// form); a `%` without two hex digits after it stays, bytes that aren't
/// UTF-8 become `�` (`io::url::decode`, a MapCSS `URL_decode`).
pub fn percent_decode(s: &str, plus: bool) -> String {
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

#[cfg(test)]
mod tests {
    #[test]
    fn folded_as_searched() {
        assert_eq!(super::fold("Vía Pública"), "via publica");
        assert_eq!(super::fold("São Paulo, Łódź, Straße, Œuvre"), "sao paulo, lodz, strasse, oeuvre");
    }
}
