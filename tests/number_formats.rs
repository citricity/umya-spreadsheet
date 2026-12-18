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

#[test]
fn the_1904_date_system_is_read_and_written() {
    let workbook = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><workbookPr date1904="1"/><sheets><sheet name="Sheet1" sheetId="1" r:id="rId1"/></sheets></workbook>"#;
    let sheet = common::sheet_xml(r#"<row r="1"><c r="A1"><v>1</v></c></row>"#);
    let bytes = common::workbook_with_parts(&[
        ("xl/worksheets/sheet1.xml", &sheet),
        ("xl/workbook.xml", workbook),
    ]);
    let book = reader::xlsx::read_reader(Cursor::new(bytes), true).unwrap();
    assert!(book.get_date1904());

    let mut written = Vec::new();
    umya_spreadsheet::writer::xlsx::write_writer(&book, &mut written).unwrap();
    let reread = reader::xlsx::read_reader(Cursor::new(written), true).unwrap();
    assert!(reread.get_date1904());
    assert!(!umya_spreadsheet::new_file().get_date1904());
}

#[test]
fn a_conditional_format_keeps_its_number_format() {
    let styles = STYLES.replace(
        "</cellXfs>",
        r#"</cellXfs><dxfs count="2"><dxf><numFmt numFmtId="166" formatCode="0.00E+00"/><fill><patternFill><bgColor rgb="FFFFFF00"/></patternFill></fill></dxf><dxf><numFmt numFmtId="10"/></dxf></dxfs>"#,
    );
    let sheet = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1"><v>-2000</v></c></row></sheetData><conditionalFormatting sqref="A1"><cfRule type="cellIs" dxfId="0" priority="1" operator="lessThan"><formula>0</formula></cfRule><cfRule type="cellIs" dxfId="1" priority="2" operator="greaterThan"><formula>0</formula></cfRule></conditionalFormatting></worksheet>"#;
    let bytes = common::workbook_with_parts(&[
        ("xl/worksheets/sheet1.xml", sheet),
        ("xl/styles.xml", &styles),
    ]);
    let book = reader::xlsx::read_reader(Cursor::new(bytes), true).unwrap();
    let codes = |book: &umya_spreadsheet::Spreadsheet| -> Vec<String> {
        book.get_sheet(&0)
            .unwrap()
            .get_conditional_formatting_collection()[0]
            .get_conditional_collection()
            .iter()
            .map(|rule| {
                rule.get_style()
                    .and_then(|style| style.get_number_format())
                    .map(|format| format.get_format_code().to_string())
                    .unwrap_or_default()
            })
            .collect()
    };
    assert_eq!(codes(&book), ["0.00E+00", "0.00%"]);

    let mut written = Vec::new();
    umya_spreadsheet::writer::xlsx::write_writer(&book, &mut written).unwrap();
    let reread = reader::xlsx::read_reader(Cursor::new(written), true).unwrap();
    assert_eq!(codes(&reread), ["0.00E+00", "0.00%"]);
}
