// dxf
use super::Alignment;
use super::Borders;
use super::Fill;
use super::Font;
use super::NumberingFormat;
use super::Style;
use crate::reader::driver::*;
use crate::writer::driver::*;
use md5::Digest;
use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;
use quick_xml::Writer;
use std::io::Cursor;

#[derive(Clone, Default, Debug)]
pub(crate) struct DifferentialFormat {
    font: Option<Box<Font>>,
    fill: Option<Fill>,
    borders: Option<Box<Borders>>,
    alignment: Option<Alignment>,
    number_format: Option<NumberingFormat>,
}

impl DifferentialFormat {
    #[inline]
    pub(crate) fn _get_font(&self) -> Option<&Font> {
        self.font.as_deref()
    }

    #[inline]
    pub(crate) fn _get_font_mut(&mut self) -> Option<&mut Font> {
        self.font.as_deref_mut()
    }

    #[inline]
    pub(crate) fn set_font(&mut self, value: Font) -> &mut Self {
        self.font = Some(Box::new(value));
        self
    }

    #[inline]
    pub(crate) fn _get_fill(&self) -> Option<&Fill> {
        self.fill.as_ref()
    }

    #[inline]
    pub(crate) fn _get_fill_mut(&mut self) -> Option<&mut Fill> {
        self.fill.as_mut()
    }

    #[inline]
    pub(crate) fn set_fill(&mut self, value: Fill) -> &mut Self {
        self.fill = Some(value);
        self
    }

    #[inline]
    pub(crate) fn _get_borders(&self) -> Option<&Borders> {
        self.borders.as_deref()
    }

    #[inline]
    pub(crate) fn _get_borders_mut(&mut self) -> Option<&mut Borders> {
        self.borders.as_deref_mut()
    }

    #[inline]
    pub(crate) fn set_borders(&mut self, value: Borders) -> &mut Self {
        self.borders = Some(Box::new(value));
        self
    }

    #[inline]
    pub(crate) fn _get_alignment(&self) -> Option<&Alignment> {
        self.alignment.as_ref()
    }

    #[inline]
    pub(crate) fn _get_alignment_mut(&mut self) -> Option<&mut Alignment> {
        self.alignment.as_mut()
    }

    #[inline]
    pub(crate) fn set_alignment(&mut self, value: Alignment) -> &mut Self {
        self.alignment = Some(value);
        self
    }

    #[inline]
    pub(crate) fn get_style(&self) -> Style {
        let mut style = Style::default();
        style.set_font_crate(self.font.as_deref().cloned());
        style.set_fill_crate(self.fill.clone());
        style.set_borders_crate(self.borders.as_deref().cloned());
        style.set_alignment_crate(self.alignment.clone());
        if let Some(number_format) = &self.number_format {
            style.set_numbering_format(number_format.clone());
        }
        style
    }

    #[inline]
    pub(crate) fn set_style(&mut self, style: &Style) {
        self.font = style.get_font().cloned().map(Box::new);
        self.fill = style.get_fill().cloned();
        self.borders = style.get_borders().cloned().map(Box::new);
        self.alignment = style.get_alignment().cloned();
        self.number_format = style.get_numbering_format().cloned();
    }

    pub(crate) fn get_hash_code(&self) -> String {
        format!(
            "{:x}",
            md5::Md5::digest(format!(
                "{}{}{}{}{}",
                match &self.font {
                    Some(v) => {
                        v.get_hash_code()
                    }
                    None => {
                        "None".into()
                    }
                },
                match &self.fill {
                    Some(v) => {
                        v.get_hash_code()
                    }
                    None => {
                        "None".into()
                    }
                },
                match &self.borders {
                    Some(v) => {
                        v.get_hash_code()
                    }
                    None => {
                        "None".into()
                    }
                },
                match &self.alignment {
                    Some(v) => {
                        v.get_hash_code()
                    }
                    None => {
                        "None".into()
                    }
                },
                match &self.number_format {
                    Some(v) => v.get_format_code().to_string(),
                    None => "None".into(),
                },
            ))
        )
    }

    pub(crate) fn set_attributes<R: std::io::BufRead>(
        &mut self,
        reader: &mut Reader<R>,
        _e: &BytesStart,
    ) {
        xml_read_loop!(
            reader,
            // A conditional format's number format (`<numFmt numFmtId=".."
            // formatCode=".."/>`) replaces the cell's while the rule holds.
            Event::Empty(ref e) => {
                match e.name().into_inner() {
                    b"numFmt" => {
                        self.number_format = read_number_format(e);
                    }
                    // Written with no children: `<alignment horizontal=".."/>`
                    // and the like.
                    b"alignment" => {
                        let mut obj = Alignment::default();
                        obj.set_attributes(reader, e);
                        self.set_alignment(obj);
                    }
                    b"font" => {
                        self.set_font(Font::default());
                    }
                    b"fill" => {
                        self.set_fill(Fill::default());
                    }
                    b"border" => {
                        self.set_borders(Borders::default());
                    }
                    _ => (),
                }
            },
            Event::Start(ref e) => {
                match e.name().into_inner() {
                    b"numFmt" => {
                        self.number_format = read_number_format(e);
                    }
                    b"font" => {
                        let mut obj = Font::default();
                        obj.set_attributes(reader, e);
                        self.set_font(obj);
                    }
                    b"fill" => {
                        let mut obj = Fill::default();
                        obj.set_attributes(reader, e);
                        self.set_fill(obj);
                    }
                    b"border" => {
                        let mut obj = Borders::default();
                        obj.set_attributes(reader, e);
                        self.set_borders(obj);
                    }
                    b"alignment" => {
                        let mut obj = Alignment::default();
                        obj.set_attributes(reader, e);
                        self.set_alignment(obj);
                    }
                    _ => (),
                }
            },
            Event::End(ref e) => {
                if e.name().into_inner() == b"dxf" {
                    return
                }
            },
            Event::Eof => panic!("Error: Could not find {} end element", "dxf")
        );
    }

    pub(crate) fn write_to(&self, writer: &mut Writer<Cursor<Vec<u8>>>) {
        // dxf
        write_start_tag(writer, "dxf", vec![], false);

        // font
        if let Some(v) = &self.font {
            v.write_to_font(writer);
        }

        // numFmt
        if let Some(v) = &self.number_format {
            v.write_to(writer, v.get_number_format_id());
        }

        // fill
        if let Some(v) = &self.fill {
            v.write_to(writer);
        }

        // border
        if let Some(v) = &self.borders {
            v.write_to(writer);
        }

        // alignment
        if let Some(v) = &self.alignment {
            v.write_to(writer);
        }

        write_end_tag(writer, "dxf");
    }
}

/// A dxf `<numFmt>`: its `formatCode`, or the built-in its `numFmtId` names
/// when the code is missing. `None` when neither can be read.
fn read_number_format(e: &BytesStart) -> Option<NumberingFormat> {
    let id = get_attribute(e, b"numFmtId").and_then(|v| v.parse::<u32>().ok());
    let mut number_format = NumberingFormat::default();
    match get_attribute(e, b"formatCode") {
        Some(code) => {
            let code = quick_xml::escape::unescape(&code).ok()?.to_string();
            number_format.set_format_code_crate(code);
            number_format.set_number_format_id_crate(id.unwrap_or(999_999));
        }
        None => {
            let id = id?;
            let code = crate::structs::numbering_format::FILL_BUILT_IN_FORMAT_CODES
                .get(&id)?
                .clone();
            number_format.set_format_code_crate(code);
            number_format.set_number_format_id_crate(id);
        }
    }
    Some(number_format)
}
