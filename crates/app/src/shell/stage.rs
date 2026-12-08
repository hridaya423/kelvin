use std::collections::HashSet;

use kelvin_app::canvas::{self, Canvas, Insets};
use kelvin_engine::geom::V2;
use kelvin_engine::geom::corner_strategy::CornerStrategy;
use kelvin_engine::geom::shape::ARC_LOW_DEF;
use kelvin_engine::geom::shape_poly_set::ShapePolySet;
use kelvin_engine::kiid::Kiid;
use rune::{Align, Cursor, El, PointerEvent, Tx, col, el, text};
use serde_json::json;

use super::model::Selection;
use super::open::Opening;
use super::probe;
use super::{BOARD, FOOTPRINT, GERBER, SHEET, SYMBOL, State, View, footprint_editor, gerbview, hierarchy, inspector, layers_panel, props, symbol_editor, tools, viewer3d};
use crate::theme::{motion, radius, space, text as ty};

const HIT_SLOP_POINTS: f64 = 4.0;

pub fn canvases(s: &mut State) -> &mut [Canvas] {
    &mut s.canvases
}

fn index_of(view: View) -> usize {
    match view {
        View::Board | View::Board3d => BOARD,
        View::Schematic => SHEET,
        View::Gerber => GERBER,
        View::Footprint => FOOTPRINT,
        View::Symbol => SYMBOL,
    }
}

fn world(canvas: &Canvas, point: [f32; 2]) -> V2 {
    let w = canvas.world_at([f64::from(point[0]), f64::from(point[1])]);
    V2::new(w[0].round() as i32, w[1].round() as i32)
}

fn title_case(kind: &str) -> String {
    let words = kind.replace('_', " ");
    let mut chars = words.chars();
    chars.next().map(|f| f.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

impl State {
    pub fn set_selection(&mut self, mut ids: HashSet<Kiid>) {
        for component in &self.doc.components {
            let touched = component.footprint_id.is_some_and(|f| ids.contains(&f)) || component.symbols.iter().any(|r| ids.contains(&r.id));
            if touched {
                ids.extend(component.footprint_id);
                ids.extend(component.symbols.iter().map(|r| r.id));
            }
        }
        self.selected = std::sync::Arc::new(ids);
        self.selection_order.retain(|id| self.selected.contains(id));
        let mut added: Vec<Kiid> = self.selected.iter().filter(|id| !self.selection_order.contains(id)).copied().collect();
        added.sort();
        self.selection_order.extend(added);
        self.emphasize();
        self.doc.selection = self.describe_selection();
        if self.ui.view == View::Board && let [only] = self.shown_selection()[..] {
            self.start_stand_in_note(only);
        }
        super::net_navigator::follow(self);
    }

    pub(super) fn catch_up_sheet_emphasis(&mut self) -> bool {
        let stale = self.sheets.as_ref().is_some_and(|sheets| sheets.emphasis_stale);
        if stale && !self.sheet_ghost_shown() && super::workspace::split::shows(self, View::Schematic) {
            self.emphasize();
            return true;
        }
        false
    }

    pub fn focus_on_items(&mut self, items: Vec<Kiid>) {
        self.focus_items = items;
        self.emphasize();
    }

    pub fn emphasize(&mut self) {
        self.tools.select.hover = None;
        let ghost = self.sheet_ghost_shown();
        let sheet_shown = super::workspace::split::shows(self, View::Schematic);
        if let Some(sheets) = self.sheets.as_mut().filter(|_| !ghost) {
            if sheet_shown {
                sheets.emphasize(&mut self.canvases[SHEET].scene, &self.selected, &self.focus_items);
            }
            sheets.emphasis_stale = !sheet_shown;
        }
        let emphasis = self.board_emphasis();
        if let Some(pcb) = self.pcb.as_mut() {
            let board = pcb.board().clone();
            pcb.select_footprints(&mut self.canvases[BOARD].scene, &board, &emphasis.selected);
        }
        if let Some(pcb) = self.pcb.as_mut() {
            pcb.emphasize(&mut self.canvases[BOARD].scene, &emphasis.brightened, &emphasis.nets);
        }
        self.sync_marker_path();
        let symbol = &self.symbol_editor;
        super::symbol_editor::emphasize(&symbol.parts, &symbol.backgrounds, &mut self.canvases[SYMBOL].scene, &self.selected);
        let fe = &mut self.footprint_editor;
        if let Some(pcb) = fe.pcb.as_mut() {
            let mut lit = HashSet::clone(&self.selected);
            lit.extend(self.pad_table.as_ref().and_then(|table| table.rows.get(table.active.0)).and_then(|draft| Kiid::parse(&draft.id)));
            pcb.emphasize(&mut self.canvases[FOOTPRINT].scene, &lit, &[]);
        }
    }

    pub(crate) fn board_emphasis(&self) -> super::pcb::BoardEmphasis {
        let mut brightened = HashSet::clone(&self.selected);
        brightened.extend(self.ghost_lit().into_iter().flatten().copied());
        brightened.extend(super::tools::brightened(self));
        brightened.extend(self.focus_items.iter().copied());
        let nets = self.net.into_iter().chain(self.also_nets.iter().copied()).collect();
        super::pcb::BoardEmphasis { selected: self.selected.clone(), brightened, nets }
    }

    pub fn set_net(&mut self, net: Option<i32>) {
        if net != self.net && self.net.is_some() {
            self.last_net = self.net;
        }
        self.current_net = net;
        self.apply_net(net);
    }

    fn apply_net(&mut self, net: Option<i32>) {
        let changed = net != self.net;
        self.net = net;
        self.also_nets.clear();
        if changed {
            self.cross_probe_net();
        }
        self.emphasize();
    }

    pub fn clear_highlight(&mut self) {
        self.set_net(None);
        self.last_net = None;
    }

    pub fn toggle_net_highlight(&mut self) {
        let turn_on = self.net.is_none() && self.current_net.is_some();
        self.apply_net(if turn_on { self.current_net } else { None });
    }

    pub fn toggle_last_net_highlight(&mut self) {
        let last = self.last_net;
        self.last_net = self.net;
        self.current_net = last;
        self.apply_net(last);
    }

    pub fn highlight_net_selection(&mut self) {
        let Some(pcb) = &self.pcb else { return };
        let nets = pcb.selection_nets(pcb.board(), &self.selected);
        match nets.first() {
            Some(&net) => {
                self.set_net(Some(net));
                self.also_nets = nets.iter().copied().skip(1).collect();
                self.emphasize();
            }
            None => {
                if let Some(point) = self.ui.pointer {
                    self.pick_net_at(point, false);
                }
            }
        }
    }

    pub fn highlight_net_under_pointer(&mut self) {
        if let Some(point) = self.ui.pointer {
            self.highlight_net_at(point);
        }
    }

    pub fn highlight_net_at(&mut self, point: [f32; 2]) {
        self.pick_net_at(point, true);
    }

    fn pick_net_at(&mut self, point: [f32; 2], toggle: bool) {
        let Some(pcb) = &self.pcb else { return };
        let canvas = &self.canvases[BOARD];
        let slop = (HIT_SLOP_POINTS / canvas.points_per_nm).round() as i32;
        let net = pcb.net_at(&canvas.scene, pcb.board(), world(canvas, point), slop);
        self.set_net(if toggle && net == self.net { None } else { net });
    }

    pub fn travel_to_net(&mut self, code: i32) {
        if !self.board_drawn() {
            return;
        }
        self.set_view(View::Board);
        self.set_net(Some(code));
        let bounds = self.pcb.as_ref().and_then(|pcb| pcb.net_bounds(&self.canvases[BOARD].scene, code));
        if let Some((lo, hi)) = bounds {
            self.go_to(lo, hi, true);
        }
    }

    pub fn shown_selection(&self) -> Vec<Kiid> {
        match (self.ui.view, &self.sheets, &self.pcb) {
            (View::Schematic, Some(sheets), _) => sheets.items.iter().map(|i| i.uuid).filter(|id| self.selected.contains(id)).chain(sheets.sub_selected(&self.selected)).collect(),
            (View::Board, _, Some(pcb)) => pcb.on_board(&self.selected),
            (View::Footprint, _, _) => self.footprint_editor.pcb.as_ref().map(|pcb| pcb.on_board(&self.selected)).unwrap_or_default(),
            (View::Symbol, _, _) => self.symbol_editor.parts.iter().map(|p| p.id).filter(|id| self.selected.contains(id)).collect(),
            _ => Vec::new(),
        }
    }

    fn describe_selection(&self) -> Option<Selection> {
        let engine = self.engine.as_ref()?;
        let shown = self.shown_selection();
        let first = *shown.first()?;
        let (groups, actions) = match (self.ui.view, &self.sheets, &engine.design().schematic, &engine.design().board) {
            (View::Schematic, Some(sheets), Some(schematic), _) => {
                let picked = props::screen_items(sheets.screen(schematic), &shown, &schematic.hierarchy[sheets.current].path);
                let mut groups = props::groups(&picked, None, None);
                let rows = props::sheet_hierarchical_path(&picked, schematic, &engine.design().text_vars, sheets.current).into_iter().chain(props::text_exclusion_row(&picked));
                if let Some(last) = groups.last_mut() {
                    last.props.extend(rows);
                }
                (groups, props::item_actions(&picked))
            }
            (View::Board, _, _, Some((_, board))) => {
                let is_symbol = |id: &Kiid| self.doc.components.iter().any(|component| component.symbols.iter().any(|symbol| symbol.id == *id));
                let ids: HashSet<Kiid> = if self.selected.len() <= 8 {
                    self.selected.iter().filter(|id| !is_symbol(id)).copied().collect()
                } else {
                    let symbols: HashSet<Kiid> = self.doc.components.iter().flat_map(|component| component.symbols.iter().map(|symbol| symbol.id)).collect();
                    self.selected.iter().filter(|id| !symbols.contains(id)).copied().collect()
                };
                let picked = match self.pcb.as_ref().filter(|pcb| pcb.indexes_board(board)) {
                    Some(pcb) => props::painted_board_items(board, &ids, |id| pcb.painted(id)),
                    None => props::board_items(board, &ids),
                };
                (props::groups(&picked, Some(board), Some(self.display_origin_transforms())), props::item_actions(&picked))
            }
            (View::Footprint, ..) => match self.footprint_editor.board.as_ref() {
                Some(board) => {
                    let picked = props::board_items(board, &self.selected);
                    (props::groups(&picked, Some(board), Some(self.display_origin_transforms())), props::item_actions(&picked))
                }
                None => (Vec::new(), Vec::new()),
            },
            _ => (Vec::new(), Vec::new()),
        };
        if shown.len() > 1 {
            return Some(Selection { kind: String::new(), reference: format!("{} objects selected", shown.len()), value: String::new(), groups, actions, stand_in: None });
        }
        let (kind, label) = match self.ui.view {
            View::Board | View::Board3d | View::Gerber | View::Footprint => tools::description(self, first)?,
            View::Symbol => return None,
            View::Schematic => match self.sheets.as_ref().and_then(|sheets| sheets.subs.iter().find(|sub| sub.id == first)) {
                Some(sub) => (sub.kind.to_owned(), sub.label.clone()),
                None => {
                    let item = engine.query("item", &json!({ "id": first.to_string() })).ok()?;
                    (item["kind"].as_str().unwrap_or_default().to_owned(), item["label"].as_str().unwrap_or_default().to_owned())
                }
            },
        };
        let component = self.doc.components.iter().find(|c| c.footprint_id == Some(first) || c.symbols.iter().any(|r| r.id == first));
        let kind = title_case(&kind);
        let (reference, value) = match component {
            Some(c) => (c.reference.clone(), c.value.clone()),
            None => (label, String::new()),
        };
        Some(Selection { kind, reference, value, groups, actions, stand_in: None })
    }

    pub fn selection_bounds(&self) -> Option<(V2, V2)> {
        self.selection_bounds_in(self.ui.view)
    }

    pub(super) fn selection_bounds_in(&self, view: View) -> Option<(V2, V2)> {
        match (view, &self.sheets, &self.pcb) {
            (View::Schematic, Some(sheets), _) => sheets.bounds(&self.canvases[SHEET].scene, &self.selected),
            (View::Board, _, Some(pcb)) => pcb.bounds(&self.canvases[BOARD].scene, &self.selected),
            _ => None,
        }
    }

    pub fn zoom_to_selection(&mut self, animate: bool) {
        match self.selection_bounds() {
            Some((lo, hi)) => self.frame(index_of(self.ui.view), lo, hi, animate),
            None => self.fit(self.ui.view, animate),
        }
    }

    pub fn go_to_marker(&mut self, at: [i64; 2], items: &[String]) {
        let ids: std::collections::HashSet<_> = items.iter().filter_map(|id| kelvin_engine::kiid::Kiid::parse(id)).collect();
        let selected = !ids.is_empty();
        self.set_selection(ids);
        if selected && self.selection_bounds().is_some() {
            self.focus_on_selection();
            return;
        }
        let canvas = &mut self.canvases[index_of(self.ui.view)];
        let scale = canvas.points_per_nm;
        canvas.jump_to(([at[0] as f64, at[1] as f64], scale));
    }

    pub fn focus_on_selection(&mut self) {
        let Some((lo, hi)) = self.selection_bounds() else { return };
        self.focus_on_location([(f64::from(lo.x) + f64::from(hi.x)) / 2.0, (f64::from(lo.y) + f64::from(hi.y)) / 2.0]);
    }

    pub fn focus_on_location(&mut self, at: [f64; 2]) {
        let [left, top, right, bottom] = self.panel_insets(self.ui.view);
        let dialog = self.dialog_rect();
        let canvas = &mut self.canvases[index_of(self.ui.view)];
        let [width, height] = canvas.viewport();
        let screen = [left, top, width - right, height - bottom];
        let mirror = if canvas.scene.mirror { -1.0 } else { 1.0 };
        let on_screen = [width / 2.0 + mirror * (at[0] - canvas.center[0]) * canvas.points_per_nm, height / 2.0 + (at[1] - canvas.center[1]) * canvas.points_per_nm];
        let shrink = (screen[2] - screen[0]) / 10.0;
        let mut centre_view = !contains([screen[0] + shrink, screen[1] + shrink, screen[2] - shrink, screen[3] - shrink], on_screen);
        if let Some([x0, y0, x1, y1]) = dialog {
            let grow = (x1 - x0) / 10.0;
            centre_view |= contains([x0 - grow, y0 - grow, x1 + grow, y1 + grow], on_screen);
        }
        if !centre_view {
            return;
        }
        let band = dialog.map(|[_, y0, _, y1]| [screen[0], y0, screen[2], y1]);
        let free = unobscured_centre(screen, band.as_slice());
        let scale = canvas.points_per_nm;
        canvas.jump_to(([at[0] - mirror * (free[0] - width / 2.0) / scale, at[1] - (free[1] - height / 2.0) / scale], scale));
    }

    fn dialog_rect(&self) -> Option<[f64; 4]> {
        self.palette.form.as_ref().filter(|f| self.ui.palette_open && f.dialog.is_some())?;
        let ([w, h], [window_w, window_h]) = (rune::memo::layout_size("palette")?, rune::memo::layout_size("shell")?);
        let (x, y) = (f64::from(window_w - w) / 2.0, f64::from(window_h * super::palette::DIALOG_TOP));
        Some([x, y, x + f64::from(w), y + f64::from(h)])
    }

    pub(super) fn cross_probing(&self) -> &kelvin_engine::settings::app_settings_params::AppSettingsParams {
        if self.ui.view == View::Board { &self.ui.pcbnew.base.params } else { &self.ui.eeschema.base.params }
    }

    pub fn cross_probe(&mut self, animate: bool) {
        self.start_cross_flash();
        let (center, zoom) = (self.cross_probing().cross_probing_center_on_items, self.cross_probing().cross_probing_zoom_to_fit);
        if !center {
            return;
        }
        if let Some((lo, hi)) = self.selection_bounds() {
            self.probe_with(lo, hi, animate, zoom);
        }
    }

    pub fn probe_to(&mut self, lo: V2, hi: V2, animate: bool) {
        self.probe_with(lo, hi, animate, true);
    }

    fn probe_with(&mut self, lo: V2, hi: V2, animate: bool, zoom: bool) {
        self.probe_in(self.ui.view, lo, hi, animate, zoom);
    }

    pub(super) fn probe_in(&mut self, view: View, lo: V2, hi: V2, animate: bool, zoom: bool) {
        if hi.x <= lo.x || hi.y <= lo.y {
            return;
        }
        let insets = self.panel_insets(view);
        let canvas = &mut self.canvases[index_of(view)];
        let viewport = canvas.viewport();
        let screen = [viewport[0] / canvas.points_per_nm, viewport[1] / canvas.points_per_nm];
        let editor = if view == View::Board { &probe::BOARD } else { &probe::SCHEMATIC };
        let scale = editor.ratio(lo, hi, screen).filter(|_| zoom).map_or(canvas.points_per_nm, |ratio| canvas.points_per_nm / ratio);
        let target = (canvas.centring(lo, hi, insets, scale), scale);
        if animate { canvas.fly_to(target, motion::SLOW) } else { canvas.jump_to(target) }
    }

    pub fn go_to(&mut self, lo: V2, hi: V2, animate: bool) {
        if hi.x < lo.x || hi.y < lo.y {
            return;
        }
        let insets = self.panel_insets(self.ui.view);
        let context = if self.ui.view == View::Schematic { GO_TO_CONTEXT_NM / super::SCH_IU_NM } else { GO_TO_CONTEXT_NM };
        let canvas = &mut self.canvases[index_of(self.ui.view)];
        let viewport = canvas.viewport();
        let free = [(viewport[0] - insets[0] - insets[2]).max(1.0), (viewport[1] - insets[1] - insets[3]).max(1.0)];
        let size = [f64::from((hi.x - lo.x).max(1)), f64::from((hi.y - lo.y).max(1))];
        let framed = (free[0] / (GO_TO_SHARE * size[0])).min(free[1] / (GO_TO_SHARE * size[1]));
        let target = framed.min(free[0].min(free[1]) / f64::from(context));
        let now = canvas.points_per_nm;
        let scale = if now <= target && now >= target / GO_TO_KEEP { now } else { target };
        let target = (canvas.centring(lo, hi, insets, scale), scale);
        if animate { canvas.fly_to(target, motion::SLOW) } else { canvas.jump_to(target) }
    }

    pub(super) fn panel_insets(&self, view: View) -> Insets {
        let edge = f64::from(space::EDGE);
        let (top, bottom) = ((edge + f64::from(space::CONTROL)).max(f64::from(super::agentbar::covered_above(self))), f64::from(space::STATUS_H + super::agentbar::covered_below(self)));
        if !self.ui.panels {
            return [0.0, top, 0.0, bottom];
        }
        let (left_open, left_width) = match view {
            View::Board => (self.ui.layers_open, layers_panel::WIDTH),
            View::Schematic => (self.ui.hierarchy_open || self.design_blocks.is_some(), hierarchy::WIDTH),
            View::Gerber => (self.ui.layers_open && self.gerbview.loaded() > 0, gerbview::WIDTH),
            View::Board3d => (self.viewer3d.built.is_some() && self.viewer3d.panel_shown(), viewer3d::appearance::WIDTH),
            View::Footprint => (self.engine.is_some() && self.ui.library_tree_open, footprint_editor::WIDTH),
            View::Symbol => (self.engine.is_some() && self.ui.library_tree_open, symbol_editor::WIDTH),
        };
        let right_open = !matches!(view, View::Gerber | View::Board3d) && ((self.ui.checks_open && !matches!(view, View::Footprint | View::Symbol)) || (self.ui.inspector_open && self.doc.selection.is_some() && view != View::Footprint) || (view == View::Symbol && self.symbol_editor.open.is_some()));
        let side = |open: bool, width: f32| if open { edge + f64::from(width) } else { 0.0 };
        let (left_open, right_open) = match view {
            View::Schematic if super::workspace::split::showing_both(self) => (left_open && self.ui.view == view, right_open && self.ui.view == view),
            View::Board if super::workspace::split::sheet_beside(self) => (false, right_open && self.ui.view == view),
            View::Board if super::workspace::split::model_beside(self) => (left_open, false),
            _ => (left_open, right_open),
        };
        [side(left_open, left_width), top, side(right_open, inspector::WIDTH), bottom]
    }

    pub fn view_extent(&self, view: View) -> Option<(V2, V2)> {
        match (view, &self.sheets, &self.pcb) {
            (View::Schematic, Some(sheets), _) => Some((V2::ZERO, sheets.page_size)),
            (View::Board, _, Some(pcb)) => Some(pcb.extent),
            (View::Gerber, _, _) => self.gerber_bounds(),
            (View::Footprint, _, _) => self.footprint_editor.pcb.as_ref().map(|pcb| pcb.extent),
            (View::Symbol, _, _) => self.symbol_editor.extent,
            _ => None,
        }
    }

    pub fn fit(&mut self, view: View, animate: bool) {
        let document = self.pcb.as_ref().filter(|_| view == View::Board).map(|pcb| pcb.zoom_to_fit_extent());
        let Some(extent) = document.or_else(|| self.view_extent(view)) else { return };
        self.frame(index_of(view), extent.0, extent.1, animate);
    }

    pub fn objects_extent(&self) -> Option<(V2, V2)> {
        let sheets = self.sheets.as_ref().filter(|_| self.ui.view == View::Schematic)?;
        sheets.bounds(&self.canvases[SHEET].scene, &sheets.items.iter().map(|i| i.uuid).collect())
    }

    pub fn zoom_to_objects(&mut self, animate: bool) {
        match self.objects_extent() {
            Some((lo, hi)) => self.frame(SHEET, lo, hi, animate),
            None => self.fit(self.ui.view, animate),
        }
    }

    pub fn zoom_to_area(&mut self, lo: V2, hi: V2) {
        self.frame(index_of(self.ui.view), lo, hi, true);
    }

    fn frame(&mut self, index: usize, lo: V2, hi: V2, animate: bool) {
        let insets = self.panel_insets([View::Board, View::Schematic, View::Gerber, View::Footprint, View::Symbol][index]);
        let canvas = &mut self.canvases[index];
        if animate && canvas.viewport()[0] > 0.0 {
            let target = canvas.framing(lo, hi, insets);
            canvas.fly_to(target, motion::SLOW);
        } else {
            canvas.fit(lo, hi, insets);
        }
    }
}

pub(super) fn auto_pan_wanted(s: &State) -> bool {
    s.ui.common.input_auto_pan && tools::any_active(s)
}

pub(super) fn stop_idle_auto_pan(s: &mut State) {
    if !auto_pan_wanted(s) {
        s.canvases.iter_mut().for_each(|canvas| canvas.set_auto_pan([0.0; 2], 0));
    }
}

pub(super) fn auto_pan(s: &mut State, index: usize, point: [f32; 2]) {
    let panning = auto_pan_wanted(s);
    let acceleration = s.ui.common.input_auto_pan_acceleration;
    let canvas = &mut s.canvases[index];
    let direction = if panning { canvas::auto_pan_vector([f64::from(point[0]), f64::from(point[1])], canvas.viewport()) } else { [0.0; 2] };
    canvas.set_auto_pan(direction, acceleration);
}

pub(super) fn wheel_under_dialog(s: &mut State, e: &rune::WheelEvent, tx: &mut Tx) -> bool {
    let index = match s.ui.view {
        View::Board if s.board_drawn() => BOARD,
        View::Schematic if s.sheets.is_some() => SHEET,
        _ => return false,
    };
    let settings = scroll(s);
    for gesture in settings.gestures(e) {
        let canvas = &mut s.canvases[index];
        match gesture {
            canvas::Gesture::Zoom(rotation) => canvas.zoom_by_rotation([f64::from(e.x), f64::from(e.y)], rotation, settings.zoom, tx.clock()),
            canvas::Gesture::Pan(dx, dy) => canvas.pan_by(dx, dy),
        }
    }
    tx.live_only();
    true
}

pub(super) fn scroll(s: &State) -> canvas::Scroll {
    let common = &s.ui.common;
    canvas::Scroll {
        zoom: canvas::ZoomController::from_settings(common.input_zoom_speed_auto, common.input_zoom_acceleration, common.input_zoom_speed),
        zoom_speed: f64::from(common.input_zoom_speed),
        middle_drag: canvas::DragAction::from_setting(common.input_mouse_middle),
        right_drag: canvas::DragAction::from_setting(common.input_mouse_right),
        zoom_modifier: common.input_scroll_modifier_zoom,
        pan_horizontal_modifier: common.input_scroll_modifier_pan_h,
        reverse_zoom: common.input_reverse_scroll_zoom,
        reverse_pan_horizontal: common.input_reverse_scroll_pan_h,
        horizontal_pan: common.input_horizontal_pan,
    }
}

pub(super) fn menu_on_press(s: &State) -> bool {
    canvas::DragAction::from_setting(s.ui.common.input_mouse_right) == canvas::DragAction::Nothing
}

pub(crate) fn slot(s: &State, index: usize) -> El {
    slot_with_cursor(index, tools::cursor_shape(s))
}

fn primary_for(index: usize) -> fn(&mut State, &rune::Drag, &mut Tx) {
    match index {
        BOARD => super::workspace::split::primary_at::<BOARD>,
        SHEET => super::workspace::split::primary_at::<SHEET>,
        _ => tools::primary,
    }
}

fn slot_with_cursor(index: usize, cursor: Cursor) -> El {
    canvas::slot_scrolling(index, canvases, primary_for(index), scroll, tools::touched)
        .key(format!("canvas{index}"))
        .label("Canvas")
        .focusable(true)
        .tab_index(5)
        .on_key(|s: &mut State, ev: &rune::KeyEvent, tx: &mut Tx| super::on_key(s, ev, tx) || !matches!(ev.key, rune::Key::Tab | rune::Key::Function(6)))
        .cursor(cursor)
        .transition(motion::at_once())
        .on_pointer_move_local(move |s: &mut State, e: PointerEvent, tx: &mut Tx| {
            if let Some(last) = s.ui.pointer.filter(|_| canvas::modifier_held(s.ui.common.input_motion_pan_modifier, &tx.mods())) {
                canvases(s)[index].pan_by(f64::from(e.x - last[0]), f64::from(e.y - last[1]));
            }
            if !super::workspace::split::takes_pointer(s, index) {
                tx.live_only();
                return;
            }
            auto_pan(s, index, [e.x, e.y]);
            let window = e.window();
            s.ui.pointer_window = Some([window.x, window.y]);
            tools::moved(s, [e.x, e.y], tx)
        })
        .on_secondary_press_local(move |s: &mut State, e: PointerEvent, tx: &mut Tx| super::workspace::split::secondary_at(s, index, e, tx))
        .on_hover_change(move |s: &mut State, inside, tx| {
            if !inside {
                tools::hover::clear(s);
                s.ui.pointer = None;
                s.ui.pointer_window = None;
                s.canvases[index].set_auto_pan([0.0; 2], 0);
            }
            tx.live_only();
        })
}

const GO_TO_CONTEXT_NM: i32 = 10_000_000;
const GO_TO_SHARE: f64 = 3.0;
const GO_TO_KEEP: f64 = 2.0;

pub(super) fn notice(s: &State, key: &str, title: String, detail: String, busy: bool) -> El {
    let c = &s.theme.c;
    let title = text(title).font(ty::BODY_STRONG).color(c.ink);
    let title = if busy { title.looping(motion::breathe(1.0, 0.55)) } else { title };
    col().key(key.to_owned())
        .max_w(440.0)
        .gap(6.0)
        .items_center()
        .transition(motion::fade(motion::MODERATE, motion::FAST_EXIT))
        .child(title)
        .child(text(detail).font(ty::LABEL).color(c.ink_muted).wrap().align(Align::Center))
}

fn contains([x0, y0, x1, y1]: [f64; 4], [x, y]: [f64; 2]) -> bool {
    (x0..=x1).contains(&x) && (y0..=y1).contains(&y)
}

fn poly_rect([x0, y0, x1, y1]: [f64; 4]) -> ShapePolySet {
    let mut set = ShapePolySet::new();
    set.new_outline();
    for (x, y) in [(x0, y0), (x1, y0), (x1, y1), (x0, y1)] {
        set.append(V2::new(x as i32, y as i32), -1, -1);
    }
    set.outline_mut(0).set_closed(true);
    set
}

pub(super) fn unobscured_centre(screen: [f64; 4], obscuring: &[[f64; 4]]) -> [f64; 2] {
    let mut centre = [(screen[0] + screen[2]) / 2.0, (screen[1] + screen[3]) / 2.0];
    if obscuring.is_empty() {
        return centre;
    }
    let mut free = poly_rect(screen);
    for rect in obscuring {
        free.boolean_subtract(&poly_rect(*rect));
    }
    let bbox = free.bbox(0);
    let step = ((bbox.width().min(bbox.height()) / 10) as i32).max(20);
    while !free.is_empty() {
        let middle = free.bbox(0).centre();
        centre = [f64::from(middle.x), f64::from(middle.y)];
        free.deflate(step, CornerStrategy::AllowAcuteCorners, ARC_LOW_DEF);
    }
    centre
}

fn marquee(s: &State, rect: [f32; 4]) -> El {
    let c = &s.theme.c;
    let touching = rect[2] < rect[0];
    let (x, y) = (rect[0].min(rect[2]), rect[1].min(rect[3]));
    el().key("marquee")
        .pin(Some(x), Some(y), None, None)
        .size((rect[2] - rect[0]).abs(), (rect[3] - rect[1]).abs())
        .radius(radius::INSET / 2.0)
        .fill(c.accent.alpha(if touching { 0.04 } else { 0.08 }))
        .border(1.0, c.accent.alpha(if touching { 0.5 } else { 0.9 }))
}

fn file_name(path: &std::path::Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned())
}

pub fn view(s: &State, window: Option<([f32; 2], f32)>) -> El {
    let fits = |shown: &super::first_picture::Shown| window.is_some_and(|(area, scale)| shown.fits(area, scale, s.adapter));
    let area = el()
        .key("canvas")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(space::STATUS_H))
        .fill(s.theme.c.ground)
        .clip_rounded(0.0)
        .accepts_extensions(&["svg", "dxf", "kicad_pcb", "kicad_sch", "png", "jpg", "jpeg", "kicad_mod", "kicad_sym"])
        .on_drop_files(|s: &mut State, files, _| s.dropped_files(files));
    let content = match (&s.opening, s.ui.view) {
        (_, View::Gerber) => gerbview::stage(s),
        (Opening::Ready, View::Board3d) => viewer3d::stage(s),
        (Opening::Ready, View::Footprint) => footprint_editor::stage(s),
        (Opening::Ready, View::Symbol) => symbol_editor::stage(s),
        (Opening::Ready, View::Board | View::Schematic) if super::workspace::split::active(s) => super::workspace::split::view(s),
        (Opening::Ready, View::Schematic) if s.sheets.is_some() => slot(s, SHEET).secondary_on_down(menu_on_press(s)),
        (Opening::Ready, View::Schematic) => notice(s, "notice", "This project has no schematic".into(), "Open its board with the switch at the top left.".into(), false),
        (Opening::Ready, View::Board) if s.board_drawn() => slot(s, BOARD).secondary_on_down(menu_on_press(s)),
        (Opening::Ready, View::Board) => notice(s, "notice", "This project has no board".into(), "Open its schematic with the switch at the top left.".into(), false),
        (Opening::Loading { path, picture, .. }, view) => picture.shown.as_ref().filter(|shown| view == View::Board && fits(shown)).map(super::first_picture::Shown::view).unwrap_or_else(|| notice(s, "notice", format!("Opening {}", file_name(path)), "The schematic and board load in the background.".into(), true)),
        (Opening::Failed { path, message }, _) => notice(s, "notice", format!("{} did not open", file_name(path)), message.clone(), false),
        (Opening::Empty, _) => notice(s, "notice", "No project is open".into(), "Start Kelvin with a project: kelvin-app path/to/project.kicad_pro".into(), false),
    };
    let centered = !matches!((&s.opening, s.ui.view), (_, View::Gerber) | (Opening::Ready, View::Board3d | View::Footprint | View::Symbol)) && (!matches!(&s.opening, Opening::Ready) || !matches!((s.ui.view, s.sheets.is_some(), s.board_drawn()), (View::Schematic, true, _) | (View::Board, _, true)));
    let area = if centered { area.center().child(content) } else { area.child(content) };
    let cover = s.cover_picture.as_ref().filter(|_| matches!((&s.opening, s.ui.view), (Opening::Ready, View::Board)));
    let area = area.children(cover.map(|(shown, _)| el().key("cover-picture").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).center().inert().transition(motion::at_once()).children(fits(shown).then(|| shown.view()))));
    let canvas_shown = match (&s.opening, s.ui.view) {
        (_, View::Gerber) => s.gerbview.loaded() > 0,
        (Opening::Ready, View::Board3d | View::Footprint | View::Symbol) => true,
        (Opening::Ready, View::Schematic) => s.sheets.is_some(),
        (Opening::Ready, View::Board) => s.board_drawn(),
        _ => false,
    };
    if super::workspace::split::active(s) {
        return area;
    }
    area.children(canvas_overlays(s, canvas_shown))
}

pub(super) fn canvas_overlays(s: &State, canvas_shown: bool) -> Vec<El> {
    let mut out: Vec<El> = tools::grid(s).into_iter().collect();
    out.extend(tools::cursor(s).filter(|_| canvas_shown));
    out.extend(s.ui.marquee.map(|m| marquee(s, m)));
    out.extend(tools::overlay(s));
    out.extend(super::autoplace::overlay(s));
    out.extend(super::plugins::overlay(s));
    out
}

#[cfg(test)]
#[path = "stage_tests.rs"]
mod tests;
