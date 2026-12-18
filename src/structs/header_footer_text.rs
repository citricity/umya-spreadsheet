// evenHeader, evenFooter, firstHeader, firstFooter
use crate::structs::StringValue;
use crate::writer::driver::*;
use quick_xml::events::BytesStart;
use quick_xml::Reader;
use quick_xml::Writer;
use std::io::Cursor;

/// The format string of one of the `headerFooter` variants that only apply
/// with `differentOddEven` (`evenHeader`, `evenFooter`) or `differentFirst`
/// (`firstHeader`, `firstFooter`). It holds the same `&`-coded string as
/// [`crate::structs::OddHeader`].
#[derive(Clone, Default, Debug)]
pub struct HeaderFooterText {
    value: StringValue,
}

impl HeaderFooterText {
    #[inline]
    pub fn get_value(&self) -> &str {
        self.value.get_value_str()
    }

    #[inline]
    pub fn set_value<S: Into<String>>(&mut self, value: S) -> &mut Self {
        self.value.set_value(value);
        self
    }

    #[inline]
    pub(crate) fn has_param(&self) -> bool {
        self.value.has_value()
    }

    pub(crate) fn set_attributes<R: std::io::BufRead>(
        &mut self,
        reader: &mut Reader<R>,
        e: &BytesStart,
    ) {
        let mut buf = Vec::new();
        let text = reader.read_text_into(e.name(), &mut buf).unwrap();
        self.set_value(crate::helper::utils::unescape_xml_text(&text));
    }

    #[inline]
    pub(crate) fn write_to(&self, writer: &mut Writer<Cursor<Vec<u8>>>, tag: &str) {
        if self.has_param() {
            write_start_tag(writer, tag, vec![], false);
            write_text_node(writer, self.value.get_value_str());
            write_end_tag(writer, tag);
        }
    }
}
