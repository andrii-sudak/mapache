//! MapCSS as text: comments, blocks, lists of selectors, declarations and
//! quoted strings. One lexer for all of it, so a quote, a bracket or a
//! regex hides what is inside it alike everywhere.

/// Where the lexer is.
#[derive(Default)]
struct Lex {
    /// Inside a string opened by this quote.
    quote: Option<u8>,
    /// Inside a condition `[…]`.
    bracket: bool,
    /// Inside a regex `/…/` of a condition.
    regex: bool,
    /// The last character that wasn't a space, outside strings.
    last: u8,
}

impl Lex {
    /// Feed byte `i` of `b`; how many bytes it took (2 for an escape) and
    /// whether it is plain MapCSS (outside strings, conditions, regexes).
    fn step(&mut self, b: &[u8], i: usize) -> (usize, bool) {
        let c = b[i];
        if self.quote.is_some() || self.regex {
            if c == b'\\' {
                return (2, false);
            }
            if self.quote == Some(c) {
                self.quote = None;
            } else if self.regex && self.quote.is_none() && c == b'/' {
                self.regex = false;
            }
            return (1, false);
        }
        let plain = match c {
            b'\\' => return (2, false),
            b'"' | b'\'' => {
                self.quote = Some(c);
                false
            }
            b'[' if !self.bracket => {
                self.bracket = true;
                false
            }
            b']' if self.bracket => {
                self.bracket = false;
                false
            }
            // A regex starts a condition (`[/key/]`, `[!/key/]`) or follows
            // `=~` / `!~`; elsewhere a slash is text (`[opening_hours=24/7]`).
            b'/' if self.bracket && matches!(self.last, b'[' | b'!' | b'~') => {
                self.regex = true;
                false
            }
            _ => !self.bracket,
        };
        if !c.is_ascii_whitespace() {
            self.last = c;
        }
        (1, plain)
    }
}

/// The source without its comments (`/* */`, and `//` to the end of the
/// line but in `://`), strings and conditions kept; a block comment
/// leaves its newlines, so lines keep their numbers.
pub fn strip_comments(src: &str) -> String {
    let b = src.as_bytes();
    let mut out = String::with_capacity(src.len());
    let (mut i, mut start) = (0, 0);
    let mut lex = Lex::default();
    while i < b.len() {
        let free = lex.quote.is_none() && !lex.bracket && !lex.regex;
        if free && b[i] == b'/' && b.get(i + 1) == Some(&b'*') {
            out.push_str(&src[start..i]);
            let end = src[i + 2..].find("*/").map_or(b.len(), |e| i + 2 + e + 2);
            out.extend(src[i..end].chars().filter(|&c| c == '\n'));
            i = end;
            start = i;
            continue;
        }
        if free && b[i] == b'/' && b.get(i + 1) == Some(&b'/') && (i == 0 || b[i - 1] != b':') {
            out.push_str(&src[start..i]);
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
            start = i;
            continue;
        }
        i += lex.step(b, i).0;
    }
    out.push_str(&src[start.min(src.len())..]);
    out
}

/// A top-level block: its selectors as written, its body, and the line
/// the selectors start on (1 the first).
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub selectors: String,
    pub body: String,
    pub line: usize,
}

/// The top-level blocks of a source without comments. A statement ended
/// by `;` (`@import "…";`) is a block with no body.
pub fn blocks(src: &str) -> Vec<Block> {
    let b = src.as_bytes();
    let mut out = Vec::new();
    let mut lex = Lex::default();
    let (mut i, mut line, mut sel_start, mut sel_line) = (0, 1, 0, 1);
    // The selectors' own line: past the blank lines before them.
    let own_line = |head: &str, from: usize| from + head[..head.len() - head.trim_start().len()].matches('\n').count();
    while i < b.len() {
        let c = b[i];
        let (took, plain) = lex.step(b, i);
        for &x in &b[i..(i + took).min(b.len())] {
            if x == b'\n' {
                line += 1;
            }
        }
        if plain && c == b';' && src[sel_start..i].trim_start().starts_with('@') {
            let head = &src[sel_start..i];
            out.push(Block { selectors: head.trim().to_string(), body: String::new(), line: own_line(head, sel_line) });
            sel_start = i + 1;
            sel_line = line;
        } else if plain && c == b'{' {
            // The body, up to the matching brace (strings hide theirs).
            let body_start = i + 1;
            let (mut depth, mut j) = (1, body_start);
            let mut inner = Lex::default();
            while j < b.len() {
                if b[j] == b'\n' {
                    line += 1;
                }
                let hidden = inner.quote.is_some() || inner.regex;
                let took = inner.step(b, j).0;
                if !hidden && took == 1 {
                    match b[j] {
                        b'{' => depth += 1,
                        b'}' => depth -= 1,
                        _ => {}
                    }
                }
                j += took;
                if depth == 0 {
                    break;
                }
            }
            let body_end = j.saturating_sub(1).max(body_start).min(b.len());
            let head = &src[sel_start..i];
            out.push(Block { selectors: head.trim().to_string(), body: src[body_start..body_end].to_string(), line: own_line(head, sel_line) });
            i = j;
            sel_start = i.min(b.len());
            sel_line = line;
            lex = Lex::default();
            continue;
        }
        i += took;
    }
    out
}

/// `s` split at `sep` where it is plain MapCSS (not in strings,
/// conditions, regexes or parentheses), each piece trimmed; empty pieces
/// kept.
pub fn split_at(s: &str, sep: u8) -> Vec<&str> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let (mut start, mut depth, mut i) = (0, 0i32, 0);
    let mut lex = Lex::default();
    while i < b.len() {
        let (took, plain) = lex.step(b, i);
        if plain {
            match b[i] {
                b'(' => depth += 1,
                b')' => depth -= 1,
                c if c == sep && depth == 0 => {
                    out.push(s[start..i].trim());
                    start = i + 1;
                }
                _ => {}
            }
        }
        i += took;
    }
    out.push(s[start.min(s.len())..].trim());
    out
}

/// A list of selectors split at its commas (not those in conditions,
/// strings or parentheses).
pub fn split_selectors(s: &str) -> Vec<&str> {
    let mut out = split_at(s, b',');
    out.retain(|x| !x.is_empty());
    out
}

/// The `name: value` declarations of a body, in order. A `;` inside a
/// string or parentheses (`eval(…)`) doesn't end one; a declaration
/// without `:` (`set .x`) has an empty value.
pub fn declarations(body: &str) -> Vec<(String, String)> {
    split_at(body, b';')
        .into_iter()
        .filter(|d| !d.is_empty())
        .map(|d| match d.split_once(':') {
            Some((k, v)) => (k.trim().to_string(), v.trim().to_string()),
            None => (d.to_string(), String::new()),
        })
        .collect()
}

/// A string without its quotes (`"…"` or `'…'`) and escapes (`\"` → `"`);
/// anything else trimmed as it is.
pub fn unquote(s: &str) -> String {
    let s = s.trim();
    let quoted = s.len() >= 2 && ((s.starts_with('"') && s.ends_with('"')) || (s.starts_with('\'') && s.ends_with('\'')));
    if !quoted {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut chars = s[1..s.len() - 1].chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(n) = chars.next() {
                out.push(n);
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comments_go_strings_stay() {
        let src = "/* a\nb */ way[name=\"/* not */\"] { text: 'x // y'; } // end\nnode[url=~/^https?:\\/\\//] {}";
        let out = strip_comments(src);
        assert_eq!(out.matches('\n').count(), 2, "lines kept");
        assert!(out.contains("\"/* not */\"") && out.contains("'x // y'") && !out.contains("end"));
        assert!(out.contains("=~/^https?:\\/\\//]"), "{out}");
        assert!(strip_comments("way[opening_hours=24/7] /* c */ {}").contains("24/7] "));
    }

    #[test]
    fn blocks_with_their_lines() {
        let src = "@import \"x.mapcss\";\n\nway[a=\"}\"] {\n  color: red;\n}\n@supports (x) {\n  node { a: b; }\n}\nnode[k=~/{/] { b: c; }";
        let bs = blocks(src);
        assert_eq!(bs.iter().map(|b| (b.selectors.as_str(), b.line)).collect::<Vec<_>>(), [("@import \"x.mapcss\"", 1), ("way[a=\"}\"]", 3), ("@supports (x)", 6), ("node[k=~/{/]", 9)]);
        assert_eq!(bs[1].body.trim(), "color: red;");
        assert!(bs[2].body.contains("node { a: b; }"), "a nested block stays in its body");
    }

    #[test]
    fn split_where_plain() {
        assert_eq!(split_at(r#" "a, b", tr("{0}", "x"), [k=","], /a,b/ , "#, b','), [r#""a, b""#, r#"tr("{0}", "x")"#, r#"[k=","]"#, "/a", "b/", ""]);
    }

    #[test]
    fn lists_declarations_and_quotes() {
        assert_eq!(split_selectors("way[name=\"a,b\"], node , area[x]"), ["way[name=\"a,b\"]", "node", "area[x]"]);
        let d = declarations("text: eval(concat(tag(\"a\"), \";\")); throwWarning: tr('a;b'); set .x; ;");
        assert_eq!(d, [("text".into(), "eval(concat(tag(\"a\"), \";\"))".into()), ("throwWarning".into(), "tr('a;b')".into()), ("set .x".into(), String::new())]);
        assert_eq!(unquote(" \"a\\\"b\\\\c\" "), "a\"b\\c");
        assert_eq!(unquote("'it\\'s'"), "it's");
        assert_eq!(unquote("plain "), "plain");
    }
}
