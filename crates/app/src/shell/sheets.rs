use std::collections::{HashMap, HashSet};

use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::project::Project;
use kelvin_engine::project::drawing_sheet::DrawingSheet;
use kelvin_engine::project::read_drawing_sheet;
use kelvin_engine::sch::hierarchy::{Schematic, compare_page_num};
use kelvin_engine::sch::screen::Screen;
use kelvin_engine::settings::color4d::Color4d;
use kelvin_engine::settings::layer_ids::{LAYER_ERC_ERR, LAYER_ERC_WARN};
use kelvin_render::sch::{Connectivity, ItemHandles, SchRenderSettings, SchematicSettings, SheetContext, SheetNets, SheetScene, build_sheet_scene, sheet_nets};
use kelvin_render::{Emphasis, Handle, LayerStyle, Scene, Shape};

use super::model::Severity;
use super::pcb::MARKER_SHAPE;

const FIT_PIXELS: f64 = 1400.0;
/// `SCALING_FACTOR` of eeschema/sch_marker.cpp: 0.15 mm in schematic units.
const MARKER_SCALE_IU: i32 = 1_500;

/// One sheet of the hierarchy as the navigator lists it.
#[derive(Clone, Debug, PartialEq, Hash)]
pub struct SheetEntry {
    pub name: String,
    pub page: String,
    pub depth: usize,
    pub path: String,
}

/// The schematic view: which sheet shows, the navigation history, and the scene handles of the sheet's items.
pub struct Sheets {
    pub settings: SchematicSettings,
    pub drawing_sheet: DrawingSheet,
    pub entries: Vec<SheetEntry>,
    pub current: usize,
    pub back: Vec<usize>,
    pub forward: Vec<usize>,
    pub items: Vec<ItemHandles>,
    pub page_size: V2,
    owner: HashMap<u32, usize>,
    backgrounds: HashSet<Handle>,
    nets: Vec<SheetNets>,
}

impl Sheets {
    pub fn new(schematic: &Schematic, project: Option<&Project>) -> Sheets {
        let settings = project.map_or_else(SchematicSettings::default, |p| SchematicSettings::from_project(&p.file));
        let drawing_sheet = read_drawing_sheet(project.and_then(|p| p.schematic_drawing_sheet_file.as_deref()))
            .unwrap_or_else(|_| DrawingSheet::default_sheet());
        let entries: Vec<SheetEntry> = (0..schematic.hierarchy.len())
            .map(|index| {
                let context = SheetContext::new(schematic, index, &settings.text_vars);
                SheetEntry {
                    name: context.sheet_names.last().cloned().unwrap_or_else(|| "Root".to_owned()),
                    page: context.page_number().to_owned(),
                    depth: schematic.hierarchy[index].path.0.len().saturating_sub(1),
                    path: schematic.hierarchy[index].path.as_string(),
                }
            })
            .collect();
        let nets = sheet_nets(schematic, project.map(|p| &p.file), &settings);
        Sheets { settings, drawing_sheet, entries, current: 0, back: Vec::new(), forward: Vec::new(), items: Vec::new(), page_size: V2::ZERO, owner: HashMap::new(), backgrounds: HashSet::new(), nets }
    }

    /// Builds the scene of the current sheet in `colors`. Selection shows as scene emphasis, so the world size of a
    /// pixel, which sizes KiCad's selection shadows, is taken at a page that fills the canvas.
    pub fn build(&mut self, schematic: &Schematic, colors: Vec<(i32, Color4d)>) -> Scene {
        let built = self.scene_of(schematic, colors);
        self.owner = built.items.iter().enumerate().flat_map(|(k, item)| item.handles.iter().map(move |h| (h.0, k))).collect();
        self.items = built.items;
        self.page_size = built.page_size;
        self.backgrounds = built.backgrounds;
        built.scene
    }

    /// `SCH_PAINTER::draw( SCH_MARKER* )`: KiCad's marker shape at `SCH_MARKER`'s fixed scale, filled in the colour of
    /// `LAYER_ERC_ERR` or `LAYER_ERC_WARN`, on layers above the sheet's items. A selection does not dim them.
    pub fn mark(scene: &mut Scene, markers: &[(V2, Severity)], colors: &[(i32, Color4d)]) {
        if markers.is_empty() {
            return;
        }
        let mut layer = |id: i32| {
            let c = colors.iter().find(|(layer, _)| *layer == id).map_or(Color4d::UNSPECIFIED, |(_, c)| c.clone());
            scene.add_layer(LayerStyle { color: [c.r as f32, c.g as f32, c.b as f32], opacity: c.a as f32, visible: true })
        };
        let (warning, error) = (layer(LAYER_ERC_WARN), layer(LAYER_ERC_ERR));
        for &(at, severity) in markers {
            let outline = MARKER_SHAPE.iter().map(|&(x, y)| at + V2::new(x * MARKER_SCALE_IU, y * MARKER_SCALE_IU)).collect();
            let handle = scene.insert(if severity == Severity::Error { error } else { warning }, &Shape::Polygon { outline, holes: Vec::new() });
            scene.set_emphasis(handle, Emphasis::Keep);
        }
    }

    /// The current sheet of `schematic`, which may be a proposed version of the design, as a scene.
    pub fn scene_of(&self, schematic: &Schematic, colors: Vec<(i32, Color4d)>) -> SheetScene {
        let mut context = SheetContext::new(schematic, self.current, &self.settings.text_vars);
        context.drawing_sheet = self.drawing_sheet.clone();
        let mut render = SchRenderSettings::editor(&self.settings);
        render.layer_colors = colors.into_iter().collect();
        render.world_per_pixel = f64::from(context.page_size().x) / FIT_PIXELS;
        let mut connectivity = Connectivity::defaults(&self.settings);
        if let Some(nets) = self.nets.get(self.current) {
            nets.apply(&mut connectivity);
        }
        build_sheet_scene(&context, &render, &self.settings, &connectivity)
    }

    /// The index in `items` of the item that drew `handle`.
    pub fn item_of(&self, handle: Handle) -> Option<usize> {
        self.owner.get(&handle.0).copied()
    }

    pub fn bounds_of(&self, scene: &Scene, item: usize) -> Option<(V2, V2)> {
        box_of(scene, &self.items[item].handles)
    }

    pub fn bounds(&self, scene: &Scene, ids: &HashSet<Kiid>) -> Option<(V2, V2)> {
        (0..self.items.len()).filter(|&k| ids.contains(&self.items[k].uuid)).filter_map(|k| self.bounds_of(scene, k)).reduce(join)
    }

    /// Selected items draw bright and the rest dims; with no selection everything draws as usual. A selected item's fill
    /// stays as it is, as KiCad keeps it translucent, so it does not cover the item's pins and text.
    pub fn emphasize(&self, scene: &mut Scene, selected: &HashSet<Kiid>) {
        let any = self.items.iter().any(|item| selected.contains(&item.uuid));
        scene.dim_normal = any;
        for item in &self.items {
            let emphasis = if selected.contains(&item.uuid) { Emphasis::Highlight } else { Emphasis::Normal };
            for &h in &item.handles {
                scene.set_emphasis(h, if self.backgrounds.contains(&h) { Emphasis::Normal } else { emphasis });
            }
        }
    }

    pub fn go(&mut self, index: usize) -> bool {
        if index == self.current || index >= self.entries.len() {
            return false;
        }
        self.back.push(self.current);
        self.forward.clear();
        self.current = index;
        true
    }

    pub fn back(&mut self) -> bool {
        let Some(index) = self.back.pop() else { return false };
        self.forward.push(self.current);
        self.current = index;
        true
    }

    pub fn forward(&mut self) -> bool {
        let Some(index) = self.forward.pop() else { return false };
        self.back.push(self.current);
        self.current = index;
        true
    }

    /// The sheet that the sheet item `sheet` on the current sheet shows.
    pub fn child(&self, sheet: Kiid) -> Option<usize> {
        let path = format!("{}/{sheet}", self.entries[self.current].path);
        self.entries.iter().position(|e| e.path == path)
    }

    pub fn parent(&self) -> Option<usize> {
        let path = &self.entries[self.current].path;
        let parent = &path[..path.rfind('/')?];
        self.entries.iter().position(|e| e.path == parent)
    }

    pub fn screen<'a>(&self, schematic: &'a Schematic) -> &'a Screen {
        screen_of(schematic, self.current)
    }

    /// The current sheet when it holds one of `ids`, else the first sheet that does.
    pub fn holding(&self, schematic: &Schematic, ids: &HashSet<Kiid>) -> Option<usize> {
        let holds = |k: usize| screen_of(schematic, k).items.iter().any(|item| ids.contains(&item.uuid()));
        if holds(self.current) { Some(self.current) } else { (0..self.entries.len()).find(|&k| holds(k)) }
    }

    /// The sheet `step` places away from the current one in page-number order.
    pub fn by_page(&self, step: isize) -> Option<usize> {
        let mut order: Vec<usize> = (0..self.entries.len()).collect();
        order.sort_by(|&a, &b| compare_page_num(&self.entries[a].page, &self.entries[b].page));
        let at = order.iter().position(|&k| k == self.current)? as isize + step;
        usize::try_from(at).ok().and_then(|at| order.get(at).copied())
    }
}

pub fn box_of<'a>(scene: &Scene, handles: impl IntoIterator<Item = &'a Handle>) -> Option<(V2, V2)> {
    handles.into_iter().filter_map(|&h| scene.bounds(h)).reduce(join)
}

pub fn join((a0, a1): (V2, V2), (b0, b1): (V2, V2)) -> (V2, V2) {
    (V2::new(a0.x.min(b0.x), a0.y.min(b0.y)), V2::new(a1.x.max(b1.x), a1.y.max(b1.y)))
}

fn screen_of(schematic: &Schematic, sheet: usize) -> &Screen {
    &schematic.screens[schematic.hierarchy[sheet].screen].screen
}

/// Whether the item with `id` on the current sheet is a sheet, for enter on double click.
pub fn is_sheet(schematic: &Schematic, sheets: &Sheets, id: Kiid) -> bool {
    sheets.screen(schematic).sheets().any(|s| s.uuid == id)
}
