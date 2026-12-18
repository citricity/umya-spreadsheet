//! Number formats as the reader resolves them from styles.xml.

mod common;

use std::io::Cursor;

use umya_spreadsheet::reader;

const STYLES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><fonts count="1"><font><sz val="11"/><name val="Calibri"/></font></fonts><fills count="2"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill></fills><borders count="1"><border/></borders><cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs><cellXfs count="3"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/><xf numFmtId="1" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="0"/><xf numFmtId="1" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/></cellXfs></styleSheet>"#;

/// Windows Excel applies a cell xf's numFmtId even when the xf says
/// applyNumberFormat="0": a native export prints 1.1 under such an xf with
/// format 1 ("0") as "1".
#[test]
fn a_cell_xf_number_format_applies_whatever_apply_number_format_says() {
    let sheet = common::sheet_xml(
        r#"<row r="1"><c r="A1" s="1"><v>1.1</v></c><c r="B1" s="2"><v>2.6</v></c></row>"#,
    );
    let bytes = common::workbook_with_parts(&[
        ("xl/worksheets/sheet1.xml", &sheet),
        ("xl/styles.xml", STYLES),
    ]);
    let book = reader::xlsx::read_reader(Cursor::new(bytes), true).unwrap();
    let sheet = book.get_sheet(&0).unwrap();
    assert_eq!(sheet.get_cell("A1").unwrap().get_formatted_value(), "1");
    assert_eq!(sheet.get_cell("B1").unwrap().get_formatted_value(), "3");
}
