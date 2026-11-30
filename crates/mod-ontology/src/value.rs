//! Values read for comparing only, never written back: numbers in the
//! pack's unit (`2 m`, `200 cm` → 2 m; `5%` → 0.05), yes/no, dates, ids.
//! What a value says in the data stays as the mapper typed it.

use std::sync::OnceLock;

use regex::Regex;

use crate::pack::{Constraint, ValueType};

/// A unit numbers are compared in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    /// Metres (`m`, `cm`, `mm`, `km`, `ft`, `'`, `"`, `mi`, `nmi`).
    Metre,
    /// Kilometres per hour (`km/h`, `mph`, `knots`).
    Kmh,
    /// Tonnes (`t`, `kg`, `lbs`, `st`).
    Tonne,
    /// A ratio (`5%` → 0.05; a bare number as is).
    Ratio,
    /// Degrees (`°`, `deg`).
    Degree,
}

impl Unit {
    pub fn parse(s: &str) -> Option<Unit> {
        Some(match s.trim() {
            "m" => Unit::Metre,
            "km/h" => Unit::Kmh,
            "t" => Unit::Tonne,
            "ratio" | "%" => Unit::Ratio,
            "deg" | "°" | "degree" => Unit::Degree,
            _ => return None,
        })
    }

    /// The factor that turns a suffix into this unit (None: a suffix of
    /// another kind).
    fn factor(self, suffix: &str) -> Option<f64> {
        Some(match (self, suffix) {
            (Unit::Metre, "" | "m") => 1.0,
            (Unit::Metre, "cm") => 0.01,
            (Unit::Metre, "mm") => 0.001,
            (Unit::Metre, "km") => 1000.0,
            (Unit::Metre, "ft" | "'") => 0.3048,
            (Unit::Metre, "in" | "\"") => 0.0254,
            (Unit::Metre, "mi") => 1609.344,
            (Unit::Metre, "nmi") => 1852.0,
            (Unit::Kmh, "" | "km/h") => 1.0,
            (Unit::Kmh, "mph") => 1.609344,
            (Unit::Kmh, "knots") => 1.852,
            (Unit::Tonne, "" | "t") => 1.0,
            (Unit::Tonne, "kg") => 0.001,
            (Unit::Tonne, "lbs") => 0.000_453_592_37,
            (Unit::Tonne, "st") => 0.907_184_74,
            (Unit::Ratio, "") => 1.0,
            (Unit::Ratio, "%") => 0.01,
            (Unit::Degree, "" | "°" | "deg") => 1.0,
            _ => return None,
        })
    }
}

/// A number with an optional unit, as OSM writes them: `2`, `2.5 m`,
/// `200cm`, `-3`, `5%`, and feet and inches (`6'6"`). None when it isn't
/// one (`2,5`, `wide`) or its unit is of another kind.
pub fn number(value: &str, unit: Option<Unit>) -> Option<f64> {
    static NUM: OnceLock<Regex> = OnceLock::new();
    static FEET: OnceLock<Regex> = OnceLock::new();
    let v = value.trim();
    if unit == Some(Unit::Metre) {
        let feet = FEET.get_or_init(|| Regex::new(r#"^(\d+)'\s*(\d+(?:\.\d+)?)"$"#).unwrap());
        if let Some(c) = feet.captures(v) {
            let f: f64 = c[1].parse().ok()?;
            let i: f64 = c[2].parse().ok()?;
            return Some(f * 0.3048 + i * 0.0254);
        }
    }
    let re = NUM.get_or_init(|| Regex::new(r#"^([+-]?(?:\d+(?:\.\d*)?|\.\d+))\s*([a-z/°%'"]*)$"#).unwrap());
    let c = re.captures(v)?;
    let n: f64 = c[1].parse().ok()?;
    let suffix = &c[2];
    match unit {
        Some(u) => Some(n * u.factor(suffix)?),
        None if suffix.is_empty() => Some(n),
        None => None,
    }
}

/// A threshold written with its unit (`8%`, `0.03 m`, `30 km/h`, `5`):
/// the number in that unit's terms, and the unit values are read in.
pub fn threshold(s: &str) -> Option<(f64, Option<Unit>)> {
    if let Some(n) = number(s, None) {
        return Some((n, None));
    }
    [Unit::Ratio, Unit::Metre, Unit::Kmh, Unit::Tonne, Unit::Degree].into_iter().find_map(|u| number(s, Some(u)).map(|n| (n, Some(u))))
}

/// Whether a value is of a type (`list` and `text` take anything).
pub fn fits_type(value: &str, kind: ValueType, unit: Option<Unit>) -> bool {
    static DATE: OnceLock<Regex> = OnceLock::new();
    let v = value.trim();
    match kind {
        ValueType::Text | ValueType::List => true,
        ValueType::Number => number(v, unit).is_some(),
        ValueType::Integer => v.parse::<i64>().is_ok(),
        ValueType::Boolean => matches!(v, "yes" | "no"),
        ValueType::Date => DATE
            .get_or_init(|| Regex::new(r"^\d{4}(-(0[1-9]|1[0-2])(-(0[1-9]|[12]\d|3[01]))?)?([T ]\d{2}:\d{2}(:\d{2})?(Z|[+-]\d{2}:?\d{2})?)?$").unwrap())
            .is_match(v),
        ValueType::Url => (v.starts_with("https://") || v.starts_with("http://")) && v.len() > 8 && !v.contains(char::is_whitespace),
        ValueType::Wikidata => v.strip_prefix('Q').is_some_and(|n| !n.is_empty() && !n.starts_with('0') && n.chars().all(|c| c.is_ascii_digit())),
    }
}

/// What's wrong with one value under a constraint, if anything.
#[derive(Clone, Debug, PartialEq)]
pub enum Problem {
    /// Not one of the listed values; `close` is a listed one it differs
    /// from only in case or spaces; `open`: the list is a suggestion.
    NotListed { close: Option<String>, open: bool },
    /// Not of the type (or not readable in the unit).
    Type,
    /// Below min or over max (the number read, in the pack's unit).
    Range(f64),
    /// Doesn't match the pattern.
    Pattern,
}

/// The constraint compiled: its pattern ready.
#[derive(Clone, Debug)]
pub struct ValueRule {
    pub kind: Option<ValueType>,
    pub values: Option<Vec<String>>,
    pub open: bool,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub unit: Option<Unit>,
    pub pattern: Option<Regex>,
}

impl ValueRule {
    pub fn new(c: &Constraint) -> ValueRule {
        ValueRule {
            kind: c.kind,
            values: c.values.clone(),
            open: c.open.unwrap_or(false),
            min: c.min,
            max: c.max,
            unit: c.unit.as_deref().and_then(Unit::parse),
            pattern: c.pattern.as_ref().and_then(|p| Regex::new(&format!("^(?:{p})$")).ok()),
        }
    }

    /// Says nothing about values.
    pub fn is_empty(&self) -> bool {
        self.kind.is_none() && self.values.is_none() && self.min.is_none() && self.max.is_none() && self.pattern.is_none()
    }

    /// The problems of a value: each item of a list checked.
    pub fn check(&self, value: &str) -> Vec<(String, Problem)> {
        if self.kind == Some(ValueType::List) {
            value.split(';').map(str::trim).filter(|s| !s.is_empty()).flat_map(|item| self.check_one(item).map(|p| (item.to_string(), p))).collect()
        } else {
            self.check_one(value).map(|p| (value.to_string(), p)).into_iter().collect()
        }
    }

    fn check_one(&self, value: &str) -> Option<Problem> {
        let v = value.trim();
        // A listed value is right whatever the type says (`up` for an
        // incline in percent).
        if let Some(list) = &self.values {
            if list.iter().any(|x| x == v) {
                return None;
            }
            let numeric = matches!(self.kind, Some(ValueType::Number | ValueType::Integer));
            if !numeric {
                let fold = |s: &str| s.trim().to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ");
                let close = list.iter().find(|x| fold(x) == fold(v)).cloned();
                return Some(Problem::NotListed { close, open: self.open });
            }
        }
        if let Some(kind) = self.kind
            && !fits_type(v, kind, self.unit)
        {
            return Some(Problem::Type);
        }
        if self.min.is_some() || self.max.is_some() {
            if let Some(n) = number(v, self.unit) {
                if self.min.is_some_and(|m| n < m) || self.max.is_some_and(|m| n > m) {
                    return Some(Problem::Range(n));
                }
            } else if self.kind.is_none() {
                return Some(Problem::Type);
            }
        }
        if let Some(re) = &self.pattern
            && !re.is_match(v)
        {
            return Some(Problem::Pattern);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_in_units() {
        let m = Some(Unit::Metre);
        assert_eq!(number("2", m), Some(2.0));
        assert_eq!(number(" 2 m ", m), Some(2.0));
        assert_eq!(number("2m", m), Some(2.0));
        assert_eq!(number("200 cm", m), Some(2.0));
        assert!((number("6'6\"", m).unwrap() - 1.9812).abs() < 1e-9);
        assert_eq!(number("2,5", m), None);
        assert_eq!(number("wide", m), None);
        assert_eq!(number("3 km/h", m), None, "a speed isn't a length");
        assert_eq!(number("5%", Some(Unit::Ratio)), Some(0.05));
        assert_eq!(number("0.05", Some(Unit::Ratio)), Some(0.05));
        assert!((number("30 mph", Some(Unit::Kmh)).unwrap() - 48.28032).abs() < 1e-9);
        assert_eq!(number("2 m", None), None, "no unit in the pack: a bare number only");
        assert_eq!(number("-3", None), Some(-3.0));
    }

    #[test]
    fn types() {
        use ValueType as T;
        assert!(fits_type("yes", T::Boolean, None) && !fits_type("true", T::Boolean, None));
        assert!(fits_type("2024", T::Date, None) && fits_type("2024-05", T::Date, None) && fits_type("2024-05-17", T::Date, None));
        assert!(!fits_type("2024-13", T::Date, None) && !fits_type("17/05/2024", T::Date, None));
        assert!(fits_type("Q42", T::Wikidata, None) && !fits_type("Q042", T::Wikidata, None) && !fits_type("42", T::Wikidata, None));
        assert!(fits_type("https://example.org/a", T::Url, None) && !fits_type("example.org", T::Url, None));
        assert!(fits_type("3", T::Integer, None) && !fits_type("3.5", T::Integer, None));
    }

    fn rule(json: &str) -> ValueRule {
        ValueRule::new(&serde_json::from_str(json).unwrap())
    }

    #[test]
    fn values_ranges_patterns() {
        let r = rule(r#"{"values":["asphalt","paving_stones"]}"#);
        assert!(r.check("asphalt").is_empty());
        assert_eq!(r.check("Asphalt")[0].1, Problem::NotListed { close: Some("asphalt".into()), open: false });
        assert_eq!(r.check("sett")[0].1, Problem::NotListed { close: None, open: false });
        let r = rule(r#"{"type":"number","unit":"m","min":0,"max":50}"#);
        assert!(r.check("200 cm").is_empty());
        assert_eq!(r.check("60 m")[0].1, Problem::Range(60.0));
        assert_eq!(r.check("wide")[0].1, Problem::Type);
        let r = rule(r#"{"type":"number","unit":"ratio","values":["up","down"],"min":-1,"max":1}"#);
        assert!(r.check("up").is_empty() && r.check("5%").is_empty());
        assert_eq!(r.check("150%")[0].1, Problem::Range(1.5));
        let r = rule(r#"{"type":"list","values":["cash","cards"]}"#);
        assert_eq!(r.check("cash; coins").iter().map(|(v, _)| v.as_str()).collect::<Vec<_>>(), ["coins"]);
        let r = rule(r#"{"pattern":"[A-Z]{2}-\\d+"}"#);
        assert!(r.check("AB-12").is_empty());
        assert_eq!(r.check("xAB-12")[0].1, Problem::Pattern, "the whole value");
    }
}
