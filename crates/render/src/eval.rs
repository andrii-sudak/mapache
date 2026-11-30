//! MapCSS `eval(…)` expressions, as JOSM's styles use them: `tag(k)`,
//! `prop(k)`, `concat(…)`, `cond(c, a, b)`, `any(…)`, `has_tag_key(k)`,
//! `max`, `min`, `num`, `str`, `upper`, `lower`, `replace`, `length`,
//! `equal`, `tr(…)`; numbers, strings, `+ - * / %`, comparisons,
//! `&& || !` and `c ? a : b`. Unknown functions give nothing.

use crate::mapcss::Props;

#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Num(f64),
    Str(String),
    Call(String, Vec<Expr>),
    Bin(String, Box<Expr>, Box<Expr>),
    Not(Box<Expr>),
    Neg(Box<Expr>),
    If(Box<Expr>, Box<Expr>, Box<Expr>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    Num(f64),
    Str(String),
    Bool(bool),
    Null,
}

impl Val {
    pub fn is_null(&self) -> bool {
        matches!(self, Val::Null)
    }
    pub fn to_text(&self) -> String {
        match self {
            Val::Num(n) if n.fract() == 0.0 && n.abs() < 1e15 => format!("{}", *n as i64),
            Val::Num(n) => format!("{n}"),
            Val::Str(s) => s.clone(),
            Val::Bool(b) => b.to_string(),
            Val::Null => String::new(),
        }
    }
    fn num(&self) -> Option<f64> {
        match self {
            Val::Num(n) => Some(*n),
            Val::Str(s) => s.trim().parse().ok(),
            Val::Bool(b) => Some(*b as u8 as f64),
            Val::Null => None,
        }
    }
    fn truthy(&self) -> bool {
        match self {
            Val::Bool(b) => *b,
            Val::Num(n) => *n != 0.0,
            Val::Str(s) => !s.is_empty() && !matches!(s.as_str(), "false" | "no" | "0"),
            Val::Null => false,
        }
    }
}

/// What an expression can read: the object's tags and the properties
/// cascaded so far.
pub struct Ctx<'a> {
    pub tags: &'a [(&'a str, &'a str)],
    pub props: &'a Props,
    /// The default subpart's, for `prop(k, default)` in another subpart.
    pub base: Option<&'a Props>,
}

// ------------------------------------------------------------------ parsing

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(f64),
    Str(String),
    Ident(String),
    Op(String),
}

fn lex(s: &str) -> Result<Vec<Tok>, String> {
    let c: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < c.len() {
        let ch = c[i];
        if ch.is_whitespace() {
            i += 1;
        } else if ch == '"' || ch == '\'' {
            let mut v = String::new();
            i += 1;
            while i < c.len() && c[i] != ch {
                if c[i] == '\\' && i + 1 < c.len() {
                    i += 1;
                }
                v.push(c[i]);
                i += 1;
            }
            i += 1;
            out.push(Tok::Str(v));
        } else if ch.is_ascii_digit() || (ch == '.' && c.get(i + 1).is_some_and(|d| d.is_ascii_digit())) {
            let st = i;
            while i < c.len() && (c[i].is_ascii_digit() || c[i] == '.') {
                i += 1;
            }
            out.push(Tok::Num(c[st..i].iter().collect::<String>().parse().map_err(|_| "bad number")?));
        } else if ch.is_alphabetic() || ch == '_' {
            let st = i;
            while i < c.len() && (c[i].is_alphanumeric() || matches!(c[i], '_' | ':' | '-')) {
                i += 1;
            }
            out.push(Tok::Ident(c[st..i].iter().collect()));
        } else {
            let two: String = c[i..(i + 2).min(c.len())].iter().collect();
            if ["==", "!=", "<=", ">=", "&&", "||"].contains(&two.as_str()) {
                out.push(Tok::Op(two));
                i += 2;
            } else if "+-*/%<>!?:(),".contains(ch) {
                out.push(Tok::Op(ch.to_string()));
                i += 1;
            } else {
                return Err(format!("unexpected {ch}"));
            }
        }
    }
    Ok(out)
}

struct P {
    t: Vec<Tok>,
    i: usize,
}

impl P {
    fn peek_op(&self, op: &str) -> bool {
        matches!(self.t.get(self.i), Some(Tok::Op(o)) if o == op)
    }
    fn eat(&mut self, op: &str) -> bool {
        let y = self.peek_op(op);
        if y {
            self.i += 1;
        }
        y
    }
    fn expr(&mut self) -> Result<Expr, String> {
        let c = self.binary(0)?;
        if self.eat("?") {
            let a = self.expr()?;
            if !self.eat(":") {
                return Err("expected :".into());
            }
            let b = self.expr()?;
            return Ok(Expr::If(Box::new(c), Box::new(a), Box::new(b)));
        }
        Ok(c)
    }
    fn binary(&mut self, level: usize) -> Result<Expr, String> {
        const LEVELS: &[&[&str]] = &[&["||"], &["&&"], &["==", "!=", "<", ">", "<=", ">="], &["+", "-"], &["*", "/", "%"]];
        if level == LEVELS.len() {
            return self.unary();
        }
        let mut left = self.binary(level + 1)?;
        loop {
            let Some(op) = LEVELS[level].iter().find(|op| self.peek_op(op)) else { break };
            self.i += 1;
            let right = self.binary(level + 1)?;
            left = Expr::Bin(op.to_string(), Box::new(left), Box::new(right));
        }
        Ok(left)
    }
    fn unary(&mut self) -> Result<Expr, String> {
        if self.eat("!") {
            return Ok(Expr::Not(Box::new(self.unary()?)));
        }
        if self.eat("-") {
            return Ok(Expr::Neg(Box::new(self.unary()?)));
        }
        self.atom()
    }
    fn atom(&mut self) -> Result<Expr, String> {
        let t = self.t.get(self.i).cloned().ok_or("unexpected end")?;
        self.i += 1;
        match t {
            Tok::Num(n) => Ok(Expr::Num(n)),
            Tok::Str(s) => Ok(Expr::Str(s)),
            Tok::Op(o) if o == "(" => {
                let e = self.expr()?;
                if !self.eat(")") {
                    return Err("expected )".into());
                }
                Ok(e)
            }
            Tok::Ident(name) => {
                if self.eat("(") {
                    let mut args = Vec::new();
                    if !self.eat(")") {
                        loop {
                            args.push(self.expr()?);
                            if self.eat(")") {
                                break;
                            }
                            if !self.eat(",") {
                                return Err("expected , or )".into());
                            }
                        }
                    }
                    Ok(Expr::Call(name, args))
                } else {
                    // A bare word: a string (JOSM accepts `tag(name)`).
                    Ok(Expr::Str(name))
                }
            }
            Tok::Op(o) => Err(format!("unexpected {o}")),
        }
    }
}

/// Parse the inside of `eval(…)`.
pub fn parse(s: &str) -> Result<Expr, String> {
    let mut p = P { t: lex(s)?, i: 0 };
    let e = p.expr()?;
    if p.i != p.t.len() {
        return Err("trailing input".into());
    }
    Ok(e)
}

// ----------------------------------------------------------------- evaluating

fn prop(props: &Props, k: &str) -> Val {
    let color = |c: Option<crate::style::Rgba>| c.map_or(Val::Null, |c| Val::Str(format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])));
    let num = |v: Option<f32>| v.map_or(Val::Null, |n| Val::Num(n as f64));
    match k {
        "width" => num(props.width),
        "color" => color(props.color),
        "opacity" => num(props.opacity),
        "fill-color" => color(props.fill),
        "fill-opacity" => num(props.fill_opacity),
        "casing-width" => num(props.casing_width),
        "casing-color" => color(props.casing_color),
        "symbol-size" => num(props.symbol_size),
        "font-size" => num(props.font_size),
        "z-index" => num(props.z_raw),
        "icon-image" => props.icon.clone().map_or(Val::Null, Val::Str),
        _ => Val::Null,
    }
}

pub fn eval(e: &Expr, cx: &Ctx) -> Val {
    let tag = |k: &str| cx.tags.iter().find(|(tk, _)| *tk == k).map(|(_, v)| v.to_string());
    match e {
        Expr::Num(n) => Val::Num(*n),
        Expr::Str(s) => Val::Str(s.clone()),
        Expr::Not(x) => Val::Bool(!eval(x, cx).truthy()),
        Expr::Neg(x) => eval(x, cx).num().map_or(Val::Null, |n| Val::Num(-n)),
        Expr::If(c, a, b) => {
            if eval(c, cx).truthy() {
                eval(a, cx)
            } else {
                eval(b, cx)
            }
        }
        Expr::Bin(op, a, b) => {
            let (x, y) = (eval(a, cx), eval(b, cx));
            match op.as_str() {
                "&&" => Val::Bool(x.truthy() && y.truthy()),
                "||" => Val::Bool(x.truthy() || y.truthy()),
                "==" => Val::Bool(match (x.num(), y.num()) {
                    (Some(p), Some(q)) => p == q,
                    _ => x.to_text() == y.to_text(),
                }),
                "!=" => Val::Bool(match (x.num(), y.num()) {
                    (Some(p), Some(q)) => p != q,
                    _ => x.to_text() != y.to_text(),
                }),
                _ => match (x.num(), y.num()) {
                    (Some(p), Some(q)) => match op.as_str() {
                        "+" => Val::Num(p + q),
                        "-" => Val::Num(p - q),
                        "*" => Val::Num(p * q),
                        "/" if q != 0.0 => Val::Num(p / q),
                        "%" if q != 0.0 => Val::Num(p % q),
                        "<" => Val::Bool(p < q),
                        ">" => Val::Bool(p > q),
                        "<=" => Val::Bool(p <= q),
                        ">=" => Val::Bool(p >= q),
                        _ => Val::Null,
                    },
                    _ if op == "+" && !x.is_null() && !y.is_null() => Val::Str(x.to_text() + &y.to_text()),
                    _ => Val::Null,
                },
            }
        }
        Expr::Call(f, args) => {
            let v: Vec<Val> = args.iter().map(|a| eval(a, cx)).collect();
            let s = |i: usize| v.get(i).map(Val::to_text).unwrap_or_default();
            match f.as_str() {
                "tag" => tag(&s(0)).map_or(Val::Null, Val::Str),
                "prop" => match (s(1).as_str(), cx.base) {
                    ("default", Some(base)) => prop(base, &s(0)),
                    _ => prop(cx.props, &s(0)),
                },
                "has_tag_key" => Val::Bool(tag(&s(0)).is_some()),
                "concat" => Val::Str(v.iter().map(Val::to_text).collect()),
                "cond" => {
                    if v.first().is_some_and(Val::truthy) {
                        v.get(1).cloned().unwrap_or(Val::Null)
                    } else {
                        v.get(2).cloned().unwrap_or(Val::Null)
                    }
                }
                "any" | "coalesce" => v.into_iter().find(|x| !x.is_null()).unwrap_or(Val::Null),
                "max" => v.iter().filter_map(Val::num).reduce(f64::max).map_or(Val::Null, Val::Num),
                "min" => v.iter().filter_map(Val::num).reduce(f64::min).map_or(Val::Null, Val::Num),
                "num" | "to_float" | "to_double" => v.first().and_then(Val::num).map_or(Val::Null, Val::Num),
                "to_int" => v.first().and_then(Val::num).map_or(Val::Null, |n| Val::Num(n.trunc())),
                "str" | "tr" => {
                    // tr("{0} m", x): placeholders filled in.
                    let mut t = s(0);
                    for (i, a) in v.iter().enumerate().skip(1) {
                        t = t.replace(&format!("{{{}}}", i - 1), &a.to_text());
                    }
                    Val::Str(t)
                }
                "upper" => Val::Str(s(0).to_uppercase()),
                "lower" => Val::Str(s(0).to_lowercase()),
                "replace" => Val::Str(s(0).replace(&s(1), &s(2))),
                "length" => Val::Num(s(0).chars().count() as f64),
                "equal" => Val::Bool(s(0) == s(1)),
                "not" => Val::Bool(!v.first().is_some_and(Val::truthy)),
                "boolean" => Val::Bool(v.first().is_some_and(Val::truthy)),
                _ => Val::Null,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(src: &str, tags: &[(&str, &str)]) -> String {
        let props = Props { width: Some(2.0), ..Default::default() };
        eval(&parse(src).unwrap(), &Ctx { tags, props: &props, base: None }).to_text()
    }

    #[test]
    fn expressions() {
        let t = [("name", "Main"), ("ref", "12"), ("lanes", "3")];
        assert_eq!(run(r#"cond(has_tag_key(ref), concat(tag(name), " (", tag(ref), ")"), tag(name))"#, &t), "Main (12)");
        assert_eq!(run("prop(width) + 2", &t), "4");
        assert_eq!(run("max(tag(lanes) * 1.5, 2)", &t), "4.5");
        assert_eq!(run(r#"tag("lanes") > 2 ? "wide" : "narrow""#, &t), "wide");
        assert_eq!(run("any(tag(missing), tag(ref))", &t), "12");
        assert_eq!(run(r#"tr("{0} lanes", tag(lanes))"#, &t), "3 lanes");
        assert!(parse("concat(").is_err());
    }
}
