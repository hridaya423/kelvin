// Port of KiCad 10.0.8 include/eda_text.h, include/font/text_attributes.h, pcbnew/pcb_text.cpp and pcbnew/pcb_field.cpp (the fields the file format holds).

use crate::geom::V2;
use crate::kiid::Kiid;

use super::layer::{PcbLayerId, F_SILKS};
use super::polyline::LineChain;
use super::trigo::{rotate_point_about, EdaAngle, ANGLE_180, ANGLE_90};
use super::units::mm_to_iu;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HAlign {
    Left = -1,
    Center = 0,
    Right = 1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VAlign {
    Top = -1,
    Center = 0,
    Bottom = 1,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EdaText {
    pub text: String,
    pub pos: V2,
    pub font_name: String,
    pub size: V2,
    pub stroke_width: i32,
    pub angle: EdaAngle,
    pub line_spacing: f64,
    pub h_align: HAlign,
    pub v_align: VAlign,
    pub italic: bool,
    pub bold: bool,
    pub mirrored: bool,
    pub multiline: bool,
    pub keep_upright: bool,
    pub visible: bool,
    pub hyperlink: String,
    pub render_cache: Option<RenderCache>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RenderCache {
    pub text: String,
    pub angle: EdaAngle,
    pub glyphs: Vec<Vec<LineChain>>,
}

impl Default for EdaText {
    fn default() -> EdaText {
        let size = mm_to_iu(1.27);
        EdaText {
            text: String::new(),
            pos: V2::default(),
            font_name: String::new(),
            size: V2 { x: size, y: size },
            stroke_width: 0,
            angle: EdaAngle(0.0),
            line_spacing: 1.0,
            h_align: HAlign::Center,
            v_align: VAlign::Center,
            italic: false,
            bold: false,
            mirrored: false,
            multiline: true,
            keep_upright: false,
            visible: true,
            hyperlink: String::new(),
            render_cache: None,
        }
    }
}

impl EdaText {
    pub fn set_text_size(&mut self, size: V2) {
        let min = mm_to_iu(0.001);
        let max = mm_to_iu(250.0);
        self.size = V2 { x: size.x.clamp(min, max), y: size.y.clamp(min, max) };
    }

    /// `EDA_TEXT::Compare`, with `TEXT_ATTRIBUTES::Compare` first.
    pub fn compare(&self, other: &EdaText) -> i32 {
        if self.font_name != other.font_name {
            return if self.font_name < other.font_name { -1 } else { 1 };
        }
        if self.size.x != other.size.x {
            return self.size.x.wrapping_sub(other.size.x);
        }
        if self.size.y != other.size.y {
            return self.size.y.wrapping_sub(other.size.y);
        }
        if self.stroke_width != other.stroke_width {
            return self.stroke_width.wrapping_sub(other.stroke_width);
        }
        if self.angle.0 != other.angle.0 {
            return if self.angle.0 < other.angle.0 { -1 } else { 1 };
        }
        if self.line_spacing != other.line_spacing {
            return if self.line_spacing < other.line_spacing { -1 } else { 1 };
        }
        if self.h_align != other.h_align {
            return self.h_align as i32 - other.h_align as i32;
        }
        if self.v_align != other.v_align {
            return self.v_align as i32 - other.v_align as i32;
        }
        if self.italic != other.italic {
            return self.italic as i32 - other.italic as i32;
        }
        if self.bold != other.bold {
            return self.bold as i32 - other.bold as i32;
        }
        if self.mirrored != other.mirrored {
            return self.mirrored as i32 - other.mirrored as i32;
        }
        if self.multiline != other.multiline {
            return self.multiline as i32 - other.multiline as i32;
        }
        if self.keep_upright != other.keep_upright {
            return self.keep_upright as i32 - other.keep_upright as i32;
        }
        if self.pos.x != other.pos.x {
            return self.pos.x.wrapping_sub(other.pos.x);
        }
        if self.pos.y != other.pos.y {
            return self.pos.y.wrapping_sub(other.pos.y);
        }
        match self.text.cmp(&other.text) {
            std::cmp::Ordering::Less => -1,
            std::cmp::Ordering::Equal => 0,
            std::cmp::Ordering::Greater => 1,
        }
    }
}

/// `PCB_TEXT`: free text on a board or in a footprint.
#[derive(Debug, Clone, PartialEq)]
pub struct Text {
    pub base: EdaText,
    pub layer: PcbLayerId,
    pub knockout: bool,
    pub locked: bool,
    pub uuid: Kiid,
}

impl Text {
    pub fn new_on_board() -> Text {
        Text { base: EdaText::default(), layer: F_SILKS, knockout: false, locked: false, uuid: Kiid::random() }
    }

    /// `PCB_TEXT( FOOTPRINT* )`.
    pub fn new_in_footprint(fp_pos: V2, fp_layer_is_back: bool) -> Text {
        let mut text = Text::new_on_board();
        text.base.multiline = false;
        text.base.keep_upright = true;
        text.base.pos = fp_pos;
        text.layer = if fp_layer_is_back { super::layer::B_SILKS } else { F_SILKS };
        text
    }

    pub fn rotate(&mut self, centre: V2, angle: EdaAngle) {
        self.base.pos = rotate_point_about(self.base.pos, centre, angle);
        self.base.angle = (self.base.angle + angle).normalized();
    }

    /// `PCB_TEXT::GetDrawRotation`.
    pub fn draw_rotation(&self, in_footprint: bool) -> EdaAngle {
        let mut rotation = self.base.angle;
        if in_footprint && self.base.keep_upright {
            while rotation > ANGLE_90 {
                rotation = rotation - ANGLE_180;
            }
            while rotation <= -ANGLE_90 {
                rotation = rotation + ANGLE_180;
            }
            rotation
        } else {
            rotation.normalized()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldId {
    User = 0,
    Reference = 1,
    Value = 2,
    Footprint = 3,
    Datasheet = 4,
    Description = 5,
}

/// `PCB_FIELD`: a footprint property.
#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub text: Text,
    pub id: FieldId,
    pub ordinal: i32,
    pub name: String,
}

impl Field {
    pub fn is_mandatory(&self) -> bool {
        matches!(self.id, FieldId::Reference | FieldId::Value | FieldId::Footprint | FieldId::Datasheet | FieldId::Description)
    }

    /// `PCB_FIELD::GetCanonicalName`.
    pub fn canonical_name(&self) -> String {
        match self.id {
            FieldId::Reference => "Reference".into(),
            FieldId::Value => "Value".into(),
            FieldId::Footprint => "Footprint".into(),
            FieldId::Datasheet => "Datasheet".into(),
            FieldId::Description => "Description".into(),
            FieldId::User if self.name.is_empty() => format!("Field{}", self.ordinal),
            FieldId::User => self.name.clone(),
        }
    }
}
