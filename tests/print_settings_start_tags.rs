//! Print settings written as a start and an end tag, not an empty element.
//! Some producers write `<pageMargins ...></pageMargins>`; the attributes
//! mean the same as in `<pageMargins .../>`.

mod common;

use std::io::Cursor;

use umya_spreadsheet::reader;

#[test]
fn print_settings_written_with_end_tags_are_read() {
    let sheet = common::sheet_xml(r#"<row r="1"><c r="A1"><v>1</v></c></row>"#).replace(
        "</sheetData>",
        r#"</sheetData><printOptions horizontalCentered="1"></printOptions><pageMargins left="1" right="1.5" top="2" bottom="2.5" header="0.5" footer="0.25"></pageMargins><pageSetup paperSize="9" orientation="landscape" scale="71"></pageSetup>"#,
    );
    let bytes = common::workbook_with_parts(&[("xl/worksheets/sheet1.xml", &sheet)]);
    let book = reader::xlsx::read_reader(Cursor::new(bytes), true).unwrap();
    let sheet = book.get_sheet(&0).unwrap();
    let margins = sheet.get_page_margins();
    assert_eq!(
        [
            *margins.get_left(),
            *margins.get_right(),
            *margins.get_top(),
            *margins.get_bottom(),
            *margins.get_header(),
            *margins.get_footer()
        ],
        [1.0, 1.5, 2.0, 2.5, 0.5, 0.25]
    );
    let setup = sheet.get_page_setup();
    assert_eq!(*setup.get_paper_size(), 9);
    assert_eq!(*setup.get_scale(), 71);
    assert!(*sheet.get_print_options().get_horizontal_centered());
}
