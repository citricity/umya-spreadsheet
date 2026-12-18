//! A cell style's `shrinkToFit` alignment flag is read and written back.

mod common;

use std::io::Cursor;

use umya_spreadsheet::{reader, writer};

const STYLES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><fonts count="1"><font><sz val="11"/><name val="Calibri"/></font></fonts><fills count="2"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill></fills><borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders><cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs><cellXfs count="2"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0" applyAlignment="1"><alignment shrinkToFit="1"/></xf></cellXfs></styleSheet>"#;

const SHEET: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1" s="1" t="inlineStr"><is><t>shrunk</t></is></c><c r="B1" t="inlineStr"><is><t>plain</t></is></c></row></sheetData></worksheet>"#;

fn shrinks(sheet: &umya_spreadsheet::Worksheet, cell: &str) -> bool {
    sheet
        .get_cell(cell)
        .and_then(|cell| cell.get_style().get_alignment())
        .is_some_and(|alignment| *alignment.get_shrink_to_fit())
}

#[test]
fn shrink_to_fit_is_read_and_written_back() {
    let bytes = common::workbook_with_parts(&[
        ("xl/worksheets/sheet1.xml", SHEET),
        ("xl/styles.xml", STYLES),
    ]);
    let book = reader::xlsx::read_reader(Cursor::new(bytes), true).unwrap();
    let sheet = book.get_sheet(&0).unwrap();
    assert!(shrinks(sheet, "A1"));
    assert!(!shrinks(sheet, "B1"));

    let mut written = Vec::new();
    writer::xlsx::write_writer(&book, &mut written).unwrap();
    let book = reader::xlsx::read_reader(Cursor::new(written), true).unwrap();
    let sheet = book.get_sheet(&0).unwrap();
    assert!(shrinks(sheet, "A1"));
    assert!(!shrinks(sheet, "B1"));
}
