// headerFooter
use crate::reader::driver::*;
use crate::structs::BooleanValue;
use crate::structs::HeaderFooterText;
use crate::structs::OddFooter;
use crate::structs::OddHeader;
use crate::writer::driver::*;
use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;
use quick_xml::Writer;
use std::io::Cursor;

#[derive(Clone, Default, Debug)]
pub struct HeaderFooter {
    odd_header: OddHeader,
    odd_footer: OddFooter,
    even_header: HeaderFooterText,
    even_footer: HeaderFooterText,
    first_header: HeaderFooterText,
    first_footer: HeaderFooterText,
    different_odd_even: BooleanValue,
    different_first: BooleanValue,
}

impl HeaderFooter {
    #[inline]
    pub fn get_odd_header(&self) -> &OddHeader {
        &self.odd_header
    }

    #[inline]
    pub fn get_odd_header_mut(&mut self) -> &mut OddHeader {
        &mut self.odd_header
    }

    #[inline]
    pub fn set_odd_header(&mut self, value: OddHeader) -> &mut Self {
        self.odd_header = value;
        self
    }

    #[inline]
    pub fn get_odd_footer(&self) -> &OddFooter {
        &self.odd_footer
    }

    #[inline]
    pub fn get_odd_footer_mut(&mut self) -> &mut OddFooter {
        &mut self.odd_footer
    }

    #[inline]
    pub fn set_odd_footer(&mut self, value: OddFooter) -> &mut Self {
        self.odd_footer = value;
        self
    }

    /// `evenHeader`: the header of even-numbered pages when
    /// [`Self::get_different_odd_even`] is set.
    #[inline]
    pub fn get_even_header(&self) -> &HeaderFooterText {
        &self.even_header
    }

    #[inline]
    pub fn get_even_header_mut(&mut self) -> &mut HeaderFooterText {
        &mut self.even_header
    }

    /// `evenFooter`: the footer of even-numbered pages when
    /// [`Self::get_different_odd_even`] is set.
    #[inline]
    pub fn get_even_footer(&self) -> &HeaderFooterText {
        &self.even_footer
    }

    #[inline]
    pub fn get_even_footer_mut(&mut self) -> &mut HeaderFooterText {
        &mut self.even_footer
    }

    /// `firstHeader`: the header of the first page when
    /// [`Self::get_different_first`] is set.
    #[inline]
    pub fn get_first_header(&self) -> &HeaderFooterText {
        &self.first_header
    }

    #[inline]
    pub fn get_first_header_mut(&mut self) -> &mut HeaderFooterText {
        &mut self.first_header
    }

    /// `firstFooter`: the footer of the first page when
    /// [`Self::get_different_first`] is set.
    #[inline]
    pub fn get_first_footer(&self) -> &HeaderFooterText {
        &self.first_footer
    }

    #[inline]
    pub fn get_first_footer_mut(&mut self) -> &mut HeaderFooterText {
        &mut self.first_footer
    }

    /// `differentOddEven`: even pages take the even header and footer.
    #[inline]
    pub fn get_different_odd_even(&self) -> &bool {
        self.different_odd_even.get_value()
    }

    #[inline]
    pub fn set_different_odd_even(&mut self, value: bool) -> &mut Self {
        self.different_odd_even.set_value(value);
        self
    }

    /// `differentFirst`: the first page takes the first header and footer.
    #[inline]
    pub fn get_different_first(&self) -> &bool {
        self.different_first.get_value()
    }

    #[inline]
    pub fn set_different_first(&mut self, value: bool) -> &mut Self {
        self.different_first.set_value(value);
        self
    }

    #[inline]
    pub(crate) fn has_param(&self) -> bool {
        self.odd_header.has_param()
            || self.odd_footer.has_param()
            || self.even_header.has_param()
            || self.even_footer.has_param()
            || self.first_header.has_param()
            || self.first_footer.has_param()
            || self.different_odd_even.has_value()
            || self.different_first.has_value()
    }

    pub(crate) fn set_attributes<R: std::io::BufRead>(
        &mut self,
        reader: &mut Reader<R>,
        e: &BytesStart,
    ) {
        set_string_from_xml!(self, e, different_odd_even, "differentOddEven");
        set_string_from_xml!(self, e, different_first, "differentFirst");
        xml_read_loop!(
            reader,
            Event::Start(ref e) => {
                match e.name().into_inner() {
                b"oddHeader" => {
                    self.odd_header.set_attributes(reader, e);
                }
                b"oddFooter" => {
                    self.odd_footer.set_attributes(reader, e);
                }
                b"evenHeader" => {
                    self.even_header.set_attributes(reader, e);
                }
                b"evenFooter" => {
                    self.even_footer.set_attributes(reader, e);
                }
                b"firstHeader" => {
                    self.first_header.set_attributes(reader, e);
                }
                b"firstFooter" => {
                    self.first_footer.set_attributes(reader, e);
                }
                _ => (),
                }
            },
            Event::End(ref e) => {
                if e.name().into_inner() == b"headerFooter" {
                    return
                }
            },
            Event::Eof => panic!("Error: Could not find {} end element", "headerFooter")
        );
    }

    pub(crate) fn write_to(&self, writer: &mut Writer<Cursor<Vec<u8>>>) {
        if self.has_param() {
            // headerFooter
            let mut attributes: Vec<(&str, &str)> = Vec::new();
            if self.different_odd_even.has_value() {
                attributes.push((
                    "differentOddEven",
                    self.different_odd_even.get_value_string(),
                ));
            }
            if self.different_first.has_value() {
                attributes.push(("differentFirst", self.different_first.get_value_string()));
            }
            write_start_tag(writer, "headerFooter", attributes, false);

            // oddHeader
            self.get_odd_header().write_to(writer);

            // oddFooter
            self.get_odd_footer().write_to(writer);

            // evenHeader, evenFooter, firstHeader, firstFooter
            self.even_header.write_to(writer, "evenHeader");
            self.even_footer.write_to(writer, "evenFooter");
            self.first_header.write_to(writer, "firstHeader");
            self.first_footer.write_to(writer, "firstFooter");

            write_end_tag(writer, "headerFooter");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_and_footer_codes_keep_escaped_ampersands() {
        let mut reader = Reader::from_str(
            r#"<headerFooter><oddHeader>&amp;L&amp;P of &amp;N</oddHeader><oddFooter>&amp;C&amp;"Arial,Bold"R&amp;D</oddFooter></headerFooter>"#,
        );
        let header_footer_start = match reader.read_event().unwrap() {
            Event::Start(event) => event,
            event => panic!("expected headerFooter start event, got {event:?}"),
        };
        let mut header_footer = HeaderFooter::default();
        header_footer.set_attributes(&mut reader, &header_footer_start);

        assert_eq!(header_footer.get_odd_header().get_value(), "&L&P of &N");
        assert_eq!(
            header_footer.get_odd_footer().get_value(),
            r#"&C&"Arial,Bold"R&D"#
        );
    }

    #[test]
    fn first_and_even_variants_and_their_flags_are_read() {
        let mut reader = Reader::from_str(
            r#"<headerFooter differentOddEven="1" differentFirst="true"><oddHeader>&amp;CODD</oddHeader><oddFooter>&amp;CODDF</oddFooter><evenHeader>&amp;CEVEN</evenHeader><evenFooter>&amp;CEVENF</evenFooter><firstHeader>&amp;CFIRST</firstHeader><firstFooter>&amp;CFIRSTF &amp;P</firstFooter></headerFooter>"#,
        );
        let header_footer_start = match reader.read_event().unwrap() {
            Event::Start(event) => event,
            event => panic!("expected headerFooter start event, got {event:?}"),
        };
        let mut header_footer = HeaderFooter::default();
        header_footer.set_attributes(&mut reader, &header_footer_start);

        assert!(*header_footer.get_different_odd_even());
        assert!(*header_footer.get_different_first());
        assert_eq!(header_footer.get_odd_header().get_value(), "&CODD");
        assert_eq!(header_footer.get_even_header().get_value(), "&CEVEN");
        assert_eq!(header_footer.get_even_footer().get_value(), "&CEVENF");
        assert_eq!(header_footer.get_first_header().get_value(), "&CFIRST");
        assert_eq!(header_footer.get_first_footer().get_value(), "&CFIRSTF &P");

        let mut writer = Writer::new(Cursor::new(Vec::new()));
        header_footer.write_to(&mut writer);
        let written = String::from_utf8(writer.into_inner().into_inner()).unwrap();
        assert!(written.starts_with(r#"<headerFooter differentOddEven="1" differentFirst="1">"#));
        assert!(written.contains("<evenHeader>&amp;CEVEN</evenHeader>"));
        assert!(written.contains("<firstFooter>&amp;CFIRSTF &amp;P</firstFooter>"));
    }

    #[test]
    fn variants_default_to_off_and_empty() {
        let mut reader =
            Reader::from_str(r#"<headerFooter><oddHeader>&amp;CODD</oddHeader></headerFooter>"#);
        let header_footer_start = match reader.read_event().unwrap() {
            Event::Start(event) => event,
            event => panic!("expected headerFooter start event, got {event:?}"),
        };
        let mut header_footer = HeaderFooter::default();
        header_footer.set_attributes(&mut reader, &header_footer_start);

        assert!(!*header_footer.get_different_odd_even());
        assert!(!*header_footer.get_different_first());
        assert_eq!(header_footer.get_even_header().get_value(), "");
        assert_eq!(header_footer.get_first_footer().get_value(), "");
    }
}
