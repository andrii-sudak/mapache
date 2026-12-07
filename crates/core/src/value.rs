use std::sync::OnceLock;

use regex::Regex;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Metre,
    Kmh,
    Tonne,
    Ratio,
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

pub fn threshold(s: &str) -> Option<(f64, Option<Unit>)> {
    if let Some(n) = number(s, None) {
        return Some((n, None));
    }
    [Unit::Ratio, Unit::Metre, Unit::Kmh, Unit::Tonne, Unit::Degree].into_iter().find_map(|u| number(s, Some(u)).map(|n| (n, Some(u))))
}
