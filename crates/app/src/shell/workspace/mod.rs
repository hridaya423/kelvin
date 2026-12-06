pub(crate) mod bom;
pub(crate) mod circuit;
mod memory;
pub(crate) mod scenes;
pub(crate) mod shared;
pub(crate) mod split;
pub(crate) mod sync;
pub(crate) mod tab_strip;

use std::path::{Path, PathBuf};

use super::open::Opening;
use super::keymap::Action;
use super::{State, View, tools};

pub use memory::resident_bytes;

#[derive(Default)]
pub struct Workspace {
    tabs: Vec<Tab>,
    active: usize,
    pub split: split::Split,
    pub bom: bom::Bom,
    pub circuit: Option<circuit::Clip>,
    pub written: Vec<PathBuf>,
}

#[derive(Default)]
struct Tab {
    parked: Option<Box<State>>,
    memory: Memory,
    asked: bool,
    changed: Vec<shared::ChangedElsewhere>,
    quiet: bool,
    announced: bool,
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Memory {
    #[default]
    Unknown,
    Opening(u64),
    Measured(u64),
}

pub struct TabInfo {
    pub index: usize,
    pub title: String,
    pub unsaved: bool,
    pub active: bool,
    pub memory: Memory,
    pub agent: Option<String>,
}

impl Workspace {
    fn ensure_first(&mut self) {
        if self.tabs.is_empty() {
            self.tabs.push(Tab::default());
            self.active = 0;
        }
    }

    pub fn count(&self) -> usize {
        self.tabs.len().max(1)
    }

    pub fn active(&self) -> usize {
        self.active
    }

    pub(crate) fn parked(&self) -> impl Iterator<Item = &State> {
        self.tabs.iter().filter_map(|tab| tab.parked.as_deref())
    }
}

pub(crate) fn hand_app_to(from: &mut State, to: &mut State) {
    std::mem::swap(&mut from.theme, &mut to.theme);
    std::mem::swap(&mut from.keymap, &mut to.keymap);
    std::mem::swap(&mut from.agents, &mut to.agents);
    std::mem::swap(&mut from.manager, &mut to.manager);
    std::mem::swap(&mut from.background_jobs, &mut to.background_jobs);
    std::mem::swap(&mut from.palette, &mut to.palette);
    std::mem::swap(&mut from.updates, &mut to.updates);
    std::mem::swap(&mut from.translations, &mut to.translations);
    std::mem::swap(&mut from.navlib, &mut to.navlib);
    std::mem::swap(&mut from.api, &mut to.api);
    std::mem::swap(&mut from.workspace, &mut to.workspace);
    std::mem::swap(&mut from.ui, &mut to.ui);
    std::mem::swap(&mut from.ui.view, &mut to.ui.view);
    std::mem::swap(&mut from.ui.hierarchy_collapsed, &mut to.ui.hierarchy_collapsed);
    std::mem::swap(&mut from.ui.selected_violation, &mut to.ui.selected_violation);
    std::mem::swap(&mut from.ui.inspect, &mut to.ui.inspect);
    std::mem::swap(&mut from.ui.marquee, &mut to.ui.marquee);
    std::mem::swap(&mut from.ui.hover, &mut to.ui.hover);
    let (leaving, window): (Vec<_>, Vec<_>) = std::mem::take(&mut to.ui.toasts).into_iter().partition(|toast| toast.undo);
    let mut toasts = window;
    for mut toast in std::mem::take(&mut from.ui.toasts) {
        if !toast.undo {
            toast.id = to.ui.next_toast;
            to.ui.next_toast += 1;
            toast.born = to.ui.now;
            toast.leaving = false;
        }
        toasts.retain(|shown| shown.title != toast.title);
        toasts.push(toast);
    }
    toasts.drain(..toasts.len().saturating_sub(3));
    to.ui.toasts = toasts;
    from.ui.toasts = leaving;
    from.leaving.hand_to(&mut to.leaving);
    to.waker = from.waker.take();
    for (canvas, old) in to.canvases.iter_mut().zip(&from.canvases) {
        canvas.set_viewport(old.viewport());
    }
}

fn hand_tab_to(from: &mut State, to: &mut State) {
    hand_app_to(from, to);
    from.manager.swap_project(&mut to.manager);
    std::mem::swap(&mut from.agents, &mut to.agents);
    to.agents.events = from.agents.events.take();
    let port = from.agents.port.or(to.agents.port);
    (from.agents.port, to.agents.port) = (port, port);
    let token = from.agents.token.clone().or_else(|| to.agents.token.clone());
    (from.agents.token, to.agents.token) = (token.clone(), token);
    to.agents.wake_window = None;
    from.agents.wake_window = to.waker.clone();
    std::mem::swap(&mut from.palette.form, &mut to.palette.form);
    std::mem::swap(&mut from.palette.form_from_list, &mut to.palette.form_from_list);
    std::mem::swap(&mut from.palette.import_layers, &mut to.palette.import_layers);
    std::mem::swap(&mut from.ui.palette_open, &mut to.ui.palette_open);
    to.palette.menu = None;
}

pub(crate) fn route_agent_event(s: &mut State, event: super::attach::Event) -> Option<super::attach::Event> {
    if s.agents.denies(&event) {
        s.agents.turn_away(event);
        return None;
    }
    if let Some(parked) = s.workspace.tabs.iter_mut().filter_map(|tab| tab.parked.as_deref_mut()).find(|parked| parked.agents.denies(&event)) {
        parked.agents.turn_away(event);
        return None;
    }
    if s.owns_agent_event(&event) {
        return Some(event);
    }
    match s.workspace.tabs.iter_mut().filter_map(|tab| tab.parked.as_deref_mut()).find(|parked| parked.owns_agent_event(&event)) {
        Some(parked) => {
            parked.agents.queue(event);
            parked.agent_events();
            None
        }
        None => Some(event),
    }
}

pub fn tabs(s: &State) -> Vec<TabInfo> {
    let w = &s.workspace;
    if w.tabs.len() < 2 {
        let title = if s.doc.project.is_empty() && matches!(s.opening, Opening::Empty) { "Kelvin".to_owned() } else { title_of(s) };
        let memory = w.tabs.first().map_or(Memory::Unknown, |tab| tab.memory);
        return vec![TabInfo { index: 0, title, unsaved: s.doc.dirty || s.symbol_editor.edited, active: true, memory, agent: s.agents.waits_for_review().map(str::to_owned) }];
    }
    w.tabs
        .iter()
        .enumerate()
        .map(|(index, tab)| {
            let state = tab.parked.as_deref().unwrap_or(s);
            let agent = state.agents.waits_for_review().map(str::to_owned);
            TabInfo { index, title: title_of(state), unsaved: state.doc.dirty || state.symbol_editor.edited, active: index == w.active, memory: tab.memory, agent }
        })
        .collect()
}

fn title_of(s: &State) -> String {
    match &s.opening {
        Opening::Loading { path, .. } | Opening::Failed { path, .. } if s.doc.project.is_empty() => {
            path.file_stem().map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into_owned())
        }
        _ if s.doc.project.is_empty() => "New tab".to_owned(),
        _ => s.doc.project.clone(),
    }
}

fn opened_file(s: &State) -> Option<PathBuf> {
    match (&s.opening, s.engine.as_ref()) {
        (_, Some(engine)) => {
            let design = engine.design();
            let root = design.schematic.as_ref().and_then(|schematic| schematic.screens.get(schematic.hierarchy.first()?.screen)).map(|loaded| loaded.file.clone());
            engine.project.as_ref().map(|project| project.path.clone()).or_else(|| design.board.as_ref().map(|(file, _)| file.clone())).or(root)
        }
        (Opening::Loading { path, .. } | Opening::Failed { path, .. }, None) => Some(asked_file(path)),
        _ => None,
    }
}

fn asked_file(path: &Path) -> PathBuf {
    if path.is_dir() {
        return super::open::project_file(path).unwrap_or_else(|_| path.to_path_buf());
    }
    let project = path.with_extension("kicad_pro");
    if project.is_file() { project } else { path.to_path_buf() }
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

pub fn tab_of(s: &State, path: &Path) -> Option<usize> {
    let wanted = asked_file(path);
    let w = &s.workspace;
    if w.tabs.is_empty() {
        return opened_file(s).filter(|file| same_file(file, &wanted)).map(|_| 0);
    }
    w.tabs.iter().enumerate().find_map(|(index, tab)| {
        let state = tab.parked.as_deref().unwrap_or(s);
        opened_file(state).filter(|file| same_file(file, &wanted)).map(|_| index)
    })
}

pub fn parked_scenes(s: &State) -> Vec<u64> {
    s.workspace.parked().flat_map(|state| state.canvases.iter().map(|canvas| canvas.scene.id())).collect()
}

fn why_busy(s: &State) -> Option<&'static str> {
    if s.plugin_runs() {
        Some("A plugin runs in this tab. Try again when it ends.")
    } else if s.engine_running() {
        Some("A command still runs in this tab. Try again when it ends.")
    } else if s.saving.is_some() {
        Some("This tab is saving. Try again when the save ends.")
    } else if super::modal_open(s) || s.confirm.is_open() {
        Some("A dialog is open in this tab. Close it first.")
    } else {
        None
    }
}

pub fn busy(s: &State) -> bool {
    why_busy(s).is_some()
}

fn refuse_if_busy(s: &mut State) -> bool {
    let Some(why) = why_busy(s) else { return false };
    super::bell::ring();
    s.toast("Not now", why, false);
    true
}

pub fn show(s: &mut State, index: usize) -> bool {
    if index != s.workspace.active && refuse_if_busy(s) {
        return false;
    }
    activate(s, index)
}

fn settle(s: &mut State) {
    tools::route::give_back_now(s);
    tools::selection_tool(s);
    s.finish_edit();
    s.ui.marquee = None;
    s.ui.pointer = None;
    s.ui.pointer_held = None;
    shared::spread(s);
}

pub fn activate(s: &mut State, index: usize) -> bool {
    s.workspace.ensure_first();
    if index == s.workspace.active || index >= s.workspace.tabs.len() || busy(s) {
        return false;
    }
    let Some(mut incoming) = s.workspace.tabs[index].parked.take() else { return false };
    settle(s);
    let left = s.workspace.active;
    hand_tab_to(s, &mut incoming);
    std::mem::swap(s, &mut *incoming);
    s.workspace.tabs[left].parked = Some(incoming);
    s.workspace.active = index;
    s.manager.shown = s.engine.is_none() && !matches!(s.opening, Opening::Loading { .. });
    s.emphasize();
    true
}

pub fn step(s: &mut State, forward: bool) -> bool {
    let count = s.workspace.count();
    if count < 2 {
        return false;
    }
    let next = if forward { (s.workspace.active + 1) % count } else { (s.workspace.active + count - 1) % count };
    show(s, next)
}

pub(super) fn park_and_add(s: &mut State) {
    s.workspace.ensure_first();
    settle(s);
    let mut fresh = Box::new(State::blank());
    let left = s.workspace.active;
    hand_tab_to(s, &mut fresh);
    std::mem::swap(s, &mut *fresh);
    s.workspace.tabs[left].parked = Some(fresh);
    s.workspace.tabs.push(Tab::default());
    s.workspace.active = s.workspace.tabs.len() - 1;
    s.ui.view = View::Board;
}

pub fn new_tab(s: &mut State) {
    if refuse_if_busy(s) {
        return;
    }
    if s.engine.is_none() && matches!(s.opening, Opening::Empty) {
        crate::project_manager::start(s);
        return;
    }
    park_and_add(s);
    crate::project_manager::start(s);
}

pub fn open_project(s: &mut State, file: PathBuf, override_foreign: bool) -> bool {
    if let Some(index) = tab_of(s, &file) {
        s.manager.shown = false;
        if index != s.workspace.active() {
            show(s, index);
        }
        return true;
    }
    if s.engine.is_none() && !matches!(s.opening, Opening::Loading { .. }) {
        return false;
    }
    if refuse_if_busy(s) {
        return true;
    }
    park_and_add(s);
    crate::project_manager::open_in_place(s, file, override_foreign);
    true
}

pub fn close_active(s: &mut State) {
    if refuse_if_busy(s) {
        return;
    }
    s.before_leaving_the_project(remove_active);
}

pub fn close_tab(s: &mut State, index: usize) {
    if index != s.workspace.active() && !show(s, index) {
        return;
    }
    close_active(s);
}

fn remove_active(s: &mut State) {
    shared::spread(s);
    crate::project_manager::close_current(s);
    s.workspace.ensure_first();
    if s.workspace.tabs.len() == 1 {
        s.switch_project(None);
        s.workspace.tabs[0].memory = Memory::Unknown;
        crate::project_manager::start(s);
        return;
    }
    let closing = s.workspace.active;
    let next = if closing + 1 < s.workspace.tabs.len() { closing + 1 } else { closing - 1 };
    let mut incoming = s.workspace.tabs[next].parked.take().expect("a parked tab holds its project");
    hand_tab_to(s, &mut incoming);
    std::mem::swap(s, &mut *incoming);
    incoming.hand_sessions_to(s);
    super::drop_later(incoming.engine.take());
    super::drop_later(incoming.pcb.take());
    drop(incoming);
    s.workspace.tabs.remove(closing);
    s.workspace.active = if next > closing { next - 1 } else { next };
    s.emphasize();
}

pub fn holds(s: &State) -> bool {
    s.workspace.parked().any(|state| state.saving.is_some() || state.unsaved_work())
}

pub fn ask_before_quit(s: &mut State, quit: impl FnOnce(&mut State) + 'static) {
    s.workspace.ensure_first();
    for tab in &mut s.workspace.tabs {
        tab.asked = false;
    }
    ask_next(s, Box::new(quit));
}

fn ask_next(s: &mut State, quit: Box<dyn FnOnce(&mut State)>) {
    let active = s.workspace.active;
    if !s.workspace.tabs[active].asked {
        s.workspace.tabs[active].asked = true;
        return s.before_leaving_the_project(move |s| ask_next(s, quit));
    }
    let waiting = s.workspace.tabs.iter().position(|tab| !tab.asked && tab.parked.as_deref().is_some_and(State::unsaved_work));
    match waiting {
        Some(index) if activate(s, index) => ask_next(s, quit),
        Some(index) => {
            let name = tabs(s).get(index).map(|tab| tab.title.clone()).unwrap_or_default();
            let why = why_busy(s).unwrap_or_default();
            super::bell::ring();
            s.toast("Kelvin did not quit", format!("{name} has unsaved changes. {why}"), false);
        }
        None => quit(s),
    }
}

pub fn left(s: &mut State) {
    for tab in &mut s.workspace.tabs {
        let Some(parked) = tab.parked.as_deref_mut() else { continue };
        parked.finish_saving();
        let keep = parked.unsaved_work() && !tab.asked;
        parked.close_autosave(keep);
        crate::project_manager::release(parked, keep);
    }
}

pub fn poll(s: &mut State, now: f64) -> bool {
    measure(s);
    bom::refresh(s);
    let mut changed = split::follow(s) | split::build_model(s) | sync::poll(s, now) | shared::spread(s);
    shared::announce(s);
    shared::ask_when_due(s);
    for tab in &mut s.workspace.tabs {
        if let Some(parked) = tab.parked.as_deref_mut() {
            changed |= parked.autosave_tick(now) | parked.agent_events() | super::agentbar::poll(parked);
        }
    }
    changed
}

pub fn run(s: &mut State, action: Action) {
    match action {
        Action::NewTab => new_tab(s),
        Action::NextTab => {
            step(s, true);
        }
        Action::PreviousTab => {
            step(s, false);
        }
        Action::SplitView => split::toggle(s),
        Action::SplitViewModel => split::toggle_model(s),
        Action::ToggleBoardCheck => sync::toggle(s),
        Action::FullWidthPane => split::full_width(s),
        Action::ToggleBom => bom::toggle(s),
        Action::CopyCircuit => circuit::copy(s),
        Action::PasteCircuit => circuit::paste(s),
        _ => {}
    }
}

fn measure(s: &mut State) {
    let loading = matches!(s.opening, Opening::Loading { .. });
    let settled = matches!(s.opening, Opening::Ready) && s.connecting.is_none() && s.rebuilding.is_none();
    s.workspace.ensure_first();
    let active = s.workspace.active;
    let memory = s.workspace.tabs[active].memory;
    s.workspace.tabs[active].memory = match memory {
        Memory::Unknown | Memory::Measured(_) if loading => resident_bytes().map_or(Memory::Unknown, Memory::Opening),
        Memory::Opening(before) if settled => resident_bytes().map_or(Memory::Unknown, |after| {
            let added = after.saturating_sub(before);
            eprintln!("kelvin: {} added {:.0} MB resident", s.doc.project, added as f64 / 1e6);
            Memory::Measured(added)
        }),
        other => other,
    };
    if matches!(memory, Memory::Opening(_)) && matches!(s.workspace.tabs[active].memory, Memory::Measured(_)) {
        warn_on_memory(s);
    }
}

const MEMORY_SHARE: f64 = 0.6;

fn warn_on_memory(s: &mut State) {
    let held: u64 = s.workspace.tabs.iter().map(|tab| if let Memory::Measured(bytes) = tab.memory { bytes } else { 0 }).sum();
    let Some(physical) = memory::physical_bytes() else { return };
    if s.workspace.tabs.len() < 2 || (held as f64) < MEMORY_SHARE * physical as f64 {
        return;
    }
    let gb = |bytes: u64| bytes as f64 / 1e9;
    s.toast("Open tabs use much memory", format!("The {} open projects hold about {:.1} GB of this computer's {:.0} GB. Close a tab you do not need to keep Kelvin quick.", s.workspace.tabs.len(), gb(held), gb(physical)), false);
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod recheck_tests;
