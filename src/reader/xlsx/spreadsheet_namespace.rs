use std::io::{self, BufRead, Read};

use quick_xml::{
    events::{BytesEnd, BytesStart, Event},
    name::{Namespace, QName, ResolveResult},
    NsReader, Writer,
};

use crate::helper::const_str::{MC_NS, SHEET_MAIN_NS, SHEET_MAIN_STRICT_NS};

/// Namespaces a stylesheet's `mc:Choice Requires` may name that Excel
/// understands: SpreadsheetML itself and Microsoft's own extensions to it.
const UNDERSTOOD_NAMESPACES: &[&str] = &[
    SHEET_MAIN_NS,
    SHEET_MAIN_STRICT_NS,
    "http://schemas.microsoft.com/office/spreadsheetml/2009/9/main",
    "http://schemas.microsoft.com/office/spreadsheetml/2009/9/ac",
    "http://schemas.microsoft.com/office/spreadsheetml/2010/11/main",
    "http://schemas.microsoft.com/office/spreadsheetml/2014/revision",
    "http://schemas.microsoft.com/office/spreadsheetml/2015/02/main",
];

/// Supplies the legacy readers of `SpreadsheetML` parts (worksheets, the
/// workbook, the shared string table and the stylesheet) with their unqualified element names
/// after resolving the namespace (transitional or Strict), so a part that
/// binds it to a prefix reads like one using the default namespace. Buffering one event bounds the
/// adapter's additional memory while parsing the stored part. Foreign default
/// namespaces receive an internal prefix so the legacy parser cannot confuse
/// their local names with `SpreadsheetML` elements. This view is only used for
/// parsing; the stored source XML is unchanged.
///
/// An element written with an explicit end tag and nothing in between
/// (`<numFmt .../></numFmt>`, `<col ...></col>`, `<sz val="7"></sz>`) is passed
/// on as the equivalent empty element (`<numFmt .../>`): the legacy readers
/// handle most leaf elements only in that form, and some writers produce
/// every element with an end tag. Holding back one start tag to see whether
/// its end follows is the only extra buffering.
pub(super) struct SpreadsheetNamespaceReader<R> {
    reader: NsReader<R>,
    input: Vec<u8>,
    output: Vec<u8>,
    position: usize,
    finished: bool,
    held_start: Option<BytesStart<'static>>,
    /// Set when `mc:AlternateContent` is resolved here (see
    /// [`Self::resolving_alternate_content`]).
    alternate_content: Option<AlternateContent>,
}

/// Markup Compatibility state while resolving `mc:AlternateContent`.
#[derive(Default)]
struct AlternateContent {
    /// One entry per open `mc:AlternateContent`: whether a branch of it has
    /// been taken already.
    open: Vec<bool>,
    /// Depth inside a branch being skipped; 0 when none is.
    skip_depth: usize,
}

impl AlternateContent {
    /// Handle `event` as Markup Compatibility processing sees it: `true` when
    /// it is consumed here (a wrapper or part of a dropped branch) and must
    /// not reach the reader. `is_mc` says whether the event's element is in
    /// the Markup Compatibility namespace; `understood` whether a `Choice`
    /// requires only namespaces Excel understands.
    fn consume(
        &mut self,
        is_mc: bool,
        event: &Event<'_>,
        understood: impl Fn(&BytesStart<'_>) -> bool,
    ) -> bool {
        if self.skip_depth > 0 {
            match event {
                Event::Start(_) => self.skip_depth += 1,
                Event::End(_) => self.skip_depth -= 1,
                _ => {}
            }
            return true;
        }
        if !is_mc {
            return false;
        }
        match event {
            Event::Start(element) => match element.local_name().as_ref() {
                b"AlternateContent" => self.open.push(false),
                branch @ (b"Choice" | b"Fallback") => {
                    let taken = self.open.last().copied().unwrap_or(true);
                    if !taken && (branch == b"Fallback" || understood(element)) {
                        if let Some(last) = self.open.last_mut() {
                            *last = true;
                        }
                    } else {
                        self.skip_depth = 1;
                    }
                }
                _ => return false,
            },
            Event::End(element) => match element.local_name().as_ref() {
                b"AlternateContent" => {
                    self.open.pop();
                }
                b"Choice" | b"Fallback" => {}
                _ => return false,
            },
            Event::Empty(element) => match element.local_name().as_ref() {
                b"AlternateContent" | b"Choice" | b"Fallback" => {}
                _ => return false,
            },
            _ => return false,
        }
        true
    }
}

/// Whether every prefix in a `Choice`'s `Requires` is bound, where the
/// `Choice` stands, to a namespace Excel understands.
fn choice_is_understood(
    resolver: &quick_xml::name::NamespaceResolver,
    element: &BytesStart<'_>,
) -> bool {
    let Ok(Some(requires)) = element.try_get_attribute("Requires") else {
        return false;
    };
    let Ok(requires) = std::str::from_utf8(&requires.value) else {
        return false;
    };
    let mut prefixes = requires.split_ascii_whitespace().peekable();
    prefixes.peek().is_some()
        && prefixes.all(|prefix| {
            // `Prefix` has no public constructor: take it from a name.
            let name = format!("{prefix}:_");
            let resolved = resolver.resolve_prefix(QName(name.as_bytes()).prefix(), false);
            UNDERSTOOD_NAMESPACES
                .iter()
                .any(|uri| resolved == ResolveResult::Bound(Namespace(uri.as_bytes())))
        })
}

impl<R: BufRead> SpreadsheetNamespaceReader<R> {
    pub(super) fn new(source: R) -> Self {
        Self {
            reader: NsReader::from_reader(source),
            input: Vec::new(),
            output: Vec::new(),
            position: 0,
            finished: false,
            held_start: None,
            alternate_content: None,
        }
    }

    /// Like [`Self::new`], but also resolves Markup Compatibility
    /// `mc:AlternateContent` the way Excel does: the first `mc:Choice` whose
    /// `Requires` names only namespaces Excel understands is read, otherwise
    /// the `mc:Fallback`, and the other branches are dropped, with the
    /// wrappers themselves. Without this both branches reach the reader, so a
    /// stylesheet wrapping its `xf`s or `font`s that way (Hancom Office does)
    /// gets each one twice and every later index points at the wrong style.
    pub(super) fn resolving_alternate_content(source: R) -> Self {
        Self {
            alternate_content: Some(AlternateContent::default()),
            ..Self::new(source)
        }
    }

    fn next_event(&mut self) -> io::Result<()> {
        self.input.clear();
        self.output.clear();
        self.position = 0;
        let (namespace, event) = self
            .reader
            .read_resolved_event_into(&mut self.input)
            .map_err(io::Error::other)?;
        // Strict OOXML packages bind SpreadsheetML to its own URI; Excel reads
        // them like transitional ones.
        let is_spreadsheet = [SHEET_MAIN_NS, SHEET_MAIN_STRICT_NS]
            .iter()
            .any(|uri| namespace == ResolveResult::Bound(Namespace(uri.as_bytes())));
        let is_mc = namespace == ResolveResult::Bound(Namespace(MC_NS.as_bytes()));
        // Owned, so the namespace resolver can be asked about prefixes below.
        let foreign_namespace: Option<Vec<u8>> = match namespace {
            ResolveResult::Bound(Namespace(uri)) if !is_spreadsheet => Some(uri.to_vec()),
            _ => None,
        };
        if let Some(state) = self.alternate_content.as_mut() {
            let resolver = self.reader.resolver();
            if state.consume(is_mc, &event, |element| {
                choice_is_understood(resolver, element)
            }) {
                return Ok(());
            }
        }
        let event = match event {
            Event::Start(mut element) if is_spreadsheet && element.name().prefix().is_some() => {
                let name = element.local_name().as_ref().to_vec();
                element.set_name(&name);
                Event::Start(element)
            }
            Event::Empty(mut element) if is_spreadsheet && element.name().prefix().is_some() => {
                let name = element.local_name().as_ref().to_vec();
                element.set_name(&name);
                Event::Empty(element)
            }
            Event::End(element) if is_spreadsheet && element.name().prefix().is_some() => {
                let name = String::from_utf8(element.local_name().as_ref().to_vec())
                    .map_err(io::Error::other)?;
                Event::End(BytesEnd::new(name))
            }
            Event::Start(mut element)
                if foreign_namespace.is_some() && element.name().prefix().is_none() =>
            {
                let mut name = b"__umya_foreign:".to_vec();
                name.extend_from_slice(element.local_name().as_ref());
                element.set_name(&name);
                if let Some(uri) = &foreign_namespace {
                    element.push_attribute((b"xmlns:__umya_foreign".as_slice(), uri.as_slice()));
                }
                Event::Start(element)
            }
            Event::Empty(mut element)
                if foreign_namespace.is_some() && element.name().prefix().is_none() =>
            {
                let mut name = b"__umya_foreign:".to_vec();
                name.extend_from_slice(element.local_name().as_ref());
                element.set_name(&name);
                if let Some(uri) = &foreign_namespace {
                    element.push_attribute((b"xmlns:__umya_foreign".as_slice(), uri.as_slice()));
                }
                Event::Empty(element)
            }
            Event::End(element)
                if foreign_namespace.is_some() && element.name().prefix().is_none() =>
            {
                let local = std::str::from_utf8(element.local_name().as_ref())
                    .map_err(io::Error::other)?
                    .to_owned();
                Event::End(BytesEnd::new(format!("__umya_foreign:{local}")))
            }
            Event::Eof => {
                if let Some(held) = self.held_start.take() {
                    Writer::new(&mut self.output).write_event(Event::Start(held))?;
                }
                self.finished = true;
                return Ok(());
            }
            other => other,
        };
        let mut writer = Writer::new(&mut self.output);
        match event {
            Event::End(ref end)
                if self
                    .held_start
                    .as_ref()
                    .is_some_and(|start| start.name().as_ref() == end.name().as_ref()) =>
            {
                let start = self.held_start.take().expect("checked above");
                writer.write_event(Event::Empty(start))?;
            }
            Event::Start(start) => {
                if let Some(held) = self.held_start.take() {
                    writer.write_event(Event::Start(held))?;
                }
                self.held_start = Some(start.into_owned());
            }
            other => {
                if let Some(held) = self.held_start.take() {
                    writer.write_event(Event::Start(held))?;
                }
                writer.write_event(other)?;
            }
        }
        Ok(())
    }
}

impl<R: BufRead> BufRead for SpreadsheetNamespaceReader<R> {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        while self.position == self.output.len() && !self.finished {
            self.next_event()?;
        }
        Ok(&self.output[self.position..])
    }

    fn consume(&mut self, amount: usize) {
        self.position = (self.position + amount).min(self.output.len());
    }
}

impl<R: BufRead> Read for SpreadsheetNamespaceReader<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if buffer.is_empty() {
            return Ok(0);
        }
        let available = self.fill_buf()?;
        let count = available.len().min(buffer.len());
        buffer[..count].copy_from_slice(&available[..count]);
        self.consume(count);
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_prefix_rebinding_preserves_foreign_names_and_text() {
        let xml = format!(
            r#"<s:worksheet xmlns:s="{SHEET_MAIN_NS}"><s:sheetData><s:row r="1"><s:c r="A1"><s:v>7</s:v></s:c></s:row><s:row xmlns:s="urn:foreign" r="2"><s:c/></s:row><alias:row xmlns:alias="{SHEET_MAIN_NS}" r="3"/></s:sheetData><s:headerFooter><s:oddHeader>&amp;CResearch &amp; Development<![CDATA[<literal>]]></s:oddHeader></s:headerFooter></s:worksheet>"#
        );
        let mut reader = SpreadsheetNamespaceReader::new(xml.as_bytes());
        let mut normalized = String::new();
        reader.read_to_string(&mut normalized).unwrap();
        assert!(normalized.contains("<row r=\"1\"><c r=\"A1\"><v>7</v></c></row>"));
        assert!(normalized.contains("<s:row xmlns:s=\"urn:foreign\" r=\"2\"><s:c/></s:row>"));
        assert!(normalized.contains(&format!("<row xmlns:alias=\"{SHEET_MAIN_NS}\" r=\"3\"/>")));
        assert!(normalized.contains("&amp;CResearch &amp; Development<![CDATA[<literal>]]>"));
        assert!(normalized.ends_with("</oddHeader></headerFooter></worksheet>"));
    }

    #[test]
    fn foreign_default_namespace_does_not_become_a_spreadsheet_row() {
        let xml = format!(
            r#"<s:worksheet xmlns:s="{SHEET_MAIN_NS}"><s:sheetData><s:row r="1"/><row xmlns="urn:foreign" r="2"/><s:row r="3"/></s:sheetData></s:worksheet>"#
        );
        let mut reader =
            quick_xml::Reader::from_reader(SpreadsheetNamespaceReader::new(xml.as_bytes()));
        let mut buffer = Vec::new();
        let mut rows = Vec::new();
        loop {
            match reader.read_event_into(&mut buffer).unwrap() {
                Event::Empty(element) if element.name().as_ref() == b"row" => {
                    rows.push(
                        element
                            .try_get_attribute("r")
                            .unwrap()
                            .unwrap()
                            .value
                            .into_owned(),
                    );
                }
                Event::Eof => break,
                _ => {}
            }
            buffer.clear();
        }
        assert_eq!(rows, vec![b"1".to_vec(), b"3".to_vec()]);
    }

    #[test]
    fn element_with_an_end_tag_and_no_content_reads_as_empty() {
        let xml = format!(
            r#"<s:worksheet xmlns:s="{SHEET_MAIN_NS}"><cols><col min="1" max="1" width="20"></col></cols><sheetData><row r="1"><c r="A1" s="1"></c><c r="B1"><v>7</v></c><c r="C1" t="inlineStr"><is><t xml:space="preserve"> </t></is></c></row></sheetData></s:worksheet>"#
        );
        let mut reader = SpreadsheetNamespaceReader::new(xml.as_bytes());
        let mut normalized = String::new();
        reader.read_to_string(&mut normalized).unwrap();
        assert!(normalized.contains(r#"<cols><col min="1" max="1" width="20"/></cols>"#));
        assert!(normalized.contains(r#"<c r="A1" s="1"/><c r="B1"><v>7</v></c>"#));
        // Text, even white space, keeps the element as it is.
        assert!(normalized.contains(r#"<t xml:space="preserve"> </t>"#));
        assert!(normalized.ends_with("</sheetData></worksheet>"));
    }

    #[test]
    fn first_event_does_not_buffer_the_complete_worksheet() {
        let xml = format!(
            "<s:worksheet xmlns:s=\"{SHEET_MAIN_NS}\"><s:sheetData>{}</s:sheetData></s:worksheet>",
            "<s:row r=\"1\"><s:c r=\"A1\"><s:v>1</s:v></s:c></s:row>".repeat(20_000),
        );
        let mut reader = SpreadsheetNamespaceReader::new(io::Cursor::new(xml.as_bytes()));
        assert!(reader.fill_buf().unwrap().starts_with(b"<worksheet "));
        assert!(reader.reader.get_ref().position() < 256);
        assert!(reader.input.len() < 256);
        assert!(reader.output.len() < 256);
    }
}
