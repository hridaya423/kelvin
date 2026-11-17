use std::collections::{HashMap, HashSet};

use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::project::Project;
use kelvin_engine::project::drawing_sheet::DrawingSheet;
use kelvin_engine::project::read_drawing_sheet;
use kelvin_engine::sch::hierarchy::{Schematic, compare_page_num};
use kelvin_engine::sch::screen::Screen;
use kelvin_engine::settings::color4d::Color4d;
use kelvin_render::sch::{Connectivity, ItemHandles, SchRenderSettings, SchematicSettings, SheetContext, SheetScene, build_sheet_scene};
use kelvin_render::{Emphasis, Scene};

use super::nets::{NetInputs, SheetNets, sheet_nets};

const FIT_PIXELS: f64 = 1400.0;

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
        let net_settings = project.map(|p| p.file.net_settings()).unwrap_or_default();
        let mut aliases: HashMap<String, Vec<String>> = project.map(|p| p.file.bus_aliases().into_iter().collect()).unwrap_or_default();
        for screen in &schematic.screens {
            aliases.extend(screen.screen.bus_aliases.iter().map(|alias| (alias.name.clone(), alias.members.clone())));
        }
        let top_names = schematic
            .top_levels
            .iter()
            .map(|top| schematic.hierarchy.iter().position(|h| h.path.0 == [top.uuid]).map_or_else(|| "Root".to_owned(), |i| entries[i].name.clone()))
            .collect();
        let nets = sheet_nets(
            schematic,
            NetInputs {
                settings: &net_settings,
                aliases,
                text_vars: settings.text_vars.iter().cloned().collect(),
                top_names,
                default: &Connectivity::defaults(&settings).default_net,
            },
        );
        Sheets { settings, drawing_sheet, entries, current: 0, back: Vec::new(), forward: Vec::new(), items: Vec::new(), page_size: V2::ZERO, owner: HashMap::new(), nets }
    }

    /// Builds the scene of the current sheet in `colors`. Selection shows as scene emphasis, so the world size of a
    /// pixel, which sizes KiCad's selection shadows, is taken at a page that fills the canvas.
    pub fn build(&mut self, schematic: &Schematic, colors: Vec<(i32, Color4d)>) -> Scene {
        let built = self.scene_of(schematic, colors);
        self.owner = built.items.iter().enumerate().flat_map(|(k, item)| item.handles.iter().map(move |h| (h.0, k))).collect();
        self.items = built.items;
        self.page_size = built.page_size;
        built.scene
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
            connectivity.nets = nets.styles.clone();
            connectivity.on_bus = nets.on_bus.clone();
        }
        build_sheet_scene(&context, &render, &self.settings, &connectivity)
    }

    /// The item under `at`: the smallest one whose primitives pass within `slop`, else the smallest whose box holds
    /// `at`, as KiCad selects a symbol by its body.
    pub fn item_at(&self, scene: &Scene, at: V2, slop: i32) -> Option<Kiid> {
        let area = |k: usize| self.bounds_of(scene, k).map_or(i128::MAX, |(lo, hi)| i128::from(hi.x - lo.x) * i128::from(hi.y - lo.y));
        let hits: HashSet<usize> = scene.hit_test(at, slop).iter().filter_map(|h| self.owner.get(&h.0).copied()).collect();
        let inside = || {
            (0..self.items.len()).filter(|&k| self.bounds_of(scene, k).is_some_and(|(lo, hi)| at.x >= lo.x && at.x <= hi.x && at.y >= lo.y && at.y <= hi.y))
        };
        let best = hits.into_iter().min_by_key(|&k| area(k)).or_else(|| inside().min_by_key(|&k| area(k)))?;
        Some(self.items[best].uuid)
    }

    /// The items whose boxes lie inside `lo`..`hi`, or touch it when `touching`.
    pub fn items_in(&self, scene: &Scene, lo: V2, hi: V2, touching: bool) -> Vec<Kiid> {
        (0..self.items.len())
            .filter(|&k| {
                self.bounds_of(scene, k).is_some_and(|(a, b)| {
                    if touching { a.x <= hi.x && b.x >= lo.x && a.y <= hi.y && b.y >= lo.y } else { a.x >= lo.x && b.x <= hi.x && a.y >= lo.y && b.y <= hi.y }
                })
            })
            .map(|k| self.items[k].uuid)
            .collect()
    }

    pub fn bounds_of(&self, scene: &Scene, item: usize) -> Option<(V2, V2)> {
        self.items[item].handles.iter().filter_map(|&h| scene.bounds(h)).reduce(|(a0, a1), (b0, b1)| {
            (V2::new(a0.x.min(b0.x), a0.y.min(b0.y)), V2::new(a1.x.max(b1.x), a1.y.max(b1.y)))
        })
    }

    /// The box of the given items on this sheet.
    pub fn bounds(&self, scene: &Scene, ids: &HashSet<Kiid>) -> Option<(V2, V2)> {
        (0..self.items.len()).filter(|&k| ids.contains(&self.items[k].uuid)).filter_map(|k| self.bounds_of(scene, k)).reduce(|(a0, a1), (b0, b1)| {
            (V2::new(a0.x.min(b0.x), a0.y.min(b0.y)), V2::new(a1.x.max(b1.x), a1.y.max(b1.y)))
        })
    }

    /// Selected items draw bright and the rest dims; with no selection everything draws as usual.
    pub fn emphasize(&self, scene: &mut Scene, selected: &HashSet<Kiid>) {
        let any = self.items.iter().any(|item| selected.contains(&item.uuid));
        scene.dim_normal = any;
        for item in &self.items {
            let emphasis = if selected.contains(&item.uuid) { Emphasis::Highlight } else { Emphasis::Normal };
            for &h in &item.handles {
                scene.set_emphasis(h, emphasis);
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
        &schematic.screens[schematic.hierarchy[self.current].screen].screen
    }

    /// The sheet `step` places away from the current one in page-number order.
    pub fn by_page(&self, step: isize) -> Option<usize> {
        let mut order: Vec<usize> = (0..self.entries.len()).collect();
        order.sort_by(|&a, &b| compare_page_num(&self.entries[a].page, &self.entries[b].page));
        let at = order.iter().position(|&k| k == self.current)? as isize + step;
        usize::try_from(at).ok().and_then(|at| order.get(at).copied())
    }
}

/// Whether the item with `id` on the current sheet is a sheet, for enter on double click.
pub fn is_sheet(schematic: &Schematic, sheets: &Sheets, id: Kiid) -> bool {
    sheets.screen(schematic).sheets().any(|s| s.uuid == id)
}
