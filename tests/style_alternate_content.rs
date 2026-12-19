//! A stylesheet that wraps its fonts and cell formats in Markup Compatibility
//! `mc:AlternateContent` (Hancom Office writes an `mc:Choice` requiring its own
//! namespace beside an identical `mc:Fallback`) reads one style per wrapper,
//! as Excel does, so the indexes after it still point at the right style.

mod common;

use std::io::Cursor;

use umya_spreadsheet::reader;

const STYLES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<x:styleSheet xmlns:x="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><x:fonts count="2"><mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><mc:Choice xmlns:ext="urn:example:vendor-extension" Requires="ext"><x:font ext:extension="1"><x:sz val="9"/><x:name val="Arial"/></x:font></mc:Choice><mc:Fallback><x:font><x:sz val="9"/><x:name val="Arial"/></x:font></mc:Fallback></mc:AlternateContent><x:font><x:b val="1"/><x:sz val="20"/><x:name val="Arial"/></x:font></x:fonts><x:fills count="2"><x:fill><x:patternFill patternType="none"/></x:fill><x:fill><x:patternFill patternType="gray125"/></x:fill></x:fills><x:borders count="1"><x:border><x:left/><x:right/><x:top/><x:bottom/><x:diagonal/></x:border></x:borders><x:cellStyleXfs count="1"><x:xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></x:cellStyleXfs><x:cellXfs count="3"><mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><mc:Choice xmlns:ext="urn:example:vendor-extension" Requires="ext"><x:xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0" ext:extension="1"/></mc:Choice><mc:Fallback><x:xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/></mc:Fallback></mc:AlternateContent><mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><mc:Choice xmlns:ext="urn:example:vendor-extension" Requires="ext"><x:xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0" applyAlignment="1" ext:extension="1"><x:alignment horizontal="center"/></x:xf></mc:Choice><mc:Fallback><x:xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0" applyAlignment="1"><x:alignment horizontal="center"/></x:xf></mc:Fallback></mc:AlternateContent><x:xf numFmtId="0" fontId="1" fillId="0" borderId="0" xfId="0" applyFont="1" applyAlignment="1"><x:alignment horizontal="right" wrapText="1"/></x:xf></x:cellXfs></x:styleSheet>"#;

const SHEET: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1" s="1" t="inlineStr"><is><t>centred</t></is></c><c r="B1" s="2" t="inlineStr"><is><t>right</t></is></c></row></sheetData></worksheet>"#;

#[test]
fn alternate_content_in_a_stylesheet_reads_one_branch() {
    let bytes = common::workbook_with_parts(&[
        ("xl/worksheets/sheet1.xml", SHEET),
        ("xl/styles.xml", STYLES),
    ]);
    let book = reader::xlsx::read_reader(Cursor::new(bytes), true).unwrap();
    let sheet = book.get_sheet(&0).unwrap();

    let centred = sheet.get_cell("A1").unwrap().get_style();
    assert_eq!(
        centred.get_alignment().unwrap().get_horizontal(),
        &umya_spreadsheet::HorizontalAlignmentValues::Center
    );
    assert_eq!(*centred.get_font().unwrap().get_size(), 9.0);

    // The third format follows two wrapped ones: it is index 2, not 4, and
    // its font is the second, not the Fallback copy of the first.
    let right = sheet.get_cell("B1").unwrap().get_style();
    assert_eq!(
        right.get_alignment().unwrap().get_horizontal(),
        &umya_spreadsheet::HorizontalAlignmentValues::Right
    );
    assert!(*right.get_alignment().unwrap().get_wrap_text());
    assert_eq!(*right.get_font().unwrap().get_size(), 20.0);
    assert!(*right.get_font().unwrap().get_bold());
}

/// A branch whose `Requires` names a namespace Excel understands is the one
/// read, and the Fallback beside it is dropped.
#[test]
fn an_understood_choice_is_read_instead_of_the_fallback() {
    let styles = STYLES
        .replace(
            r#"xmlns:ext="urn:example:vendor-extension""#,
            r#"xmlns:ext="http://schemas.microsoft.com/office/spreadsheetml/2009/9/ac""#,
        )
        .replace(
            r#"<x:alignment horizontal="center"/></x:xf></mc:Choice>"#,
            r#"<x:alignment horizontal="left"/></x:xf></mc:Choice>"#,
        );
    let bytes = common::workbook_with_parts(&[
        ("xl/worksheets/sheet1.xml", SHEET),
        ("xl/styles.xml", &styles),
    ]);
    let book = reader::xlsx::read_reader(Cursor::new(bytes), true).unwrap();
    let sheet = book.get_sheet(&0).unwrap();
    assert_eq!(
        sheet
            .get_cell("A1")
            .unwrap()
            .get_style()
            .get_alignment()
            .unwrap()
            .get_horizontal(),
        &umya_spreadsheet::HorizontalAlignmentValues::Left
    );
    assert_eq!(
        sheet
            .get_cell("B1")
            .unwrap()
            .get_style()
            .get_alignment()
            .unwrap()
            .get_horizontal(),
        &umya_spreadsheet::HorizontalAlignmentValues::Right
    );
}
