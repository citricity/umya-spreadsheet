// si
use super::PhoneticRun;
use super::RichText;
use super::Text;
use super::TextElement;
use crate::reader::driver::*;
use crate::writer::driver::*;
use md5::Digest;
use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;
use quick_xml::Writer;
use std::hash::Hasher;
use std::io::Cursor;
extern crate ahash;
use self::ahash::AHasher;

#[derive(Clone, Default, Debug)]
pub(crate) struct SharedStringItem {
    text: Option<Text>,
    rich_text: Option<RichText>,
}

impl SharedStringItem {
    #[inline]
    pub(crate) fn get_text(&self) -> Option<&Text> {
        self.text.as_ref()
    }

    #[inline]
    pub(crate) fn _get_text_mut(&mut self) -> Option<&mut Text> {
        self.text.as_mut()
    }

    #[inline]
    pub(crate) fn set_text(&mut self, value: Text) -> &mut Self {
        self.text = Some(value);
        self
    }

    #[inline]
    pub(crate) fn _remove_text(&mut self) -> &mut Self {
        self.text = None;
        self
    }

    #[inline]
    pub(crate) fn get_rich_text(&self) -> Option<&RichText> {
        self.rich_text.as_ref()
    }

    #[inline]
    pub(crate) fn get_rich_text_mut(&mut self) -> Option<&mut RichText> {
        self.rich_text.as_mut()
    }

    #[inline]
    pub(crate) fn set_rich_text(&mut self, value: RichText) -> &mut Self {
        self.rich_text = Some(value);
        self
    }

    #[inline]
    pub(crate) fn _remove_rich_text(&mut self) -> &mut Self {
        self.rich_text = None;
        self
    }

    pub(crate) fn get_hash_u64(&self) -> u64 {
        let mut h = AHasher::default();
        let content = format!(
            "{}{}",
            self.text
                .as_ref()
                .map_or(String::from("NONE"), |v| v.get_hash_code()),
            self.rich_text
                .as_ref()
                .map_or(String::from("NONE"), |v| v.get_hash_code())
        );
        h.write(content.as_bytes());
        h.finish()
    }

    pub(crate) fn set_attributes<R: std::io::BufRead>(
        &mut self,
        reader: &mut Reader<R>,
        _e: &BytesStart,
    ) {
        let mut vec_text_element: Vec<TextElement> = Vec::new();

        xml_read_loop!(
            reader,
            Event::Start(ref e) => {
                match e.name().into_inner() {
                    b"t" => {
                        let mut obj = Text::default();
                        obj.set_attributes(reader, e);
                        self.set_text(obj);
                    }
                    b"r" => {
                        let mut obj = TextElement::default();
                        obj.set_attributes(reader, e);
                        vec_text_element.push(obj);
                    }
                    b"rPh" => {
                        let mut obj = PhoneticRun::default();
                        obj.set_attributes(reader, e);
                    }
                    _ => (),
                }
            },
            // `<t/>` is the empty string, which is still a value: Excel keeps
            // a cell holding it from being blank (a neighbour's text does not
            // paint across it).
            Event::Empty(ref e) => {
                if e.name().into_inner() == b"t" {
                    self.set_text(Text::default());
                }
            },
            Event::End(ref e) => {
                if e.name().into_inner() == b"si" {
                    if !vec_text_element.is_empty() {
                        let mut obj = RichText::default();
                        obj.set_rich_text_elements(vec_text_element);
                        self.set_rich_text(obj);
                    }
                    return;
                }
            },
            Event::Eof => panic!("Error: Could not find {} end element", "si")
        );
    }

    pub(crate) fn write_to(&self, writer: &mut Writer<Cursor<Vec<u8>>>) {
        // si
        write_start_tag(writer, "si", vec![], false);

        // t
        if let Some(v) = &self.text {
            v.write_to(writer);
        }

        // r
        if let Some(v) = &self.rich_text {
            v.write_to(writer);
        }

        write_start_tag(writer, "phoneticPr", vec![("fontId", "1")], true);

        write_end_tag(writer, "si");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_shared_string_item(xml: &str) -> SharedStringItem {
        let mut reader = Reader::from_str(xml);
        let si_start = match reader.read_event().unwrap() {
            Event::Start(event) => event,
            event => panic!("expected si start event, got {event:?}"),
        };
        let mut item = SharedStringItem::default();
        item.set_attributes(&mut reader, &si_start);
        item
    }

    #[test]
    fn plain_text_keeps_escaped_characters() {
        let item = read_shared_string_item(r#"<si><t>R&amp;D &lt;2025&gt;</t></si>"#);

        assert_eq!(item.get_text().unwrap().get_value(), "R&D <2025>");
    }

    #[test]
    fn self_closing_text_is_the_empty_string() {
        let item = read_shared_string_item(r#"<si><t/></si>"#);

        assert_eq!(item.get_text().map(|text| text.get_value()), Some(""));
    }

    #[test]
    fn rich_text_runs_keep_escaped_characters() {
        let item = read_shared_string_item(
            r#"<si><r><t>R&amp;D</t></r><r><rPr><b/></rPr><t xml:space="preserve"> &amp; Sales</t></r></si>"#,
        );

        let rich_text = item.get_rich_text().unwrap();
        let runs: Vec<&str> = rich_text
            .get_rich_text_elements()
            .iter()
            .map(|run| run.get_text())
            .collect();
        assert_eq!(runs, ["R&D", " & Sales"]);
        assert_eq!(rich_text.get_text(), "R&D & Sales");
    }
}
