//! Reading a hyperlink must not invent a `<col>` entry for its column: the
//! column keeps the sheet's default width, as it has no entry of its own.

mod common;

use std::io::Cursor;

use umya_spreadsheet::reader;

#[test]
fn hyperlink_leaves_its_column_without_a_dimension() {
    let sheet = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetFormatPr baseColWidth="10" defaultRowHeight="15"/><cols><col min="1" max="1" width="20" customWidth="1"/></cols><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>a</t></is></c><c r="B1" t="inlineStr"><is><t>b</t></is></c></row></sheetData><hyperlinks><hyperlink ref="B1" location="Sheet1!A1"/><hyperlink ref="C3" location="Sheet1!A1"/></hyperlinks></worksheet>"#;
    let bytes = common::workbook_with_parts(&[("xl/worksheets/sheet1.xml", sheet)]);
    let book = reader::xlsx::read_reader(Cursor::new(bytes), true).unwrap();
    let sheet = book.get_sheet(&0).unwrap();

    assert!(sheet.get_cell("B1").unwrap().get_hyperlink().is_some());
    assert!(sheet.get_cell("C3").unwrap().get_hyperlink().is_some());
    let columns: Vec<u32> = sheet
        .get_column_dimensions()
        .iter()
        .map(|column| *column.get_col_num())
        .collect();
    assert_eq!(columns, vec![1], "only the declared column has a dimension");
    assert!(
        sheet.get_row_dimension(&3).is_none(),
        "a hyperlink adds no row either"
    );
}
