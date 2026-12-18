//! A number cell's `<v>` may carry white space around the number.

mod common;

use std::io::Cursor;

use umya_spreadsheet::reader;

#[test]
fn a_number_with_white_space_around_it_is_a_number() {
    let sheet = common::sheet_xml(
        r#"<row r="1"><c r="A1"><v>    1.234567891234</v></c><c r="B1" t="n"><v> 42 </v></c></row>"#,
    );
    let bytes = common::workbook_with_parts(&[("xl/worksheets/sheet1.xml", &sheet)]);
    let book = reader::xlsx::read_reader(Cursor::new(bytes), true).unwrap();
    let sheet = book.get_sheet(&0).unwrap();
    assert_eq!(
        sheet.get_cell("A1").unwrap().get_value_number(),
        Some(1.234567891234)
    );
    assert_eq!(sheet.get_cell("B1").unwrap().get_value_number(), Some(42.0));
}
