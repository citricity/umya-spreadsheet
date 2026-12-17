//! The workbook, shared-string and style parts may bind SpreadsheetML to a
//! prefix, as worksheets may (`worksheet_namespaces.rs`), and a Strict OOXML
//! package binds it to the Strict URI. Excel for Mac and Windows read all of
//! these forms alike (developer0hye/office2pdf#2518).

use std::io::{Cursor, Read, Write};

use quick_xml::{events::BytesEnd, events::Event, Reader, Writer};
use umya_spreadsheet::{reader, writer};
use zip::{write::SimpleFileOptions, ZipArchive, ZipWriter};

const SHEET_MAIN_NS: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const WORKBOOK_PART: &str = "xl/workbook.xml";
const SHARED_STRINGS_PART: &str = "xl/sharedStrings.xml";
const STYLES_PART: &str = "xl/styles.xml";

/// A two-sheet workbook whose text is all in the shared string table, with a
/// sheet-scoped defined name, saved by this crate's writer.
fn source_workbook() -> Vec<u8> {
    let mut book = umya_spreadsheet::new_file();
    book.get_sheet_mut(&0).unwrap().set_name("Summary");
    let summary = book.get_sheet_mut(&0).unwrap();
    summary.get_cell_mut("A1").set_value("Quarterly report");
    summary.get_cell_mut("B2").set_value_number(240);
    let style = summary.get_style_mut("B2");
    style.get_font_mut().set_bold(true);
    style.get_number_format_mut().set_format_code("#,##0.00");
    book.new_sheet("Data").unwrap();
    let data = book.get_sheet_by_name_mut("Data").unwrap();
    data.get_cell_mut("A1").set_value("Region");
    data.get_cell_mut("A2").set_value("North & South");
    data.add_defined_name("Regions", "Data!$A$1:$A$2").unwrap();
    let mut bytes = Vec::new();
    writer::xlsx::write_writer(&book, &mut bytes).unwrap();
    bytes
}

/// `source_workbook` with the named parts' SpreadsheetML elements prefixed.
fn workbook_with_prefixed_parts(parts: &[&str], prefix: &str) -> Vec<u8> {
    let mut input = ZipArchive::new(Cursor::new(source_workbook())).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    let mut prefixed = Vec::new();
    for index in 0..input.len() {
        let mut part = input.by_index(index).unwrap();
        let name = part.name().unwrap().to_string();
        let mut bytes = Vec::new();
        part.read_to_end(&mut bytes).unwrap();
        if parts.contains(&&*name) {
            bytes = rewrite(&bytes, prefix);
            prefixed.push(name.clone());
        }
        output
            .start_file(name.clone(), SimpleFileOptions::default())
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    assert_eq!(prefixed.len(), parts.len(), "every named part must exist");
    output.finish().unwrap().into_inner()
}

/// Rewrites every unprefixed element of `xml` into `prefix:`, binding the
/// prefix to SpreadsheetML on the root. Elements already in another namespace
/// keep their own prefix; attributes and text are unchanged.
fn rewrite(xml: &[u8], prefix: &str) -> Vec<u8> {
    let mut reader = Reader::from_reader(xml);
    let mut serialized = Writer::new(Vec::new());
    let mut root = true;
    loop {
        let event = match reader.read_event().unwrap() {
            Event::Eof => break,
            Event::Start(element) if element.name().prefix().is_none() => {
                Event::Start(rename(element.into_owned(), prefix, &mut root))
            }
            Event::Empty(element) if element.name().prefix().is_none() => {
                Event::Empty(rename(element.into_owned(), prefix, &mut root))
            }
            Event::End(element) if element.name().prefix().is_none() => {
                Event::End(BytesEnd::new(format!(
                    "{prefix}:{}",
                    std::str::from_utf8(element.name().as_ref()).unwrap()
                )))
            }
            other => other.into_owned(),
        };
        serialized.write_event(event).unwrap();
    }
    let bytes = serialized.into_inner();
    let text = std::str::from_utf8(&bytes).unwrap();
    assert!(
        text.contains(&format!("<{prefix}:")),
        "the rewritten part must use the prefix"
    );
    bytes
}

fn rename(
    mut element: quick_xml::events::BytesStart<'static>,
    prefix: &str,
    root: &mut bool,
) -> quick_xml::events::BytesStart<'static> {
    let local = String::from_utf8(element.name().as_ref().to_vec()).unwrap();
    element.set_name(format!("{prefix}:{local}").as_bytes());
    if *root {
        element.push_attribute((format!("xmlns:{prefix}").as_str(), SHEET_MAIN_NS));
        *root = false;
    }
    element
}

fn assert_contents(book: &umya_spreadsheet::Spreadsheet) {
    let names: Vec<&str> = book
        .get_sheet_collection()
        .iter()
        .map(|s| s.get_name())
        .collect();
    assert_eq!(names, vec!["Summary", "Data"], "every sheet must be found");
    let summary = book.get_sheet_by_name("Summary").unwrap();
    assert_eq!(
        summary.get_cell("A1").unwrap().get_value(),
        "Quarterly report"
    );
    assert_eq!(
        summary.get_cell("B2").unwrap().get_value_number(),
        Some(240.0)
    );
    let style = summary.get_style("B2");
    assert_eq!(
        style.get_font().map(|font| *font.get_bold()),
        Some(true),
        "the stylesheet's font must survive"
    );
    assert_eq!(
        style
            .get_number_format()
            .map(|format| format.get_format_code()),
        Some("#,##0.00"),
        "the stylesheet's number format must survive"
    );
    let data = book.get_sheet_by_name("Data").unwrap();
    assert_eq!(data.get_cell("A1").unwrap().get_value(), "Region");
    assert_eq!(data.get_cell("A2").unwrap().get_value(), "North & South");
    let defined: Vec<&str> = data
        .get_defined_names()
        .iter()
        .map(|n| n.get_name())
        .collect();
    assert_eq!(
        defined,
        vec!["Regions"],
        "the sheet-scoped name must survive"
    );
}

fn assert_reads(parts: &[&str], prefix: &str) {
    let bytes = workbook_with_prefixed_parts(parts, prefix);
    for with_sheet_read in [false, true] {
        let mut book =
            reader::xlsx::read_reader(Cursor::new(bytes.clone()), with_sheet_read).unwrap();
        book.read_sheet_collection();
        assert_contents(&book);
        let mut rewritten = Vec::new();
        writer::xlsx::write_writer(&book, &mut rewritten).unwrap();
        assert_contents(&reader::xlsx::read_reader(Cursor::new(rewritten), true).unwrap());
    }
}

#[test]
fn default_namespace_parts_preserve_contents() {
    assert_reads(&[], "x");
}

#[test]
fn prefixed_workbook_part_preserves_sheets_and_names() {
    assert_reads(&[WORKBOOK_PART], "x");
}

#[test]
fn prefixed_shared_strings_part_preserves_text() {
    assert_reads(&[SHARED_STRINGS_PART], "x");
}

#[test]
fn long_prefix_on_all_parts_preserves_contents() {
    assert_reads(
        &[WORKBOOK_PART, SHARED_STRINGS_PART, STYLES_PART],
        "spreadsheet",
    );
}

#[test]
fn prefixed_styles_part_preserves_formatting() {
    assert_reads(&[STYLES_PART], "x");
}

/// `source_workbook` saved as Strict OOXML: every part binds SpreadsheetML and
/// the officeDocument relationships to their Strict URIs, as Excel's "Strict
/// Open XML Spreadsheet" format does. Excel reads it like the transitional
/// form, whether or not the elements are prefixed.
fn strict_workbook(prefix: Option<&str>) -> Vec<u8> {
    const RELATIONSHIPS_NS: &str =
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let mut input = ZipArchive::new(Cursor::new(source_workbook())).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut part = input.by_index(index).unwrap();
        let name = part.name().unwrap().to_string();
        let mut bytes = Vec::new();
        part.read_to_end(&mut bytes).unwrap();
        let spreadsheet_part = [WORKBOOK_PART, SHARED_STRINGS_PART, STYLES_PART]
            .contains(&name.as_str())
            || name.starts_with("xl/worksheets/sheet");
        if let (Some(prefix), true) = (prefix, spreadsheet_part) {
            bytes = rewrite(&bytes, prefix);
        }
        if name.ends_with(".xml") || name.ends_with(".rels") {
            bytes = String::from_utf8(bytes)
                .unwrap()
                .replace(
                    SHEET_MAIN_NS,
                    "http://purl.oclc.org/ooxml/spreadsheetml/main",
                )
                .replace(
                    RELATIONSHIPS_NS,
                    "http://purl.oclc.org/ooxml/officeDocument/relationships",
                )
                .into_bytes();
        }
        output
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

#[test]
fn strict_workbook_preserves_contents() {
    for prefix in [None, Some("x")] {
        let bytes = strict_workbook(prefix);
        for with_sheet_read in [false, true] {
            let mut book =
                reader::xlsx::read_reader(Cursor::new(bytes.clone()), with_sheet_read).unwrap();
            book.read_sheet_collection();
            assert_contents(&book);
        }
    }
}
