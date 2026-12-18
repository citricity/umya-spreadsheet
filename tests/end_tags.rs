//! Parts whose writer closes every element with an end tag
//! (`<numFmt ...></numFmt>`, `<col ...></col>`) read like the empty elements
//! they are.

mod common;

use std::io::Cursor;

use std::io::{Read, Write};

use umya_spreadsheet::{reader, writer};
use zip::{write::SimpleFileOptions, ZipArchive, ZipWriter};

/// A one-sheet workbook with a shared-string part, whose named parts are
/// swapped for the XML given with them.
fn workbook_with_shared_strings(parts: &[(&str, &str)]) -> Vec<u8> {
    let mut book = umya_spreadsheet::new_file();
    book.get_sheet_mut(&0)
        .unwrap()
        .get_cell_mut("A1")
        .set_value("x");
    let mut original = Vec::new();
    writer::xlsx::write_writer(&book, &mut original).unwrap();
    let mut input = ZipArchive::new(Cursor::new(original)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut part = input.by_index(index).unwrap();
        let mut bytes = Vec::new();
        part.read_to_end(&mut bytes).unwrap();
        let name = part.name().unwrap().to_string();
        if let Some((_, xml)) = parts.iter().find(|(part, _)| *part == name) {
            bytes = xml.as_bytes().to_vec();
        }
        output
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

const STYLES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><numFmts count="1"><numFmt numFmtId="82" formatCode="dd-mmm-yyyy"></numFmt></numFmts><fonts count="2"><font><sz val="11"></sz><name val="Calibri"></name></font><font><b></b><sz val="20"></sz><name val="Calibri"></name></font></fonts><fills count="2"><fill><patternFill patternType="none"></patternFill></fill><fill><patternFill patternType="gray125"></patternFill></fill></fills><borders count="1"><border><left></left><right></right><top></top><bottom></bottom><diagonal></diagonal></border></borders><cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"></xf></cellStyleXfs><cellXfs count="3"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"></xf><xf numFmtId="82" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"></xf><xf numFmtId="0" fontId="1" fillId="0" borderId="0" xfId="0" applyFont="1" applyAlignment="1"><alignment horizontal="right"></alignment></xf></cellXfs></styleSheet>"#;

const SHEET: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><cols><col min="1" max="1" width="30" customWidth="1"></col></cols><sheetData><row r="1"><c r="A1" s="1"><v>45435</v></c><c r="B1" s="2" t="inlineStr"><is><t>x</t></is></c><c r="C1" s="2"></c></row></sheetData><mergeCells count="1"><mergeCell ref="B1:C1"></mergeCell></mergeCells><pageSetup orientation="landscape"></pageSetup></worksheet>"#;

const SHARED_STRINGS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<sst xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" count="3" uniqueCount="3"><si><t>first</t></si><si></si><si><t>third</t></si></sst>"#;

#[test]
fn elements_closed_by_an_end_tag_are_read() {
    let bytes = common::workbook_with_parts(&[
        ("xl/worksheets/sheet1.xml", SHEET),
        ("xl/styles.xml", STYLES),
    ]);
    let book = reader::xlsx::read_reader(Cursor::new(bytes), true).unwrap();
    let sheet = book.get_sheet(&0).unwrap();
    assert_eq!(
        sheet.get_cell("A1").unwrap().get_formatted_value(),
        "23-May-2024"
    );
    let title = sheet.get_cell("B1").unwrap().get_style();
    assert_eq!(*title.get_font().unwrap().get_size(), 20.0);
    assert!(*title.get_font().unwrap().get_bold());
    assert_eq!(
        title.get_alignment().unwrap().get_horizontal(),
        &umya_spreadsheet::HorizontalAlignmentValues::Right
    );
    assert_eq!(*sheet.get_column_dimension("A").unwrap().get_width(), 30.0);
    assert_eq!(sheet.get_merge_cells().len(), 1);
    assert!(matches!(
        sheet.get_page_setup().get_orientation(),
        umya_spreadsheet::OrientationValues::Landscape
    ));
}

/// An empty shared string, `<si></si>` or `<si/>`, still takes its index, so
/// the strings after it are not shifted onto the wrong cells.
#[test]
fn an_empty_shared_string_keeps_its_index() {
    let sheet = common::sheet_xml(
        r#"<row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" t="s"><v>1</v></c><c r="C1" t="s"><v>2</v></c></row>"#,
    );
    for strings in [
        SHARED_STRINGS.to_string(),
        SHARED_STRINGS.replace("<si></si>", "<si/>"),
    ] {
        let bytes = workbook_with_shared_strings(&[
            ("xl/worksheets/sheet1.xml", &sheet),
            ("xl/sharedStrings.xml", &strings),
        ]);
        let book = reader::xlsx::read_reader(Cursor::new(bytes), true).unwrap();
        let sheet = book.get_sheet(&0).unwrap();
        assert_eq!(sheet.get_value("A1"), "first");
        assert_eq!(sheet.get_value("B1"), "");
        assert_eq!(sheet.get_value("C1"), "third");
    }
}
