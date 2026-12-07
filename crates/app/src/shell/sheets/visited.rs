use std::collections::{HashMap, HashSet};

use kelvin_engine::geom::V2;
use kelvin_engine::settings::color4d::Color4d;
use kelvin_engine::settings::eeschema_settings::EeschemaSettings;
use kelvin_render::sch::{ItemHandles, SheetContext, SheetLayers};
use kelvin_render::{Handle, Scene};

use super::super::groups::Groups;
use super::super::{SHEET, State, View, sheet_scene};
use super::{Sheets, SubItem};
use crate::theme::schematic::sheet_colors;

const KEPT_PRIMITIVES: usize = 200_000;

#[derive(PartialEq)]
struct VisitKey {
    sheet: usize,
    revision: u64,
    zoom: f64,
    colors: Vec<(i32, Color4d)>,
    cfg: EeschemaSettings,
}

struct Visit {
    key: VisitKey,
    scene: Scene,
    layers: SheetLayers,
    items: Vec<ItemHandles>,
    subs: Vec<SubItem>,
    owner: HashMap<u32, usize>,
    backgrounds: HashSet<Handle>,
    page_size: V2,
    groups: Groups,
}

#[derive(Default)]
pub(super) struct Visits {
    kept: Vec<Visit>,
    #[cfg(test)]
    pub(super) hits: usize,
}

impl Sheets {
    pub fn forget_visits(&mut self) {
        self.visits.kept.clear();
    }

    #[cfg(test)]
    pub fn revisits(&self) -> usize {
        self.visits.hits
    }

    fn keep_visit(&mut self, key: VisitKey, built: &Scene) {
        let (scene, layers) = self.layers.reissue(built);
        self.visits.kept.retain(|visit| visit.key.sheet != key.sheet);
        self.visits.kept.push(Visit {
            key,
            scene,
            layers,
            items: self.items.clone(),
            subs: self.subs.clone(),
            owner: self.owner.clone(),
            backgrounds: self.backgrounds.clone(),
            page_size: self.page_size,
            groups: self.groups.clone(),
        });
        let mut primitives = 0;
        let mut first = self.visits.kept.len();
        while first > 0 && primitives + self.visits.kept[first - 1].scene.primitive_count() <= KEPT_PRIMITIVES {
            first -= 1;
            primitives += self.visits.kept[first].scene.primitive_count();
        }
        self.visits.kept.drain(..first);
    }

    fn revisit(&mut self, key: &VisitKey) -> Option<Scene> {
        let at = self.visits.kept.iter().position(|visit| visit.key == *key)?;
        let visit = self.visits.kept.remove(at);
        let (scene, layers) = visit.layers.reissue(&visit.scene);
        self.layers = layers;
        self.items = visit.items.clone();
        self.subs = visit.subs.clone();
        self.owner = visit.owner.clone();
        self.backgrounds = visit.backgrounds.clone();
        self.page_size = visit.page_size;
        self.groups = visit.groups.clone();
        self.zoom = visit.key.zoom;
        self.visits.kept.push(visit);
        #[cfg(test)]
        {
            self.visits.hits += 1;
        }
        Some(scene)
    }
}

impl State {
    pub(in super::super) fn arrive_at_sheet(&mut self) {
        if self.ghost() {
            return;
        }
        let insets = self.panel_insets(View::Schematic);
        let colors = sheet_colors(self.ui.layer_colors, &self.theme.c, self.ui.user_theme.as_deref());
        let (Some(engine), Some(sheets)) = (&self.engine, self.sheets.as_mut()) else { return };
        let Some(schematic) = &engine.design().schematic else { return };
        let page = SheetContext::new(schematic, sheets.current, &sheets.settings.text_vars).page_size();
        let canvas = &self.canvases[SHEET];
        let zoom = match self.ui.view == View::Schematic && canvas.viewport()[0] > 0.0 {
            true => canvas.framing(V2::ZERO, page, insets).1,
            false => canvas.points_per_nm,
        };
        let key = VisitKey { sheet: sheets.current, revision: engine.revision(), zoom, colors, cfg: (*self.ui.eeschema).clone() };
        let scene = match sheets.revisit(&key) {
            Some(scene) => scene,
            None => {
                let scene = sheet_scene(sheets, engine.design(), engine.project.as_ref(), zoom, key.colors.clone(), &self.ui.eeschema);
                sheets.keep_visit(key, &scene);
                scene
            }
        };
        self.canvases[SHEET].scene = scene;
        self.emphasize();
    }
}

#[cfg(test)]
#[path = "visited_tests.rs"]
mod tests;
