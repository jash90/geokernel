// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/commands/CmdGetTime.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! `GetTime`: the moment a line runs. The reference computes it once, into
//! a free list or text, so the line is rewritten with the value.

use super::commands::{argument_error, count_error};
use super::{call, Workbench};
use geo_kernel::script::text::literal;
use geo_kernel::Value;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

const DAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
/// The longest format, and the most calls of one line.
const MAX_FORMAT: usize = 4096;
const MAX_CALLS: usize = 64;

/// How many seconds local time is ahead of UTC at a Unix time.
pub type LocalOffset = fn(i64) -> i32;

static LOCAL_OFFSET: OnceLock<LocalOffset> = OnceLock::new();

/// Sets the time zone `GetTime` reads; it is UTC without one.
pub fn set_local_offset(offset: LocalOffset) {
    let _ = LOCAL_OFFSET.set(offset);
}

/// A moment of local time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Moment {
    unix_ms: i64,
    year: i64,
    /// From 1.
    month: u32,
    day: u32,
    /// From 0, Sunday.
    weekday: u32,
    hour: u32,
    minute: u32,
    second: u32,
}

impl Moment {
    fn now() -> Moment {
        let since = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let ms = i64::try_from(since.as_millis()).unwrap_or(0);
        let offset = LOCAL_OFFSET.get().map_or(0, |offset| offset(ms / 1000));
        Moment::at(ms, offset)
    }

    fn at(unix_ms: i64, offset: i32) -> Moment {
        let seconds = unix_ms.div_euclid(1000) + i64::from(offset);
        let days = seconds.div_euclid(86_400);
        let rest = seconds.rem_euclid(86_400) as u32;
        // the Gregorian date of a day count, in years that start in March
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z.rem_euclid(146_097);
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        Moment {
            unix_ms,
            year: yoe + era * 400 + i64::from(month <= 2),
            month,
            day: (doy - (153 * mp + 2) / 5 + 1) as u32,
            weekday: (days + 4).rem_euclid(7) as u32,
            hour: rest / 3600,
            minute: rest / 60 % 60,
            second: rest % 60,
        }
    }

    fn leap(&self) -> bool {
        (self.year % 4 == 0 && self.year % 100 != 0) || self.year % 400 == 0
    }

    fn month_days(&self, month: u32) -> u32 {
        match month {
            2 if self.leap() => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        }
    }

    /// From 0.
    fn yearday(&self) -> u32 {
        (1..self.month).map(|m| self.month_days(m)).sum::<u32>() + self.day - 1
    }

    fn day_name(&self) -> &'static str {
        DAYS[self.weekday as usize]
    }

    fn month_name(&self) -> &'static str {
        MONTHS[self.month as usize - 1]
    }

    /// The list of `GetTime()`.
    fn list(&self) -> String {
        format!(
            "{{{}, {}, {}, {}, {}, {}, {}, {}, {}, {}}}",
            self.unix_ms.rem_euclid(1000),
            self.second,
            self.minute,
            self.hour,
            self.day,
            self.month,
            self.year,
            literal(self.month_name()),
            literal(self.day_name()),
            self.weekday + 1
        )
    }

    /// `buildLocalizedDate`.
    fn format(&self, format: &str) -> String {
        let mut out = String::new();
        let mut chars = format.chars();
        while let Some(c) = chars.next() {
            if c != '\\' {
                out.push(c);
                continue;
            }
            match chars.next() {
                Some(code) => self.decode(code, &mut out),
                None => out.push('\\'),
            }
        }
        out
    }

    fn decode(&self, code: char, out: &mut String) {
        use std::fmt::Write;
        let hour12 = self.hour % 12 + 1;
        // writing to a string cannot fail
        let _ = match code {
            'd' => write!(out, "{:02}", self.day),
            'D' => write!(out, "{}", &self.day_name()[..3]),
            'j' => write!(out, "{}", self.day),
            'l' => write!(out, "{}", self.day_name()),
            'N' => write!(out, "{}", if self.weekday == 0 { 7 } else { self.weekday }),
            'S' => write!(out, "{}", ordinal(self.day)),
            'w' => write!(out, "{}", self.weekday),
            'z' => write!(out, "{}", self.yearday()),
            'W' => write!(out, "{}", self.week()),
            'F' => write!(out, "{}", self.month_name()),
            'm' => write!(out, "{:02}", self.month),
            'M' => write!(out, "{}", &self.month_name()[..3]),
            'n' => write!(out, "{}", self.month),
            't' => write!(out, "{}", self.month_days(self.month)),
            'L' => write!(out, "{}", u8::from(self.leap())),
            'Y' => write!(out, "{}", self.year),
            'y' => write!(out, "{}", self.year % 100),
            'a' => write!(out, "{}", if self.hour >= 12 { "pm" } else { "am" }),
            'A' => write!(out, "{}", if self.hour >= 12 { "PM" } else { "AM" }),
            // the reference adds one to the hour
            'g' => write!(out, "{hour12}"),
            'G' => write!(out, "{}", self.hour),
            'h' => write!(out, "{hour12:02}"),
            'H' => write!(out, "{:02}", self.hour),
            'i' => write!(out, "{:02}", self.minute),
            's' => write!(out, "{:02}", self.second),
            'U' => write!(out, "{}", self.unix_ms / 1000),
            '\\' => write!(out, "\\"),
            _ => write!(out, "?"),
        };
    }

    /// The week of the year as the reference counts it.
    fn week(&self) -> i64 {
        let yearday = i64::from(self.yearday());
        // the weekday of the first of January, from 1
        let first = (i64::from(self.weekday) - yearday).rem_euclid(7) + 1;
        let mut days = yearday - (9 - first) % 7;
        if days < 0 {
            days = -7;
        }
        days / 7 + 1
    }
}

/// The English ordinal ending of a day.
fn ordinal(day: u32) -> &'static str {
    match (day % 10, day % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    }
}

/// The places of `GetTime(...)` calls outside quoted text, with their ends.
fn calls(line: &str) -> Vec<(usize, usize)> {
    const NAME: &str = "GetTime";
    let bytes = line.as_bytes();
    let mut found = Vec::new();
    let mut quoted = false;
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'"' {
            quoted = !quoted;
        }
        let starts = !quoted
            && line
                .get(at..at + NAME.len())
                .is_some_and(|word| word.eq_ignore_ascii_case(NAME))
            && !line[..at]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_alphanumeric() || c == '_');
        if starts {
            if let Some(end) = closing(bytes, at + NAME.len()) {
                found.push((at, end));
                at = end;
                continue;
            }
        }
        at += 1;
    }
    found
}

/// The end of the bracket that opens at `open`, after it.
fn closing(bytes: &[u8], open: usize) -> Option<usize> {
    let (from, to) = match bytes.get(open)? {
        b'(' => (b'(', b')'),
        b'[' => (b'[', b']'),
        _ => return None,
    };
    let mut depth = 0usize;
    let mut quoted = false;
    for (i, &byte) in bytes.iter().enumerate().skip(open) {
        if byte == b'"' {
            quoted = !quoted;
        } else if !quoted && byte == from {
            depth += 1;
        } else if !quoted && byte == to {
            depth -= 1;
            if depth == 0 {
                return Some(i + 1);
            }
        }
    }
    None
}

impl Workbench {
    /// The line with the value of every `GetTime` call in it.
    pub(crate) fn with_time(&self, line: String) -> Result<String, String> {
        let places = calls(&line);
        if places.is_empty() {
            return Ok(line);
        }
        if places.len() > MAX_CALLS {
            return Err("too many calls of `GetTime`".into());
        }
        let now = Moment::now();
        let mut out = String::with_capacity(line.len());
        let mut done = 0;
        for (start, end) in places {
            out.push_str(&line[done..start]);
            let (_, args) =
                call(&line[start..end]).ok_or_else(|| count_error("GetTime", "0 or 1"))?;
            out.push_str(&self.time_value(&now, &args)?);
            done = end;
        }
        out.push_str(&line[done..]);
        Ok(out)
    }

    fn time_value(&self, now: &Moment, args: &[&str]) -> Result<String, String> {
        match args {
            [] | [""] => Ok(now.list()),
            [format] => {
                let text = self
                    .format_text(format.trim())
                    .filter(|text| text.len() <= MAX_FORMAT)
                    .ok_or_else(|| argument_error(format))?;
                Ok(literal(&now.format(&text)))
            }
            _ => Err(count_error("GetTime", "0 or 1")),
        }
    }

    /// A quoted text, or the value of an object.
    fn format_text(&self, argument: &str) -> Option<String> {
        if let Some(inner) = argument
            .strip_prefix('"')
            .and_then(|rest| rest.strip_suffix('"'))
        {
            return (!inner.contains('"')).then(|| inner.to_owned());
        }
        let c = &self.construction;
        let id = c.id(argument)?;
        match c.value(id) {
            Value::Number(v) => Some(v.to_string()),
            _ => c.text(id).map(|text| text.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2024-02-29 13:04:05.678 UTC, a Thursday.
    const LEAP: i64 = 1_709_211_845_678;

    #[test]
    fn a_moment_has_its_date() {
        let m = Moment::at(LEAP, 0);
        assert_eq!((m.year, m.month, m.day), (2024, 2, 29));
        assert_eq!((m.hour, m.minute, m.second), (13, 4, 5));
        assert_eq!(m.day_name(), "Thursday");
        assert_eq!(
            m.list(),
            "{678, 5, 4, 13, 29, 2, 2024, \"February\", \"Thursday\", 5}"
        );
        // the zone moves the day
        let east = Moment::at(LEAP, 11 * 3600);
        assert_eq!((east.month, east.day, east.hour), (3, 1, 0));
        let epoch = Moment::at(0, -3600);
        assert_eq!((epoch.year, epoch.month, epoch.day), (1969, 12, 31));
        assert_eq!(epoch.day_name(), "Wednesday");
        assert_eq!(Moment::at(0, 0).day_name(), "Thursday");
    }

    #[test]
    fn the_codes_of_a_format() {
        let m = Moment::at(LEAP, 0);
        for (code, want) in [
            ("\\d.\\m.\\Y", "29.02.2024"),
            ("\\D \\l \\N \\w", "Thu Thursday 4 4"),
            ("\\j\\S", "29th"),
            ("\\z \\t \\L", "59 29 1"),
            ("\\F \\M \\n \\y", "February Feb 2 24"),
            ("\\a \\A", "pm PM"),
            ("\\g \\G \\h \\H", "2 13 02 13"),
            ("\\H:\\i:\\s", "13:04:05"),
            ("\\U", "1709211845"),
            ("\\\\ \\q \\", "\\ ? \\"),
            ("\\W", "9"),
            ("plain", "plain"),
        ] {
            assert_eq!(m.format(code), want, "{code}");
        }
        // the first days of a year before its first Monday
        assert_eq!(Moment::at(1_672_531_200_000, 0).format("\\N \\W"), "7 0");
        for (day, ending) in [(1, "st"), (2, "nd"), (3, "rd"), (11, "th"), (22, "nd")] {
            assert_eq!(ordinal(day), ending);
        }
    }

    #[test]
    fn calls_are_found_outside_text() {
        assert_eq!(calls("GetTime()"), [(0, 9)]);
        assert_eq!(calls("a = Element(gettime[\")\"], 3)"), [(12, 24)]);
        assert!(calls("\"GetTime()\"").is_empty());
        assert!(calls("MyGetTime() + GetTimes() + GetTime").is_empty());
        assert!(calls("GetTime(").is_empty());
        assert!(calls("żGetTime() ł").is_empty());
    }

    #[test]
    fn the_input_row_makes_a_free_list_and_a_free_text() {
        let mut w = Workbench::default();
        w.run_line("l = GetTime()").unwrap();
        w.run_line("t = GetTime(\"\\Y?\")").unwrap();
        w.run_line("n = Element(l, 7)").unwrap();
        w.run_line("q = Element(GetTime(), 7)").unwrap();
        let c = w.construction();
        let id = |label: &str| c.id(label).unwrap();
        assert_eq!(c.kind(id("l")), geo_kernel::Kind::List);
        assert_eq!(c.elements(id("l")).map(|l| l.len()), Some(10));
        assert_eq!(c.kind(id("t")), geo_kernel::Kind::Text);
        for label in ["n", "q"] {
            match c.value(id(label)) {
                Value::Number(year) => assert!((2024.0..3000.0).contains(&year)),
                v => panic!("{label}: {v:?}"),
            }
        }
        assert!(w.run_line("GetTime(1, 2)").is_err());
        assert!(w.run_line("GetTime(nothing)").is_err());
        // the journal holds the value, so a rebuild keeps it
        let before = w.snapshot_text();
        assert!(!before.contains("GetTime"), "{before}");
    }

    #[test]
    fn a_script_reads_the_time() {
        let mut w = Workbench::from_script("a = 0").unwrap();
        w.set_scripts_allowed(true);
        w.run_command("SetValue(a, Element(GetTime(), 7))").unwrap();
        let c = w.construction();
        match c.value(c.id("a").unwrap()) {
            Value::Number(year) => assert!((2024.0..3000.0).contains(&year)),
            v => panic!("{v:?}"),
        }
    }

    #[test]
    fn a_line_full_of_calls_is_refused() {
        let mut w = Workbench::default();
        let line = vec!["GetTime()"; 1000].join("+");
        assert!(w.run_line(&line).is_err());
        assert!(w.run_line(&"GetTime(".repeat(5000)).is_err());
    }
}
