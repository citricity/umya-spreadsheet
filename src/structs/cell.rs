use crate::helper::coordinate::*;
use crate::helper::formula::*;
use crate::helper::number_format::*;
use crate::reader::driver::*;
use crate::structs::CellFormula;
use crate::structs::CellFormulaValues;
use crate::structs::CellRawValue;
use crate::structs::CellValue;
use crate::structs::Coordinate;
use crate::structs::Hyperlink;
use crate::structs::NumberingFormat;
use crate::structs::RichText;
use crate::structs::SharedStringItem;
use crate::structs::SharedStringTable;
use crate::structs::Style;
use crate::structs::Stylesheet;
use crate::structs::UInt32Value;
use crate::traits::AdjustmentCoordinate;
use crate::traits::AdjustmentCoordinateWith2Sheet;
use crate::writer::driver::*;
use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;
use quick_xml::Writer;
use std::borrow::Cow;
use std::collections::HashMap;
use std::io::Cursor;
use std::sync::{Arc, RwLock};

#[derive(Clone, Default, Debug, PartialEq, PartialOrd)]
pub struct Cell {
    coordinate: Coordinate,
    pub(crate) cell_value: Box<CellValue>,
    style: Box<Style>,
    hyperlink: Option<Box<Hyperlink>>,
    cell_meta_index: UInt32Value,
}
impl Cell {
    #[inline]
    pub fn get_cell_value(&self) -> &CellValue {
        &self.cell_value
    }

    #[inline]
    pub fn get_cell_value_mut(&mut self) -> &mut CellValue {
        &mut self.cell_value
    }

    #[inline]
    pub fn set_cell_value(&mut self, value: CellValue) -> &mut Self {
        self.cell_value = Box::new(value);
        self
    }

    #[inline]
    pub fn get_style(&self) -> &Style {
        &self.style
    }

    #[inline]
    pub fn get_style_mut(&mut self) -> &mut Style {
        &mut self.style
    }

    #[inline]
    pub fn set_style(&mut self, value: Style) -> &mut Self {
        self.style = Box::new(value);
        self
    }

    #[inline]
    pub fn get_coordinate(&self) -> &Coordinate {
        &self.coordinate
    }

    #[inline]
    pub fn get_coordinate_mut(&mut self) -> &mut Coordinate {
        &mut self.coordinate
    }

    /// Change the coordinate.
    /// Change the formula address as well.
    pub fn set_coordinate<T>(&mut self, coordinate: T) -> &mut Self
    where
        T: Into<CellCoordinates>,
    {
        let CellCoordinates { col, row } = coordinate.into();

        let formula = self.cell_value.get_formula();
        if formula != "" {
            let org_col_num = self.coordinate.get_col_num();
            let org_row_num = self.coordinate.get_row_num();
            let offset_col_num = col as i32 - *org_col_num as i32;
            let offset_row_num = row as i32 - *org_row_num as i32;
            let mut tokens = parse_to_tokens(format!("={}", formula));
            adjustment_formula_coordinate(&mut tokens, &offset_col_num, &offset_row_num);
            let result_formula = render(tokens.as_ref());
            self.cell_value.set_formula(result_formula);
        }
        self.coordinate.set_col_num(col);
        self.coordinate.set_row_num(row);
        self
    }

    #[inline]
    pub fn get_hyperlink(&self) -> Option<&Hyperlink> {
        self.hyperlink.as_deref()
    }

    #[inline]
    pub fn get_hyperlink_mut(&mut self) -> &mut Hyperlink {
        if self.hyperlink.is_some() {
            return self.hyperlink.as_mut().unwrap();
        }
        self.set_hyperlink(Hyperlink::default());
        self.hyperlink.as_mut().unwrap()
    }

    #[inline]
    pub fn set_hyperlink(&mut self, value: Hyperlink) -> &mut Self {
        self.hyperlink = Some(Box::new(value));
        self
    }

    #[inline]
    pub fn get_cell_meta_index(&self) -> &u32 {
        self.cell_meta_index.get_value()
    }

    #[inline]
    pub fn set_cell_meta_index(&mut self, value: u32) -> &mut Self {
        self.cell_meta_index.set_value(value);
        self
    }

    #[inline]
    pub fn get_value(&self) -> Cow<'static, str> {
        self.cell_value.get_value()
    }

    #[inline]
    pub fn get_value_number(&self) -> Option<f64> {
        self.cell_value.get_value_number()
    }

    #[inline]
    pub fn get_value_lazy(&mut self) -> Cow<'static, str> {
        self.cell_value.get_value_lazy()
    }

    /// Set the cell's value after trying to convert `value` into one of the supported data types.
    /// <br />
    /// Types that `value` may be converted to:
    /// - `Empty` - if the string was `""`
    /// - `Numeric` - if the string can be parsed to an `f64`
    /// - `Bool` - if the string was either `"TRUE"` or `"FALSE"`
    /// - `Error` - if the string was either `"#VALUE!"`,`"#REF!"`,`"#NUM!"`,`"#NULL!"`,`"#NAME?"`,`"#N/A"`,`"#DATA!"` or `"#DIV/0!"`
    /// - `String` - if the string does not fulfill any of the other conditions
    #[inline]
    pub fn set_value<S: Into<String>>(&mut self, value: S) -> &mut Self {
        self.cell_value.set_value(value);
        self
    }

    #[inline]
    pub(crate) fn set_value_crate<S: Into<String>>(&mut self, value: S) -> &mut Self {
        self.cell_value.set_value_crate(value);
        self
    }

    #[inline]
    pub fn set_value_lazy<S: Into<String>>(&mut self, value: S) -> &mut Self {
        self.cell_value.set_value_lazy(value);
        self
    }

    #[inline]
    pub fn set_value_string<S: Into<String>>(&mut self, value: S) -> &mut Self {
        self.cell_value.set_value_string(value);
        self
    }

    #[inline]
    pub(crate) fn set_value_string_crate<S: Into<String>>(&mut self, value: S) -> &mut Self {
        self.cell_value.set_value_string_crate(value);
        self
    }

    #[inline]
    pub fn set_value_bool(&mut self, value: bool) -> &mut Self {
        self.cell_value.set_value_bool(value);
        self
    }

    #[inline]
    pub(crate) fn set_value_bool_crate(&mut self, value: bool) -> &mut Self {
        self.cell_value.set_value_bool_crate(value);
        self
    }

    #[inline]
    pub fn set_value_number<T>(&mut self, value: T) -> &mut Self
    where
        T: Into<f64>,
    {
        self.cell_value.set_value_number(value);
        self
    }

    #[inline]
    pub fn set_rich_text(&mut self, value: RichText) -> &mut Self {
        self.cell_value.set_rich_text(value);
        self
    }

    #[inline]
    pub fn set_error<S: Into<String>>(&mut self, value: S) -> &mut Self {
        self.cell_value.set_error(value);
        self
    }

    #[inline]
    pub fn set_formula<S: Into<String>>(&mut self, value: S) -> &mut Self {
        self.cell_value.set_formula(value);
        self
    }

    #[inline]
    pub fn set_formula_result_default<S: Into<String>>(&mut self, value: S) -> &mut Self {
        self.cell_value.set_formula_result_default(value);
        self
    }

    #[inline]
    pub fn set_blank(&mut self) -> &mut Self {
        self.cell_value.set_blank();
        self
    }

    #[inline]
    pub(crate) fn set_shared_string_item(&mut self, value: &SharedStringItem) -> &mut Self {
        self.cell_value.set_shared_string_item(value);
        self
    }

    #[inline]
    pub fn get_data_type(&self) -> &str {
        self.cell_value.get_data_type()
    }

    #[inline]
    pub fn get_raw_value(&self) -> &CellRawValue {
        self.cell_value.get_raw_value()
    }

    #[inline]
    pub(crate) fn get_data_type_crate(&self) -> &str {
        self.cell_value.get_data_type_crate()
    }

    #[inline]
    pub fn is_formula(&self) -> bool {
        self.cell_value.is_formula()
    }

    #[inline]
    pub fn get_formula(&self) -> &str {
        self.cell_value.get_formula()
    }

    #[inline]
    pub fn get_formula_obj(&self) -> Option<&CellFormula> {
        self.cell_value.get_formula_obj()
    }

    #[inline]
    pub fn get_formula_shared_index(&self) -> Option<&u32> {
        if let Some(v) = self.get_formula_obj() {
            if v.get_formula_type() == &CellFormulaValues::Shared {
                return Some(v.get_shared_index());
            }
        }
        None
    }

    pub(crate) fn get_width_point(&self, column_font_size: &f64) -> f64 {
        // get cell value len.
        let char_cnt = self.get_width_point_cell();

        // get font size.
        let font_size = match self.get_style().get_font() {
            Some(font) => font.get_font_size().get_val(),
            None => column_font_size,
        };

        let mut column_width = 1.4 * char_cnt;
        column_width = column_width * font_size / 11f64;

        column_width
    }

    pub(crate) fn get_width_point_cell(&self) -> f64 {
        let value = self.get_formatted_value();

        value.split('\n').fold(0f64, |mut acc, value| {
            let mut point = 0f64;
            for chr in value.chars() {
                let clen = if chr.len_utf8() > 1 { 1.5 } else { 1.0 };

                point += clen;
            }
            if point > acc {
                acc = point;
            }
            acc
        })
    }

    pub fn get_formatted_value(&self) -> String {
        let value = self.get_value();

        if matches!(
            self.get_raw_value(),
            CellRawValue::String(_) | CellRawValue::RichText(_)
        ) {
            return value.into_owned();
        }

        // convert value
        let result = match self.get_style().get_number_format() {
            Some(nmuber_format) => to_formatted_string(&value, nmuber_format.get_format_code()),
            None => to_formatted_string(&value, NumberingFormat::FORMAT_GENERAL),
        };
        result
    }

    // When opened in software such as Excel, it is visually blank.
    #[inline]
    pub(crate) fn is_visually_empty(&self) -> bool {
        self.cell_value.is_visually_empty()
            && self.style.is_visually_empty()
            && self.hyperlink.is_none()
    }

    #[inline]
    pub(crate) fn set_obj(&mut self, cell: Self) -> &mut Self {
        self.cell_value = cell.cell_value;
        self.style = cell.style;
        self.hyperlink = cell.hyperlink;
        self
    }

    pub(crate) fn set_attributes<R: std::io::BufRead>(
        &mut self,
        reader: &mut Reader<R>,
        e: &BytesStart,
        shared_string_table: &SharedStringTable,
        stylesheet: &Stylesheet,
        empty_flag: bool,
        formula_shared_list: &mut HashMap<u32, (String, Vec<FormulaToken>)>,
    ) {
        let mut next_col = 1;
        self.set_attributes_at(
            reader,
            e,
            shared_string_table,
            stylesheet,
            empty_flag,
            formula_shared_list,
            1,
            &mut next_col,
        );
    }

    /// Reads a `<c>` in row `row_num`. A missing or unparsable `r` is placed
    /// the way Excel does: in the column after the previous cell of the row
    /// (`next_col`, which this advances).
    pub(crate) fn set_attributes_at<R: std::io::BufRead>(
        &mut self,
        reader: &mut Reader<R>,
        e: &BytesStart,
        shared_string_table: &SharedStringTable,
        stylesheet: &Stylesheet,
        empty_flag: bool,
        formula_shared_list: &mut HashMap<u32, (String, Vec<FormulaToken>)>,
        row_num: u32,
        next_col: &mut u32,
    ) {
        let mut type_value: String = String::new();
        let parsed = get_attribute(e, b"r")
            .map(|v| crate::helper::coordinate::index_from_coordinate(&v))
            .unwrap_or_default();
        let col = match parsed.0 {
            Some(c) if c >= 1 && parsed.1.is_some() => c,
            _ => *next_col,
        };
        let row = match (parsed.0, parsed.1) {
            (Some(_), Some(r)) if r >= 1 => r,
            _ => row_num,
        };
        self.coordinate.set_col_num(col);
        self.coordinate.set_row_num(row);
        *next_col = col + 1;
        let cell_reference: String = self.coordinate.get_coordinate();

        if let Some(v) = get_attribute(e, b"s") {
            if let Ok(id) = v.parse::<usize>() {
                let style = stylesheet.get_style(id);
                self.set_style(style);
            }
        }

        if let Some(v) = get_attribute(e, b"t") {
            type_value = v;
        }

        set_string_from_xml!(self, e, cell_meta_index, "cm");

        if empty_flag {
            return;
        }

        let mut string_value: String = String::new();
        let mut buf = Vec::new();
        loop {
            match reader.read_event_into(&mut buf) {
                Ok(Event::Start(ref e)) => match e.name().into_inner() {
                    b"f" => {
                        let mut obj = CellFormula::default();
                        obj.set_attributes(reader, e, false, &cell_reference, formula_shared_list);
                        self.cell_value.set_formula_obj(obj);
                    }
                    // Phonetic guide text is not printed; skip the whole <rPh>.
                    b"rPh" => {
                        let mut skip = Vec::new();
                        let _ = reader.read_to_end_into(e.name(), &mut skip);
                    }
                    b"t" => {
                        // read_text_into returns the raw content, so leading and
                        // trailing spaces survive without toggling trim_text.
                        // An inline string's rich runs each carry a <t>: join them.
                        let mut buf = Vec::new();
                        string_value.push_str(&crate::helper::utils::unescape_xml_text(
                            &reader.read_text_into(e.name(), &mut buf).unwrap(),
                        ));
                    }
                    // Some writers wrap an inline string's <is> in <v>. Leave
                    // that <v> unread so the nested <is><t> is parsed below.
                    b"v" if type_value != "inlineStr" => {
                        let mut buf = Vec::new();
                        let text = crate::helper::utils::unescape_xml_text(
                            &reader.read_text_into(e.name(), &mut buf).unwrap(),
                        );
                        match type_value.as_str() {
                            "str" => {
                                self.set_value_string_crate(&crate::helper::utils::decode_xstring(
                                    text,
                                ));
                            }
                            // White space around an index, a boolean or a
                            // number is allowed; Excel reads past it.
                            "s" => {
                                if let Ok(index) = text.trim().parse::<usize>() {
                                    if let Some(shared_string_item) =
                                        shared_string_table.get_shared_string_item().get(index)
                                    {
                                        self.set_shared_string_item(shared_string_item);
                                    }
                                }
                            }
                            "b" => {
                                // xsd:boolean has two spellings.
                                let prm = matches!(text.trim(), "1" | "true" | "TRUE");
                                self.set_value_bool_crate(prm);
                            }
                            "e" => {
                                self.set_error(&text);
                            }
                            // An ISO 8601 date is the date's serial number.
                            "d" => match crate::helper::date::serial_from_iso8601(text.trim()) {
                                Some(serial) => {
                                    self.set_value_crate(serial.to_string());
                                }
                                None => {
                                    self.set_value_string_crate(&text);
                                }
                            },
                            "" | "n" => {
                                // A number's `<v>` is an xsd:double, which
                                // allows white space around it
                                // (`<v>    1.25</v>`); Excel reads it as the
                                // number, not as text.
                                let trimmed = text.trim();
                                if trimmed.len() != text.len() && trimmed.parse::<f64>().is_ok() {
                                    self.set_value_crate(trimmed);
                                } else {
                                    self.set_value_crate(&text);
                                }
                            }
                            _ => {}
                        }
                    }
                    _ => (),
                },
                Ok(Event::Empty(ref e)) => {
                    if e.name().into_inner() == b"f" {
                        let mut obj = CellFormula::default();
                        obj.set_attributes(reader, e, true, &cell_reference, formula_shared_list);
                        self.cell_value.set_formula_obj(obj);
                    }
                }
                Ok(Event::End(ref e)) => match e.name().into_inner() {
                    b"is" => {
                        if type_value == "inlineStr" {
                            self.set_value_string_crate(&crate::helper::utils::decode_xstring(
                                std::mem::take(&mut string_value),
                            ));
                        }
                    }
                    b"c" => return,
                    _ => (),
                },
                Ok(Event::Eof) => panic!("Error: Could not find {} end element", "c"),
                Err(e) => panic!("Error at position {}: {:?}", reader.buffer_position(), e),
                _ => (),
            }
            buf.clear();
        }
    }

    pub(crate) fn write_to(
        &self,
        writer: &mut Writer<Cursor<Vec<u8>>>,
        shared_string_table: &RwLock<SharedStringTable>,
        stylesheet: &mut Stylesheet,
        formula_shared_list: &HashMap<&u32, (String, Option<String>)>,
    ) {
        let empty_flag_value = self.cell_value.is_empty();
        let empty_flag_style = self.style.is_empty();
        if empty_flag_value && empty_flag_style {
            return;
        }

        // c
        let mut attributes: Vec<(&str, &str)> = Vec::new();
        let coordinate = self.coordinate.to_string();
        attributes.push(("r", &coordinate));
        if self.get_data_type_crate() == "s"
            || self.get_data_type_crate() == "b"
            || self.get_data_type_crate() == "str"
            || self.get_data_type_crate() == "e"
        {
            attributes.push(("t", self.get_data_type_crate()));
        }
        let xf_index_str: String;
        let xf_index = stylesheet.set_style(self.get_style());
        if xf_index > 0 {
            xf_index_str = xf_index.to_string();
            attributes.push(("s", &xf_index_str));
        }

        let cell_meta_index_str = self.cell_meta_index.get_value_string();
        if self.cell_meta_index.has_value() {
            // NOT SUPPORT
            //attributes.push(("cm", &cell_meta_index_str));
        }

        if empty_flag_value {
            write_start_tag(writer, "c", attributes, true);
            return;
        }

        write_start_tag(writer, "c", attributes, false);
        // f
        match &self.cell_value.formula {
            Some(v) => {
                v.write_to(writer, &coordinate, formula_shared_list);
            }
            None => {}
        }

        // v
        if self.cell_value.is_value_empty() {
            write_start_tag(writer, "v", vec![], true);
        } else {
            write_start_tag(writer, "v", vec![], false);

            //todo use typed value
            match self.get_data_type_crate() {
                "s" => {
                    let val_index = shared_string_table
                        .write()
                        .unwrap()
                        .set_cell(self.get_cell_value());
                    write_text_node(writer, val_index.to_string());
                }
                "str" => {
                    write_text_node_conversion(writer, self.get_value());
                }
                "b" => {
                    let upper_value = self.get_value().to_uppercase();
                    let prm = if upper_value == "TRUE" { "1" } else { "0" };
                    write_text_node(writer, prm);
                }
                "e" => {
                    let prm = "#VALUE!";
                    write_text_node(writer, prm);
                }
                _ => write_text_node_conversion(writer, self.get_value()),
            }
            write_end_tag(writer, "v");
        }

        write_end_tag(writer, "c");
    }
}
impl AdjustmentCoordinate for Cell {
    #[inline]
    fn adjustment_insert_coordinate(
        &mut self,
        root_col_num: &u32,
        offset_col_num: &u32,
        root_row_num: &u32,
        offset_row_num: &u32,
    ) {
        self.coordinate.adjustment_insert_coordinate(
            root_col_num,
            offset_col_num,
            root_row_num,
            offset_row_num,
        );
    }

    #[inline]
    fn adjustment_remove_coordinate(
        &mut self,
        root_col_num: &u32,
        offset_col_num: &u32,
        root_row_num: &u32,
        offset_row_num: &u32,
    ) {
        self.coordinate.adjustment_remove_coordinate(
            root_col_num,
            offset_col_num,
            root_row_num,
            offset_row_num,
        );
    }
}
impl AdjustmentCoordinateWith2Sheet for Cell {
    #[inline]
    fn adjustment_insert_coordinate_with_2sheet(
        &mut self,
        self_sheet_name: &str,
        sheet_name: &str,
        root_col_num: &u32,
        offset_col_num: &u32,
        root_row_num: &u32,
        offset_row_num: &u32,
    ) {
        self.cell_value.adjustment_insert_coordinate_with_2sheet(
            self_sheet_name,
            sheet_name,
            root_col_num,
            offset_col_num,
            root_row_num,
            offset_row_num,
        );
    }

    #[inline]
    fn adjustment_remove_coordinate_with_2sheet(
        &mut self,
        self_sheet_name: &str,
        sheet_name: &str,
        root_col_num: &u32,
        offset_col_num: &u32,
        root_row_num: &u32,
        offset_row_num: &u32,
    ) {
        self.cell_value.adjustment_remove_coordinate_with_2sheet(
            self_sheet_name,
            sheet_name,
            root_col_num,
            offset_col_num,
            root_row_num,
            offset_row_num,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_string_that_looks_numeric_stays_string() {
        let mut reader = Reader::from_str(r#"<c r="A1" t="inlineStr"><is><t>0050</t></is></c>"#);
        let cell_start = match reader.read_event().unwrap() {
            Event::Start(event) => event,
            event => panic!("expected cell start event, got {event:?}"),
        };
        let mut cell = Cell::default();
        let mut formula_shared_list = HashMap::new();

        cell.set_attributes(
            &mut reader,
            &cell_start,
            &SharedStringTable::default(),
            &Stylesheet::default(),
            false,
            &mut formula_shared_list,
        );

        assert_eq!(cell.get_value(), "0050");
        assert_eq!(cell.get_formatted_value(), "0050");
        assert_eq!(cell.get_data_type(), "s");
        assert!(cell.get_value_number().is_none());
    }
    fn read_cell(xml: &str) -> Cell {
        let mut reader = Reader::from_str(xml);
        let cell_start = match reader.read_event().unwrap() {
            Event::Start(event) => event,
            event => panic!("expected cell start event, got {event:?}"),
        };
        let mut cell = Cell::default();
        let mut formula_shared_list = HashMap::new();
        cell.set_attributes(
            &mut reader,
            &cell_start,
            &SharedStringTable::default(),
            &Stylesheet::default(),
            false,
            &mut formula_shared_list,
        );
        cell
    }

    #[test]
    fn formula_and_cached_string_keep_escaped_ampersands() {
        let cell =
            read_cell(r#"<c r="C2" t="str"><f>A2&amp;" &amp; "&amp;B2</f><v>R &amp; D</v></c>"#);

        assert_eq!(cell.get_formula(), r#"A2&" & "&B2"#);
        assert_eq!(cell.get_value(), "R & D");
    }

    #[test]
    fn a_boolean_reads_in_either_spelling() {
        for (value, expected) in [
            ("1", "TRUE"),
            ("true", "TRUE"),
            (" 1 ", "TRUE"),
            ("0", "FALSE"),
            ("false", "FALSE"),
        ] {
            let cell = read_cell(&format!(r#"<c r="A1" t="b"><v>{value}</v></c>"#));
            assert_eq!(cell.get_value(), expected, "{value}");
        }
    }

    #[test]
    fn an_iso_date_reads_as_its_serial_number() {
        for (value, expected) in [
            ("2015-03-09", 42072.0),
            ("2015-03-09T12:00:00", 42072.5),
            ("2015-03-09T06:00:00.000Z", 42072.25),
        ] {
            let cell = read_cell(&format!(r#"<c r="A1" t="d"><v>{value}</v></c>"#));
            assert_eq!(cell.get_value_number(), Some(expected), "{value}");
        }
        let cell = read_cell(r#"<c r="A1" t="d"><v>soon</v></c>"#);
        assert_eq!(cell.get_value(), "soon");
    }

    #[test]
    fn cell_text_decodes_its_escaped_characters() {
        let inline = read_cell(r#"<c r="A1" t="inlineStr"><is><t>a_x000D_b</t></is></c>"#);
        assert_eq!(inline.get_value(), "a\rb");
        let cached = read_cell(r#"<c r="A1" t="str"><v>a_x0041_</v></c>"#);
        assert_eq!(cached.get_value(), "aA");
    }

    #[test]
    fn inline_string_nested_in_a_value_keeps_its_text() {
        // Some writers wrap the inline string in <v>. The 2.3.3 reader
        // collected any text in the cell, so these read correctly and must
        // keep doing so.
        let cell = read_cell(r#"<c r="A1" t="inlineStr"><v><is><t>Names</t></is></v></c>"#);

        assert_eq!(cell.get_value(), "Names");
    }

    #[test]
    fn inline_string_keeps_escaped_characters() {
        let cell = read_cell(r#"<c r="A1" t="inlineStr"><is><t>R&amp;D &lt;2025&gt;</t></is></c>"#);

        assert_eq!(cell.get_value(), "R&D <2025>");
    }
}
