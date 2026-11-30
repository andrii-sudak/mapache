//! The part of the `opening_hours` syntax a week can show: rules of
//! weekdays (`Mo-Fr`, `Sa,Su`), public holidays (`PH`), time spans
//! (`09:00-14:00,17:00-20:30`, `22:00-02:00` into the next day), `off` /
//! `closed` and `24/7`, joined by `;` (a later rule replaces the days it
//! names) or `,` before days (an added rule); open ends (`17:00+`); the
//! sun's times (`sunrise`, `sunset`, `dawn`, `dusk`, offsets as
//! `(sunrise+01:00)`); a rule's comment (`Mo-Fr 09:00-18:00 "by
//! appointment"`); and seasons: rules that start with a period (months
//! `Jun-Sep`, `Nov-Feb`, `Jan,Mar`; dates `Dec 24`, `Dec 24-Jan 06`;
//! weeks of the year `week 01-10`, `week 01-52/2`; school holidays `SH`),
//! each a week of its own over the rest of the year (`Hours`). Anything
//! else (years, comments alone, fallback rules) is not read: the value
//! stays as it is, to edit as text.
//!
//! `format` writes a week back in one tidy form: days with the same hours
//! together, ranges of three days or more with `-`, spans in order and
//! merged where they overlap or touch.

use mapache_editor::module::DayHours;

/// Monday to Sunday, then public holidays.
pub type Week = [DayHours; 8];

/// Where public holidays are in a week.
pub const PH: usize = 7;

/// A span's end that isn't said (`17:00+`, open end).
pub const OPEN_END: u16 = u16::MAX;

/// The sun's times, by name and where they usually are (minutes).
const EVENTS: [(&str, u16); 4] = [("dawn", 330), ("sunrise", 360), ("sunset", 1200), ("dusk", 1230)];
/// Where the sun's times start among span ends; each has 1000 values,
/// its offset in minutes from -499 to +499 (`sun`).
const SUN_BASE: u16 = 60000;
/// The sun's times with no offset.
pub const DAWN: u16 = SUN_BASE + 500;
pub const SUNRISE: u16 = SUN_BASE + 1500;
pub const SUNSET: u16 = SUN_BASE + 2500;
pub const DUSK: u16 = SUN_BASE + 3500;

/// The sun's time `which` (0 dawn, 1 sunrise, 2 sunset, 3 dusk), `off`
/// minutes later (earlier when negative; within ±499).
pub fn sun(which: usize, off: i16) -> Option<u16> {
    (which < 4 && off.abs() < 500).then(|| SUN_BASE + which as u16 * 1000 + (off + 500) as u16)
}

/// Which of the sun's times a span end is, and its offset.
pub fn sun_parts(m: u16) -> Option<(usize, i16)> {
    (SUN_BASE..SUN_BASE + 4000).contains(&m).then(|| (((m - SUN_BASE) / 1000) as usize, ((m - SUN_BASE) % 1000) as i16 - 500))
}

/// The sun's time's name (`sunrise`).
pub fn sun_name(which: usize) -> &'static str {
    EVENTS[which].0
}

/// Whether a time is the sun's or an end not said (not minutes).
pub fn is_event(m: u16) -> bool {
    m >= SUN_BASE
}

/// Minutes a time stands for, roughly (the sun's at a typical day's
/// time, with its offset; an end not said at midnight): for drawing and
/// ordering.
pub fn approx(m: u16) -> u16 {
    if m == OPEN_END {
        return 1440;
    }
    match sun_parts(m) {
        Some((w, off)) => (EVENTS[w].1 as i16 + off).clamp(0, 1440) as u16,
        None => m,
    }
}

/// Whether a span can be written: from a time of the day (or the sun's)
/// to a later one within a day, into the next; or to the sun's time or an
/// end not said.
pub fn valid_span(s: [u16; 2]) -> bool {
    let start = if is_event(s[0]) { s[0] != OPEN_END } else { s[0] < 1440 };
    let end = is_event(s[1]) || (is_event(s[0]) && s[1] <= 2880) || (s[1] > s[0] && s[1] - s[0] <= 1440 && s[1] <= 2880);
    start && end
}

const DAYS: [&str; 7] = ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"];
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// Months as bits, January first.
pub type Months = u16;

/// A date: month (0 January) and day.
pub type Date = (u8, u8);

/// What a season is about.
#[derive(Clone, Debug, PartialEq)]
pub enum Period {
    Months(Months),
    /// School holidays (`SH`).
    Sh,
    /// Dates or ranges of dates (`Dec 24`, `Dec 24-Jan 06`): from, to.
    Dates(Vec<[Date; 2]>),
    /// Weeks of the year (`week 01-10/2`): from, to, every how many.
    Weeks(Vec<(u8, u8, u8)>),
}

/// A value as weeks: the rest of the year, and each season's, in the
/// order they first appear. A season's days left unset follow the rest
/// of the year's.
#[derive(Clone, Debug, PartialEq)]
pub struct Hours {
    pub base: Week,
    pub seasons: Vec<(Period, Week)>,
}

/// A week with nothing said.
pub fn empty() -> Week {
    std::array::from_fn(|_| DayHours::Unset)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Tok {
    Day(usize),
    Ph,
    Dash,
    Comma,
    Semi,
    Time(u16),
    Off,
    AllWeek,
    Month(usize),
    Plus,
    Sh,
    /// A comment, by its place in the comments read.
    Comment(usize),
    /// A number alone (a day of the month, a week).
    Num(u16),
    Week,
    Slash,
}

fn tokens(s: &str, comments: &mut Vec<String>) -> Option<Vec<Tok>> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        let rest = &s[i..];
        if rest.starts_with("24/7") {
            out.push(Tok::AllWeek);
            i += 4;
        } else if c.is_ascii_digit() {
            // H:MM or HH:MM; hours up to 48 (an end in the next day). Else
            // a number alone (a day, a week).
            let digits = b[i..].iter().take_while(|c| c.is_ascii_digit()).count();
            if b.get(i + digits) != Some(&b':') {
                if digits > 2 {
                    return None;
                }
                out.push(Tok::Num(s[i..i + digits].parse().ok()?));
                i += digits;
                continue;
            }
            if !(1..=2).contains(&digits) {
                return None;
            }
            let m = &b[i + digits + 1..];
            if m.len() < 2 || !m[0].is_ascii_digit() || !m[1].is_ascii_digit() || m.get(2).is_some_and(|c| c.is_ascii_digit()) {
                return None;
            }
            let h: u16 = s[i..i + digits].parse().ok()?;
            let min = ((m[0] - b'0') * 10 + (m[1] - b'0')) as u16;
            if h > 48 || min > 59 || (h == 48 && min > 0) {
                return None;
            }
            out.push(Tok::Time(h * 60 + min));
            i += digits + 3;
        } else if c == b'-' {
            out.push(Tok::Dash);
            i += 1;
        } else if c == b',' {
            out.push(Tok::Comma);
            i += 1;
        } else if c == b';' {
            out.push(Tok::Semi);
            i += 1;
        } else if c == b'+' {
            out.push(Tok::Plus);
            i += 1;
        } else if c == b'/' {
            out.push(Tok::Slash);
            i += 1;
        } else if c == b'(' {
            // The sun's time with an offset: `(sunrise+01:00)`.
            let end = s[i..].find(')')? + i;
            let inner = &s[i + 1..end];
            let at = inner.find(['+', '-'])?;
            let which = EVENTS.iter().position(|e| e.0 == &inner[..at])?;
            let sign: i16 = if &inner[at..at + 1] == "-" { -1 } else { 1 };
            let (h, m) = inner[at + 1..].split_once(':')?;
            if h.len() != 2 || m.len() != 2 {
                return None;
            }
            let off: i16 = h.parse::<i16>().ok()? * 60 + m.parse::<i16>().ok()?;
            out.push(Tok::Time(sun(which, sign * off)?));
            i = end + 1;
        } else if c == b'"' {
            let end = s[i + 1..].find('"')? + i + 1;
            let text = &s[i + 1..end];
            if text.trim().is_empty() {
                return None;
            }
            comments.push(text.to_string());
            out.push(Tok::Comment(comments.len() - 1));
            i = end + 1;
        } else if c.is_ascii_alphabetic() {
            let n = b[i..].iter().take_while(|c| c.is_ascii_alphabetic()).count();
            let word = &s[i..i + n];
            out.push(match word {
                "PH" => Tok::Ph,
                "SH" => Tok::Sh,
                "week" => Tok::Week,
                "off" | "closed" => Tok::Off,
                w if EVENTS.iter().any(|e| e.0 == w) => Tok::Time(sun(EVENTS.iter().position(|e| e.0 == w).expect("found"), 0).expect("in range")),
                w => match DAYS.iter().position(|d| *d == w) {
                    Some(d) => Tok::Day(d),
                    None => Tok::Month(MONTHS.iter().position(|m| *m == w)?),
                },
            });
            i += n;
        } else {
            return None;
        }
    }
    Some(out)
}

/// What one rule says for its days.
enum Body {
    Off,
    Spans(Vec<[u16; 2]>),
}

struct Parser {
    t: Vec<Tok>,
    i: usize,
}

impl Parser {
    fn peek(&self) -> Option<Tok> {
        self.t.get(self.i).copied()
    }
    fn peek2(&self) -> Option<Tok> {
        self.t.get(self.i + 1).copied()
    }
    fn next(&mut self) -> Option<Tok> {
        let t = self.peek();
        self.i += 1;
        t
    }

    /// Days: `Mo`, `Mo-Fr`, `Fr-Mo` (round the week), `PH`, joined by `,`.
    fn days(&mut self) -> Option<Vec<usize>> {
        let mut out = Vec::new();
        loop {
            match self.next()? {
                Tok::Ph => out.push(PH),
                Tok::Day(a) => {
                    if self.peek() == Some(Tok::Dash) {
                        self.i += 1;
                        let Tok::Day(b) = self.next()? else { return None };
                        let mut d = a;
                        loop {
                            out.push(d);
                            if d == b {
                                break;
                            }
                            d = (d + 1) % 7;
                        }
                    } else {
                        out.push(a);
                    }
                }
                _ => return None,
            }
            if self.peek() == Some(Tok::Comma) && matches!(self.peek2(), Some(Tok::Day(_) | Tok::Ph)) {
                // `Mo,We` (days go on) or `…, Sa 10:00…` (a new rule):
                // days go on only while no time has come yet, which is
                // the case here.
                self.i += 1;
                continue;
            }
            return Some(out);
        }
    }

    /// Months: `Jun`, `Jun-Sep`, `Nov-Feb` (round the year), joined by `,`.
    /// A period at a rule's start: months, dates, weeks or `SH`.
    fn period(&mut self) -> Option<Period> {
        match self.peek()? {
            Tok::Sh if self.peek2() != Some(Tok::Comma) => {
                self.i += 1;
                Some(Period::Sh)
            }
            Tok::Week => {
                self.i += 1;
                self.weeks().map(Period::Weeks)
            }
            // A month and a day: dates.
            Tok::Month(_) if matches!(self.peek2(), Some(Tok::Num(_))) => self.dates().map(Period::Dates),
            Tok::Month(_) => self.months().map(Period::Months),
            _ => None,
        }
    }

    /// `Dec 24`, `Dec 24-26`, `Dec 24-Jan 06`, joined by `,`.
    fn dates(&mut self) -> Option<Vec<[Date; 2]>> {
        let mut out = Vec::new();
        let date = |m: usize, d: u16| (1..=31).contains(&d).then_some((m as u8, d as u8));
        loop {
            let Tok::Month(m) = self.next()? else { return None };
            let Tok::Num(d) = self.next()? else { return None };
            let from = date(m, d)?;
            let to = if self.peek() == Some(Tok::Dash) {
                self.i += 1;
                match self.next()? {
                    Tok::Num(d2) => date(m, d2)?,
                    Tok::Month(m2) => {
                        let Tok::Num(d2) = self.next()? else { return None };
                        date(m2, d2)?
                    }
                    _ => return None,
                }
            } else {
                from
            };
            out.push([from, to]);
            if self.peek() == Some(Tok::Comma) && matches!(self.peek2(), Some(Tok::Month(_))) {
                self.i += 1;
                continue;
            }
            return Some(out);
        }
    }

    /// `01-10`, `05`, `01-52/2`, joined by `,` (after `week`).
    fn weeks(&mut self) -> Option<Vec<(u8, u8, u8)>> {
        let mut out = Vec::new();
        let week = |n: u16| (1..=53).contains(&n).then_some(n as u8);
        loop {
            let Tok::Num(a) = self.next()? else { return None };
            let a = week(a)?;
            let b = if self.peek() == Some(Tok::Dash) {
                self.i += 1;
                let Tok::Num(b) = self.next()? else { return None };
                week(b)?
            } else {
                a
            };
            let step = if self.peek() == Some(Tok::Slash) {
                self.i += 1;
                let Tok::Num(n) = self.next()? else { return None };
                if !(2..=26).contains(&n) {
                    return None;
                }
                n as u8
            } else {
                1
            };
            out.push((a, b, step));
            if self.peek() == Some(Tok::Comma) && matches!(self.peek2(), Some(Tok::Num(_))) {
                self.i += 1;
                continue;
            }
            return Some(out);
        }
    }

    fn months(&mut self) -> Option<Months> {
        let mut out: Months = 0;
        loop {
            let Tok::Month(a) = self.next()? else { return None };
            if self.peek() == Some(Tok::Dash) {
                self.i += 1;
                let Tok::Month(b) = self.next()? else { return None };
                let mut m = a;
                loop {
                    out |= 1 << m;
                    if m == b {
                        break;
                    }
                    m = (m + 1) % 12;
                }
            } else {
                out |= 1 << a;
            }
            if self.peek() == Some(Tok::Comma) && matches!(self.peek2(), Some(Tok::Month(_))) {
                self.i += 1;
                continue;
            }
            return Some(out);
        }
    }

    /// `09:00-14:00,17:00-20:00`, `17:00+`, `sunrise-sunset`; stops
    /// before `, Sa …`.
    fn spans(&mut self) -> Option<Vec<[u16; 2]>> {
        let mut out = Vec::new();
        loop {
            let Tok::Time(a) = self.next()? else { return None };
            if self.peek() == Some(Tok::Plus) {
                self.i += 1;
                if !valid_span([a, OPEN_END]) {
                    return None;
                }
                out.push([a, OPEN_END]);
                if self.peek() == Some(Tok::Comma) && matches!(self.peek2(), Some(Tok::Time(_))) {
                    self.i += 1;
                    continue;
                }
                return Some(out);
            }
            if self.next()? != Tok::Dash {
                return None;
            }
            let Tok::Time(b) = self.next()? else { return None };
            // An end before the start runs into the next day (when both
            // are clock times).
            let b = if !is_event(a) && !is_event(b) && b <= a { b + 1440 } else { b };
            if !valid_span([a, b]) {
                return None;
            }
            out.push([a, b]);
            if self.peek() == Some(Tok::Comma) && matches!(self.peek2(), Some(Tok::Time(_))) {
                self.i += 1;
                continue;
            }
            return Some(out);
        }
    }
}

/// The week an `opening_hours` value says, if one week can show it (no
/// seasons).
pub fn parse(value: &str) -> Option<Week> {
    parse_all(value).filter(|h| h.seasons.is_empty()).map(|h| h.base)
}

/// The weeks an `opening_hours` value says, if weeks can show it.
pub fn parse_all(value: &str) -> Option<Hours> {
    let mut comments = Vec::new();
    let mut p = Parser { t: tokens(value, &mut comments)?, i: 0 };
    let mut hours = Hours { base: empty(), seasons: Vec::new() };
    let mut added = false;
    while p.peek().is_some() {
        // The months the rule is about (a season), or school holidays
        // (`SH Mo-Fr …`, `SH off`; not `SH,PH`), if it says.
        let season = match p.peek() {
            Some(Tok::Month(_) | Tok::Sh | Tok::Week) => Some(p.period()?),
            _ => None,
        };
        let week = match season {
            None => &mut hours.base,
            Some(m) => {
                if !hours.seasons.iter().any(|s| s.0 == m) {
                    hours.seasons.push((m.clone(), empty()));
                }
                &mut hours.seasons.iter_mut().find(|s| s.0 == m).expect("added above").1
            }
        };
        // The days the rule is about; `None`: every day.
        let (days, body) = if p.peek() == Some(Tok::AllWeek) {
            p.i += 1;
            (None, Body::Spans(vec![[0, 1440]]))
        } else {
            let days = if matches!(p.peek(), Some(Tok::Day(_) | Tok::Ph)) { Some(p.days()?) } else { None };
            let body = match p.peek() {
                Some(Tok::Off) => {
                    p.i += 1;
                    Body::Off
                }
                Some(Tok::Time(_)) => Body::Spans(p.spans()?),
                // A comment alone says nothing of hours (unknown).
                Some(Tok::Comment(_)) => return None,
                // Days alone: open all day.
                _ if days.is_some() => Body::Spans(vec![[0, 1440]]),
                _ => return None,
            };
            (days, body)
        };
        // The rule's comment.
        let comment = match p.peek() {
            Some(Tok::Comment(c)) => {
                p.i += 1;
                Some(comments[c].clone())
            }
            _ => None,
        };
        let state = match body {
            Body::Off => DayHours::Closed { comment },
            Body::Spans(s) => DayHours::Open { spans: s, comment },
        };
        match days {
            Some(days) => {
                for d in days {
                    week[d] = match (&week[d], &state) {
                        (DayHours::Open { spans: a, comment: ca }, DayHours::Open { spans: b, comment: cb }) if added => DayHours::Open { spans: a.iter().chain(b).copied().collect(), comment: cb.clone().or_else(|| ca.clone()) },
                        _ => state.clone(),
                    };
                }
            }
            None => {
                // Every weekday; holidays then follow their weekday.
                for d in week.iter_mut().take(7) {
                    *d = state.clone();
                }
                week[PH] = DayHours::Unset;
            }
        }
        match p.next() {
            None => break,
            Some(Tok::Semi) => {
                added = false;
                // A `;` at the very end.
                if p.peek().is_none() {
                    break;
                }
            }
            Some(Tok::Comma) if matches!(p.peek(), Some(Tok::Day(_) | Tok::Ph)) => added = true,
            _ => return None,
        }
    }
    hours.base = hours.base.map(tidy);
    for s in &mut hours.seasons {
        s.1 = s.1.clone().map(tidy);
    }
    Some(hours)
}

/// Months written back: `Jun-Sep`, `Nov-Feb`, `Jan,Mar-Apr`; runs of three
/// or more with `-`.
pub fn months_label(m: Months) -> String {
    let m = m & 0x0fff;
    if m == 0x0fff {
        return "Jan-Dec".into();
    }
    // From January, unless a run goes round the new year: from its start.
    let on = |i: usize| m & (1 << i) != 0;
    let start = if on(0) && on(11) { (1..12).rev().find(|&i| !on(i - 1)).unwrap_or(0) } else { 0 };
    let mut parts = Vec::new();
    let mut k = 0;
    while k < 12 {
        let i = (start + k) % 12;
        if m & (1 << i) == 0 {
            k += 1;
            continue;
        }
        let mut len = 1;
        while k + len < 12 && m & (1 << ((start + k + len) % 12)) != 0 {
            len += 1;
        }
        let last = (i + len - 1) % 12;
        parts.push(match len {
            1 => MONTHS[i].to_string(),
            2 => format!("{},{}", MONTHS[i], MONTHS[last]),
            _ => format!("{}-{}", MONTHS[i], MONTHS[last]),
        });
        k += len;
    }
    parts.join(",")
}

/// A period written back: months, `SH`, `Dec 24-Jan 06`, `week 01-10/2`.
pub fn period_label(p: &Period) -> String {
    let date = |d: Date| format!("{} {:02}", MONTHS[d.0 as usize], d.1);
    match p {
        Period::Months(m) => months_label(*m),
        Period::Sh => "SH".into(),
        Period::Dates(ds) => ds
            .iter()
            .map(|[a, b]| match (a == b, a.0 == b.0) {
                (true, _) => date(*a),
                (false, true) => format!("{}-{:02}", date(*a), b.1),
                (false, false) => format!("{}-{}", date(*a), date(*b)),
            })
            .collect::<Vec<_>>()
            .join(","),
        Period::Weeks(ws) => {
            let each: Vec<String> = ws
                .iter()
                .map(|&(a, b, n)| {
                    let mut s = format!("{a:02}");
                    if b != a {
                        s += &format!("-{b:02}");
                    }
                    if n > 1 {
                        s += &format!("/{n}");
                    }
                    s
                })
                .collect();
            format!("week {}", each.join(","))
        }
    }
}

/// A period from how it is written (`Jun-Sep`, `SH`, `Dec 24`,
/// `week 01-10`).
pub fn parse_period(s: &str) -> Option<Period> {
    let mut p = Parser { t: tokens(s, &mut Vec::new())?, i: 0 };
    let period = p.period()?;
    p.peek().is_none().then_some(period)
}

/// The value for weeks: the rest of the year, then each season, its
/// rules led by its months.
///
/// With seasons, public holidays' rules come last (the rest of the year's,
/// then each season's): a later rule wins, and `PH off` is meant for every
/// holiday, school holidays' and summer's too.
pub fn format_all(h: &Hours) -> String {
    if h.seasons.is_empty() {
        return format(&h.base);
    }
    let without_ph = |w: &Week| {
        let mut w = w.clone();
        w[PH] = DayHours::Unset;
        w
    };
    let only_ph = |w: &Week| {
        let mut o = empty();
        o[PH] = w[PH].clone();
        o
    };
    let season = |p: &Period, w: &Week| -> Vec<String> {
        let label = period_label(p);
        rules(w)
            .into_iter()
            // `24/7` reads as all year: a season says its days and hours.
            .map(|r| if r == "24/7" { "Mo-Su 00:00-24:00".to_string() } else { r })
            // Dates go without every day's `Mo-Su`.
            .map(|r| match (p, r.strip_prefix("Mo-Su ")) {
                (Period::Dates(_), Some(rest)) => rest.to_string(),
                _ => r,
            })
            .map(|r| format!("{label} {r}"))
            .collect()
    };
    let mut parts = rules(&without_ph(&h.base));
    for (m, w) in &h.seasons {
        parts.extend(season(m, &without_ph(w)));
    }
    parts.extend(rules(&only_ph(&h.base)));
    for (m, w) in &h.seasons {
        parts.extend(season(m, &only_ph(w)));
    }
    parts.join("; ")
}

/// Spans in order, merged where they overlap or touch; open with no
/// spans is not said.
pub fn tidy(d: DayHours) -> DayHours {
    let DayHours::Open { mut spans, comment } = d else { return d };
    spans.sort_by_key(|s| (approx(s[0]), approx(s[1])));
    let mut out: Vec<[u16; 2]> = Vec::with_capacity(spans.len());
    for s in spans {
        match out.last_mut() {
            // Only clock times merge: the sun's and an end not said move.
            Some(last) if !is_event(s[0]) && !is_event(s[1]) && !is_event(last[1]) && s[0] <= last[1] => last[1] = last[1].max(s[1]),
            _ => out.push(s),
        }
    }
    if out.is_empty() { DayHours::Unset } else { DayHours::Open { spans: out, comment } }
}

fn time(m: u16) -> String {
    format!("{:02}:{:02}", m / 60, m % 60)
}

/// A time as written: `09:30`, or the sun's (`sunrise`,
/// `(sunset-00:30)`).
fn moment(m: u16) -> String {
    match sun_parts(m) {
        Some((w, 0)) => EVENTS[w].0.to_string(),
        Some((w, off)) => format!("({}{}{:02}:{:02})", EVENTS[w].0, if off < 0 { '-' } else { '+' }, off.abs() / 60, off.abs() % 60),
        None => time(m),
    }
}

fn span(s: [u16; 2]) -> String {
    if s[1] == OPEN_END {
        return format!("{}+", moment(s[0]));
    }
    if is_event(s[0]) || is_event(s[1]) {
        return format!("{}-{}", moment(s[0]), moment(s[1]));
    }
    // Into the next day: written as the clock reads (22:00-02:00) when
    // that can't be read as the same day; 24:00 as is.
    let end = if s[1] > 1440 && s[1] - 1440 < s[0] { s[1] - 1440 } else { s[1] };
    format!("{}-{}", time(s[0]), time(end))
}

fn days(ds: &[usize]) -> String {
    let mut parts = Vec::new();
    let week: Vec<usize> = ds.iter().copied().filter(|&d| d < 7).collect();
    let mut i = 0;
    while i < week.len() {
        let mut j = i;
        while j + 1 < week.len() && week[j + 1] == week[j] + 1 {
            j += 1;
        }
        match j - i {
            0 => parts.push(DAYS[week[i]].to_string()),
            1 => parts.push(format!("{},{}", DAYS[week[i]], DAYS[week[j]])),
            _ => parts.push(format!("{}-{}", DAYS[week[i]], DAYS[week[j]])),
        }
        i = j + 1;
    }
    if ds.contains(&PH) {
        parts.push("PH".into());
    }
    parts.join(",")
}

/// The value for a week; empty when nothing is said.
pub fn format(week: &Week) -> String {
    rules(week).join("; ")
}

/// A week's rules, in the order `format` writes them.
fn rules(week: &Week) -> Vec<String> {
    let week: Vec<DayHours> = week.iter().cloned().map(tidy).collect();
    // Days with the same hours, in the order of their first day.
    let mut groups: Vec<(DayHours, Vec<usize>)> = Vec::new();
    for (d, h) in week.iter().enumerate() {
        if *h == DayHours::Unset {
            continue;
        }
        match groups.iter_mut().find(|(g, _)| g == h) {
            Some((_, ds)) => ds.push(d),
            None => groups.push((h.clone(), vec![d])),
        }
    }
    groups
        .iter()
        .map(|(h, ds)| {
            let body = match h {
                DayHours::Closed { .. } => "off".to_string(),
                DayHours::Open { spans, .. } => spans.iter().map(|&s| span(s)).collect::<Vec<_>>().join(","),
                DayHours::Unset => unreachable!(),
            };
            let note = h.comment().map(|c| format!(" \"{c}\"")).unwrap_or_default();
            if *ds == [0, 1, 2, 3, 4, 5, 6] && *h == DayHours::open(vec![[0, 1440]]) {
                return "24/7".to_string();
            }
            format!("{} {body}{note}", days(ds))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(spans: &[[u16; 2]]) -> DayHours {
        DayHours::open(spans.to_vec())
    }
    const H9_18: [u16; 2] = [540, 1080];

    #[test]
    fn reads_weekdays_and_holidays() {
        let w = parse("Mo-Fr 09:00-18:00; Sa 10:00-14:00; Su,PH off").unwrap();
        for d in 0..5 {
            assert_eq!(w[d], open(&[H9_18]));
        }
        assert_eq!(w[5], open(&[[600, 840]]));
        assert_eq!(w[6], DayHours::CLOSED);
        assert_eq!(w[PH], DayHours::CLOSED);
    }

    #[test]
    fn later_rules_replace_added_rules_add() {
        let w = parse("Mo-Su 09:00-18:00; Su off").unwrap();
        assert_eq!(w[5], open(&[H9_18]));
        assert_eq!(w[6], DayHours::CLOSED);
        let w = parse("Mo-Fr 08:00-12:00; Mo-Fr 14:00-18:00").unwrap();
        assert_eq!(w[0], open(&[[840, 1080]]));
        let w = parse("Mo-Fr 08:00-12:00, Mo 14:00-18:00").unwrap();
        assert_eq!(w[0], open(&[[480, 720], [840, 1080]]));
        assert_eq!(w[1], open(&[[480, 720]]));
    }

    #[test]
    fn reads_several_spans_overnight_and_whole_days() {
        let w = parse("Mo-Fr 09:00-14:00,17:00-20:30").unwrap();
        assert_eq!(w[2], open(&[[540, 840], [1020, 1230]]));
        let w = parse("Fr,Sa 22:00-02:00").unwrap();
        assert_eq!(w[4], open(&[[1320, 1560]]));
        let w = parse("24/7").unwrap();
        assert!(w[..7].iter().all(|d| *d == open(&[[0, 1440]])));
        assert_eq!(w[PH], DayHours::Unset);
        let w = parse("Sa-Mo 10:00-12:00").unwrap();
        assert_eq!([&w[5], &w[6], &w[0]], [&open(&[[600, 720]]); 3]);
        assert_eq!(w[1], DayHours::Unset);
        let w = parse("09:00-18:00; PH off").unwrap();
        assert!(w[..7].iter().all(|d| *d == open(&[H9_18])));
        assert_eq!(w[PH], DayHours::CLOSED);
        assert_eq!(parse("Mo-Fr 9:00-18:00;").unwrap()[0], open(&[H9_18]));
    }

    #[test]
    fn leaves_what_a_week_cannot_show() {
        for v in [
            "SH,PH off",
            "Mo \"by appointment\"",
            "Mo-Fr 09:00-18:00 \"\"",
            "Mo-Fr 09:00-18:00 || \"call\"",
            "Mo[1] 09:00-12:00",
            "mo-fr 09:00-18:00",
            "Mo-Fr: 09:00-18:00",
            "Mo-Fr 9-18",
            "Mo-Fr 09:00-18:00 open",
        ] {
            assert!(parse(v).is_none(), "{v}");
        }
    }

    #[test]
    fn writes_one_tidy_form() {
        let mut w = empty();
        for d in 0..5 {
            w[d] = open(&[H9_18]);
        }
        w[5] = open(&[[600, 840]]);
        w[6] = DayHours::CLOSED;
        w[PH] = DayHours::CLOSED;
        assert_eq!(format(&w), "Mo-Fr 09:00-18:00; Sa 10:00-14:00; Su,PH off");
        let mut w = empty();
        w[0] = open(&[[1020, 1230], [540, 840], [800, 900]]);
        w[2] = w[0].clone();
        w[5] = open(&[[1320, 1560]]);
        w[6] = open(&[[1320, 1560]]);
        assert_eq!(format(&w), "Mo,We 09:00-15:00,17:00-20:30; Sa,Su 22:00-02:00");
        assert_eq!(format(&parse("24/7").unwrap()), "24/7");
        assert_eq!(format(&parse("Mo-Su 00:00-24:00; PH off").unwrap()), "24/7; PH off");
        assert_eq!(format(&empty()), "");
        // Into the next day as the clock reads, unless that reads as the same day.
        let mut w = empty();
        w[0] = open(&[[600, 1500]]);
        assert_eq!(format(&w), "Mo 10:00-01:00");
        w[0] = open(&[[60, 1500]]);
        assert_eq!(format(&w), "Mo 01:00-25:00");
        assert_eq!(parse("Mo 01:00-25:00").unwrap(), w);
    }

    #[test]
    fn reads_seasons_and_open_ends() {
        let h = parse_all("Mo-Fr 09:00-18:00; Jul-Aug Mo-Fr 09:00-14:00; Nov-Feb Sa off").unwrap();
        assert_eq!(h.base[0], open(&[H9_18]));
        assert_eq!(h.seasons.len(), 2);
        assert_eq!(h.seasons[0].0, Period::Months(0b0000_1100_0000));
        assert_eq!(h.seasons[0].1[0], open(&[[540, 840]]));
        assert_eq!(h.seasons[0].1[5], DayHours::Unset, "follows the rest of the year");
        assert_eq!(h.seasons[1].0, Period::Months(0b1100_0000_0011));
        assert_eq!(h.seasons[1].1[5], DayHours::CLOSED);
        assert!(parse("Jul-Aug Mo-Fr 09:00-14:00").is_none(), "one week can't show a season");
        // Days alone in a season, and every day.
        assert_eq!(parse_all("Jun-Sep 10:00-22:00").unwrap().seasons[0].1[6], open(&[[600, 1320]]));
        let h = parse_all("Mo-Sa 09:00-14:00,17:00+").unwrap();
        assert_eq!(h.base[0], open(&[[540, 840], [1020, OPEN_END]]));
        assert!(parse_all("Mo 25:00+").is_none());
    }

    #[test]
    fn reads_school_holidays_the_sun_and_comments() {
        let h = parse_all("Mo-Fr 09:00-18:00; SH Mo-Fr 10:00-14:00; PH off \"except Easter\"").unwrap();
        assert_eq!(h.seasons, [(Period::Sh, {
            let mut w = empty();
            for d in 0..5 {
                w[d] = open(&[[600, 840]]);
            }
            w
        })]);
        assert_eq!(h.base[PH], DayHours::Closed { comment: Some("except Easter".into()) });
        assert_eq!(parse_all("Mo-Fr 09:00-18:00; SH off").unwrap().seasons[0].1[3], DayHours::CLOSED);
        let w = parse("Mo-Su sunrise-sunset; Sa 10:00-dusk").unwrap();
        assert_eq!(w[0], open(&[[SUNRISE, SUNSET]]));
        assert_eq!(w[5], open(&[[600, DUSK]]));
        let w = parse("Mo-Fr 09:00-14:00 \"by appointment\"; Sa 10:00-12:00").unwrap();
        assert_eq!(w[0].comment(), Some("by appointment"));
        assert_eq!(w[5].comment(), None);
    }

    #[test]
    fn reads_dates_weeks_and_offsets() {
        let h = parse_all("Mo-Sa 09:00-21:00; Dec 24,Dec 31 09:00-14:00; Dec 25-26,Jan 01 off").unwrap();
        assert_eq!(h.seasons[0].0, Period::Dates(vec![[(11, 24), (11, 24)], [(11, 31), (11, 31)]]));
        assert_eq!(h.seasons[1].0, Period::Dates(vec![[(11, 25), (11, 26)], [(0, 1), (0, 1)]]));
        assert_eq!(h.seasons[1].1[2], DayHours::CLOSED);
        let h = parse_all("week 01-10,40-52/2 Mo 08:00-12:00").unwrap();
        assert_eq!(h.seasons[0].0, Period::Weeks(vec![(1, 10, 1), (40, 52, 2)]));
        let w = parse("Mo-Su (sunrise+01:00)-(sunset-00:30)").unwrap();
        assert_eq!(w[0], open(&[[sun(1, 60).unwrap(), sun(2, -30).unwrap()]]));
        assert_eq!(approx(sun(2, -30).unwrap()), 1170);
        assert_eq!(parse_period("Dec 24-Jan 06"), Some(Period::Dates(vec![[(11, 24), (0, 6)]])));
        for bad in ["Dec 32 off", "week 54 Mo 08:00-12:00", "(noon+01:00)-18:00", "Mo (sunrise+1:00)-18:00", "2025 Dec 24 off", "Dec 24 Jan off"] {
            assert!(parse_all(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn writes_dates_weeks_and_offsets_back() {
        for v in [
            "Mo-Sa 09:00-21:00; Dec 24,Dec 31 09:00-14:00; Dec 25-26,Jan 01 off",
            "week 01-10,40-52/2 Mo 08:00-12:00",
            "Mo-Su (sunrise+01:00)-(sunset-00:30)",
            "Dec 24-Jan 06 Sa 10:00-14:00",
            "Mo-Fr 09:00-18:00; Dec 24 off",
        ] {
            let h = parse_all(v).unwrap();
            assert_eq!(format_all(&h), v);
            assert_eq!(parse_all(&format_all(&h)).unwrap(), h);
        }
        // A dated rule open all day.
        assert_eq!(format_all(&parse_all("Mo-Fr 09:00-18:00; Dec 31 24/7").unwrap()), "Mo-Fr 09:00-18:00; Dec 31 00:00-24:00");
    }

    #[test]
    fn with_seasons_holidays_come_last() {
        // `PH off` after the school holidays' rule keeps winning.
        let h = parse_all("Tu-Su 10:00-18:00; Su,PH off; SH Tu-Su 10:00-20:00").unwrap();
        assert_eq!(format_all(&h), "Tu-Sa 10:00-18:00; Su off; SH Tu-Su 10:00-20:00; PH off");
        let v = "Mo-Fr 09:00-18:00; SH Tu-Su 10:00-20:00; PH off \"except Easter\"";
        assert_eq!(format_all(&parse_all(v).unwrap()), v);
        // A comment holding "; " stays whole.
        let v = "Mo-Fr 09:00-18:00 \"a; b\"; Jul,Aug Mo-Fr 09:00-14:00";
        assert_eq!(format_all(&parse_all(v).unwrap()), v);
    }

    #[test]
    fn writes_school_holidays_the_sun_and_comments_back() {
        for v in [
            "Mo-Fr 09:00-18:00; SH Mo-Fr 10:00-14:00",
            "Mo-Su sunrise-sunset",
            "Mo-Fr 09:00-14:00,16:00-dusk; Sa dawn-12:00",
            "Mo-Fr 09:00-18:00 \"by appointment\"; Sa 10:00-14:00; PH off \"except Easter\"",
            "Fr,Sa sunset+",
        ] {
            let h = parse_all(v).unwrap();
            assert_eq!(format_all(&h), v);
            assert_eq!(parse_all(&format_all(&h)).unwrap(), h);
        }
        // Same hours, different comments: not one rule.
        assert_eq!(format_all(&parse_all("Mo 09:00-12:00 \"a\"; Tu 09:00-12:00 \"b\"").unwrap()), "Mo 09:00-12:00 \"a\"; Tu 09:00-12:00 \"b\"");
        assert_eq!(period_label(&Period::Sh), "SH");
        assert_eq!(parse_period("SH"), Some(Period::Sh));
    }

    #[test]
    fn writes_seasons_after_the_rest_of_the_year() {
        for v in [
            "Mo-Fr 09:00-18:00; Jul,Aug Mo-Fr 09:00-14:00; Nov-Feb Sa off",
            "Jun-Sep Mo-Su 10:00-22:00; Oct-May Mo-Fr 09:00-18:00",
            "Mo-Sa 09:00-14:00,17:00+",
            "Jan,Mar Mo 08:00-12:00",
        ] {
            let h = parse_all(v).unwrap();
            assert_eq!(format_all(&h), v);
            assert_eq!(parse_all(&format_all(&h)).unwrap(), h);
        }
        assert_eq!(months_label(0b1000_0000_0111), "Dec-Mar");
        assert_eq!(months_label(0x0fff), "Jan-Dec");
        assert_eq!(parse_period("Nov-Feb"), Some(Period::Months(0b1100_0000_0011)));
        assert_eq!(parse_period("Jun Mo"), None);
    }

    #[test]
    fn writing_reads_back_the_same() {
        for v in ["Mo-Fr 09:00-18:00; Sa 10:00-14:00; Su,PH off", "Mo,We,Fr 08:00-12:00,13:00-17:00", "Tu-Th 10:00-02:00; PH 10:00-14:00", "24/7", "Mo-Su 09:00-21:00"] {
            let w = parse(v).unwrap();
            assert_eq!(format(&w), v);
            assert_eq!(parse(&format(&w)).unwrap(), w);
        }
    }
}
