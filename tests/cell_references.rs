//! Cells and rows whose `r` attribute is missing or not an A1 reference.
//! Excel places such a cell in the column after the previous cell of its row,
//! and such a row one after the previous row.

mod common;

use std::io::Cursor;

use umya_spreadsheet::reader;

fn read(sheet_data: &str, with_sheet_read: bool) -> umya_spreadsheet::Spreadsheet {
    let sheet = common::sheet_xml(sheet_data);
    let bytes = common::workbook_with_parts(&[("xl/worksheets/sheet1.xml", &sheet)]);
    reader::xlsx::read_reader(Cursor::new(bytes), with_sheet_read).unwrap()
}

fn value(book: &umya_spreadsheet::Spreadsheet, coordinate: &str) -> String {
    book.get_sheet(&0)
        .unwrap()
        .get_cell(coordinate)
        .map(|cell| cell.get_value().to_string())
        .unwrap_or_default()
}

const R_LESS: &str = r#"<row><c t="inlineStr"><is><t>a1</t></is></c><c t="inlineStr"><is><t>b1</t></is></c></row><row><c t="inlineStr"><is><t>a2</t></is></c><c><v>7</v></c></row>"#;

#[test]
fn r_less_rows_and_cells_are_placed_by_position() {
    let book = read(R_LESS, true);
    assert_eq!(value(&book, "A1"), "a1");
    assert_eq!(value(&book, "B1"), "b1");
    assert_eq!(value(&book, "A2"), "a2");
    assert_eq!(value(&book, "B2"), "7");
}

#[test]
fn r_less_cells_follow_the_previous_explicit_reference() {
    let book = read(
        r#"<row r="3"><c t="inlineStr"><is><t>a3</t></is></c><c r="D3" t="inlineStr"><is><t>d3</t></is></c><c t="inlineStr"><is><t>e3</t></is></c></row><row><c><v>1</v></c></row>"#,
        true,
    );
    assert_eq!(value(&book, "A3"), "a3");
    assert_eq!(value(&book, "D3"), "d3");
    assert_eq!(value(&book, "E3"), "e3");
    assert_eq!(value(&book, "A4"), "1");
}

#[test]
fn non_a1_references_are_placed_by_position_without_panicking() {
    let book = read(
        r#"<row r="1"><c r="B" t="inlineStr"><is><t>x</t></is></c><c r="1_1" t="inlineStr"><is><t>y</t></is></c></row>"#,
        true,
    );
    assert_eq!(value(&book, "A1"), "x");
    assert_eq!(value(&book, "B1"), "y");
}

#[test]
fn lazily_read_cells_use_the_same_positions() {
    let book = read(R_LESS, false);
    let cells = book.get_lazy_read_sheet_cells(&0).unwrap();
    assert_eq!(cells.get_cell_value((2, 2)).get_value(), "7");
    assert_eq!(cells.get_cell_value((1, 2)).get_value(), "a2");
}

#[test]
fn inline_rich_text_keeps_every_run_and_skips_phonetic_text() {
    let book = read(
        r#"<row r="1"><c r="A1" t="inlineStr"><is><r><rPr><b/></rPr><t>first </t></r><r><t>second</t></r></is></c><c r="B1" t="inlineStr"><is><t>base</t><rPh sb="0" eb="1"><t>guide</t></rPh></is></c></row>"#,
        true,
    );
    assert_eq!(value(&book, "A1"), "first second");
    assert_eq!(value(&book, "B1"), "base");
}
