// Port of KiCad 10.0.8 common/plotters/PDF_plotter.cpp (the drawing and text functions of PDF_PLOTTER).

use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::font::layout::Placement;
use crate::font::markup::{self, Node, NodeKind};
use crate::font::outline::{EmbeddingPermission, OutlineFont};
use crate::font::{Angle, Font, Metrics, TextAttributes, TextStyle};
use crate::geom::box2::Box2I;
use crate::geom::eda_angle::EdaAngle;
use crate::geom::shape_line_chain::ShapeLineChain;
use crate::geom::shape_poly_set::ShapePolySet;
use crate::geom::shape_rect::ShapeRect;
use crate::geom::trigo::rotate_point;
use crate::geom::util::ki_round;
use crate::geom::{V2, V2D};
use crate::sch::common::LineStyle;
use crate::settings::color4d::Color4d;

use super::fmt::{f6, general, shortest, write_fixed};
use super::pdf_outline_font::{PdfOutlineFontManager, PdfOutlineFontRun};
use super::pdf_stroke_font::{PDF_STROKE_FONT_X_OFFSET, PDF_STROKE_FONT_Y_OFFSET, PdfStrokeFontManager};
use super::plotter::{FillT, HAlign, PlotData, PlotFormat, PlotImage, Plotter, PlotterBase, TextSpec, VAlign, clamp_to_i32};
use super::ps::{TextParameters, compute_text_parameters};
use super::pslike::{self, PsLike};
use super::{DO_NOT_SET_LINE_WIDTH, USE_DEFAULT_LINE_WIDTH};

const ITALIC_TILT: f64 = crate::font::attributes::ITALIC_TILT;

pub(super) struct OutlineNode {
    pub action_handle: i32,
    pub title: String,
    pub entry_handle: i32,
    pub children: Vec<usize>,
}

struct OverbarInfo {
    start_pos: V2,
    end_pos: V2,
    font_size: V2,
    is_outline: bool,
    v_align: VAlign,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct UserBox {
    pub origin: V2D,
    pub size: V2D,
}

impl UserBox {
    pub fn new(origin: V2D, end: V2D) -> UserBox {
        UserBox { origin, size: V2D { x: end.x - origin.x, y: end.y - origin.y } }
    }

    pub fn left(&self) -> f64 {
        self.origin.x
    }

    pub fn top(&self) -> f64 {
        self.origin.y
    }

    pub fn right(&self) -> f64 {
        self.origin.x + self.size.x
    }

    pub fn bottom(&self) -> f64 {
        self.origin.y + self.size.y
    }
}

pub(super) enum Deferred {
    Stream(crate::threads::Pending<Vec<u8>>),
    Length(usize),
}

pub(super) struct StrokeWord {
    pub(super) units: Vec<u16>,
    pub(super) width: i32,
    pub(super) size: V2,
    pub(super) bold: bool,
    pub(super) italic: bool,
    pub(super) font_size: f64,
}

#[derive(Default)]
pub(super) struct Recording {
    pub(super) words: Vec<(usize, StrokeWord)>,
    pub(super) gap: Gap,
    pub(super) needs_document: bool,
}

#[derive(Default, Clone, Copy)]
pub(super) struct Gap {
    pub(super) at: usize,
    pub(super) width_before: i32,
    pub(super) width_after: i32,
}

pub struct DetachedPage {
    pub(super) gap: Gap,
    pub(super) body: Vec<u8>,
    pub(super) words: Vec<(usize, StrokeWord)>,
    pub(super) hyperlinks: Vec<(Box2I, String)>,
    pub(super) hyperlink_menus: Vec<(Box2I, Vec<String>)>,
    pub(super) bookmarks: BTreeMap<Vec<u16>, (String, Vec<(Box2I, String)>)>,
}

pub struct PdfPlotter {
    pub(super) recording: Option<Recording>,
    pub base: PlotterBase,
    pub output: Vec<u8>,
    pub(super) deferred: Vec<(usize, Deferred)>,
    pub plot_scale_adj_x: f64,
    pub plot_scale_adj_y: f64,
    pub creation_date: String,
    pub resolve_uri: Box<dyn Fn(&str) -> String>,
    pub(super) page_tree_handle: i32,
    pub(super) font_res_dict_handle: i32,
    pub(super) img_res_dict_handle: i32,
    pub(super) js_names_handle: i32,
    pub(super) page_handles: Vec<i32>,
    pub(super) page_stream_handle: i32,
    pub(super) stream_length_handle: i32,
    pub(super) in_stream: bool,
    pub(super) page_name: String,
    pub(super) parent_page_name: String,
    pub(super) xref_table: Vec<usize>,
    pub(super) page_numbers: Vec<String>,
    pub(super) hyperlinks_in_page: Vec<(Box2I, String)>,
    pub(super) hyperlink_menus_in_page: Vec<(Box2I, Vec<String>)>,
    pub(super) hyperlink_handles: BTreeMap<i32, (UserBox, String)>,
    pub(super) hyperlink_menu_handles: BTreeMap<i32, (UserBox, Vec<String>)>,
    pub(super) bookmarks_in_page: BTreeMap<Vec<u16>, (String, Vec<(Box2I, String)>)>,
    pub(super) image_handles: BTreeMap<i32, PlotImage>,
    pub(super) outline_nodes: Vec<OutlineNode>,
    pub(super) total_outline_nodes: i32,
    pub(super) stroke_fonts: PdfStrokeFontManager,
    pub(super) outline_fonts: PdfOutlineFontManager,
    pub export_3d_mode: bool,
    pub(super) model_3d_handle: i32,
}

pub fn encode_double(value: f64) -> String {
    let mut out = String::with_capacity(16);
    write_double(&mut out, value);
    out
}

pub fn write_double(out: &mut String, value: f64) {
    let magnitude = value.abs();
    if !(0.0001..100_000.0).contains(&magnitude) {
        out.push_str(&encode_double_general(value));
        return;
    }
    let mut exponent: i32 = match magnitude {
        m if m >= 10_000.0 => 4,
        m if m >= 1_000.0 => 3,
        m if m >= 100.0 => 2,
        m if m >= 10.0 => 1,
        m if m >= 1.0 => 0,
        m if m >= 0.1 => -1,
        m if m >= 0.01 => -2,
        m if m >= 0.001 => -3,
        _ => -4,
    };
    let start = out.len();
    loop {
        out.truncate(start);
        write_fixed(out, value, (5 - exponent) as usize);
        let text = out[start..].strip_prefix('-').unwrap_or(&out[start..]);
        let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
        let rounded_exponent = if whole != "0" { whole.len() as i32 - 1 } else { -(fraction.bytes().take_while(|&b| b == b'0').count() as i32 + 1) };
        if rounded_exponent > exponent {
            exponent += 1;
            continue;
        }
        break;
    }
    if out[start..].contains('.') {
        let kept = start + out[start..].trim_end_matches('0').trim_end_matches('.').len();
        out.truncate(kept);
    }
}

fn encode_double_general(value: f64) -> String {
    let mut buf = general(value, 6);
    if buf.contains(['e', 'E']) {
        buf = format!("{value:.10}");
    }
    if buf.contains('.') {
        while buf.len() > 1 && buf.ends_with('0') {
            buf.pop();
        }
        if buf.ends_with('.') {
            buf.pop();
        }
    }
    if buf == "-0" {
        buf = "0".to_string();
    }
    buf
}

pub fn encode_string(text: &str) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    if units.iter().all(|&unit| unit < 0x7F) {
        let mut result = String::from("(");
        for &unit in &units {
            let c = unit as u8 as char;
            if matches!(c, '(' | ')' | '\\') {
                result.push('\\');
            }
            result.push(c);
        }
        result.push(')');
        result
    } else {
        let mut result = String::from("<FEFF");
        for unit in units {
            result.push_str(&format!("{unit:04X}"));
        }
        result.push('>');
        result
    }
}

pub fn encode_byte_string(bytes: &[u8]) -> String {
    let mut result = String::with_capacity(bytes.len() * 4 + 2);
    result.push('(');
    for &byte in bytes {
        if matches!(byte, b'(' | b')' | b'\\') {
            result.push('\\');
            result.push(byte as char);
        } else if !(32..=126).contains(&byte) {
            result.push_str(&format!("\\{byte:03o}"));
        } else {
            result.push(byte as char);
        }
    }
    result.push(')');
    result
}

fn to_v2i(v: V2D) -> V2 {
    V2::new(clamp_to_i32(v.x), clamp_to_i32(v.y))
}

fn rotated(mut v: V2, angle: EdaAngle) -> V2 {
    rotate_point(&mut v, angle);
    v
}

fn space_tokens(text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    for c in text.chars() {
        current.push(c);
        if c == ' ' {
            tokens.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

struct WordContext<'a> {
    orient: EdaAngle,
    mirrored: bool,
    width: i32,
    font: &'a Font,
    v_justify: VAlign,
}

impl PdfPlotter {
    pub fn new() -> PdfPlotter {
        PdfPlotter {
            base: PlotterBase::default(),
            output: Vec::new(),
            deferred: Vec::new(),
            plot_scale_adj_x: 1.0,
            plot_scale_adj_y: 1.0,
            creation_date: String::new(),
            resolve_uri: Box::new(|uri| uri.to_string()),
            page_tree_handle: 0,
            font_res_dict_handle: 0,
            img_res_dict_handle: 0,
            js_names_handle: 0,
            page_handles: Vec::new(),
            page_stream_handle: -1,
            stream_length_handle: 0,
            in_stream: false,
            page_name: String::new(),
            parent_page_name: String::new(),
            xref_table: Vec::new(),
            page_numbers: Vec::new(),
            hyperlinks_in_page: Vec::new(),
            hyperlink_menus_in_page: Vec::new(),
            hyperlink_handles: BTreeMap::new(),
            hyperlink_menu_handles: BTreeMap::new(),
            bookmarks_in_page: BTreeMap::new(),
            image_handles: BTreeMap::new(),
            recording: None,
            outline_nodes: Vec::new(),
            total_outline_nodes: 0,
            stroke_fonts: PdfStrokeFontManager::default(),
            outline_fonts: PdfOutlineFontManager::default(),
            export_3d_mode: false,
            model_3d_handle: -1,
        }
    }

    fn dev(&self, pos: V2) -> V2D {
        self.base.user_to_device_coordinates(pos)
    }

    fn emit_path(&mut self, path: &[V2D], fill: FillT, width: i32) {
        if path.len() <= 1 {
            return;
        }
        let mut s = String::with_capacity(path.len() * 24 + 8);
        write_double(&mut s, path[0].x);
        s.push(' ');
        write_double(&mut s, path[0].y);
        s.push_str(" m ");
        for point in &path[1..] {
            write_double(&mut s, point.x);
            s.push(' ');
            write_double(&mut s, point.y);
            s.push_str(" l ");
        }
        s.push_str(if fill == FillT::NoFill {
            "S\n"
        } else if width == 0 {
            "h f\n"
        } else {
            "b\n"
        });
        self.base.write(&s);
    }

    fn arc_path(&self, center: V2D, start_angle: EdaAngle, angle: EdaAngle, radius: f64) -> Vec<V2D> {
        let mut path = Vec::new();
        let mut start_angle = -start_angle;
        let mut end_angle = start_angle - angle;
        let delta = EdaAngle::degrees(5.0);
        if start_angle > end_angle {
            std::mem::swap(&mut start_angle, &mut end_angle);
        }
        let point = |a: EdaAngle| V2::new(ki_round(center.x + radius * (-a).cos()), ki_round(center.y + radius * (-a).sin()));
        path.push(self.dev(point(start_angle)));
        let mut ii = start_angle + delta;
        while ii < end_angle {
            path.push(self.dev(point(ii)));
            ii += delta;
        }
        path.push(self.dev(point(end_angle)));
        path
    }

    fn cursor_advance_x(font: &Font, text: &str, size: V2, style: TextStyle) -> i32 {
        let placement = Placement { size, angle: Angle::ZERO, mirror: false, origin: V2::ZERO };
        font.get_text_as_glyphs(None, text, &placement, V2::ZERO, style).next.x
    }

    #[allow(clippy::too_many_arguments)]
    fn pdf_text(
        &mut self,
        pos: V2,
        color: &Color4d,
        text: &str,
        orient: EdaAngle,
        size: V2,
        h_justify: HAlign,
        v_justify: VAlign,
        width: i32,
        italic: bool,
        bold: bool,
        font: Option<Font>,
        metrics: &Metrics,
    ) {
        if size.x == 0 || size.y == 0 {
            return;
        }
        let evaluated = crate::text_eval::evaluate_expressions(text);
        let text: &str = &evaluated;
        let font = font.unwrap_or_else(|| crate::font::get_font(&self.base.render_settings.default_font, false, false, &[]));
        if let Font::Outline(outline) = &font
            && !matches!(outline.get_embedding_permission(), EmbeddingPermission::Installable | EmbeddingPermission::Editable)
        {
            self.phantom_outline_text(pos, color, text, orient, size, h_justify, v_justify, width, italic, bold, &font, metrics);
            return;
        }
        self.set_color(color);
        self.set_current_line_width(width, None);
        let t_size = V2::new(size.x.abs(), size.y.abs());
        let mirrored = size.x < 0;
        let mut width = width;
        if width == 0 && bold {
            width = crate::font::text::pen_size_for_bold(t_size.x.min(t_size.y));
        }
        if width < 0 {
            width = -width;
        }
        let start = if font.is_stroke() {
            let attrs = TextAttributes { size: t_size, stroke_width: width, halign: h_justify, valign: v_justify, bold, italic, ..TextAttributes::default() };
            let mut draw_offset = font.get_aligned_draw_position(text, V2::ZERO, &attrs, metrics);
            if mirrored {
                draw_offset.x = -draw_offset.x;
            }
            pos + rotated(draw_offset, orient)
        } else {
            let mut full_box = font.string_boundary_limits(text, t_size, width, bold, italic, metrics);
            if mirrored {
                full_box.x = -full_box.x;
            }
            let box_x = rotated(V2::new(full_box.x, 0), orient);
            let box_y = rotated(V2::new(0, full_box.y), orient);
            let mut start = pos;
            match h_justify {
                HAlign::Center => start = start - box_x / 2.0,
                HAlign::Right => start = start - box_x,
                HAlign::Left => {}
            }
            match v_justify {
                VAlign::Center => start = start + box_y / 2.0,
                VAlign::Top => start = start + box_y,
                VAlign::Bottom => {}
            }
            start
        };
        let tree = markup::parse(text);
        let context = WordContext { orient, mirrored, width, font: &font, v_justify };
        let mut overbars = Vec::new();
        self.render_markup_node(&tree, start, t_size, bold, italic, TextStyle(0), &context, &mut overbars);
        self.draw_overbars(&overbars, orient, metrics);
    }

    fn render_word(&mut self, word: &str, position: V2, size: V2, bold: bool, italic: bool, style: TextStyle, ctx: &WordContext) -> V2 {
        if word.is_empty() {
            return position;
        }
        let mut metrics_style = 0;
        if bold {
            metrics_style |= TextStyle::BOLD;
        }
        if italic {
            metrics_style |= TextStyle::ITALIC;
        }
        let metrics_style = TextStyle(metrics_style);
        let advance = |text: &str| {
            let mut v = V2::new(Self::cursor_advance_x(ctx.font, text, size, metrics_style), 0);
            if ctx.mirrored {
                v.x = -v.x;
            }
            rotated(v, ctx.orient)
        };
        if word == " " {
            return position + advance(" ");
        }
        if word.contains('\t') {
            let mut prefix = String::new();
            let mut segment = String::new();
            for c in word.chars() {
                if c == '\t' {
                    if !segment.is_empty() {
                        self.render_word(&segment, position + advance(&prefix), size, bold, italic, style, ctx);
                        prefix.push_str(&segment);
                        segment.clear();
                    }
                    prefix.push(c);
                } else {
                    segment.push(c);
                }
            }
            if !segment.is_empty() {
                self.render_word(&segment, position + advance(&prefix), size, bold, italic, style, ctx);
            }
            return position + advance(word);
        }
        let mut ink_pos = position;
        if style.subscript() || style.superscript() {
            let offset = V2::new(0, ki_round(size.y as f64 * ctx.font.super_sub_baseline_offset(style)));
            ink_pos = ink_pos + rotated(offset, ctx.orient);
        }
        let params = compute_text_parameters(&self.base, ink_pos, word, ctx.orient, size, ctx.mirrored, HAlign::Left, VAlign::Bottom, ctx.width, italic);
        let next_pos = position + advance(word);
        if let Font::Outline(font) = ctx.font {
            if let Some(recording) = &mut self.recording {
                recording.needs_document = true;
                return next_pos;
            }
            let want_italic = italic || style.italic();
            let want_bold = bold || style.bold();
            let runs = self.outline_fonts.encode_string(word, font, want_italic, want_bold);
            if !runs.is_empty() {
                self.write_outline_runs(&runs, font, size, style, want_italic, want_bold, &params, ctx);
            }
            return next_pos;
        }
        let units: Vec<u16> = word.encode_utf16().collect();
        let [ctm_a, ctm_b, ctm_c, ctm_d, ctm_e, ctm_f] = params.ctm;
        let dev_size = self.base.user_to_device_size_v(size);
        let font_size = dev_size.y;
        let (mut adj_c, mut adj_d) = (ctm_c, ctm_d);
        if italic {
            let mut tilt = -ITALIC_TILT;
            if params.widening_factor < 0.0 {
                tilt = -tilt;
            }
            adj_c -= ctm_a * tilt;
            adj_d -= ctm_b * tilt;
        }
        let x_cancel_dev = PDF_STROKE_FONT_X_OFFSET * dev_size.x;
        let y_cancel_dev = PDF_STROKE_FONT_Y_OFFSET * dev_size.y;
        let x_sign = if params.widening_factor < 0.0 { -1.0 } else { 1.0 };
        let adj_ctm_e = ctm_e - y_cancel_dev * adj_c - x_sign * x_cancel_dev * ctm_a;
        let adj_ctm_f = ctm_f - y_cancel_dev * adj_d - x_sign * x_cancel_dev * ctm_b;
        let tz_factor = if params.widening_factor < 0.0 { -100.0 } else { 100.0 };
        let mut s = format!(
            "q {} {} {} {} {} {} cm BT 0 Tr {} Tz ",
            f6(ctm_a),
            f6(ctm_b),
            f6(adj_c),
            f6(adj_d),
            f6(adj_ctm_e),
            f6(adj_ctm_f),
            encode_double(tz_factor)
        );
        let word = StrokeWord { units, width: ctx.width, size, bold, italic, font_size };
        match &mut self.recording {
            Some(recording) => {
                self.base.write(&s);
                recording.words.push((self.base.out.len(), word));
                self.base.write("ET\nQ\n");
            }
            None => {
                self.push_stroke_runs(&word, &mut s);
                s.push_str("ET\nQ\n");
                self.base.write(&s);
            }
        }
        next_pos
    }

    pub(super) fn push_stroke_runs(&mut self, word: &StrokeWord, out: &mut String) {
        for run in self.stroke_fonts.encode_string(&word.units, word.width, word.size.x, word.size.y, word.bold, word.italic) {
            let subset = self.stroke_fonts.subset(run.subset);
            let _ = write!(out, "{} {} Tf {} Tj ", subset.resource_name(), encode_double(word.font_size), encode_byte_string(&run.bytes));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn write_outline_runs(&mut self, runs: &[PdfOutlineFontRun], font: &OutlineFont, size: V2, style: TextStyle, want_italic: bool, want_bold: bool, params: &TextParameters, ctx: &WordContext) {
        let alignment_multiplier = match ctx.v_justify {
            VAlign::Center => 2.0,
            VAlign::Top => 4.0,
            VAlign::Bottom => 1.0,
        };
        let mut line_height = self.base.user_to_device_size_v(size).y;
        if style.subscript() || style.superscript() {
            line_height /= font.super_sub_size_multiplier();
        }
        let baseline_adjustment = line_height * 0.17 * alignment_multiplier;
        let [ctm_a, ctm_b, ctm_c, ctm_d, ctm_e, ctm_f] = params.ctm;
        let angle_rad = ctx.orient.as_radians();
        let adjusted_ctm_e = ctm_e - baseline_adjustment * angle_rad.sin();
        let adjusted_ctm_f = ctm_f + baseline_adjustment * angle_rad.cos();
        let (mut syn_a, mut syn_b, mut syn_c, mut syn_d) = (ctm_a, ctm_b, ctm_c, ctm_d);
        let real_italic_face = font.is_italic() && !font.is_fake_italic();
        let mut applied_tilt = None;
        if want_italic && !real_italic_face {
            let tilt = if params.widening_factor < 0.0 { -ITALIC_TILT } else { ITALIC_TILT };
            syn_c = ctm_c + tilt * syn_a;
            syn_d = ctm_d + tilt * syn_b;
            applied_tilt = Some(tilt);
        }
        if want_bold && !font.is_bold() {
            syn_a *= 1.03;
            syn_b *= 1.03;
        }
        let mut s = String::new();
        if let Some(tilt) = applied_tilt {
            s.push_str(&format!("% syn-italic tilt={} a={} b={} c={} d={}\n", shortest(tilt), shortest(syn_a), shortest(syn_b), shortest(syn_c), shortest(syn_d)));
        }
        s.push_str(&format!(
            "q {} {} {} {} {} {} cm BT 0 Tr {} Tz ",
            f6(syn_a),
            f6(syn_b),
            f6(syn_c),
            f6(syn_d),
            f6(adjusted_ctm_e),
            f6(adjusted_ctm_f),
            encode_double(params.widening_factor * 100.0)
        ));
        for run in runs {
            s.push_str(&format!("{} {} Tf <", self.outline_fonts.subset(run.subset).resource_name(), encode_double(params.height_factor)));
            for cid in &run.cids {
                s.push_str(&format!("{cid:04X}"));
            }
            s.push_str("> Tj ");
        }
        s.push_str("ET\nQ\n");
        self.base.write(&s);
    }

    #[allow(clippy::too_many_arguments)]
    fn phantom_outline_text(&mut self, pos: V2, color: &Color4d, text: &str, orient: EdaAngle, size: V2, h_justify: HAlign, v_justify: VAlign, width: i32, italic: bool, bold: bool, font: &Font, metrics: &Metrics) {
        let font_name = match (italic, bold) {
            (true, true) => "/KicadFontBI",
            (true, false) => "/KicadFontI",
            (false, true) => "/KicadFontB",
            (false, false) => "/KicadFont",
        };
        let t_size = V2::new(size.x.abs(), size.y.abs());
        let mirrored = size.x < 0;
        self.set_color(color);
        self.set_current_line_width(width, None);
        let mut full_box = font.string_boundary_limits(text, t_size, width, bold, italic, metrics);
        if mirrored {
            full_box.x = -full_box.x;
        }
        let box_x = rotated(V2::new(full_box.x, 0), orient);
        let box_y = rotated(V2::new(0, full_box.y), orient);
        let mut word_pos = pos;
        match h_justify {
            HAlign::Center => word_pos = word_pos - box_x / 2.0,
            HAlign::Right => word_pos = word_pos - box_x,
            HAlign::Left => {}
        }
        match v_justify {
            VAlign::Center => word_pos = word_pos + box_y / 2.0,
            VAlign::Top => word_pos = word_pos + box_y,
            VAlign::Bottom => {}
        }
        for word in space_tokens(text) {
            let params = compute_text_parameters(&self.base, word_pos, &word, orient, t_size, mirrored, HAlign::Left, VAlign::Bottom, width, italic);
            let mut bbox = V2::new(font.string_boundary_limits(&word, t_size, width, bold, italic, metrics).x, 0);
            if mirrored {
                bbox.x = -bbox.x;
            }
            word_pos = word_pos + rotated(bbox, orient);
            if word.trim().is_empty() {
                continue;
            }
            let [a, b, c, d, e, f] = params.ctm;
            let s = format!(
                "q {} {} {} {} {} {} cm BT {} {} Tf 3 Tr {} Tz {} Tj ET\nQ\n",
                f6(a),
                f6(b),
                f6(c),
                f6(d),
                f6(e),
                f6(f),
                font_name,
                general(params.height_factor, 6),
                general(params.widening_factor * 100.0, 6),
                encode_string(&word)
            );
            self.base.write(&s);
        }
        let spec = TextSpec { orient, size, h_justify, v_justify, pen_width: width, italic, bold, multiline: true, font: Some(font.clone()), metrics };
        super::plotter::base_text(self, pos, color, text, &spec, None);
    }

    #[allow(clippy::too_many_arguments)]
    fn render_markup_node(
        &mut self,
        node: &Node,
        position: V2,
        base_size: V2,
        base_bold: bool,
        base_italic: bool,
        text_style: TextStyle,
        ctx: &WordContext,
        overbars: &mut Vec<OverbarInfo>,
    ) -> V2 {
        let mut next_position = position;
        let mut current_style = text_style;
        let mut current_size = base_size;
        let mut draw_overbar = false;
        if !node.is_root() {
            if matches!(node.kind, NodeKind::Subscript | NodeKind::Superscript) {
                current_style = current_style.with(if node.kind == NodeKind::Subscript { TextStyle::SUBSCRIPT } else { TextStyle::SUPERSCRIPT });
                let scale = ctx.font.super_sub_size_multiplier();
                current_size = V2::new(ki_round(base_size.x as f64 * scale), ki_round(base_size.y as f64 * scale));
            }
            if node.kind == NodeKind::Overbar {
                draw_overbar = true;
            }
            if node.has_content() {
                for word in space_tokens(node.text()) {
                    next_position = self.render_word(
                        &word,
                        next_position,
                        current_size,
                        base_bold || current_style.bold(),
                        base_italic || current_style.italic(),
                        current_style,
                        ctx,
                    );
                }
            }
        }
        for child in &node.children {
            let start_pos = next_position;
            next_position = self.render_markup_node(child, next_position, current_size, base_bold, base_italic, current_style, ctx, overbars);
            if draw_overbar {
                overbars.push(OverbarInfo { start_pos, end_pos: next_position, font_size: current_size, is_outline: ctx.font.is_outline(), v_align: ctx.v_justify });
            }
        }
        next_position
    }

    fn draw_overbars(&mut self, overbars: &[OverbarInfo], orient: EdaAngle, metrics: &Metrics) {
        for overbar in overbars {
            let mut dir = V2D { x: (overbar.end_pos.x - overbar.start_pos.x) as f64, y: (overbar.end_pos.y - overbar.start_pos.y) as f64 };
            let mut len = dir.x.hypot(dir.y);
            if len <= 1e-6 {
                let ang = orient.as_radians();
                dir = V2D { x: ang.cos(), y: ang.sin() };
                len = 1.0;
            }
            dir.x /= len;
            dir.y /= len;
            let nrm = V2D { x: -dir.y, y: dir.x };
            let mut bar_offset = metrics.overbar_vertical_position(overbar.font_size.y as f64);
            bar_offset += overbar.font_size.y as f64 * if overbar.is_outline { 0.16 } else { 0.32 };
            let align_mult = match overbar.v_align {
                VAlign::Center if overbar.is_outline => 2.0,
                VAlign::Top if overbar.is_outline => 4.0,
                _ => 1.0,
            };
            if align_mult > 1.0 {
                bar_offset += (align_mult - 1.0) * (0.17 * overbar.font_size.y as f64);
            }
            let bar_trim = overbar.font_size.x as f64 * 0.1;
            let off_vec = V2D { x: -bar_offset * nrm.x, y: -bar_offset * nrm.y };
            let mut start = V2D { x: overbar.start_pos.x as f64, y: overbar.start_pos.y as f64 };
            let mut end = V2D { x: overbar.end_pos.x as f64, y: overbar.end_pos.y as f64 };
            start.x += dir.x * bar_trim + off_vec.x;
            start.y += dir.y * bar_trim + off_vec.y;
            end.x -= dir.x * bar_trim - off_vec.x;
            end.y -= dir.y * bar_trim - off_vec.y;
            self.move_to(V2::new(ki_round(start.x), ki_round(start.y)));
            self.line_to(V2::new(ki_round(end.x), ki_round(end.y)));
            self.pen_finish();
        }
    }
}

impl Default for PdfPlotter {
    fn default() -> PdfPlotter {
        PdfPlotter::new()
    }
}

impl PsLike for PdfPlotter {
    fn emit_set_rgb_color(&mut self, r: f64, g: f64, b: f64, a: f64) {
        let (mut r, mut g, mut b) = (r, g, b);
        if a < 1.0 {
            r = (r * a) + (1.0 - a);
            g = (g * a) + (1.0 - a);
            b = (b * a) + (1.0 - a);
        }
        let (r, g, b) = (encode_double(r), encode_double(g), encode_double(b));
        let line = format!("{r} {g} {b} rg {r} {g} {b} RG\n");
        self.base.write(&line);
    }
}

impl Plotter for PdfPlotter {
    fn base(&self) -> &PlotterBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut PlotterBase {
        &mut self.base
    }

    fn plotter_type(&self) -> PlotFormat {
        PlotFormat::Pdf
    }

    fn start_plot(&mut self, page_number: &str) -> bool {
        self.start_plot_named(page_number, "")
    }

    fn end_plot(&mut self) -> bool {
        self.end_plot_document()
    }

    fn set_viewport(&mut self, offset: V2, ius_per_decimil: f64, scale: f64, mirror: bool) {
        self.base.plot_mirror = mirror;
        self.base.plot_offset = offset;
        self.base.plot_scale = scale;
        self.base.ius_per_decimil = ius_per_decimil;
        self.base.iu_per_device_unit = 1.0 / ius_per_decimil;
    }

    fn set_current_line_width(&mut self, width: i32, _data: PlotData) {
        let width = match width {
            DO_NOT_SET_LINE_WIDTH => return,
            USE_DEFAULT_LINE_WIDTH => self.base.render_settings.default_pen_width,
            width => width,
        };
        let width = if width == 0 { 1 } else { width };
        if width != self.base.current_pen_width {
            let line = format!("{} w\n", encode_double(self.base.user_to_device_size(width as f64)));
            self.base.write(&line);
        }
        self.base.current_pen_width = width;
    }

    fn set_color(&mut self, color: &Color4d) {
        pslike::set_color(self, color);
    }

    fn set_dash(&mut self, line_width: i32, line_style: LineStyle) {
        let b = &self.base;
        let (dash, gap, dot) = (b.dash_mark_len_iu(line_width) as i32, b.dash_gap_len_iu(line_width) as i32, b.dot_mark_len_iu(line_width) as i32);
        let pattern: Vec<i32> = match line_style {
            LineStyle::Dash => vec![dash, gap],
            LineStyle::Dot => vec![dot, gap],
            LineStyle::DashDot => vec![dash, gap, dot, gap],
            LineStyle::DashDotDot => vec![dash, gap, dot, gap, dot, gap],
            LineStyle::Default | LineStyle::Solid => Vec::new(),
        };
        if pattern.iter().all(|&v| v == 0) {
            self.base.write("[] 0 d\n");
            return;
        }
        let joined: Vec<String> = pattern.iter().map(i32::to_string).collect();
        let line = format!("[{}] 0 d\n", joined.join(" "));
        self.base.write(&line);
    }

    fn rect(&mut self, p1: V2, p2: V2, fill: FillT, width: i32, corner_radius: i32) {
        if fill == FillT::NoFill && width == 0 {
            return;
        }
        self.set_current_line_width(width, None);
        if corner_radius > 0 {
            let mut bbox = Box2I::from_size(p1, V2::new(p2.x - p1.x, p2.y - p1.y));
            bbox.normalize();
            let mut rect = ShapeRect::from_box(&bbox);
            rect.set_radius(corner_radius);
            self.plot_poly_chain(&rect.outline(), fill, width, None);
            return;
        }
        let size = p2 - p1;
        if size.x == 0 && size.y == 0 {
            self.move_to(p1);
            self.finish_to(p1);
            return;
        }
        if size.x.abs().min(size.y.abs()) < width {
            let corners = [p1, V2::new(p2.x, p1.y), p2, V2::new(p1.x, p2.y), p1];
            self.plot_poly(&corners, fill, width, None);
            return;
        }
        let p1_dev = self.dev(p1);
        let p2_dev = self.dev(p2);
        let paint_op = if fill == FillT::NoFill {
            'S'
        } else if width > 0 {
            'B'
        } else {
            'f'
        };
        let line = format!(
            "{} {} {} {} re {}\n",
            encode_double(p1_dev.x),
            encode_double(p1_dev.y),
            encode_double(p2_dev.x - p1_dev.x),
            encode_double(p2_dev.y - p1_dev.y),
            paint_op
        );
        self.base.write(&line);
    }

    fn circle(&mut self, pos: V2, diametre: i32, fill: FillT, width: i32) {
        if fill == FillT::NoFill && width == 0 {
            return;
        }
        self.set_current_line_width(width, None);
        let pos_dev = self.dev(pos);
        let effective_width = self.base.current_pen_width;
        let mut radius = self.base.user_to_device_size(diametre as f64 / 2.0);
        let mut paint_op = if fill == FillT::NoFill {
            's'
        } else if width == 0 {
            'f'
        } else {
            'b'
        };
        if fill == FillT::NoFill && diametre < effective_width {
            radius = self.base.user_to_device_size((diametre as f64 / 2.0) + (effective_width as f64 / 2.0));
            paint_op = 'f';
        }
        let magic = radius * 0.551784;
        let (x, y) = (pos_dev.x, pos_dev.y);
        let e = encode_double;
        let line = format!(
            "{} {} m {} {} {} {} {} {} c {} {} {} {} {} {} c {} {} {} {} {} {} c {} {} {} {} {} {} c {}\n",
            e(x - radius),
            e(y),
            e(x - radius),
            e(y + magic),
            e(x - magic),
            e(y + radius),
            e(x),
            e(y + radius),
            e(x + magic),
            e(y + radius),
            e(x + radius),
            e(y + magic),
            e(x + radius),
            e(y),
            e(x + radius),
            e(y - magic),
            e(x + magic),
            e(y - radius),
            e(x),
            e(y - radius),
            e(x - magic),
            e(y - radius),
            e(x - radius),
            e(y - magic),
            e(x - radius),
            e(y),
            paint_op
        );
        self.base.write(&line);
    }

    fn arc(&mut self, center: V2D, start_angle: EdaAngle, angle: EdaAngle, radius: f64, fill: FillT, width: i32) {
        self.set_current_line_width(width, None);
        if radius <= 0.0 {
            let pen = self.base.current_pen_width;
            self.circle(to_v2i(center), pen, FillT::FilledShape, 0);
            return;
        }
        let path = self.arc_path(center, start_angle, angle, radius);
        let mut s = String::new();
        if path.len() >= 2 {
            s.push_str(&format!("{} {} m ", encode_double(path[0].x), encode_double(path[0].y)));
            for point in &path[1..] {
                s.push_str(&format!("{} {} l ", encode_double(point.x), encode_double(point.y)));
            }
        }
        if fill == FillT::NoFill {
            s.push_str("S\n");
        } else {
            let pos_dev = self.dev(to_v2i(center));
            s.push_str(&format!("{} {} l b\n", encode_double(pos_dev.x), encode_double(pos_dev.y)));
        }
        self.base.write(&s);
    }

    fn plot_poly(&mut self, corner_list: &[V2], fill: FillT, width: i32, _data: PlotData) {
        if corner_list.len() <= 1 {
            return;
        }
        if fill == FillT::NoFill && width == 0 {
            return;
        }
        self.set_current_line_width(width, None);
        let pos = self.dev(corner_list[0]);
        let mut s = String::with_capacity(corner_list.len() * 32 + 8);
        write_fixed(&mut s, pos.x, 6);
        s.push(' ');
        write_fixed(&mut s, pos.y, 6);
        s.push_str(" m ");
        for corner in &corner_list[1..] {
            let pos = self.dev(*corner);
            write_fixed(&mut s, pos.x, 6);
            s.push(' ');
            write_fixed(&mut s, pos.y, 6);
            s.push_str(" l ");
        }
        s.push_str(if fill == FillT::NoFill {
            "S\n"
        } else if width == 0 {
            "h f\n"
        } else {
            "b\n"
        });
        self.base.write(&s);
    }

    fn plot_poly_chain(&mut self, line_chain: &ShapeLineChain, fill: FillT, width: i32, _data: PlotData) {
        self.set_current_line_width(width, None);
        let mut handled_arcs = std::collections::BTreeSet::new();
        let mut path = Vec::new();
        for ii in 0..line_chain.segment_count() {
            if line_chain.is_arc_segment(ii as usize) {
                let arc_index = line_chain.arc_index(ii as usize);
                if handled_arcs.insert(arc_index) {
                    let arc = line_chain.arc(arc_index as usize);
                    let arc_path = self.arc_path(V2D::from(arc.center()), arc.start_angle(), arc.central_angle(), arc.radius());
                    path.extend(arc_path.into_iter().rev());
                }
            } else {
                let seg = line_chain.segment(ii);
                path.push(self.dev(seg.a));
                path.push(self.dev(seg.b));
            }
        }
        self.emit_path(&path, fill, width);
    }

    fn pen_to(&mut self, pos: V2, plume: u8) {
        if plume == b'Z' {
            if self.base.pen_state != b'Z' {
                self.base.write("S\n");
                self.base.pen_state = b'Z';
                self.base.pen_lastpos = V2::new(-1, -1);
            }
            return;
        }
        if self.base.pen_state != plume || pos != self.base.pen_lastpos {
            let pos_dev = self.dev(pos);
            let line = format!("{} {} {}\n", f6(pos_dev.x), f6(pos_dev.y), if plume == b'D' { 'l' } else { 'm' });
            self.base.write(&line);
        }
        self.base.pen_state = plume;
        self.base.pen_lastpos = pos;
    }

    fn plot_image(&mut self, image: &PlotImage, pos: V2, scale_factor: f64) {
        if let Some(recording) = &mut self.recording {
            recording.needs_document = true;
            return;
        }
        let draw_size = V2D { x: scale_factor * image.width as f64, y: scale_factor * image.height as f64 };
        let start = V2::new((pos.x as f64 - draw_size.x / 2.0) as i32, (pos.y as f64 + draw_size.y / 2.0) as i32);
        let dev_start = self.dev(start);
        let existing = self.image_handles.iter().find(|(_, other)| *other == image).map(|(&handle, _)| handle);
        let img_handle = match existing {
            Some(handle) => handle,
            None => {
                let handle = self.alloc_pdf_object();
                self.image_handles.insert(handle, image.clone());
                handle
            }
        };
        let line = format!(
            "q {} 0 0 {} {} {} cm\n/Im{} Do\nQ\n",
            encode_double(self.base.user_to_device_size(draw_size.x)),
            encode_double(self.base.user_to_device_size(draw_size.y)),
            encode_double(dev_start.x),
            encode_double(dev_start.y),
            img_handle
        );
        self.base.write(&line);
    }

    fn flash_pad_circle(&mut self, pad_pos: V2, diameter: i32, data: PlotData) {
        pslike::flash_pad_circle(self, pad_pos, diameter, data);
    }

    fn flash_pad_oval(&mut self, pad_pos: V2, size: V2, pad_orient: EdaAngle, data: PlotData) {
        pslike::flash_pad_oval(self, pad_pos, size, pad_orient, data);
    }

    fn flash_pad_rect(&mut self, pad_pos: V2, size: V2, pad_orient: EdaAngle, data: PlotData) {
        pslike::flash_pad_rect(self, pad_pos, size, pad_orient, data);
    }

    fn flash_pad_round_rect(&mut self, pad_pos: V2, size: V2, corner_radius: i32, orient: EdaAngle, data: PlotData) {
        pslike::flash_pad_round_rect(self, pad_pos, size, corner_radius, orient, data);
    }

    fn flash_pad_custom(&mut self, _pad_pos: V2, _size: V2, _pad_orient: EdaAngle, polygons: &ShapePolySet, data: PlotData) {
        pslike::flash_pad_custom(self, polygons, data);
    }

    fn flash_pad_trapez(&mut self, pad_pos: V2, corners: &[V2; 4], pad_orient: EdaAngle, data: PlotData) {
        pslike::flash_pad_trapez(self, pad_pos, corners, pad_orient, data);
    }

    fn flash_regular_polygon(&mut self, _shape_pos: V2, _diameter: i32, _corner_count: i32, _orient: EdaAngle, _data: PlotData) {}

    fn text(&mut self, pos: V2, color: &Color4d, text: &str, spec: &TextSpec, _data: PlotData) {
        self.pdf_text(pos, color, text, spec.orient, spec.size, spec.h_justify, spec.v_justify, spec.pen_width, spec.italic, spec.bold, spec.font.clone(), spec.metrics);
    }

    fn plot_text(&mut self, pos: V2, color: &Color4d, text: &str, attributes: &TextAttributes, font: Option<Font>, metrics: &Metrics, _data: PlotData) {
        let mut size = attributes.size;
        if size.x == 0 || size.y == 0 {
            return;
        }
        if attributes.mirrored {
            size.x = -size.x;
        }
        let orient = EdaAngle::degrees(attributes.angle.degrees);
        self.pdf_text(pos, color, text, orient, size, attributes.halign, attributes.valign, attributes.stroke_width, attributes.italic, attributes.bold, font, metrics);
    }

    fn hyperlink_box(&mut self, bbox: Box2I, destination_url: &str) {
        self.hyperlinks_in_page.push((bbox, destination_url.to_string()));
    }

    fn hyperlink_menu(&mut self, bbox: Box2I, dest_urls: &[String]) {
        self.hyperlink_menus_in_page.push((bbox, dest_urls.to_vec()));
    }

    fn bookmark(&mut self, bbox: Box2I, name: &str, group_name: &str) {
        let key: Vec<u16> = group_name.encode_utf16().collect();
        self.bookmarks_in_page.entry(key).or_insert_with(|| (group_name.to_string(), Vec::new())).1.push((bbox, name.to_string()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_double_equals_the_general_form() {
        let mut state: u64 = 0x1234_5678_9abc_def1;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        let mut values = vec![0.0001, 0.00099999995, 0.0009999995, 0.0099999995, 0.099999995, 0.999999, 0.9999995, 9.999995, 99.99995, 999.9995, 9999.995, 99999.95, 99999.99, 99999.5, 123456.0, 1.0, 10.0, 100.0, 0.5, 2.5, 0.0001234, 0.00009999];
        for exponent in -5..=6 {
            let power = 10f64.powi(exponent);
            for factor in [1.0, 1.0 - 1e-16, 1.0 + 2e-16, 9.99999, 9.999995, 9.9999949999, 5.5, 1.000005, 1.0000049999] {
                values.push(power * factor);
            }
        }
        for _ in 0..300_000 {
            let r = next();
            values.push(match r % 5 {
                0 => ((r >> 11) as f64 / (1u64 << 53) as f64 - 0.5) * 2000.0,
                1 => ((r >> 20) % 100_000_000) as f64 * 1e-6,
                2 => ((r >> 20) % 1_000_000) as f64 * 0.0254,
                3 => -(((r >> 20) % 10_000_000) as f64) * 1e-7,
                _ => f64::from_bits(r),
            });
        }
        for value in values {
            for value in [value, -value] {
                let mut fast = String::from("x 0");
                write_double(&mut fast, value);
                assert_eq!(&fast[3..], encode_double_general(value), "{value:e}");
            }
        }
    }

    #[test]
    fn encode_double_has_no_exponent() {
        assert_eq!(encode_double(0.0), "0");
        assert_eq!(encode_double(-0.0), "0");
        assert_eq!(encode_double(1.5), "1.5");
        assert_eq!(encode_double(0.00001), "0.00001");
        assert_eq!(encode_double(1234567.0), "1234567");
        assert_eq!(encode_double(0.0072), "0.0072");
    }

    #[test]
    fn encode_strings() {
        assert_eq!(encode_string("a(b)\\"), "(a\\(b\\)\\\\)");
        assert_eq!(encode_string("é"), "<FEFF00E9>");
        assert_eq!(encode_byte_string(&[1, b'A', b')']), "(\\001A\\))");
    }

    #[test]
    fn space_tokens_keep_delimiters() {
        assert_eq!(space_tokens("a  b"), vec!["a ", " ", "b"]);
        assert_eq!(space_tokens(" a"), vec![" ", "a"]);
    }
}
