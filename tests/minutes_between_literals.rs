//! `m`/`mm` next to an hour or a second is minutes, even with a quoted
//! literal between them.

use umya_spreadsheet::helper::number_format::to_formatted_string;

/// 2010-03-21 13:05:09.
const SERIAL: &str = "40258.545243055556";

#[test]
fn minutes_after_an_hour_and_a_literal_print_minutes() {
    assert_eq!(
        to_formatted_string(SERIAL, r#"h"时"mm"分"ss"秒""#),
        "13时05分09秒"
    );
    assert_eq!(to_formatted_string(SERIAL, r#"h"h"m"m""#), "13h5m");
}

#[test]
fn minutes_before_a_second_print_minutes() {
    assert_eq!(to_formatted_string(SERIAL, r#"mm"'"ss"#), "05'09");
}

#[test]
fn a_month_away_from_hours_and_seconds_stays_a_month() {
    assert_eq!(
        to_formatted_string(SERIAL, r#"yyyy"年"m"月"d"日""#),
        "2010年3月21日"
    );
    assert_eq!(to_formatted_string(SERIAL, "mm/dd/yyyy"), "03/21/2010");
    assert_eq!(to_formatted_string(SERIAL, "hh:mm"), "13:05");
    assert_eq!(to_formatted_string(SERIAL, "mmm"), "Mar");
}
