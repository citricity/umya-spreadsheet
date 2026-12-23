//! Cell values as other producers write them, read as Excel reads them.

mod common;

use std::io::Cursor;

use common::{sheet_xml, workbook_with_parts_of};
use umya_spreadsheet::reader;

#[test]
fn a_shared_string_index_may_have_white_space_around_it() {
    let sheet = sheet_xml(r#"<row r="1"><c r="A1" t="s"><v>1 </v></c></row>"#);
    let strings = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<sst xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" count="1" uniqueCount="2"><si><t>first</t></si><si><t>sec_x006F_nd</t></si></sst>"#;
    // A workbook with a string of its own has the part to replace.
    let mut original = umya_spreadsheet::new_file();
    original
        .get_sheet_mut(&0)
        .unwrap()
        .get_cell_mut("A1")
        .set_value("text");
    let data = workbook_with_parts_of(
        &original,
        &[
            ("xl/worksheets/sheet1.xml", &sheet),
            ("xl/sharedStrings.xml", strings),
        ],
    );
    let book = reader::xlsx::read_reader(Cursor::new(data), true).unwrap();
    assert_eq!(book.get_sheet(&0).unwrap().get_value("A1"), "second");
}
