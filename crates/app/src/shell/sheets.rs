use std::collections::{HashMap, HashSet};

use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::project::Project;
use kelvin_engine::project::drawing_sheet::DrawingSheet;
use kelvin_engine::project::read_drawing_sheet;
use kelvin_engine::sch::hierarchy::{Schematic, compare_page_num};
use kelvin_engine::sch::label::LabelKind;
use kelvin_engine::sch::lib_symbol::LibItem;
use kelvin_engine::sch::screen::{SchItem, Screen};
use kelvin_engine::settings::color4d::Color4d;
use kelvin_engine::settings::eeschema_settings::EeschemaSettings;
use kelvin_render::sch::{
    Connectivity, ItemHandles, NetHighlight, SchRenderSettings, SchematicSettings, ScreenMarker, SheetContext, SheetNets, SheetScene,
    build_sheet_scene, cross_probe_connection, net_highlights, sheet_nets,
};
use kelvin_render::{Emphasis, Handle, Scene};

use super::{State, View};
use super::keymap::Action;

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
    backgrounds: HashSet<Handle>,
    nets: Vec<SheetNets>,
    /// The markers of the last electrical rules check.
    pub markers: Vec<ScreenMarker>,
    /// `SCH_EDIT_FRAME::GetHighlightedConnection`.
    pub highlighted: String,
    highlights: Vec<NetHighlight>,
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
        Sheets {
            settings,
            drawing_sheet,
            entries,
            current: 0,
            back: Vec::new(),
            forward: Vec::new(),
            items: Vec::new(),
            page_size: V2::ZERO,
            owner: HashMap::new(),
            backgrounds: HashSet::new(),
            nets,
            markers: Vec::new(),
            highlighted: String::new(),
            highlights: Vec::new(),
        }
    }

    /// Builds the scene of the current sheet in `colors`. Selection shows as scene emphasis, so the world size of a
    /// pixel, which sizes KiCad's selection shadows, is taken at a page that fills the canvas.
    pub fn build(&mut self, schematic: &Schematic, colors: Vec<(i32, Color4d)>, cfg: &EeschemaSettings) -> Scene {
        let built = self.scene_of(schematic, colors, cfg);
        self.owner = built.items.iter().enumerate().flat_map(|(k, item)| item.handles.iter().map(move |h| (h.0, k))).collect();
        self.items = built.items;
        self.page_size = built.page_size;
        self.backgrounds = built.backgrounds;
        built.scene
    }

    /// The current sheet of `schematic`, which may be a proposed version of the design, as a scene, with the user's
    /// appearance settings `cfg`, the net highlight and the markers of the last check.
    pub fn scene_of(&self, schematic: &Schematic, colors: Vec<(i32, Color4d)>, cfg: &EeschemaSettings) -> SheetScene {
        let mut context = SheetContext::new(schematic, self.current, &self.settings.text_vars);
        context.drawing_sheet = self.drawing_sheet.clone();
        let mut render = SchRenderSettings::editor(&self.settings);
        render.apply_appearance(cfg);
        render.layer_colors = colors.into_iter().collect();
        render.world_per_pixel = f64::from(context.page_size().x) / FIT_PIXELS;
        let mut connectivity = Connectivity::defaults(&self.settings);
        if let Some(nets) = self.nets.get(self.current) {
            nets.apply(&mut connectivity);
        }
        if let Some(highlight) = self.highlights.get(self.current) {
            highlight.apply(&mut connectivity);
        }
        let screen = schematic.hierarchy[self.current].screen;
        connectivity.markers = self.markers.iter().filter(|m| m.on_sheet(self.current, screen)).map(|m| m.marker.clone()).collect();
        build_sheet_scene(&context, &render, &self.settings, &connectivity)
    }

    /// `SetHighlightedConnection` and `UpdateNetHighlighting` on every sheet; an empty name highlights nothing.
    pub fn highlight(&mut self, schematic: &Schematic, project: Option<&Project>, connection: String) {
        self.highlights = if connection.is_empty() { Vec::new() } else { net_highlights(schematic, project.map(|p| &p.file), &self.settings, &connection, false) };
        self.highlighted = connection;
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

impl State {
    /// `SCH_EDITOR_CONTROL::ToggleHiddenPins` and the other appearance toggles of the schematic editor: the setting
    /// flips and the sheet draws again. False for another action.
    pub fn toggle_appearance(&mut self, action: Action) -> bool {
        let cfg = &mut self.ui.eeschema;
        let flag = match action {
            Action::SchShowHiddenPins => &mut cfg.appearance_show_hidden_pins,
            Action::SchShowHiddenFields => &mut cfg.appearance_show_hidden_fields,
            Action::SchShowDirectiveLabels => &mut cfg.appearance_show_directive_labels,
            Action::SchShowErcWarnings => &mut cfg.appearance_show_erc_warnings,
            Action::SchShowErcErrors => &mut cfg.appearance_show_erc_errors,
            Action::SchShowErcExclusions => &mut cfg.appearance_show_erc_exclusions,
            Action::SchShowPinAltIcons => &mut cfg.appearance_show_pin_alt_icons,
            _ => return false,
        };
        *flag = !*flag;
        self.rebuild_sheet();
        true
    }

    /// The check mark of a toggle, as `SCH_EDIT_FRAME::setupUIConditions` gives it to the menu; none for an action
    /// that is not a toggle.
    pub fn checked(&self, action: Action) -> Option<bool> {
        let cfg = &self.ui.eeschema;
        Some(match action {
            Action::SchShowHiddenPins => cfg.appearance_show_hidden_pins,
            Action::SchShowHiddenFields => cfg.appearance_show_hidden_fields,
            Action::SchShowDirectiveLabels => cfg.appearance_show_directive_labels,
            Action::SchShowErcWarnings => cfg.appearance_show_erc_warnings,
            Action::SchShowErcErrors => cfg.appearance_show_erc_errors,
            Action::SchShowErcExclusions => cfg.appearance_show_erc_exclusions,
            Action::SchShowPinAltIcons => cfg.appearance_show_pin_alt_icons,
            _ => return self.gerbview_checked(action),
        })
    }

    /// `SendCrossProbeNetName` of the board's net highlight, and the `$NET:` command that the schematic editor runs
    /// on it: the connection of that net is highlighted on every sheet, and nothing when the board highlights no net.
    pub(super) fn cross_probe_net(&mut self) {
        let name = self.net.and_then(|code| self.doc.nets.iter().find(|n| n.code == code)).map(|n| n.name.clone()).unwrap_or_default();
        let (Some(engine), Some(sheets)) = (&self.engine, self.sheets.as_mut()) else { return };
        let Some(schematic) = engine.design().schematic.as_ref() else { return };
        let project = engine.project.as_ref();
        let connection = if name.is_empty() { String::new() } else { cross_probe_connection(schematic, project.map(|p| &p.file), &sheets.settings, &name) };
        if connection == sheets.highlighted {
            return;
        }
        sheets.highlight(schematic, project, connection);
        self.rebuild_sheet();
    }
}

/// Shows the schematic at the first sheet whose screen holds an item that `wanted` accepts, for a snapshot scene.
pub(super) fn show_sheet_with(s: &mut State, wanted: fn(&Screen, &SchItem) -> bool) {
    s.set_view(View::Schematic);
    let schematic = s.engine.as_ref().and_then(|engine| engine.design().schematic.as_ref());
    let found = schematic.and_then(|schematic| {
        schematic.hierarchy.iter().position(|path| {
            let screen = &schematic.screens[path.screen].screen;
            screen.items.iter().any(|item| wanted(screen, item))
        })
    });
    if let Some(index) = found {
        s.go_to_sheet(index);
    }
}

pub(super) fn directive_label(_: &Screen, item: &SchItem) -> bool {
    matches!(item, SchItem::Label(label) if label.kind == LabelKind::Directive)
}

pub(super) fn alternate_pins(screen: &Screen, item: &SchItem) -> bool {
    let SchItem::Symbol(symbol) = item else { return false };
    let lib = screen.lib_symbols.get(&symbol.sch_symbol_library_name());
    lib.is_some_and(|lib| lib.items.iter().any(|lib_item| matches!(lib_item, LibItem::Pin(pin) if !pin.alternates.is_empty())))
}
