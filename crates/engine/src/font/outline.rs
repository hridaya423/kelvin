// Port of KiCad 10.0.8 common/font/outline_font.cpp and common/font/outline_decomposer.cpp, on rustybuzz and skrifa instead of HarfBuzz and FreeType.
use std::path::PathBuf;
use std::sync::OnceLock;

use rustybuzz::ttf_parser::{GlyphId, Tag};
use skrifa::MetadataProvider;
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, HintingInstance, HintingOptions, OutlineGlyphCollection, OutlinePen};

use super::attributes::{Metrics, TextStyle};
use super::bezier;
use super::fontconfig::{find_font, FindResult};
use super::geometry::{ki_round, rotate_point_d_about, Angle, Box2I, V2D};
use super::glyph::{Glyph, OutlineGlyph, Polygon};
use super::stroke::TextRun;
use crate::geom::V2;

const FACE_SIZE_UNITS: i32 = 16;
const CHAR_SIZE_SCALER: i32 = 64;
const SIZE_COMPENSATION: f64 = 1.4;
const SUPER_SUB_SIZE: f64 = 0.64;
const SUBSCRIPT_VERTICAL_OFFSET: f64 = -0.25;
const SUPERSCRIPT_VERTICAL_OFFSET: f64 = 0.45;
const GLYPH_RESOLUTION: i64 = 1152;
const GLYPH_SIZE_SCALER: f64 = 72.0 / GLYPH_RESOLUTION as f64;
const FONT_ERROR_SIZE: f64 = 2.0;
const TAB_WIDTH: f64 = 4.0 * 0.6;

fn face_size() -> i32 {
    (FACE_SIZE_UNITS as f64 * CHAR_SIZE_SCALER as f64 * SIZE_COMPENSATION) as i32
}

fn subscript_size() -> i32 {
    ki_round(face_size() as f64 * SUPER_SUB_SIZE)
}

fn ft_mul_fix(a: i64, b: i64) -> i64 {
    let sign = if (a < 0) != (b < 0) { -1 } else { 1 };
    sign * ((a.abs() * b.abs() + 0x8000) >> 16)
}

fn ft_div_fix(a: i64, b: i64) -> i64 {
    let sign = if (a < 0) != (b < 0) { -1 } else { 1 };
    let (a, b) = (a.abs(), b.abs());
    sign * (((a << 16) + (b >> 1)) / b)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Orientation {
    TrueType,
    PostScript,
}

#[derive(Debug, Clone, Copy)]
struct Pt {
    x: i64,
    y: i64,
}

enum Segment {
    Line(Pt),
    Quad(Pt, Pt),
    Cubic(Pt, Pt, Pt),
}

struct RawContour {
    start: Pt,
    segments: Vec<Segment>,
}

struct Contour {
    points: Vec<V2D>,
    winding: i32,
    orientation: Orientation,
}

/// Receives a glyph outline in pixels, as `FT_Load_Glyph` leaves it in 26.6 fixed point.
struct Collector {
    transform: Option<(i64, i64)>,
    contours: Vec<RawContour>,
}

impl Collector {
    fn point(&self, x: f32, y: f32) -> Pt {
        let to_26_6 = |pixels: f32| (pixels as f64 * 64.0).round() as i64;
        let (x, y) = (to_26_6(x), to_26_6(y));
        match self.transform {
            Some((xx, xy)) => Pt { x: ft_mul_fix(x, xx) + ft_mul_fix(y, xy), y },
            None => Pt { x, y },
        }
    }

    fn current(&mut self) -> &mut RawContour {
        self.contours.last_mut().expect("a contour is open")
    }
}

impl OutlinePen for Collector {
    fn move_to(&mut self, x: f32, y: f32) {
        let start = self.point(x, y);
        self.contours.push(RawContour { start, segments: Vec::new() });
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let end = self.point(x, y);
        self.current().segments.push(Segment::Line(end));
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (control, end) = (self.point(x1, y1), self.point(x, y));
        self.current().segments.push(Segment::Quad(control, end));
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (c1, c2, end) = (self.point(x1, y1), self.point(x2, y2), self.point(x, y));
        self.current().segments.push(Segment::Cubic(c1, c2, end));
    }

    fn close(&mut self) {}
}

fn contour_points(contour: &RawContour) -> Vec<Pt> {
    let mut points = vec![contour.start];
    for segment in &contour.segments {
        match segment {
            Segment::Line(p) => points.push(*p),
            Segment::Quad(c, p) => points.extend([*c, *p]),
            Segment::Cubic(c1, c2, p) => points.extend([*c1, *c2, *p]),
        }
    }
    points
}

fn orientation_of(contours: &[RawContour]) -> Orientation {
    let mut area: i128 = 0;
    for contour in contours {
        let points = contour_points(contour);
        let mut previous = points[points.len() - 1];
        for current in points {
            area += (current.y - previous.y) as i128 * (current.x + previous.x) as i128;
            previous = current;
        }
    }
    if area > 0 { Orientation::PostScript } else { Orientation::TrueType }
}

fn embolden(contours: &mut [RawContour], strength: i64) {
    let orientation = orientation_of(contours);
    let half = strength / 2;
    for contour in contours {
        let points = contour_points(contour);
        let count = points.len();
        let mut shifted = Vec::with_capacity(count);
        for j in 0..count {
            let previous = points[(j + count - 1) % count];
            let current = points[j];
            let next = points[(j + 1) % count];
            let unit = |from: Pt, to: Pt| {
                let (dx, dy) = ((to.x - from.x) as f64, (to.y - from.y) as f64);
                let length = dx.hypot(dy);
                if length == 0.0 { (0.0, 0.0, 0.0) } else { (dx / length, dy / length, length) }
            };
            let (in_x, in_y, in_length) = unit(previous, current);
            let (out_x, out_y, out_length) = unit(current, next);
            let d = in_x * out_x + in_y * out_y;
            let (mut shift_x, mut shift_y) = (0.0, 0.0);
            if d > -0.9375 {
                let d = d + 1.0;
                let (mut sx, mut sy) = (in_y + out_y, in_x + out_x);
                if orientation == Orientation::TrueType {
                    sx = -sx;
                } else {
                    sy = -sy;
                }
                let mut q = out_x * in_y - out_y * in_x;
                if orientation == Orientation::TrueType {
                    q = -q;
                }
                let length = in_length.min(out_length);
                let strength = half as f64;
                shift_x = if strength * q <= length * d { sx * strength / d } else { sx * length / q };
                shift_y = if strength * q <= length * d { sy * strength / d } else { sy * length / q };
            }
            shifted.push(Pt { x: current.x + half + shift_x as i64, y: current.y + half + shift_y as i64 });
        }
        let mut iterator = shifted.into_iter();
        contour.start = iterator.next().expect("a contour has a start point");
        for segment in &mut contour.segments {
            match segment {
                Segment::Line(p) => *p = iterator.next().expect("point"),
                Segment::Quad(c, p) => {
                    *c = iterator.next().expect("point");
                    *p = iterator.next().expect("point");
                }
                Segment::Cubic(c1, c2, p) => {
                    *c1 = iterator.next().expect("point");
                    *c2 = iterator.next().expect("point");
                    *p = iterator.next().expect("point");
                }
            }
        }
    }
}

fn to_vector(point: Pt) -> V2D {
    V2D::new(point.x as f64 * GLYPH_SIZE_SCALER, point.y as f64 * GLYPH_SIZE_SCALER)
}

fn winding(points: &[V2D]) -> i32 {
    if points.len() < 2 {
        return 0;
    }
    let mut sum = 0.0;
    for pair in points.windows(2) {
        sum += (pair[1].x - pair[0].x) * (pair[1].y + pair[0].y);
    }
    let (first, last) = (points[0], points[points.len() - 1]);
    sum += (first.x - last.x) * (first.y + last.y);
    if sum > 0.0 {
        1
    } else if sum < 0.0 {
        -1
    } else {
        0
    }
}

fn decompose(contours: &[RawContour]) -> Vec<Contour> {
    let orientation = orientation_of(contours);
    let mut result = Vec::with_capacity(contours.len());
    for raw in contours {
        let mut points: Vec<V2D> = Vec::new();
        let mut add = |point: V2D| {
            if points.last() != Some(&point) {
                points.push(point);
            }
        };
        let start = to_vector(raw.start);
        add(start);
        let mut last = start;
        for segment in &raw.segments {
            match segment {
                Segment::Line(p) => {
                    last = to_vector(*p);
                    add(last);
                }
                Segment::Quad(c, p) => {
                    let end = to_vector(*p);
                    for point in bezier::flatten(vec![last, to_vector(*c), end], FONT_ERROR_SIZE) {
                        add(point);
                    }
                    last = end;
                }
                Segment::Cubic(c1, c2, p) => {
                    let end = to_vector(*p);
                    for point in bezier::flatten(vec![last, to_vector(*c1), to_vector(*c2), end], FONT_ERROR_SIZE) {
                        add(point);
                    }
                    last = end;
                }
            }
        }
        add(start);
        let winding = winding(&points);
        result.push(Contour { points, winding, orientation });
    }
    result
}

fn contour_is_filled(contour: &Contour) -> bool {
    match contour.orientation {
        Orientation::TrueType => contour.winding == 1,
        Orientation::PostScript => contour.winding == -1,
    }
}

fn rescale(numerator: i32, value: i32, denominator: i32) -> i32 {
    let product = numerator as i64 * value as i64;
    let denominator = denominator as i64;
    let rounded = if (product < 0) ^ (denominator < 0) { (product - denominator / 2) / denominator } else { (product + denominator / 2) / denominator };
    rounded as i32
}

pub(crate) fn point_inside(outline: &[V2], point: V2) -> bool {
    if outline.len() < 3 {
        return false;
    }
    let mut inside = false;
    for i in 0..outline.len() {
        let p1 = outline[i];
        let p2 = outline[(i + 1) % outline.len()];
        let diff = p2 - p1;
        if diff.y == 0 {
            continue;
        }
        let d = rescale(diff.x, point.y - p1.y, diff.y);
        if ((p1.y >= point.y) != (p2.y >= point.y)) && (point.x - p1.x < d) {
            inside = !inside;
        }
    }
    inside
}

struct Scales {
    supersub: bool,
    ppem: f32,
    advance: i64,
    ascender: i32,
    descender: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmbeddingPermission {
    Installable,
    Editable,
    PrintPreviewOnly,
    Restricted,
}

pub struct OutlineFont {
    face: rustybuzz::Face<'static>,
    outlines: OutlineGlyphCollection<'static>,
    /// The hinting state of `FT_Set_Char_Size` at the face size and at the subscript size.
    hinting: [OnceLock<Option<HintingInstance>>; 2],
    pub name: String,
    pub file: PathBuf,
    fake_bold: bool,
    fake_italic: bool,
    units_per_em: i64,
    rounds_ppem: bool,
}

impl OutlineFont {
    pub fn load(name: &str, bold: bool, italic: bool, embedded_files: &[PathBuf]) -> Option<OutlineFont> {
        let found = find_font(name, bold, italic, embedded_files)?;
        let data: &'static [u8] = Box::leak(std::fs::read(&found.file).ok()?.into_boxed_slice());
        let face = rustybuzz::Face::from_slice(data, found.face_index)?;
        let outlines = skrifa::FontRef::from_index(data, found.face_index).ok()?.outline_glyphs();
        let units_per_em = face.units_per_em() as i64;
        let is_truetype = face.tables().glyf.is_some();
        let head_flags = face.raw_face().table(Tag::from_bytes(b"head")).filter(|head| head.len() >= 18).map(|head| u16::from_be_bytes([head[16], head[17]])).unwrap_or(0);
        Some(OutlineFont {
            face,
            outlines,
            hinting: [OnceLock::new(), OnceLock::new()],
            name: name.to_string(),
            file: found.file,
            fake_bold: matches!(found.result, FindResult::MissingBold | FindResult::MissingBoldItal),
            fake_italic: matches!(found.result, FindResult::MissingItal | FindResult::MissingBoldItal),
            units_per_em,
            rounds_ppem: is_truetype && head_flags & 8 != 0,
        })
    }

    pub fn face(&self) -> &rustybuzz::Face<'static> {
        &self.face
    }

    /// FreeType's `FT_STYLE_FLAG_BOLD` and `FT_STYLE_FLAG_ITALIC`: from the OS/2 `fsSelection`, else the head `macStyle`.
    fn style_flags(&self) -> (bool, bool) {
        let raw = self.face.raw_face();
        match raw.table(Tag::from_bytes(b"OS/2")).filter(|os2| os2.len() >= 64) {
            Some(os2) => {
                let selection = u16::from_be_bytes([os2[62], os2[63]]);
                (selection & 32 != 0, selection & (512 | 1) != 0)
            }
            None => {
                let mac_style = raw.table(Tag::from_bytes(b"head")).filter(|head| head.len() >= 46).map_or(0, |head| u16::from_be_bytes([head[44], head[45]]));
                (mac_style & 1 != 0, mac_style & 2 != 0)
            }
        }
    }

    pub fn face_is_bold(&self) -> bool {
        self.style_flags().0
    }

    pub fn face_is_italic(&self) -> bool {
        self.style_flags().1
    }

    pub fn is_bold(&self) -> bool {
        self.fake_bold || self.face_is_bold()
    }

    pub fn is_italic(&self) -> bool {
        self.fake_italic || self.face_is_italic()
    }

    pub fn is_fake_italic(&self) -> bool {
        self.fake_italic
    }

    pub fn get_embedding_permission(&self) -> EmbeddingPermission {
        let Some(os2) = self.face.raw_face().table(Tag::from_bytes(b"OS/2")).filter(|os2| os2.len() >= 10) else {
            return EmbeddingPermission::Restricted;
        };
        let fs_type = u16::from_be_bytes([os2[8], os2[9]]);
        if fs_type & 0x200 != 0 {
            return EmbeddingPermission::Restricted;
        }
        match fs_type & 0xF {
            0 => EmbeddingPermission::Installable,
            bits if bits & 8 != 0 => EmbeddingPermission::Editable,
            bits if bits & 4 != 0 => EmbeddingPermission::PrintPreviewOnly,
            _ => EmbeddingPermission::Restricted,
        }
    }

    pub fn interline(&self, glyph_height: f64, metrics: &Metrics) -> f64 {
        metrics.interline(glyph_height)
    }

    pub fn super_sub_size_multiplier(&self) -> f64 {
        SUPER_SUB_SIZE
    }

    pub fn super_sub_baseline_offset(&self, style: TextStyle) -> f64 {
        let offset = if style.subscript() {
            SUBSCRIPT_VERTICAL_OFFSET
        } else if style.superscript() {
            SUPERSCRIPT_VERTICAL_OFFSET
        } else {
            0.0
        };
        -offset * SIZE_COMPENSATION
    }

    fn scales(&self, supersub: bool) -> Scales {
        let char_size = if supersub { subscript_size() } else { face_size() };
        let scaled = (char_size as i64 * GLYPH_RESOLUTION + 36) / 72;
        let advance = ft_div_fix(scaled, self.units_per_em);
        let outline = if self.rounds_ppem { ft_div_fix(((scaled + 32) >> 6) << 6, self.units_per_em) } else { advance };
        let ascender = ft_mul_fix(self.face.ascender() as i64, outline);
        let descender = ft_mul_fix(self.face.descender() as i64, outline);
        let (ascender, descender) = if self.rounds_ppem {
            ((ascender + 32) & !63, (descender + 32) & !63)
        } else {
            ((ascender + 63) & !63, descender & !63)
        };
        Scales { supersub, ppem: scaled as f32 / 64.0, advance, ascender: ascender as i32, descender: descender as i32 }
    }

    /// `FT_Load_Glyph` without `FT_LOAD_NO_HINTING` hints with the engine FreeType picks for the font.
    fn hinting(&self, scales: &Scales) -> Option<&HintingInstance> {
        self.hinting[scales.supersub as usize]
            .get_or_init(|| HintingInstance::new(&self.outlines, Size::new(scales.ppem), LocationRef::default(), HintingOptions::default()).ok())
            .as_ref()
    }

    fn glyph_contours(&self, glyph_id: u16, scales: &Scales) -> Vec<Contour> {
        let transform = self.fake_italic.then(|| {
            let angle = (-std::f64::consts::PI * 12.0f32 as f64 / 180.0) as f32 as f64;
            ((angle.cos() * 65536.0) as i64, (-angle.sin() * 65536.0) as i64)
        });
        let mut collector = Collector { transform, contours: Vec::new() };
        let (Some(glyph), Some(hinting)) = (self.outlines.get(skrifa::GlyphId::new(glyph_id as u32)), self.hinting(scales)) else {
            return Vec::new();
        };
        if glyph.draw(DrawSettings::hinted(hinting, false), &mut collector).is_err() {
            return Vec::new();
        }
        if self.fake_bold {
            embolden(&mut collector.contours, 1 << 6);
        }
        decompose(&collector.contours)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn get_text_as_glyphs(&self, mut glyphs: Option<&mut Vec<Glyph>>, text: &str, size: V2, position: V2, angle: Angle, mirror: bool, origin: V2, style: TextStyle) -> TextRun {
        let mut position = position;
        let mut bounding_box = Box2I::default();
        bounding_box.set_origin(position);
        bounding_box.set_end(position);
        let mut run = String::new();
        for c in text.chars() {
            if c == '\t' {
                if !run.is_empty() {
                    position = self.shape_run(glyphs.as_deref_mut(), &mut bounding_box, &run, size, position, angle, mirror, origin, style);
                    run.clear();
                }
                let tab_width = ki_round(size.x as f64 * TAB_WIDTH);
                let current_intrusion = (position.x - origin.x) % tab_width;
                position.x += tab_width - current_intrusion;
            } else {
                run.push(c);
            }
        }
        if !run.is_empty() {
            position = self.shape_run(glyphs.as_deref_mut(), &mut bounding_box, &run, size, position, angle, mirror, origin, style);
        }
        TextRun { next: position, bounding_box }
    }

    #[allow(clippy::too_many_arguments)]
    fn shape_run(&self, glyphs: Option<&mut Vec<Glyph>>, bounding_box: &mut Box2I, text: &str, size: V2, position: V2, angle: Angle, mirror: bool, origin: V2, style: TextStyle) -> V2 {
        let supersub = style.superscript() || style.subscript();
        let scales = self.scales(supersub);
        let mut buffer = rustybuzz::UnicodeBuffer::new();
        buffer.push_str(text);
        buffer.guess_segment_properties();
        let shaped = rustybuzz::shape(&self.face, &[], buffer);
        let hb_scale = (scales.advance * self.units_per_em + 32768) >> 16;
        let hb_multiplier = (hb_scale << 16) / self.units_per_em;
        let advance_of = |info: &rustybuzz::GlyphInfo, position: &rustybuzz::GlyphPosition| {
            let base = self.face.glyph_hor_advance(GlyphId(info.glyph_id as u16)).unwrap_or(0) as i64;
            ft_mul_fix(base, scales.advance) + (((position.x_advance as i64 - base) * hb_multiplier + 32768) >> 16)
        };
        let scale_factor = V2D::new(size.x as f64 / face_size() as f64 * SIZE_COMPENSATION, -(size.y as f64) / face_size() as f64 * SIZE_COMPENSATION);
        let mut draw_origin = V2D::from(position);
        if supersub {
            draw_origin.y += size.y as f64 * SUPER_SUB_SIZE * self.super_sub_baseline_offset(style);
        }
        let mut cursor = V2::ZERO;
        let mut sink = glyphs;
        for (info, glyph_position) in shaped.glyph_infos().iter().zip(shaped.glyph_positions()) {
            if let Some(sink) = sink.as_deref_mut() {
                sink.push(Glyph::Outline(self.build_glyph(info.glyph_id as u16, &scales, cursor, scale_factor, draw_origin, angle, mirror, origin)));
            }
            cursor.x = (cursor.x as f64 + advance_of(info, glyph_position) as f64 * GLYPH_SIZE_SCALER) as i32;
            cursor.y = (cursor.y as f64 + glyph_position.y_advance as f64 * GLYPH_SIZE_SCALER) as i32;
        }
        let ascender = (scales.ascender as f64 * GLYPH_SIZE_SCALER).abs() as i32;
        let descender = (scales.descender as f64 * GLYPH_SIZE_SCALER).abs() as i32;
        bounding_box.merge_point(position - V2::new(0, (ascender as f64 * scale_factor.y.abs()) as i32));
        bounding_box.merge_point(position + V2::new((cursor.x as f64 * scale_factor.x) as i32, (descender as f64 * scale_factor.y.abs()) as i32));
        V2::new((position.x as f64 + cursor.x as f64 * scale_factor.x) as i32, (position.y as f64 - cursor.y as f64 * scale_factor.y) as i32)
    }

    #[allow(clippy::too_many_arguments)]
    fn build_glyph(&self, glyph_id: u16, scales: &Scales, cursor: V2, scale_factor: V2D, draw_origin: V2D, angle: Angle, mirror: bool, origin: V2) -> OutlineGlyph {
        let origin_d = V2D::from(origin);
        let mut outlines: Vec<Vec<V2>> = Vec::new();
        let mut holes: Vec<Vec<V2>> = Vec::new();
        for contour in self.glyph_contours(glyph_id, scales) {
            let mut shape: Vec<V2> = Vec::with_capacity(contour.points.len());
            for point in &contour.points {
                let mut pt = V2D::new((point.x + cursor.x as f64) * scale_factor.x + draw_origin.x, (point.y + cursor.y as f64) * scale_factor.y + draw_origin.y);
                if mirror {
                    pt.x = origin_d.x - (pt.x - origin_d.x);
                }
                if !angle.is_zero() {
                    pt = rotate_point_d_about(pt, origin_d, angle);
                }
                let vertex = pt.truncate();
                if shape.last() != Some(&vertex) {
                    shape.push(vertex);
                }
            }
            if shape.len() < 3 {
                continue;
            }
            if contour_is_filled(&contour) {
                outlines.push(shape);
            } else {
                holes.push(shape);
            }
        }
        let mut polygons: Vec<Polygon> = outlines.into_iter().map(|outline| Polygon { outline, holes: Vec::new() }).collect();
        for hole in holes {
            let Some(first) = hole.first().copied() else { continue };
            match polygons.iter().position(|polygon| point_inside(&polygon.outline, first)) {
                Some(index) => polygons[index].holes.push(hole),
                None => polygons.push(Polygon { outline: hole, holes: Vec::new() }),
            }
        }
        OutlineGlyph { polygons }
    }
}
