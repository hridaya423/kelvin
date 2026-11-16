// Port of KiCad 10.0.8 common/font/outline_font.cpp.
use super::attributes::{Metrics, TextStyle};
use super::geometry::Angle;
use super::glyph::Glyph;
use super::stroke::TextRun;
use crate::geom::V2;

pub struct OutlineFont;

impl OutlineFont {
    pub fn load(_name: &str, _bold: bool, _italic: bool) -> Option<OutlineFont> {
        None
    }

    pub fn interline(&self, glyph_height: f64, metrics: &Metrics) -> f64 {
        metrics.interline(glyph_height)
    }

    pub fn super_sub_size_multiplier(&self) -> f64 {
        0.64
    }

    pub fn super_sub_baseline_offset(&self, _style: TextStyle) -> f64 {
        0.0
    }

    #[allow(clippy::too_many_arguments)]
    pub fn get_text_as_glyphs(&self, _glyphs: Option<&mut Vec<Glyph>>, _text: &str, _size: V2, _position: V2, _angle: Angle, _mirror: bool, _origin: V2, _style: TextStyle) -> TextRun {
        unimplemented!()
    }
}
