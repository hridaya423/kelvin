use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant};

use crate::core::{BoardItems, carry_connectivity};
use crate::core::checks::{DrcInput, Narrowing, ScopedDrc};
use crate::core::pcb_item::{BoardRef, each_child_id, ids};
use crate::geom::box2::Box2I;
use crate::kiid::Kiid;
use crate::pcb::board::Board;
use crate::pcb::connectivity::ConnectivityData;
use crate::pcb::design_settings::BoardDesignSettings;
use crate::pcb::board_bbox::zone_bbox;
use crate::pcb::drc::code::DrcCode;
use crate::pcb::drc::silk_clearance::{SilkCarry, SilkHits};
use crate::pcb::footprint::Footprint;
use crate::pcb::footprint_bbox::{BoardVisibility, footprint_bbox};
use crate::pcb::item::Drawing;
use crate::pcb::item_bbox::{drawing_bbox, track_bbox};
use crate::pcb::layer::{EDGE_CUTS, MARGIN, PcbLayerId};
use crate::pcb::track::BoardTrack;
use crate::pcb::zone::Zone;

use super::Slots;
use super::check::{Found, GLOBAL_CODES, REGION_SKIPS, collect, reach_needed};
use super::find::net_of;
use crate::pcb::drc::cache::{max_clearance_value, max_clearances};
use super::names::Names;
use super::narrow::{self, Edit, Narrowed, Touch};
use super::region::{EXACT_REACH, Named, Region, RuleReach, board_reach, frame};

pub struct Scene {
    pub global: Vec<Found>,
    pub local: Vec<Found>,
    scoped: ScopedDrc,
    source: Board,
    renetted: Vec<(Kiid, Box2I)>,
    named: Named,
    margin: i32,
    dirty: Option<usize>,
    connectivity: Mutex<Option<ConnectivityData>>,
    silk: Option<Arc<SilkHits>>,
    silk_pending: HashSet<Kiid>,
    narrowed: Narrowed,
}

impl std::fmt::Debug for Scene {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Scene").field("global", &self.global.len()).field("local", &self.local.len()).field("dirty", &self.dirty).finish()
    }
}

#[derive(Clone)]
pub struct Input {
    pub revision: u64,
    pub template: DrcInput,
    pub board: Arc<Board>,
    pub names: Arc<Names>,
    pub items: Arc<BoardItems>,
}

#[derive(Default)]
pub struct Scenes {
    state: Mutex<State>,
    done: Condvar,
}

impl std::fmt::Debug for Scenes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let state = self.state();
        f.debug_struct("Scenes").field("built", &state.built.as_ref().map(|(revision, _)| *revision)).field("building", &state.building).finish()
    }
}

#[derive(Default)]
pub(super) struct State {
    built: Option<(u64, Arc<Scene>)>,
    building: Option<u64>,
    pending: Option<Input>,
    working: bool,
    stores: u64,
    used: Option<Instant>,
    released: bool,
    watching: bool,
}

const IDLE: Duration = if cfg!(test) { Duration::from_millis(400) } else { Duration::from_secs(30) };
const TICK: Duration = if cfg!(test) { Duration::from_millis(50) } else { Duration::from_secs(5) };

impl State {
    fn has(&self, revision: u64) -> bool {
        self.built.as_ref().is_some_and(|(built, _)| *built == revision) || self.building == Some(revision) || self.pending.as_ref().is_some_and(|input| input.revision == revision)
    }

    pub(super) fn store(&mut self, slots: &Arc<Slots>, revision: u64, scene: Arc<Scene>) {
        self.built = Some((revision, scene));
        self.stores += 1;
        self.touch(slots);
    }

    fn touch(&mut self, slots: &Arc<Slots>) {
        self.used = Some(Instant::now());
        self.released = false;
        if !self.watching {
            let weak = Arc::downgrade(slots);
            self.watching = crate::threads::spawn_or_give_back("kelvin-drc-scene-idle", move || release_when_idle(weak)).is_ok();
        }
    }

    fn idle_wait(&mut self) -> Option<Duration> {
        if self.working || self.building.is_some() {
            return Some(TICK);
        }
        let Some(used) = self.used.filter(|_| self.built.is_some() && !self.released) else {
            self.watching = false;
            return None;
        };
        let remaining = IDLE.saturating_sub(used.elapsed());
        if !remaining.is_zero() {
            return Some(remaining);
        }
        if let Some((_, scene)) = &self.built {
            scene.scoped.run_caches().clear();
        }
        self.released = true;
        self.watching = false;
        None
    }

    pub(super) fn store_unless_stored_since(&mut self, slots: &Arc<Slots>, stores: u64, revision: u64, scene: Arc<Scene>) {
        if self.stores == stores {
            self.store(slots, revision, scene);
        }
    }

    pub(super) fn stores(&self) -> u64 {
        self.stores
    }

    #[cfg(test)]
    pub(super) fn built_revision(&self) -> Option<u64> {
        self.built.as_ref().map(|(revision, _)| *revision)
    }
}

impl Scenes {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn has(&self, revision: u64) -> bool {
        self.state().has(revision)
    }

    pub fn wanted(&self) -> bool {
        let state = self.state();
        state.built.is_some() || state.building.is_some() || state.pending.is_some()
    }

    #[cfg(test)]
    pub(super) fn watching(&self) -> bool {
        self.state().watching
    }

    #[cfg(test)]
    pub(super) fn built(&self) -> Option<Arc<Scene>> {
        self.state().built.as_ref().map(|(_, scene)| scene.clone())
    }
}

pub fn request(slots: &Arc<Slots>, input: Input) {
    let mut state = slots.scenes.state();
    if state.has(input.revision) {
        return;
    }
    state.touch(slots);
    state.pending = Some(input);
    if !state.working {
        state.working = true;
        let owned = slots.clone();
        if let Err(work) = crate::threads::spawn_or_give_back("kelvin-drc-scene", move || work(&owned)) {
            drop(state);
            work();
        }
    }
}

fn release_when_idle(slots: Weak<Slots>) {
    loop {
        let Some(live) = slots.upgrade() else {
            return;
        };
        let wait = live.scenes.state().idle_wait();
        drop(live);
        match wait {
            Some(wait) => std::thread::sleep(wait),
            None => return,
        }
    }
}

fn work(slots: &Arc<Slots>) {
    let scenes = &slots.scenes;
    loop {
        let (input, base, stores) = {
            let mut state = scenes.state();
            let Some(input) = state.pending.take() else {
                state.working = false;
                return;
            };
            state.building = Some(input.revision);
            (input, state.built.as_ref().map(|(_, scene)| scene.clone()), state.stores())
        };
        let revision = input.revision;
        let built = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| Scene::of(input, base.as_deref())));
        let mut state = scenes.state();
        state.building = None;
        if let Ok(scene) = built {
            state.store_unless_stored_since(slots, stores, revision, Arc::new(scene));
        }
        scenes.done.notify_all();
    }
}

pub fn scene(slots: &Arc<Slots>, input: Input) -> Arc<Scene> {
    let scenes = &slots.scenes;
    let revision = input.revision;
    let mut state = scenes.state();
    loop {
        if let Some((built, scene)) = &state.built
            && *built == revision
        {
            let scene = scene.clone();
            state.touch(slots);
            return scene;
        }
        if !state.has(revision) {
            break;
        }
        state = scenes.done.wait(state).unwrap_or_else(PoisonError::into_inner);
    }
    let base = state.built.as_ref().map(|(_, scene)| scene.clone());
    drop(state);
    let scene = Arc::new(Scene::of(input, base.as_deref()));
    scenes.state().store(slots, revision, scene.clone());
    scene
}

impl Scene {
    pub fn of(input: Input, base: Option<&Scene>) -> Scene {
        let audit = base.and(std::env::var_os("KELVIN_SCENE_AUDIT")).map(|path| (path, input.clone()));
        let scene = Scene::build(input, base, base.map(|base| base.scoped.board_uuid()));
        if let Some((path, reference)) = audit {
            audit_against_full(&path, &scene, reference);
        }
        scene
    }

    fn build(input: Input, base: Option<&Scene>, board_uuid: Option<Kiid>) -> Scene {
        let Input { template, board, names, items, .. } = input;
        let reach = RuleReach::of(template.rules_text());
        let (mut scoped, prepared) = template.scoped();
        if let Some(board_uuid) = board_uuid {
            scoped.keep_board_uuid(board_uuid);
        }
        if let Some(base) = base {
            scoped.share_run_caches(base.scoped.run_caches());
        }
        let changes = base.filter(|base| reach.local && base.scoped.same_source(&scoped)).and_then(|base| Some((base, changes(&base.source, &prepared)?)));
        match changes.filter(|(_, changes)| !forces_full(changes, &reach)) {
            Some((base, changes)) if changes.is_empty() => {
                let connectivity = Mutex::new(base.take_connectivity());
                Scene { global: base.global.clone(), local: base.local.clone(), scoped, source: prepared, renetted: base.renetted.clone(), named: base.named.clone(), margin: base.margin, dirty: Some(0), connectivity, silk: base.silk.clone(), silk_pending: base.silk_pending.clone(), narrowed: base.narrowed.clone() }
            }
            Some((base, changes)) => Scene::updated(base, &changes, &reach, scoped, prepared, &board, &names, &items),
            None => Scene::full(&reach, scoped, prepared, &board, &names, &items),
        }
    }

    fn full(reach: &RuleReach, scoped: ScopedDrc, prepared: Board, board: &Board, names: &Names, items: &BoardItems) -> Scene {
        let ((found, needed), propagated, connectivity, silk) = scoped.run(prepared.clone(), true, &REGION_SKIPS, None, None, None, |_, _| Narrowing::default(), |context, checker, violations| (collect(context, checker, violations, board, names, items), reach_needed(checker, context.board, max_clearance_value(checker, context.board))));
        let (global, local) = found.into_iter().partition(|found| is_global(found.code));
        let margin = needed.max(board_reach(&propagated));
        scoped.run_caches().evict(&propagated, false, false);
        Scene { global, local, named: reach.named(&propagated), renetted: renetted(&prepared, &propagated), scoped, source: prepared, margin, dirty: None, connectivity: Mutex::new(Some(connectivity)), silk, silk_pending: HashSet::new(), narrowed: Narrowed::default() }
    }

    #[allow(clippy::too_many_arguments)]
    fn updated(base: &Scene, changes: &[Change], reach: &RuleReach, scoped: ScopedDrc, prepared: Board, board: &Board, names: &Names, items: &BoardItems) -> Scene {
        let frame = frame(&prepared);
        let local_codes: Vec<DrcCode> = DrcCode::ALL.into_iter().filter(|code| !GLOBAL_CODES.contains(code)).collect();
        let carried = base.take_connectivity().and_then(|data| carry_connectivity(data, &base.source, &prepared));
        let changed: Arc<HashSet<Kiid>> = Arc::new(changes.iter().flat_map(|change| change.items.iter().copied()).collect());
        let stale: HashSet<Kiid> = changed.iter().chain(&base.silk_pending).copied().collect();
        let stale = Arc::new(stale);
        let silk = base.silk.clone().map(|hits| SilkCarry { hits, changed: stale.clone() });
        let board_uuid = scoped.board_uuid();
        let mut narrowed = Narrowed::default();
        let narrow = |propagated: &Board, design: &BoardDesignSettings| {
            let own = renetted(&prepared, propagated);
            let renetted: Vec<&(Kiid, Box2I)> = base.renetted.iter().chain(&own).collect();
            let touch = changes.iter().fold(Touch::NOTHING, |touch, change| touch.and(change.touch));
            let boxes = changes.iter().flat_map(|change| change.boxes.iter().copied()).collect();
            let margin = base.margin.max(board_reach(propagated)).saturating_add(EXACT_REACH).saturating_add(design.solder_mask_to_copper_clearance.max(0));
            narrowed = narrow::narrowed(Edit { boxes, items: &changed, renetted: &renetted, touch, margin, base: &base.global, board_uuid }, propagated, names);
            narrowed.narrowing()
        };
        let ((mut global, needed, whole), propagated, connectivity, silk) = scoped.run(prepared.clone(), true, &local_codes, carried, silk, None, narrow, |context, checker, violations| {
            let whole = max_clearances(checker, context.board);
            (collect(context, checker, violations, board, names, items), reach_needed(checker, context.board, whole.clearance), whole)
        });
        global.extend(base.global.iter().filter(|found| narrowed.carries(found)).cloned());
        let silk_skipped = narrowed.skips(DrcCode::SilkClearance);
        let (silk, silk_pending) = if silk_skipped { (base.silk.clone(), Arc::unwrap_or_clone(stale)) } else { (silk, HashSet::new()) };
        let margin = needed.max(board_reach(&propagated));
        let named = reach.named(&propagated);
        let own = renetted(&prepared, &propagated);
        let moved: Vec<&(Kiid, Box2I)> = base.renetted.iter().chain(&own).collect();
        let dirty: Vec<Box2I> = changes.iter().flat_map(|change| &change.boxes).chain(moved.iter().map(|(_, bbox)| bbox)).map(|bbox| bbox.inflated_by(margin.saturating_add(EXACT_REACH))).collect();
        let affected = |found: &Found| dirty.iter().any(|bbox| bbox.contains(found.position)) || found.uuids.iter().any(|uuid| changed.contains(uuid) || moved.iter().any(|(id, _)| id == uuid));
        let ignored: Vec<DrcCode> = REGION_SKIPS.iter().chain(&GLOBAL_CODES).copied().collect();
        let (sub, hidden_zones) = Region::of_boxes(dirty.clone()).sub_board(&propagated, &frame, &named, names, margin.saturating_add(EXACT_REACH));
        narrowed.zones_hidden.0 = hidden_zones.iter().filter(|&&hidden| hidden).count();
        if std::env::var_os("KELVIN_DRC_TRACE").is_some() {
            let examined = narrowed.tracks.as_ref().map_or(propagated.tracks.len(), |tracks| tracks.len());
            let skipped: Vec<&str> = narrowed.skipped.iter().map(|code| code.settings_key()).collect();
            let (hidden, zones) = narrowed.zones_hidden;
            eprintln!("drc scene: examined {examined} of {} tracks, hid {hidden} of {zones} zones, skipped {skipped:?}", propagated.tracks.len());
        }
        let hide = |_: &Board, _: &BoardDesignSettings| Narrowing { hidden_zones, ..Narrowing::default() };
        let (fresh, _, _, _) = scoped.run(sub, false, &ignored, None, None, Some(whole), hide, |context, checker, violations| collect(context, checker, violations, board, names, items));
        let local = base.local.iter().filter(|found| !affected(found)).cloned().chain(fresh.into_iter().filter(|found| affected(found))).collect();
        scoped.run_caches().evict(&propagated, silk_skipped, narrowed.skips(DrcCode::ConnectionWidth));
        Scene { global, local, named, renetted: own, scoped, source: prepared, margin, dirty: Some(dirty.len()), connectivity: Mutex::new(Some(connectivity)), silk, silk_pending, narrowed }
    }

    fn take_connectivity(&self) -> Option<ConnectivityData> {
        self.connectivity.lock().unwrap_or_else(PoisonError::into_inner).take()
    }

    #[cfg(test)]
    pub fn cached_entries(&self) -> usize {
        self.scoped.run_caches().entries()
    }

    #[cfg(test)]
    pub fn carried_silk(&self) -> bool {
        self.silk.as_ref().is_some_and(|hits| hits.carried())
    }

    #[cfg(test)]
    pub fn reused_silk_tree_layers(&self) -> usize {
        self.silk.as_ref().map_or(0, |hits| hits.reused_tree_layers())
    }

    #[cfg(test)]
    pub fn renetted_items(&self) -> Vec<Kiid> {
        self.renetted.iter().map(|(id, _)| *id).collect()
    }

    #[cfg(test)]
    pub fn narrowed(&self) -> &Narrowed {
        &self.narrowed
    }

    #[cfg(test)]
    pub fn dirty(&self) -> Option<usize> {
        self.dirty
    }
}

fn audit_against_full(path: &std::ffi::OsStr, scene: &Scene, reference: Input) {
    use std::io::Write;
    let revision = reference.revision;
    let full = Scene::build(reference, None, Some(scene.scoped.board_uuid()));
    let listed = |scene: &Scene| -> Vec<String> {
        let found = scene.global.iter().chain(&scene.local);
        found.map(|found| serde_json::json!([found.code, found.position.x, found.position.y, found.uuids.iter().map(Kiid::to_string).collect::<Vec<_>>(), found.detail]).to_string()).collect()
    };
    let mut counts: HashMap<String, i64> = HashMap::new();
    for marker in listed(scene) {
        *counts.entry(marker).or_default() += 1;
    }
    for marker in listed(&full) {
        *counts.entry(marker).or_default() -= 1;
    }
    let only = |sign: i64| -> Vec<serde_json::Value> {
        let mut markers: Vec<&String> = counts.iter().filter(|(_, count)| count.signum() == sign).flat_map(|(marker, count)| std::iter::repeat_n(marker, count.unsigned_abs() as usize)).collect();
        markers.sort();
        markers.into_iter().map(|marker| serde_json::from_str(marker).expect("a marker is JSON")).collect()
    };
    let path_taken = match scene.dirty {
        Some(0) => "reused",
        Some(_) => "updated",
        None => "full",
    };
    let line = serde_json::json!({ "revision": revision, "path": path_taken, "markers": scene.global.len() + scene.local.len(), "only_updated": only(1), "only_full": only(-1) });
    let written = std::fs::OpenOptions::new().create(true).append(true).open(path).and_then(|mut file| writeln!(file, "{line}"));
    if let Err(error) = written {
        eprintln!("scene audit {}: {error}", std::path::Path::new(path).display());
    }
}

fn is_global(code: &str) -> bool {
    GLOBAL_CODES.iter().any(|global| global.settings_key() == code)
}

struct Change {
    boxes: Vec<Box2I>,
    items: Vec<Kiid>,
    part_or_zone: bool,
    full: bool,
    touch: Touch,
}

fn forces_full(changes: &[Change], reach: &RuleReach) -> bool {
    changes.iter().any(|change| change.full || (change.part_or_zone && reach.reads_places()))
}

fn outline_layer(layer: PcbLayerId) -> bool {
    layer == EDGE_CUTS || layer == MARGIN
}

fn footprint_change(board: &Board, footprint: &Footprint) -> (Box2I, bool) {
    let outline = footprint.drawings.iter().any(|drawing| outline_layer(drawing.layer())) || footprint.zones.iter().any(|zone| zone.is_rule_area);
    (footprint_bbox(board, &BoardVisibility::default(), footprint, true), outline)
}

fn renetted(source: &Board, propagated: &Board) -> Vec<(Kiid, Box2I)> {
    let shape_net = |drawing: &Drawing| match drawing {
        Drawing::Shape(shape) => Some(shape.net),
        _ => None,
    };
    let tracks = source.tracks.iter().zip(propagated.tracks.iter()).filter(|(was, now)| net_of(was) != net_of(now)).map(|(_, now)| (now.uuid(), track_bbox(propagated, now)));
    let drawings = source.drawings.iter().zip(propagated.drawings.iter()).filter(|(was, now)| shape_net(was) != shape_net(now)).filter_map(|(_, now)| Some((now.uuid(), drawing_bbox(propagated, None, now)?)));
    tracks.chain(drawings).collect()
}

fn changes(old: &Board, new: &Board) -> Option<Vec<Change>> {
    if !same_frame(old, new) {
        return None;
    }
    let mut changes = Vec::new();
    let (mut before, mut after) = (Vec::new(), Vec::new());
    let footprints = paired(&old.footprints, &new.footprints, |footprint| footprint.uuid, |a, b| std::ptr::eq(&**a, &**b) || **a == **b)?;
    for (was, now) in footprints {
        let mut change = Change { boxes: Vec::new(), items: Vec::new(), part_or_zone: true, full: false, touch: Touch::ANYTHING };
        for (board, footprint, side) in [(old, was, &mut before), (new, now, &mut after)] {
            if let Some(footprint) = footprint {
                let (bbox, outline) = footprint_change(board, footprint);
                change.boxes.push(bbox);
                let held = ids(BoardRef::Footprint(footprint));
                change.items.extend(&held);
                side.extend(held);
                change.full |= outline;
            }
        }
        changes.push(change);
    }
    if !std::ptr::eq(&*old.tracks, &*new.tracks) {
        for (was, now) in paired(&old.tracks, &new.tracks, BoardTrack::uuid, |a, b| a == b)? {
            let boxes = [(old, was), (new, now)].into_iter().filter_map(|(board, track)| Some(track_bbox(board, track?))).collect();
            before.extend(was.map(BoardTrack::uuid));
            after.extend(now.map(BoardTrack::uuid));
            let items = [was, now].into_iter().flatten().map(BoardTrack::uuid).collect();
            let touch = [(old, was), (new, now)].into_iter().filter_map(|(board, track)| Some(Touch::track(board, track?))).fold(Touch::NOTHING, Touch::and);
            changes.push(Change { boxes, items, part_or_zone: false, full: false, touch });
        }
    }
    if !std::ptr::eq(&*old.zones, &*new.zones) {
        for (was, now) in paired(&old.zones, &new.zones, |zone| zone.uuid, |a, b| a == b)? {
            let full = [was, now].into_iter().flatten().any(|zone: &Zone| zone.is_rule_area || zone.layers.seq().into_iter().any(outline_layer));
            before.extend(was.map(|zone| zone.uuid));
            after.extend(now.map(|zone| zone.uuid));
            let items = [was, now].into_iter().flatten().map(|zone| zone.uuid).collect();
            changes.push(Change { boxes: [was, now].into_iter().flatten().map(zone_bbox).collect(), items, part_or_zone: true, full, touch: Touch::ANYTHING });
        }
    }
    if !std::ptr::eq(&*old.drawings, &*new.drawings) {
        for (was, now) in paired(&old.drawings, &new.drawings, Drawing::uuid, |a, b| a == b)? {
            let full = [was, now].into_iter().flatten().any(|drawing| outline_layer(drawing.layer()));
            let boxes = [(old, was), (new, now)].into_iter().filter_map(|(board, drawing)| drawing_bbox(board, None, drawing?)).collect();
            let (was_ids, now_ids): (Vec<Kiid>, Vec<Kiid>) = (was.into_iter().flat_map(|drawing| ids(BoardRef::Drawing(drawing))).collect(), now.into_iter().flat_map(|drawing| ids(BoardRef::Drawing(drawing))).collect());
            before.extend(&was_ids);
            after.extend(&now_ids);
            let touch = [was, now].into_iter().flatten().map(Touch::drawing).fold(Touch::NOTHING, Touch::and);
            changes.push(Change { boxes, items: was_ids.into_iter().chain(now_ids).collect(), part_or_zone: false, full, touch });
        }
    }
    if shares_a_uuid(old, &before) || shares_a_uuid(new, &after) {
        return None;
    }
    Some(changes)
}

fn shares_a_uuid(board: &Board, changed: &[Kiid]) -> bool {
    let mut owned: HashMap<Kiid, usize> = HashMap::new();
    for &id in changed {
        *owned.entry(id).or_default() += 1;
    }
    let mut held: HashMap<Kiid, usize> = HashMap::new();
    let mut count = |id: Kiid| {
        if owned.contains_key(&id) {
            *held.entry(id).or_default() += 1;
        }
    };
    for footprint in board.footprints.iter() {
        count(footprint.uuid);
        each_child_id(BoardRef::Footprint(footprint), &mut count);
    }
    board.tracks.iter().for_each(|track| count(track.uuid()));
    board.zones.iter().for_each(|zone| count(zone.uuid));
    for drawing in board.drawings.iter() {
        count(drawing.uuid());
        each_child_id(BoardRef::Drawing(drawing), &mut count);
    }
    held.iter().any(|(id, &count)| count > owned[id])
}

type Pairs<'a, T> = Vec<(Option<&'a T>, Option<&'a T>)>;

fn paired<'a, T>(old: &'a [T], new: &'a [T], uuid: impl Fn(&T) -> Kiid, same: impl Fn(&T, &T) -> bool) -> Option<Pairs<'a, T>> {
    let before: HashMap<Kiid, &T> = old.iter().map(|item| (uuid(item), item)).collect();
    let after: HashMap<Kiid, &T> = new.iter().map(|item| (uuid(item), item)).collect();
    let kept_old: Vec<Kiid> = old.iter().map(&uuid).filter(|id| after.contains_key(id)).collect();
    let kept_new: Vec<Kiid> = new.iter().map(&uuid).filter(|id| before.contains_key(id)).collect();
    if kept_old != kept_new || before.len() != old.len() || after.len() != new.len() {
        return None;
    }
    let mut pairs = Vec::new();
    for item in new {
        match before.get(&uuid(item)) {
            Some(&was) if same(was, item) => {}
            Some(&was) => pairs.push((Some(was), Some(item))),
            None => pairs.push((None, Some(item))),
        }
    }
    pairs.extend(old.iter().filter(|item| !after.contains_key(&uuid(item))).map(|item| (Some(item), None)));
    Some(pairs)
}

fn same_frame(a: &Board, b: &Board) -> bool {
    let Board {
        file_format_version_at_load,
        generator,
        legacy_teardrops,
        page,
        title_block,
        layers,
        enabled_layers,
        copper_layer_count,
        design,
        plot_params,
        properties,
        variants,
        current_variant,
        nets,
        footprints: _,
        drawings: _,
        tracks: _,
        embedded_fonts,
        embedded_files,
        points,
        zones: _,
        groups,
        generators,
        markers,
        legacy,
        file_name,
        project: _,
        zone_triangulations: _,
    } = a;
    *file_format_version_at_load == b.file_format_version_at_load
        && *generator == b.generator
        && *legacy_teardrops == b.legacy_teardrops
        && *page == b.page
        && *title_block == b.title_block
        && *layers == b.layers
        && *enabled_layers == b.enabled_layers
        && *copper_layer_count == b.copper_layer_count
        && *design == b.design
        && *plot_params == b.plot_params
        && *properties == b.properties
        && *variants == b.variants
        && *current_variant == b.current_variant
        && *nets == b.nets
        && *embedded_fonts == b.embedded_fonts
        && *embedded_files == b.embedded_files
        && *points == b.points
        && *groups == b.groups
        && *generators == b.generators
        && *markers == b.markers
        && *legacy == b.legacy
        && *file_name == b.file_name
}
