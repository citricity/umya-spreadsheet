use std::borrow::Cow;

use crate::helper::date::*;
use crate::structs::Color;
use crate::structs::NumberingFormat;
use chrono::Timelike;
use fancy_regex::Captures;
use fancy_regex::Matches;
use fancy_regex::Regex;
use thousands::Separable;

const DATE_FORMAT_REPLACEMENTS: &[(&str, &str)] = &[
    // first remove escapes related to non-format characters
    ("\\", ""),
    // Era - no rust equivalent
    ("ggge", "%Y"),
    // 4-digit year
    ("e", "%Y"),
    ("yyyy", "%Y"),
    // 2-digit year
    ("yy", "%y"),
    // first letter of month - no rust equivalent
    ("mmmmm", "%b"),
    // full month name
    ("mmmm", "%B"),
    // short month name
    ("mmm", "%b"),
    // mm is minutes if time, but can also be month w/leading zero
    // so we try to identify times be the inclusion of a : separator in the mask
    // It isn't perfect, but the best way I know how
    (":mm", ":%M"),
    ("mm:", "%M:"),
    // month leading zero (first)
    ("mm", "MM"),
    // month no leading zero
    ("m", "%-m"),
    // month leading zero (second)
    ("MM", "%m"),
    // full day of week name
    ("dddd", "%A"),
    // short day of week name
    ("ddd", "%a"),
    // days leading zero (first)
    ("dd", "D"),
    // days no leading zero
    ("d", "%-d"),
    // days leading zero (second)
    ("D", "%d"),
    // seconds
    ("ss", "%S"),
    // fractional seconds - no rust equivalent
    (".s", ""),
];

const DATE_FORMAT_REPLACEMENTS_24: &[(&str, &str)] = &[("hh", "%H"), ("h", "%-H")];

const DATE_FORMAT_REPLACEMENTS_12: &[(&str, &str)] = &[("hh", "%I"), ("h", "%-I")];

lazy_static! {
    // Compiled once: every date cell goes through these (see number_format.rs).
    static ref LOCALE_PREFIX_REGEX: Regex =
        Regex::new(r"^(\[[0-9A-Za-z]*\])*(\[\$[A-Z]*-[0-9A-F]*\])").unwrap();
    static ref UNQUOTED_BLOCK_REGEX: Regex = Regex::new(r#"(?:^|")([^"]*)(?:$|")"#).unwrap();
    static ref QUOTED_BLOCK_REGEX: Regex = Regex::new(r#""(.*)""#).unwrap();
}

/// The last serial Excel prints as a date (9999-12-31).
const MAX_DATE_SERIAL: f64 = 2_958_465.0;

/// What Excel prints for a date serial it cannot show: a "#" fill, which the
/// renderer widens to the cell.
pub(crate) const DATE_OUT_OF_RANGE: &str = "########";

pub(crate) fn format_as_date<'input>(value: &f64, format: &'input str) -> Cow<'input, str> {
    // Excel prints a "#" fill for a serial outside 0..=2958465 (and the
    // date arithmetic below would overflow on very large ones).
    if !value.is_finite() || *value < 0.0 || *value >= MAX_DATE_SERIAL + 1.0 {
        return Cow::Borrowed(DATE_OUT_OF_RANGE);
    }
    let format = Cow::Borrowed(format);

    // strip off first part containing e.g. [$-F800] or [$USD-409]
    // general syntax: [$<Currency string>-<language info>]
    // language info is in hexadecimal
    // strip off chinese part like [DBNum1][$-804]
    let format = LOCALE_PREFIX_REGEX.replace_all(&format, r#""#);

    // Excel prints the AM/PM marker in the case the format writes it
    // (`AM/PM` gives "PM", `am/pm` "pm", `A/P` "P"). Lower-casing below
    // would lose that, so mark each one with a private-use character first.
    let format = mark_am_pm(&format);
    let twelve_hour = format.contains(AM_PM_MARKERS);

    // OpenOffice.org uses upper-case number formats, e.g. 'YYYY', convert to lower-case;
    //    but we don't want to change any quoted strings
    let format = UNQUOTED_BLOCK_REGEX.replace_all(&format, |caps: &Captures| {
        let caps_string = caps.get(0).unwrap().as_str();
        caps_string.to_lowercase()
    });

    // `m`/`mm` after an hour or before a second are minutes, even with a
    // literal between them (`h"时"mm"分"`); mark them before the format is
    // split at its quotes, which hides that context from each block.
    let mut format = Cow::Owned(mark_minutes(&format));

    // Fractional seconds (`ss.0` to `ss.000`).
    let fraction_digits = fractional_second_digits(&format);

    // Only process the non-quoted blocks for date format characters
    let blocks: Vec<&str> = format.split('"').collect();
    let mut converted_blocks: Vec<String> = Vec::new();
    let mut i = 0;
    for block in blocks {
        let mut block = block.to_string();
        if i % 2 == 0 {
            block = replace_elapsed_time(&block, value);
            if fraction_digits > 0 {
                block = FRACTIONAL_SECONDS_REGEX
                    .replace_all(&block, format!("s.{FRACTION_MARKER}"))
                    .into_owned();
            }
            for (before, after) in DATE_FORMAT_REPLACEMENTS {
                block = block.replace(before, after);
            }
            block = block
                .replace(MINUTES_PADDED_MARKER, "%M")
                .replace(MINUTES_MARKER, "%-M");
            if !twelve_hour {
                // 24-hour time format
                for (before, after) in DATE_FORMAT_REPLACEMENTS_24 {
                    block = block.replace(before, after);
                }
            } else {
                for (before, after) in DATE_FORMAT_REPLACEMENTS_12 {
                    block = block.replace(before, after);
                }
            }
        }
        converted_blocks.push(block);
        i += 1;
    }
    format = Cow::Owned(converted_blocks.join(r#""#));

    // escape any quoted characters so that DateTime format() will render them correctly
    let format = QUOTED_BLOCK_REGEX.replace_all(&format, |caps: &Captures| {
        let caps_string = caps.get(0).unwrap().as_str();
        caps_string.to_lowercase()
    });

    // Split the value into whole seconds and the shown fraction of one in
    // integer units, so a fraction that rounds up carries into the seconds.
    let scale = 10u64.pow(fraction_digits as u32);
    let units = (value * 86_400.0 * scale as f64).round() as u64;
    let whole_seconds_value = if fraction_digits > 0 {
        (units / scale) as f64 / 86_400.0
    } else {
        *value
    };
    // A serial below 1 is a time on Excel's "January 0, 1900", which chrono
    // cannot represent: print that date's fields as Excel does (its
    // weekday is a Saturday).
    let format = if whole_seconds_value < 1.0 {
        Cow::Owned(january_zero_1900(&format))
    } else {
        format
    };
    let date_obj = excel_to_date_time_object(&whole_seconds_value, None);
    let mut formatted = date_obj.format(&format).to_string();
    if fraction_digits > 0 {
        formatted = formatted.replace(
            FRACTION_MARKER,
            &format!("{:0width$}", units % scale, width = fraction_digits),
        );
    }
    Cow::Owned(fill_am_pm(&formatted, date_obj.hour() >= 12))
}

/// Write the date fields of serial 0, "January 0, 1900", into a chrono
/// format as literals.
fn january_zero_1900(format: &str) -> String {
    let mut out = String::with_capacity(format.len());
    let mut chars = format.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch != '%' {
            out.push(ch);
            continue;
        }
        let mut spec = String::from("%");
        if chars.peek() == Some(&'-') {
            spec.push(chars.next().unwrap());
        }
        if let Some(letter) = chars.next() {
            spec.push(letter);
        }
        out.push_str(match spec.as_str() {
            "%Y" => "1900",
            "%y" => "00",
            "%m" => "01",
            "%-m" => "1",
            "%B" => "January",
            "%b" => "Jan",
            "%d" => "00",
            "%-d" => "0",
            "%A" => "Saturday",
            "%a" => "Sat",
            other => other,
        });
    }
    out
}

/// Marks where the fraction of a second goes.
const FRACTION_MARKER: char = '\u{E010}';

/// Mark a minute `mm` and a minute `m` (see [`mark_minutes`]).
const MINUTES_PADDED_MARKER: char = '\u{E020}';
const MINUTES_MARKER: char = '\u{E021}';

/// Replace each `m` or `mm` of a lower-cased format that Excel reads as
/// minutes with [`MINUTES_MARKER`] or [`MINUTES_PADDED_MARKER`]: one whose
/// nearest date code before it is an hour (`h`), or after it a second
/// (`s`). Quoted text, `\`-escaped characters and `[...]` sections are
/// literals in between, not codes, so `h"时"mm"分"ss"秒"` prints minutes.
/// `mmm` and longer are always months.
fn mark_minutes(format: &str) -> String {
    let chars: Vec<char> = format.chars().collect();
    // (start, length, letter) of each run of one date-code letter.
    let mut runs: Vec<(usize, usize, char)> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '"' => {
                i += 1;
                while i < chars.len() && chars[i] != '"' {
                    i += 1;
                }
                i += 1;
            }
            '\\' => i += 2,
            '[' => {
                while i < chars.len() && chars[i] != ']' {
                    i += 1;
                }
                i += 1;
            }
            letter @ ('y' | 'm' | 'd' | 'h' | 's') => {
                let start = i;
                while i < chars.len() && chars[i] == letter {
                    i += 1;
                }
                runs.push((start, i - start, letter));
            }
            _ => i += 1,
        }
    }
    let mut out = chars.clone();
    let mut marked: Vec<(usize, usize, char)> = Vec::new();
    for (index, &(start, len, letter)) in runs.iter().enumerate() {
        if letter != 'm' || len > 2 {
            continue;
        }
        let after_hour = index > 0 && runs[index - 1].2 == 'h';
        let before_second = runs.get(index + 1).is_some_and(|run| run.2 == 's');
        if after_hour || before_second {
            let marker = if len == 2 {
                MINUTES_PADDED_MARKER
            } else {
                MINUTES_MARKER
            };
            marked.push((start, len, marker));
        }
    }
    for (start, len, marker) in marked.into_iter().rev() {
        out.splice(start..start + len, [marker]);
    }
    out.into_iter().collect()
}

lazy_static! {
    /// `s.0` to `s.000` in a lower-cased format.
    static ref FRACTIONAL_SECONDS_REGEX: Regex = Regex::new(r"s\.0{1,3}").unwrap();
}

/// How many decimals of a second the (lower-cased) format shows, outside
/// quotes: `ss.00` shows 2. Excel allows up to 3.
fn fractional_second_digits(format: &str) -> usize {
    format
        .split('"')
        .step_by(2)
        .flat_map(|block| {
            FRACTIONAL_SECONDS_REGEX
                .find_iter(block)
                .filter_map(|m| m.ok())
                .map(|m| m.as_str().len() - 2)
                .collect::<Vec<_>>()
        })
        .max()
        .unwrap_or(0)
}

/// Replace the elapsed-time tokens `[h]`, `[m]` and `[s]` (and their
/// doubled, zero-padded forms) with the whole hours, minutes or seconds in
/// `value` days. The minutes and seconds after them still come from the
/// time of day, which is the remainder Excel shows.
fn replace_elapsed_time(block: &str, value: &f64) -> String {
    if !block.contains('[') {
        return block.to_string();
    }
    let total_seconds = (value * 86_400.0).round();
    let mut out = block.to_string();
    for (token, unit) in [
        ("[hh]", 3_600.0),
        ("[h]", 3_600.0),
        ("[mm]", 60.0),
        ("[m]", 60.0),
        ("[ss]", 1.0),
        ("[s]", 1.0),
    ] {
        if out.contains(token) {
            let whole = (total_seconds / unit).floor();
            let width = token.len() - 2;
            out = out.replace(token, &format!("{:0width$}", whole as i64));
        }
    }
    out
}

/// `AM/PM`, `am/pm`, `A/P` and `a/p`, in that order.
const AM_PM_MARKERS: [char; 4] = ['\u{E000}', '\u{E001}', '\u{E002}', '\u{E003}'];

/// Replace each AM/PM marker outside quotes with a private-use character
/// that keeps the case it was written in.
fn mark_am_pm(format: &str) -> String {
    let mut out = String::with_capacity(format.len());
    let mut in_quotes = false;
    let mut rest = format;
    while let Some(ch) = rest.chars().next() {
        if ch == '"' {
            in_quotes = !in_quotes;
        } else if !in_quotes {
            let marker = if rest.starts_with("AM/PM") {
                Some((AM_PM_MARKERS[0], 5))
            } else if rest
                .get(..5)
                .is_some_and(|head| head.eq_ignore_ascii_case("am/pm"))
            {
                Some((AM_PM_MARKERS[1], 5))
            } else if rest.starts_with("A/P") {
                Some((AM_PM_MARKERS[2], 3))
            } else if rest.starts_with("a/p") {
                Some((AM_PM_MARKERS[3], 3))
            } else {
                None
            };
            if let Some((marker, len)) = marker {
                out.push(marker);
                rest = &rest[len..];
                continue;
            }
        }
        out.push(ch);
        rest = &rest[ch.len_utf8()..];
    }
    out
}

fn fill_am_pm(formatted: &str, pm: bool) -> String {
    let texts = if pm {
        ["PM", "pm", "P", "p"]
    } else {
        ["AM", "am", "A", "a"]
    };
    let mut out = formatted.to_string();
    for (marker, text) in AM_PM_MARKERS.iter().zip(texts) {
        out = out.replace(*marker, text);
    }
    out
}
