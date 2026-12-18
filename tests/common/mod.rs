//! Shared helper: a workbook whose first worksheet part is replaced by
//! hand-written XML, for reader behaviour that the writer never produces.

use std::io::{Cursor, Read, Write};

use umya_spreadsheet::writer;
use zip::{write::SimpleFileOptions, ZipArchive, ZipWriter};

/// Builds a one-sheet workbook and swaps `xl/worksheets/sheet1.xml` for
/// `sheet_xml` (and `xl/workbook.xml` for `workbook_xml` when given).
#[allow(dead_code)]
pub fn workbook_with_parts(sheet_xml: &str, workbook_xml: Option<&str>) -> Vec<u8> {
    let book = umya_spreadsheet::new_file();
    let mut original = Vec::new();
    writer::xlsx::write_writer(&book, &mut original).unwrap();
    let mut input = ZipArchive::new(Cursor::new(original)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut part = input.by_index(index).unwrap();
        let mut bytes = Vec::new();
        part.read_to_end(&mut bytes).unwrap();
        let name = part.name().unwrap().to_string();
        if name == "xl/worksheets/sheet1.xml" {
            bytes = sheet_xml.as_bytes().to_vec();
        } else if name == "xl/workbook.xml" {
            if let Some(xml) = workbook_xml {
                bytes = xml.as_bytes().to_vec();
            }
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
