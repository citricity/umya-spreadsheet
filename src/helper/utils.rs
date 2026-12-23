#[macro_export]
macro_rules! from_err {
    ($from:ty, $to:tt, $var:tt) => {
        impl From<$from> for $to {
            #[inline]
            fn from(e: $from) -> $to {
                $to::$var(e)
            }
        }
    };
}

/// Decodes a text span and resolves its entity and character references.
///
/// quick-xml reports references as separate `GeneralRef` events, so a text
/// event alone would read `R&amp;D` as `R` and `D`. Readers take the raw
/// element content with `Reader::read_text_into` and unescape it here.
/// CDATA content stays literal; malformed spans keep their raw text.
pub(crate) fn unescape_xml_text(e: &quick_xml::events::BytesText<'_>) -> String {
    let decoded = match e.decode() {
        Ok(decoded) => decoded,
        Err(_) => String::from_utf8_lossy(e),
    };
    let mut remaining = decoded.as_ref();
    let mut output = String::with_capacity(remaining.len());
    while let Some(start) = remaining.find("<![CDATA[") {
        let prefix = &remaining[..start];
        output.push_str(&quick_xml::escape::unescape(prefix).unwrap_or(prefix.into()));
        let content = &remaining[start + 9..];
        let Some(end) = content.find("]]>") else {
            return decoded.into_owned();
        };
        output.push_str(&content[..end]);
        remaining = &content[end + 3..];
    }
    output.push_str(&quick_xml::escape::unescape(remaining).unwrap_or(remaining.into()));
    output
}

/// Decode a spreadsheet string's `_xHHHH_` escapes (`ST_Xstring`, ECMA-376
/// Part 1, 22.9.2.19), the form it uses for a character XML cannot carry:
/// `_x000D_` is a carriage return. `_x005F_` is a literal underscore, so the
/// result isn't scanned again. Anything else passes through.
pub(crate) fn decode_xstring(text: String) -> String {
    if !text.contains("_x") {
        return text;
    }
    let mut output = String::with_capacity(text.len());
    let mut remaining = text.as_str();
    while let Some(start) = remaining.find("_x") {
        output.push_str(&remaining[..start]);
        remaining = &remaining[start..];
        let decoded = remaining
            .get(2..6)
            .filter(|hex| hex.bytes().all(|byte| byte.is_ascii_hexdigit()))
            .filter(|_| remaining.as_bytes().get(6) == Some(&b'_'))
            .and_then(|hex| u32::from_str_radix(hex, 16).ok())
            .and_then(char::from_u32);
        match decoded {
            Some(character) => {
                output.push(character);
                remaining = &remaining[7..];
            }
            None => {
                output.push('_');
                remaining = &remaining[1..];
            }
        }
    }
    output.push_str(remaining);
    output
}

#[cfg(test)]
mod tests {
    #[test]
    fn xstring_escapes_decode_once_and_other_text_passes_through() {
        for (text, expected) in [
            ("a_x000D_b", "a\rb"),
            ("a_x0041__x0042_", "aAB"),
            ("a_x005F_x000D_", "a_x000D_"),
            ("a_x00_ _xZZZZ_ _x", "a_x00_ _xZZZZ_ _x"),
            ("_x12é4_", "_x12é4_"),
        ] {
            assert_eq!(super::decode_xstring(text.to_string()), expected);
        }
    }

    #[test]
    fn malformed_text_keeps_the_existing_tolerant_behavior() {
        for text in ["R&broken", "<![CDATA[unfinished", "before &unknown; after"] {
            let raw = quick_xml::events::BytesText::from_escaped(text);
            assert_eq!(super::unescape_xml_text(&raw), text);
        }
    }
}
