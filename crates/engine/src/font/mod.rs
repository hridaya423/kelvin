pub mod attributes;
pub mod bezier;
pub mod fontconfig;
mod ft_outline;
pub mod geometry;
pub mod glyph;
pub mod layout;
pub mod markup;
pub mod outline;
pub mod strings;
pub mod stroke;
pub mod text;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

pub use attributes::{HAlign, Metrics, TextAttributes, TextStyle, VAlign};
pub use geometry::{Angle, Box2I, V2D};
pub use glyph::{Glyph, OutlineGlyph, Polygon, StrokeGlyph};
pub use layout::Font;
pub use text::TextItem;

pub const KICAD_FONT_NAME: &str = "KiCad Font";

/// The name that `EDA_TEXT::SetFontProp` stores: the face name when an outline font loads, else the stroke font name.
pub fn resolved_font_name(name: &str, bold: bool, italic: bool) -> String {
    match get_font(name, bold, italic, &[]) {
        Font::Outline(_) => name.to_string(),
        Font::Stroke(_) => KICAD_FONT_NAME.to_string(),
    }
}

/// The choices of the `Font` property: the family names of the system fonts, behind the stroke font and, in eeschema, the default font.
pub fn font_choices(eeschema: bool) -> Vec<String> {
    let mut names = Vec::new();
    if eeschema {
        names.push("Default Font".to_string());
    }
    names.push(KICAD_FONT_NAME.to_string());
    names.extend(fontconfig::list_fonts(&[]));
    names
}

type FontKey = (String, bool, bool);

pub fn get_font(name: &str, bold: bool, italic: bool, embedded_files: &[PathBuf]) -> Font {
    if name.is_empty() || name.starts_with(KICAD_FONT_NAME) {
        return Font::Stroke(stroke::StrokeFont::default_font());
    }
    static CACHE: OnceLock<Mutex<HashMap<FontKey, Font>>> = OnceLock::new();
    let mut cache = CACHE.get_or_init(Default::default).lock().expect("font cache lock");
    cache
        .entry((name.to_string(), bold, italic))
        .or_insert_with(|| match outline::OutlineFont::load(name, bold, italic, embedded_files) {
            Some(font) => Font::Outline(Arc::new(font)),
            None => Font::Stroke(stroke::StrokeFont::default_font()),
        })
        .clone()
}
