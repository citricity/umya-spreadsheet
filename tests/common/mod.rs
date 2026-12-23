//! Shared helper: a workbook whose first worksheet part is replaced by
//! hand-written XML, for reader behaviour that the writer never produces.

use std::io::{Cursor, Read, Write};

use umya_spreadsheet::writer;
use zip::{write::SimpleFileOptions, ZipArchive, ZipWriter};

/// Builds a one-sheet workbook and swaps each named part (such as
/// `xl/worksheets/sheet1.xml`) for the XML given with it.
#[allow(dead_code)]
pub fn workbook_with_parts(parts: &[(&str, &str)]) -> Vec<u8> {
    workbook_with_parts_of(&umya_spreadsheet::new_file(), parts)
}

/// As [`workbook_with_parts`], starting from `book`'s own parts.
#[allow(dead_code)]
pub fn workbook_with_parts_of(
    book: &umya_spreadsheet::Spreadsheet,
    parts: &[(&str, &str)],
) -> Vec<u8> {
    let mut original = Vec::new();
    writer::xlsx::write_writer(book, &mut original).unwrap();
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

/// Wraps `sheet_data` (the children of `<sheetData>`) in a worksheet part.
#[allow(dead_code)]
pub fn sheet_xml(sheet_data: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>{sheet_data}</sheetData></worksheet>"#
    )
}
