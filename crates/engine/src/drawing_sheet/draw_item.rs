// Port of KiCad 10.0.8 common/drawing_sheet/ds_draw_item.cpp and include/drawing_sheet/ds_draw_item.h (the draw items and their plot geometry).
use crate::font::strings::unescape_string;
use crate::font::{Angle, Glyph, HAlign, Metrics, TextAttributes, TextItem, VAlign};
use crate::geom::V2;
use crate::project::drawing_sheet::{Color, HAlign as DsHAlign, VAlign as DsVAlign};

/// The data item that a draw item came from: its index in `DrawingSheet::items` and its index
/// in the repeat run (`DS_DRAW_ITEM_BASE::GetPeer` and `GetIndexInPeer`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Peer {
    pub item: usize,
    pub index: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DrawLine {
    pub peer: Peer,
    pub start: V2,
    pub end: V2,
    pub pen_width: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DrawRect {
    pub peer: Peer,
    pub start: V2,
    pub end: V2,
    pub pen_width: i32,
}

/// Outlines without holes, in internal units.
#[derive(Debug, Clone, PartialEq)]
pub struct DrawPolygons {
    pub peer: Peer,
    pub position: V2,
    pub pen_width: i32,
    pub outlines: Vec<Vec<V2>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DrawText {
    pub peer: Peer,
    pub text: String,
    pub position: V2,
    pub size: V2,
    pub pen_width: i32,
    pub font_face: String,
    pub italic: bool,
    pub bold: bool,
    pub color: Option<Color>,
    pub halign: DsHAlign,
    pub valign: DsVAlign,
    pub angle_degrees: f64,
    pub multiline: bool,
}

/// The image stays in the `DsBitmap` that `peer` names. `position` is the centre of the image.
#[derive(Debug, Clone, PartialEq)]
pub struct DrawBitmap {
    pub peer: Peer,
    pub position: V2,
    pub pixel_width: u32,
    pub pixel_height: u32,
    pub scaling_factor: f64,
    pub size: V2,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DrawItem {
    Line(DrawLine),
    Rect(DrawRect),
    Polygons(DrawPolygons),
    Text(DrawText),
    Bitmap(DrawBitmap),
}

impl DrawItem {
    pub fn peer(&self) -> Peer {
        match self {
            DrawItem::Line(item) => item.peer,
            DrawItem::Rect(item) => item.peer,
            DrawItem::Polygons(item) => item.peer,
            DrawItem::Text(item) => item.peer,
            DrawItem::Bitmap(item) => item.peer,
        }
    }
}

impl DrawText {
    /// The `EDA_TEXT` that `DS_DRAW_ITEM_TEXT` is, with the text unescaped as `GetShownText` does.
    pub fn text_item(&self) -> TextItem {
        TextItem {
            shown_text: unescape_string(&self.text),
            draw_pos: self.position,
            attributes: TextAttributes {
                font_name: self.font_face.clone(),
                halign: match self.halign {
                    DsHAlign::Left => HAlign::Left,
                    DsHAlign::Center => HAlign::Center,
                    DsHAlign::Right => HAlign::Right,
                },
                valign: match self.valign {
                    DsVAlign::Top => VAlign::Top,
                    DsVAlign::Center => VAlign::Center,
                    DsVAlign::Bottom => VAlign::Bottom,
                },
                angle: Angle::from_degrees(self.angle_degrees),
                stroke_width: self.pen_width,
                italic: self.italic,
                bold: self.bold,
                multiline: self.multiline,
                size: self.size,
                ..TextAttributes::default()
            },
        }
    }

    /// The pen width that `PlotDrawingSheet` gives the plotter.
    pub fn plot_pen_width(&self, default_pen_width: i32) -> i32 {
        self.text_item().effective_pen_width(0).max(default_pen_width)
    }

    /// The glyphs that `PlotDrawingSheet` plots for this text.
    pub fn plot_glyphs(&self, default_pen_width: i32) -> Vec<Glyph> {
        let mut item = self.text_item();
        item.attributes.stroke_width = self.plot_pen_width(default_pen_width);
        item.plot_glyphs(0, V2::ZERO, &Metrics::DEFAULT)
    }
}
