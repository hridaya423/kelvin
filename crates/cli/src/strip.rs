use std::collections::{HashMap, HashSet};

use kelvin_engine::core::{Diff, DocId, Engine, ItemChange};
use kelvin_engine::geom::V2;
use kelvin_engine::geom::box2::Box2I;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::connectivity::ConnectivityData;
use kelvin_engine::pcb::item_bbox::{drawing_bbox, footprint_bbox, track_bbox};
use kelvin_engine::project::drawing_sheet::DrawingSheet;
use kelvin_engine::project::read_drawing_sheet;
use kelvin_render::pcb::paint::board_outline_loops;
use kelvin_render::pcb::{BoardScene, Inputs, Palette, ViewOptions};
use kelvin_render::sch::{Connectivity, SchRenderSettings, SchematicSettings, SheetContext, build_sheet_scene, sheet_nets};
use kelvin_render::{Emphasis, render_rgba};

const PANEL_PIXELS: f64 = 1100.0;
const GAP: u32 = 12;
const GAP_COLOR: [u8; 4] = [235, 233, 228, 255];
const ADDED: [u8; 4] = [64, 255, 120, 255];
const MOVED: [u8; 4] = [255, 190, 40, 255];
const REMOVED: [u8; 4] = [255, 70, 200, 255];
const MARK_PAD: i64 = 2;
const MARK_WIDTH: i64 = 2;
const MARK_SMALLEST: i64 = 7;

pub struct Picture {
    rgba: Vec<u8>,
    size: (u32, u32),
}

pub struct Camera {
    center: [f64; 2],
    pixels_per_iu: f64,
    size: (u32, u32),
}

impl Camera {
    fn framing(lo: V2, hi: V2) -> Camera {
        let span = [f64::from(hi.x - lo.x).max(1.0), f64::from(hi.y - lo.y).max(1.0)];
        let margin = 1.06;
        let pixels_per_iu = PANEL_PIXELS / (span[0].max(span[1]) * margin);
        let size = |span: f64| (span * margin * pixels_per_iu).round().clamp(16.0, PANEL_PIXELS) as u32;
        Camera {
            center: [(f64::from(lo.x) + f64::from(hi.x)) / 2.0, (f64::from(lo.y) + f64::from(hi.y)) / 2.0],
            pixels_per_iu,
            size: (size(span[0]), size(span[1])),
        }
    }

    fn view(&self) -> kelvin_render::Camera {
        kelvin_render::Camera { center: self.center, pixels_per_nm: self.pixels_per_iu }
    }

    pub fn of(engine: &Engine) -> Option<Camera> {
        let (_, board) = engine.design().board.as_ref()?;
        let outline = board_outline_loops(board, board.design.max_error)
            .into_iter()
            .flatten()
            .map(|p| (p, p))
            .reduce(|(a, b), (c, d)| (V2::new(a.x.min(c.x), a.y.min(c.y)), V2::new(b.x.max(d.x), b.y.max(d.y))));
        let (lo, hi) = outline.or_else(|| scene_of(engine, 1e-5)?.bounds())?;
        Some(Camera::framing(lo, hi))
    }

    pub fn picture(&self, engine: &Engine) -> Option<Picture> {
        let built = scene_of(engine, self.pixels_per_iu)?;
        Some(Picture { rgba: render_rgba(&built.scene, &self.view(), self.size), size: self.size })
    }

    fn pixel(&self, at: V2) -> (i64, i64) {
        let to = |value: i32, center: f64, size: u32| ((f64::from(value) - center) * self.pixels_per_iu + f64::from(size) / 2.0).round() as i64;
        (to(at.x, self.center[0], self.size.0), to(at.y, self.center[1], self.size.1))
    }

    fn mark(&self, picture: &mut Picture, area: Box2I, color: [u8; 4]) {
        let (left, top) = self.pixel(area.origin());
        let (right, bottom) = self.pixel(area.end());
        let grow = |low: i64, high: i64| {
            let short = (MARK_SMALLEST - (high - low)).max(0);
            (low - MARK_PAD - short / 2, high + MARK_PAD + (short + 1) / 2)
        };
        let ((left, right), (top, bottom)) = (grow(left, right), grow(top, bottom));
        let mut paint = |x: i64, y: i64| {
            if x >= 0 && y >= 0 && x < i64::from(picture.size.0) && y < i64::from(picture.size.1) {
                let at = (y as usize * picture.size.0 as usize + x as usize) * 4;
                picture.rgba[at..at + 4].copy_from_slice(&color);
            }
        };
        for line in 0..MARK_WIDTH {
            for x in left..=right {
                paint(x, top + line);
                paint(x, bottom - line);
            }
            for y in top..=bottom {
                paint(left + line, y);
                paint(right - line, y);
            }
        }
    }

    pub fn compare(&self, mut before: Picture, mut after: Picture, old: &Boxes, new: &Boxes, diff: &Diff) -> Vec<u8> {
        let ids = |changes: &[ItemChange]| changes.iter().filter_map(|change| Kiid::parse(&change.id)).collect::<Vec<_>>();
        for id in ids(&diff.added) {
            if let Some(&area) = new.get(&id) {
                self.mark(&mut after, area, ADDED);
            }
        }
        for id in ids(&diff.modified) {
            if let (Some(&was), Some(&is)) = (old.get(&id), new.get(&id))
                && (was.origin(), was.end()) != (is.origin(), is.end())
            {
                self.mark(&mut before, was, MOVED);
                self.mark(&mut after, is, MOVED);
            }
        }
        for id in ids(&diff.removed) {
            if let Some(&area) = old.get(&id) {
                self.mark(&mut before, area, REMOVED);
            }
        }
        side_by_side(&before, &after)
    }
}

pub type Boxes = HashMap<Kiid, Box2I>;

pub fn boxes(engine: &Engine) -> Boxes {
    let mut boxes = Boxes::new();
    let Some((_, board)) = engine.design().board.as_ref() else { return boxes };
    for footprint in &board.footprints {
        boxes.extend(footprint_bbox(board, footprint, false).map(|area| (footprint.uuid, area)));
    }
    for track in &board.tracks {
        boxes.insert(track.uuid(), track_bbox(board, track));
    }
    for drawing in &board.drawings {
        boxes.extend(drawing_bbox(board, None, drawing).map(|area| (drawing.uuid(), area)));
    }
    boxes
}

fn scene_of(engine: &Engine, pixels_per_iu: f64) -> Option<BoardScene> {
    let (_, board) = engine.design().board.as_ref()?;
    let mut connected = kelvin_engine::pcb::board::Board::clone(board);
    let connectivity = ConnectivityData::build(&mut connected);
    let inputs = Inputs::from_connectivity(&connected, &connectivity);
    drop(connected);
    let view = ViewOptions { palette: Palette::KiCad, ..ViewOptions::default() };
    Some(BoardScene::build(board, &inputs, view, pixels_per_iu))
}

fn sheet_picture(engine: &Engine, screen: usize, changed: &HashSet<Kiid>) -> Option<Picture> {
    let schematic = engine.design().schematic.as_ref()?;
    let index = schematic.hierarchy.iter().position(|path| path.screen == screen)?;
    let project = engine.project.as_ref();
    let settings = project.map_or_else(SchematicSettings::default, |p| SchematicSettings::from_project(&p.file));
    let mut context = SheetContext::new(schematic, index, &settings.text_vars);
    context.drawing_sheet = read_drawing_sheet(project.and_then(|p| p.schematic_drawing_sheet_file.as_deref())).unwrap_or_else(|_| DrawingSheet::default_sheet());
    let mut connectivity = Connectivity::defaults(&settings);
    if let Some(nets) = sheet_nets(schematic, project.map(|p| &p.file), &settings).get(index) {
        nets.apply(&mut connectivity);
    }
    let mut built = build_sheet_scene(&context, &SchRenderSettings::editor(&settings), &settings, &connectivity);
    let handles: Vec<_> = built.items.iter().filter(|item| changed.contains(&item.uuid)).flat_map(|item| item.handles.iter().copied()).collect();
    if !handles.is_empty() {
        built.scene.dim_normal = true;
        for handle in handles.into_iter().filter(|handle| !built.backgrounds.contains(handle)) {
            built.scene.set_emphasis(handle, Emphasis::Highlight);
        }
    }
    let camera = Camera::framing(V2::ZERO, built.page_size);
    Some(Picture { rgba: render_rgba(&built.scene, &camera.view(), camera.size), size: camera.size })
}

pub fn sheet_pair(before: &Engine, after: &Engine, doc: DocId, changed: &[Kiid]) -> Option<Vec<u8>> {
    let DocId::Screen(screen) = doc else { return None };
    let changed: HashSet<Kiid> = changed.iter().copied().collect();
    let first = sheet_picture(before, screen, &HashSet::new())?;
    let second = sheet_picture(after, screen, &changed)?;
    Some(side_by_side(&first, &second))
}

pub fn side_by_side(before: &Picture, after: &Picture) -> Vec<u8> {
    let width = before.size.0 + GAP + after.size.0;
    let height = before.size.1.max(after.size.1);
    let mut rgba = GAP_COLOR.repeat(width as usize * height as usize);
    for (picture, left) in [(before, 0), (after, before.size.0 + GAP)] {
        for (row, line) in picture.rgba.chunks_exact(picture.size.0 as usize * 4).enumerate() {
            let start = (row * width as usize + left as usize) * 4;
            rgba[start..start + line.len()].copy_from_slice(line);
        }
    }
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
    let mut writer = encoder.write_header().expect("PNG header into memory");
    writer.write_image_data(&rgba).expect("PNG data into memory");
    writer.finish().expect("PNG end into memory");
    png
}
