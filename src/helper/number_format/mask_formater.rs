//! A placeholder-by-placeholder number formatter for the format shapes the
//! regex-based formatter cannot express: scientific notation, fractions with
//! a digit limit, and integer masks with literals or zero padding between
//! the digits (`000-00-0000`, `00\ 00\ 00`). It also formats `General` the
//! way Excel does.

use super::number_formater::{group_thousands, round_decimal_string};

#[derive(Debug, Clone, PartialEq)]
enum Token {
    /// `0`, `#` or `?`.
    Digit(char),
    Point,
    Comma,
    Percent,
    /// `E+` (`true`) or `E-` (`false`).
    Exponent(bool),
    Slash,
    /// A fixed fraction denominator such as the `16` of `# ?/16`.
    Denominator(u64),
    Literal(String),
}

fn tokenize(format: &str) -> Option<Vec<Token>> {
    let mut tokens: Vec<Token> = Vec::new();
    let mut chars = format.chars().peekable();
    let mut seen_point = false;
    while let Some(ch) = chars.next() {
        match ch {
            '"' => {
                let mut literal = String::new();
                for quoted in chars.by_ref() {
                    if quoted == '"' {
                        break;
                    }
                    // Upstream turns some escapes into quoted `"\x"`.
                    if quoted != '\\' {
                        literal.push(quoted);
                    }
                }
                tokens.push(Token::Literal(literal));
            }
            '\\' | '*' => tokens.push(Token::Literal(chars.next()?.to_string())),
            '_' => {
                chars.next();
                tokens.push(Token::Literal(" ".to_string()));
            }
            '[' => {
                let mut control = String::new();
                for c in chars.by_ref() {
                    if c == ']' {
                        break;
                    }
                    control.push(c);
                }
                // `[$€-407]` prints its currency text; colours, conditions
                // and locale codes print nothing.
                if let Some(currency) = control.strip_prefix('$') {
                    let text = currency.split('-').next().unwrap_or("");
                    if !text.is_empty() {
                        tokens.push(Token::Literal(text.to_string()));
                    }
                }
            }
            '0' | '#' | '?' => tokens.push(Token::Digit(ch)),
            '.' if !seen_point
                && !tokens
                    .iter()
                    .any(|t| matches!(t, Token::Exponent(_) | Token::Slash)) =>
            {
                seen_point = true;
                tokens.push(Token::Point);
            }
            ',' => tokens.push(Token::Comma),
            '%' => tokens.push(Token::Percent),
            'E' | 'e' if matches!(chars.peek(), Some('+') | Some('-')) => {
                let plus = chars.next() == Some('+');
                tokens.push(Token::Exponent(plus));
            }
            '/' if matches!(tokens.last(), Some(Token::Digit(_))) => tokens.push(Token::Slash),
            '1'..='9' if matches!(tokens.last(), Some(Token::Slash)) => {
                let mut digits = ch.to_string();
                while let Some(next) = chars.peek().copied().filter(char::is_ascii_digit) {
                    digits.push(next);
                    chars.next();
                }
                tokens.push(Token::Denominator(digits.parse().ok()?));
            }
            '@' => return None,
            other => tokens.push(Token::Literal(other.to_string())),
        }
    }
    Some(tokens)
}

/// Whether `format` (one section, colours and conditions already removed)
/// needs this formatter rather than the regex-based one: scientific
/// notation, a fraction, or an integer part whose digits are padded with
/// zeros or interleaved with literals.
pub(crate) fn needs_mask_formatter(format: &str) -> bool {
    let Some(tokens) = tokenize(format) else {
        return false;
    };
    if tokens
        .iter()
        .any(|t| matches!(t, Token::Exponent(_) | Token::Slash))
    {
        return true;
    }
    let integer: &[Token] = match tokens.iter().position(|t| *t == Token::Point) {
        Some(point) => &tokens[..point],
        None => &tokens,
    };
    let Some(first) = integer.iter().position(|t| matches!(t, Token::Digit(_))) else {
        return false;
    };
    let last = integer
        .iter()
        .rposition(|t| matches!(t, Token::Digit(_)))
        .unwrap_or(first);
    let inner_literal = integer[first..=last]
        .iter()
        .any(|t| matches!(t, Token::Literal(_)));
    let zero_padding = integer.iter().filter(|t| **t == Token::Digit('0')).count() > 1;
    inner_literal || zero_padding
}

/// Formats `value` with one number-format section. A negative `value` gets a
/// leading minus sign (callers pass the absolute value when the format has a
/// negative section). Returns `None` for shapes it does not handle.
pub(crate) fn format_with_mask(value: f64, format: &str) -> Option<String> {
    let tokens = tokenize(format)?;
    let sign = if value < 0.0 { "-" } else { "" };
    let magnitude = value.abs();
    let body = if tokens.contains(&Token::Slash) {
        format_fraction(magnitude, &tokens)?
    } else if let Some(exp) = tokens.iter().position(|t| matches!(t, Token::Exponent(_))) {
        format_scientific(magnitude, &tokens, exp)?
    } else {
        format_fixed(magnitude, &tokens)?
    };
    Some(format!("{sign}{body}"))
}

/// Shift a plain decimal string's point `places` to the right (left when
/// negative), keeping the digits exact.
fn shift_decimal(value: &str, places: i32) -> String {
    let (int_part, frac_part) = value.split_once('.').unwrap_or((value, ""));
    let mut digits: String = format!("{int_part}{frac_part}");
    let mut point = int_part.len() as i32 + places;
    if point <= 0 {
        digits = format!("{}{digits}", "0".repeat((1 - point) as usize));
        point = 1;
    }
    if point as usize > digits.len() {
        digits.push_str(&"0".repeat(point as usize - digits.len()));
    }
    let (int_digits, frac_digits) = digits.split_at(point as usize);
    let int_digits = int_digits.trim_start_matches('0');
    let int_digits = if int_digits.is_empty() {
        "0"
    } else {
        int_digits
    };
    if frac_digits.is_empty() {
        int_digits.to_string()
    } else {
        format!("{int_digits}.{frac_digits}")
    }
}

/// The digit placeholders of a token slice.
fn placeholders(tokens: &[Token]) -> Vec<char> {
    tokens
        .iter()
        .filter_map(|t| match t {
            Token::Digit(c) => Some(*c),
            _ => None,
        })
        .collect()
}

/// Lay `digits` (an integer without leading zeros, `""` for zero) into the
/// integer placeholders of `tokens`, keeping the literals where they are.
fn fill_integer(tokens: &[Token], digits: &str, grouped: bool) -> String {
    let holders = placeholders(tokens);
    if grouped {
        let zeros = holders.iter().filter(|c| **c == '0').count();
        let padded = format!("{digits:0>zeros$}");
        let mut text = if padded.is_empty() {
            String::new()
        } else {
            group_thousands(&padded)
        };
        let blanks = holders.iter().filter(|c| **c == '?').count();
        let shown = padded.len();
        if blanks > 0 && shown < holders.len() {
            let pad = (holders.len() - shown).min(blanks);
            text = format!("{}{text}", " ".repeat(pad));
        }
        let first = tokens.iter().position(|t| matches!(t, Token::Digit(_)));
        let last = tokens.iter().rposition(|t| matches!(t, Token::Digit(_)));
        let mut out = String::new();
        for (index, token) in tokens.iter().enumerate() {
            if Some(index) == first {
                out.push_str(&text);
            }
            if let Token::Literal(lit) = token {
                if first.is_none_or(|f| index < f) || last.is_none_or(|l| index > l) {
                    out.push_str(lit);
                }
            }
        }
        return out;
    }

    // Right to left: each placeholder takes the next digit; the leftmost one
    // takes every digit left over.
    let digit_chars: Vec<char> = digits.chars().collect();
    let mut remaining = digit_chars.len();
    let mut filled: Vec<String> = vec![String::new(); holders.len()];
    for (slot, holder) in holders.iter().enumerate().rev() {
        if remaining > 0 {
            if slot == 0 {
                filled[slot] = digit_chars[..remaining].iter().collect();
                remaining = 0;
            } else {
                filled[slot] = digit_chars[remaining - 1].to_string();
                remaining -= 1;
            }
        } else {
            filled[slot] = match holder {
                '0' => "0".to_string(),
                '?' => " ".to_string(),
                _ => String::new(),
            };
        }
    }
    let mut out = String::new();
    let mut slot = 0;
    for token in tokens {
        match token {
            Token::Digit(_) => {
                out.push_str(&filled[slot]);
                slot += 1;
            }
            Token::Literal(lit) => out.push_str(lit),
            Token::Percent => out.push('%'),
            _ => {}
        }
    }
    out
}

/// Lay rounded fraction `digits` (exactly one per placeholder) into the
/// decimal placeholders: trailing zeros vanish under `#` and become spaces
/// under `?`.
fn fill_decimals(tokens: &[Token], digits: &str) -> String {
    let holders = placeholders(tokens);
    let mut chars: Vec<String> = digits.chars().map(|c| c.to_string()).collect();
    for index in (0..holders.len()).rev() {
        if chars[index] != "0" {
            break;
        }
        match holders[index] {
            '#' => chars[index] = String::new(),
            '?' => chars[index] = " ".to_string(),
            _ => break,
        }
    }
    let mut out = String::new();
    let mut slot = 0;
    for token in tokens {
        match token {
            Token::Digit(_) => {
                out.push_str(&chars[slot]);
                slot += 1;
            }
            Token::Literal(lit) => out.push_str(lit),
            Token::Percent => out.push('%'),
            _ => {}
        }
    }
    out
}

/// Splits the mantissa tokens into integer and decimal parts, removing the
/// thousands and scaling commas. Returns (integer tokens, decimal tokens,
/// thousands grouping, scaling commas, percent signs, has a point).
fn mantissa_parts(tokens: &[Token]) -> (Vec<Token>, Vec<Token>, bool, i32, i32, bool) {
    let percent = tokens.iter().filter(|t| **t == Token::Percent).count() as i32;
    let last_digit = tokens.iter().rposition(|t| matches!(t, Token::Digit(_)));
    let point = tokens.iter().position(|t| *t == Token::Point);
    let mut grouped = false;
    let mut scale = 0;
    let mut integer: Vec<Token> = Vec::new();
    let mut decimals: Vec<Token> = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        let in_decimals = point.is_some_and(|p| index > p);
        if *token == Token::Comma {
            let digit_before = tokens[..index].iter().any(|t| matches!(t, Token::Digit(_)));
            let digit_after = tokens[index + 1..]
                .iter()
                .take_while(|t| **t != Token::Point)
                .any(|t| matches!(t, Token::Digit(_)));
            if digit_before && digit_after && !in_decimals {
                grouped = true;
            } else if digit_before && last_digit.is_some_and(|l| index > l)
                || digit_before && !digit_after && !in_decimals
            {
                scale += 1;
            } else {
                let target = if in_decimals {
                    &mut decimals
                } else {
                    &mut integer
                };
                target.push(Token::Literal(",".to_string()));
            }
            continue;
        }
        if *token == Token::Point {
            continue;
        }
        if in_decimals {
            decimals.push(token.clone());
        } else {
            integer.push(token.clone());
        }
    }
    (integer, decimals, grouped, scale, percent, point.is_some())
}

fn format_fixed(magnitude: f64, tokens: &[Token]) -> Option<String> {
    let (integer, decimals, grouped, scale, percent, has_point) = mantissa_parts(tokens);
    let places = 2 * percent - 3 * scale;
    let shifted = shift_decimal(&magnitude.to_string(), places);
    Some(join_mantissa(
        &shifted, &integer, &decimals, grouped, has_point,
    ))
}

/// Rounds a plain decimal string to the decimal placeholders and lays it out.
fn join_mantissa(
    value: &str,
    integer: &[Token],
    decimals: &[Token],
    grouped: bool,
    has_point: bool,
) -> String {
    let decimal_count = placeholders(decimals).len();
    let rounded = round_decimal_string(value, decimal_count);
    let (int_digits, frac_digits) = rounded.split_once('.').unwrap_or((&rounded, ""));
    let int_digits = int_digits.trim_start_matches('0');
    let mut out = fill_integer(integer, int_digits, grouped);
    if has_point {
        out.push('.');
    }
    out.push_str(&fill_decimals(decimals, frac_digits));
    out
}

fn format_scientific(magnitude: f64, tokens: &[Token], exp_index: usize) -> Option<String> {
    let Token::Exponent(plus) = tokens[exp_index] else {
        return None;
    };
    let (integer, decimals, grouped, _, _, has_point) = mantissa_parts(&tokens[..exp_index]);
    let exponent_tokens = &tokens[exp_index + 1..];
    let int_holders = placeholders(&integer).len().max(1) as i32;
    let decimal_count = placeholders(&decimals).len();
    // `##0.0E+0`: the exponent is a multiple of the integer placeholders
    // (engineering notation). `00.0E+0`: the mantissa keeps that many
    // integer digits.
    let engineering = int_holders > 1 && placeholders(&integer).contains(&'#');

    let exponent_for = |leading: i32| -> i32 {
        if engineering {
            leading.div_euclid(int_holders) * int_holders
        } else {
            leading - (int_holders - 1)
        }
    };
    let decimal = magnitude.to_string();
    let mut exponent = 0;
    let mut mantissa = "0".to_string();
    if magnitude != 0.0 {
        let mut leading = leading_exponent(&decimal);
        exponent = exponent_for(leading);
        mantissa = round_decimal_string(&shift_decimal(&decimal, -exponent), decimal_count);
        // Rounding can carry into a new leading digit (9.995 -> 10.00).
        let int_len = mantissa.split('.').next().unwrap_or("").len() as i32;
        if int_len > leading - exponent + 1 {
            leading += 1;
            exponent = exponent_for(leading);
            mantissa = round_decimal_string(&shift_decimal(&decimal, -exponent), decimal_count);
        }
    }
    let mut out = join_mantissa(&mantissa, &integer, &decimals, grouped, has_point);
    let exp_holders = placeholders(exponent_tokens);
    let min_digits = exp_holders.iter().filter(|c| **c == '0').count().max(1);
    let exp_sign = if exponent < 0 {
        "-"
    } else if plus {
        "+"
    } else {
        ""
    };
    out.push('E');
    out.push_str(exp_sign);
    let digits = format!("{:0>min_digits$}", exponent.unsigned_abs());
    let mut wrote_digits = false;
    for token in exponent_tokens {
        match token {
            Token::Digit(_) if !wrote_digits => {
                out.push_str(&digits);
                wrote_digits = true;
            }
            Token::Literal(lit) => out.push_str(lit),
            Token::Percent => out.push('%'),
            _ => {}
        }
    }
    if !wrote_digits {
        out.push_str(&digits);
    }
    Some(out)
}

/// The power of ten of the leading significant digit of a plain decimal
/// string (`123.4` -> 2, `0.0012` -> -3).
fn leading_exponent(decimal: &str) -> i32 {
    let (int_part, frac_part) = decimal.split_once('.').unwrap_or((decimal, ""));
    let int_part = int_part.trim_start_matches('0');
    if !int_part.is_empty() {
        return int_part.len() as i32 - 1;
    }
    let zeros = frac_part.chars().take_while(|c| *c == '0').count();
    -(zeros as i32) - 1
}

/// The closest fraction to `value` (0..1) whose denominator is at most
/// `max_denominator`, by continued fractions.
fn best_fraction(value: f64, max_denominator: u64) -> (u64, u64) {
    let (mut p0, mut q0, mut p1, mut q1) = (0u64, 1u64, 1u64, 0u64);
    let mut x = value;
    loop {
        let a = x.floor();
        if a > u64::MAX as f64 / 2.0 {
            break;
        }
        let a = a as u64;
        let q2 = a.saturating_mul(q1).saturating_add(q0);
        if q2 > max_denominator {
            // Best semiconvergent within the limit.
            let k = (max_denominator - q0) / q1.max(1);
            let (ps, qs) = (p0 + k * p1, q0 + k * q1);
            let semi = (ps as f64 / qs as f64 - value).abs();
            let conv = (p1 as f64 / q1.max(1) as f64 - value).abs();
            return if q1 == 0 || semi < conv {
                (ps, qs)
            } else {
                (p1, q1)
            };
        }
        let p2 = a.saturating_mul(p1).saturating_add(p0);
        (p0, q0, p1, q1) = (p1, q1, p2, q2);
        let frac = x - a as f64;
        if frac.abs() < 1e-12 || (p1 as f64 / q1 as f64 - value).abs() < 1e-15 {
            break;
        }
        x = 1.0 / frac;
    }
    (p1, q1.max(1))
}

fn format_fraction(magnitude: f64, tokens: &[Token]) -> Option<String> {
    let slash = tokens.iter().position(|t| *t == Token::Slash)?;
    // The numerator is the run of placeholders just before the slash; any
    // placeholder before that run (past a literal) is the whole-number part.
    let mut numerator_start = slash;
    while numerator_start > 0 && matches!(tokens[numerator_start - 1], Token::Digit(_)) {
        numerator_start -= 1;
    }
    let whole_tokens = &tokens[..numerator_start];
    let has_whole = whole_tokens.iter().any(|t| matches!(t, Token::Digit(_)));
    let numerator_tokens = &tokens[numerator_start..slash];
    let after = &tokens[slash + 1..];
    let denominator_end = after
        .iter()
        .position(|t| !matches!(t, Token::Digit(_) | Token::Denominator(_)))
        .unwrap_or(after.len());
    let denominator_tokens = &after[..denominator_end];
    let trailing = &after[denominator_end..];

    let (whole, fraction) = if has_whole {
        (magnitude.trunc(), magnitude.fract())
    } else {
        (0.0, magnitude)
    };
    let (mut numerator, denominator) = match denominator_tokens.first() {
        Some(Token::Denominator(fixed)) => ((fraction * *fixed as f64).round() as u64, *fixed),
        _ => {
            let digits = placeholders(denominator_tokens).len().clamp(1, 9) as u32;
            let max = 10u64.pow(digits) - 1;
            let (n, d) = best_fraction(fraction.fract(), max);
            (n + fraction.trunc() as u64 * d, d)
        }
    };
    let mut whole = whole as u64;
    if has_whole && numerator == denominator {
        whole += 1;
        numerator = 0;
    }

    let mut out = String::new();
    let whole_digits = if whole == 0 {
        String::new()
    } else {
        whole.to_string()
    };
    if has_whole && numerator == 0 {
        // Excel blanks the fraction and shows the whole number (or 0).
        let shown = if whole == 0 {
            "0".to_string()
        } else {
            whole_digits
        };
        out.push_str(fill_integer(whole_tokens, &shown, false).trim());
        return Some(out);
    }
    if has_whole {
        out.push_str(&fill_integer(whole_tokens, &whole_digits, false));
    } else {
        out.push_str(&fill_integer(whole_tokens, "", false));
    }
    out.push_str(&fill_integer(
        numerator_tokens,
        &numerator.to_string(),
        false,
    ));
    out.push('/');
    let denominator_text = denominator.to_string();
    if matches!(denominator_tokens.first(), Some(Token::Denominator(_))) {
        out.push_str(&denominator_text);
    } else {
        let holders = placeholders(denominator_tokens);
        out.push_str(&denominator_text);
        for holder in holders.iter().skip(denominator_text.len()) {
            match holder {
                '0' => out.push('0'),
                '?' => out.push(' '),
                _ => {}
            }
        }
    }
    for token in trailing {
        if let Token::Literal(lit) = token {
            out.push_str(lit);
        }
    }
    Some(out)
}

/// Excel's `General` display of a number in at most `max_chars` characters
/// (the minus sign included), or `None` when it cannot fit.
///
/// A number whose integer part fits prints in fixed notation, rounded to the
/// decimals that fit; a larger one prints in scientific notation
/// (`1.23457E+11`). Below 1, fixed notation wins unless scientific shows more
/// significant digits (`0.0001` but `1.23457E-05`). Excel caps a cell's
/// `General` text at 11 characters plus the sign.
pub fn format_general(value: f64, max_chars: usize) -> Option<String> {
    if !value.is_finite() {
        return None;
    }
    if value == 0.0 {
        return Some("0".to_string());
    }
    let sign = if value < 0.0 { "-" } else { "" };
    let budget = max_chars.checked_sub(sign.len())?;
    if budget == 0 {
        return None;
    }
    let magnitude = value.abs();
    let decimal = magnitude.to_string();
    let leading = leading_exponent(&decimal);
    let fixed = general_fixed(&decimal, budget);
    let scientific = general_scientific(&decimal, leading, budget);
    let chosen = if magnitude >= 1.0 {
        fixed.or(scientific)
    } else {
        match (fixed, scientific) {
            (Some(f), Some(s)) => {
                if significant_digits(&s) > significant_digits(&f) {
                    Some(s)
                } else {
                    Some(f)
                }
            }
            (f, s) => f.or(s),
        }
    }?;
    Some(format!("{sign}{chosen}"))
}

/// Count the significant digits of a General string (mantissa only).
fn significant_digits(text: &str) -> usize {
    let mantissa = text.split('E').next().unwrap_or(text);
    mantissa
        .chars()
        .filter(char::is_ascii_digit)
        .skip_while(|c| *c == '0')
        .count()
}

fn trim_decimal_zeros(text: &str) -> String {
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        text.to_string()
    }
}

fn general_fixed(decimal: &str, budget: usize) -> Option<String> {
    let int_len = decimal.split('.').next().unwrap_or(decimal).len();
    if int_len > budget {
        return None;
    }
    let decimals = budget.saturating_sub(int_len + 1);
    let rounded = trim_decimal_zeros(&round_decimal_string(decimal, decimals));
    (rounded.len() <= budget).then_some(rounded)
}

fn general_scientific(decimal: &str, leading: i32, budget: usize) -> Option<String> {
    let mut exponent = leading;
    let exponent_text =
        |e: i32| format!("E{}{:02}", if e < 0 { '-' } else { '+' }, e.unsigned_abs());
    // Mantissa "d" or "d.ddd", at most 6 significant digits.
    let room = budget.checked_sub(exponent_text(exponent).len() + 1)?;
    let decimals = if room >= 2 { (room - 1).min(5) } else { 0 };
    let mut mantissa = round_decimal_string(&shift_decimal(decimal, -exponent), decimals);
    if mantissa.split('.').next().unwrap_or("").len() > 1 {
        exponent += 1;
        mantissa = round_decimal_string(&shift_decimal(decimal, -exponent), decimals);
    }
    let text = format!(
        "{}{}",
        trim_decimal_zeros(&mantissa),
        exponent_text(exponent)
    );
    (text.len() <= budget).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn general_matches_excel_in_a_wide_column() {
        let cases = [
            (1.0 / 3.0, "0.333333333"),
            (2.0 / 3.0, "0.666666667"),
            (123456789012.0, "1.23457E+11"),
            (12345678901.0, "12345678901"),
            (1e20, "1E+20"),
            (1.2345678e-05, "1.23457E-05"),
            (0.0001, "0.0001"),
            (1e-5, "0.00001"),
            (1e-7, "0.0000001"),
            (0.00012345678, "0.000123457"),
            (1e-10, "1E-10"),
            (12345678.123456789, "12345678.12"),
            (99999.99999999, "100000"),
            (0.30000000000000004, "0.3"),
            (-1.0 / 3.0, "-0.333333333"),
            (-123456789012.0, "-1.23457E+11"),
            (1234.5678, "1234.5678"),
            (1e15, "1E+15"),
            (123456789012345.0, "1.23457E+14"),
            (99999999999.9, "1E+11"),
            (100.0, "100"),
            (-1e-7, "-0.0000001"),
        ];
        for (value, expected) in cases {
            let cap = 11 + usize::from(value < 0.0);
            assert_eq!(
                format_general(value, cap).as_deref(),
                Some(expected),
                "{value}"
            );
        }
    }

    #[test]
    fn general_shortens_to_fit_a_narrow_column() {
        // Windows Excel, Calibri 11, default-width column (7 characters).
        assert_eq!(format_general(1.0 / 3.0, 7).as_deref(), Some("0.33333"));
        assert_eq!(
            format_general(123456789012.0, 7).as_deref(),
            Some("1.2E+11")
        );
        assert_eq!(format_general(12345678.0, 7).as_deref(), Some("1.2E+07"));
        assert_eq!(format_general(1.2345678e-05, 7).as_deref(), Some("1.2E-05"));
        assert_eq!(format_general(1e-6, 7).as_deref(), Some("1E-06"));
        assert_eq!(format_general(0.00012345678, 7).as_deref(), Some("0.00012"));
        assert_eq!(format_general(1234.5678, 7).as_deref(), Some("1234.57"));
        // Five characters.
        assert_eq!(format_general(123456789012.0, 5).as_deref(), Some("1E+11"));
        assert_eq!(format_general(0.0001, 5).as_deref(), Some("1E-04"));
        assert_eq!(format_general(1234.5678, 5).as_deref(), Some("1235"));
        assert_eq!(format_general(-123456789012.0, 5), None);
        // Three characters: small values round to zero, large ones fail.
        assert_eq!(format_general(1e-5, 3).as_deref(), Some("0"));
        assert_eq!(format_general(-1.0 / 3.0, 2).as_deref(), Some("-0"));
        assert_eq!(format_general(1e20, 3), None);
    }

    #[test]
    fn scientific_formats() {
        assert_eq!(
            format_with_mask(123456.789, "0.00E+00").unwrap(),
            "1.23E+05"
        );
        assert_eq!(format_with_mask(0.000123, "0.00E+00").unwrap(), "1.23E-04");
        assert_eq!(format_with_mask(-0.0456, "0.00E+00").unwrap(), "-4.56E-02");
        assert_eq!(format_with_mask(0.0, "0.00E+00").unwrap(), "0.00E+00");
        assert_eq!(format_with_mask(9.999, "0.00E+00").unwrap(), "1.00E+01");
        assert_eq!(format_with_mask(1e-100, "0.00E+00").unwrap(), "1.00E-100");
        assert_eq!(
            format_with_mask(123456.789, "##0.0E+0").unwrap(),
            "123.5E+3"
        );
        assert_eq!(format_with_mask(0.000123, "##0.0E+0").unwrap(), "123.0E-6");
        assert_eq!(format_with_mask(1234.0, "0E+0").unwrap(), "1E+3");
        assert_eq!(
            format_with_mask(0.000123456, "0.000E+00").unwrap(),
            "1.235E-04"
        );
        assert_eq!(format_with_mask(1234.0, "0.0E-00").unwrap(), "1.2E03");
    }

    #[test]
    fn integer_masks_keep_literals_and_zero_padding() {
        assert_eq!(
            format_with_mask(123456789.0, "000-00-0000").unwrap(),
            "123-45-6789"
        );
        assert_eq!(format_with_mask(1234.0, "00000").unwrap(), "01234");
        assert_eq!(
            format_with_mask(123456789.0, "00000-0000").unwrap(),
            "12345-6789"
        );
        assert_eq!(
            format_with_mask(612345678.0, "00 00 00 00 00").unwrap(),
            "06 12 34 56 78"
        );
        assert_eq!(
            format_with_mask(5551234567.0, "(###) ###-####").unwrap(),
            "(555) 123-4567"
        );
        assert_eq!(format_with_mask(5.0, "00").unwrap(), "05");
        assert_eq!(format_with_mask(5.0, "000.0").unwrap(), "005.0");
    }

    #[test]
    fn fractions_respect_the_denominator_digits() {
        assert_eq!(format_with_mask(3.25, "# ?/?").unwrap(), "3 1/4");
        assert_eq!(format_with_mask(3.3333333, "# ?/?").unwrap(), "3 1/3");
        assert_eq!(format_with_mask(3.14159, "# ?/?").unwrap(), "3 1/7");
        assert_eq!(format_with_mask(3.14159, "# ??/??").unwrap(), "3 14/99");
        assert_eq!(format_with_mask(3.14159, "# ???/???").unwrap(), "3  16/113");
        assert_eq!(format_with_mask(0.5, "# ?/8").unwrap(), " 4/8");
        assert_eq!(format_with_mask(3.0, "# ?/?").unwrap(), "3");
        assert_eq!(format_with_mask(0.0, "# ?/?").unwrap(), "0");
        assert_eq!(format_with_mask(1.25, "?/?").unwrap(), "5/4");
        assert_eq!(format_with_mask(-1.25, "# ?/?").unwrap(), "-1 1/4");
        assert_eq!(format_with_mask(0.999, "# ?/?").unwrap(), "1");
    }
}
