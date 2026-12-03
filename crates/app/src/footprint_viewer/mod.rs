// Port of KiCad 10.0.8 pcbnew/footprint_viewer_frame.cpp (ReCreateLibraryList, ReCreateFootprintList, ClickOnLibList,
// ClickOnFootprintList, SelectAndViewFootprint, AddFootprintToPCB, OnCharHook) in Kelvin's look.

pub mod scenes;
pub mod view;

use kelvin_engine::library::pattern::CombinedMatcher;
use kelvin_engine::sch::lib_symbol::str_num_cmp_ignore_case;
use kelvin_render::library::footprint_preview;
use rune::TextEdit;
use rune_kit::Kit;

pub use view::view;

use crate::shell::tools;
use crate::shell::{PREVIEW, State, View};
use crate::theme::kit;

pub const TITLE: &str = "Footprint Viewer";
pub const PREVIEW_SIZE: (u32, u32) = (620, 330);

pub struct LibraryEntry {
    pub name: String,
    pub pinned: bool,
}

pub struct FootprintEntry {
    pub name: String,
    pub pads: usize,
    pub description: String,
    pub keywords: String,
}

pub struct Viewer {
    pub library_filter: TextEdit,
    pub footprint_filter: TextEdit,
    pub libraries: Vec<LibraryEntry>,
    pub footprints: Vec<FootprintEntry>,
    pub library: String,
    pub footprint: String,
    pub tab3d: bool,
    pub drawn: bool,
    pub reveal: bool,
    pub kit: Kit,
}

impl Viewer {
    pub fn library_index(&self) -> Option<usize> {
        self.libraries.iter().position(|entry| entry.name == self.library)
    }

    pub fn footprint_index(&self) -> Option<usize> {
        self.footprints.iter().position(|entry| entry.name == self.footprint)
    }

    pub fn lib_id(&self) -> Option<String> {
        (!self.library.is_empty() && !self.footprint.is_empty()).then(|| format!("{}:{}", self.library, self.footprint))
    }

    pub fn current(&self) -> Option<&FootprintEntry> {
        self.footprint_index().map(|index| &self.footprints[index])
    }
}

fn tool(s: &mut State) -> &mut Viewer {
    s.footprint_viewer.as_mut().expect("the footprint viewer is open")
}

fn terms(filter: &str) -> impl Iterator<Item = String> + '_ {
    filter.split([' ', '\t', '\r', '\n']).filter(|term| !term.is_empty()).map(str::to_lowercase)
}

impl State {
    pub fn open_footprint_viewer(&mut self) {
        if self.engine.is_none() {
            return;
        }
        let kit = kit(&self.theme.c);
        self.footprint_viewer = Some(Box::new(Viewer {
            library_filter: TextEdit::new(""),
            footprint_filter: TextEdit::new(""),
            libraries: Vec::new(),
            footprints: Vec::new(),
            library: String::new(),
            footprint: String::new(),
            tab3d: false,
            drawn: false,
            reveal: true,
            kit,
        }));
        self.fpv_recreate_libraries();
    }

    pub fn reveal_footprint_viewer(&mut self, tx: &mut rune::Tx) {
        let Some(viewer) = self.footprint_viewer.as_mut() else { return };
        if !std::mem::take(&mut viewer.reveal) {
            return;
        }
        tx.scroll_into_view(view::library_row_key(&viewer.library));
        if let Some(at) = viewer.footprint_index() {
            tx.scroll_into_view(view::footprint_row_key(at, &viewer.footprint));
        }
    }

    pub fn fpv_close(&mut self) {
        self.footprint_viewer = None;
    }

    pub fn fpv_recreate_libraries(&mut self) {
        let session_pinned = self.ui.common.session_pinned_fp_libs.clone();
        let Some(engine) = self.engine.as_ref() else { return };
        let mut pinned = engine.project.as_ref().map(|project| project.file.pinned_footprint_libs()).unwrap_or_default();
        pinned.extend(session_pinned);
        let mut nicknames: Vec<String> = engine.libraries().chooser_rows(kelvin_engine::library::LibraryKind::Footprint).map(|row| row.nickname.clone()).collect();
        nicknames.sort_by(|a, b| str_num_cmp_ignore_case(a, b));
        let filter = tool(self).library_filter.text.clone();
        let mut matches: Vec<&String> = Vec::new();
        if filter.is_empty() {
            matches.extend(nicknames.iter());
        } else {
            for term in terms(&filter) {
                let matcher = CombinedMatcher::new(&term);
                matches.extend(nicknames.iter().filter(|nickname| matcher.find(&nickname.to_lowercase()).is_some()));
            }
        }
        let (pinned_matches, other_matches): (Vec<&String>, Vec<&String>) = matches.into_iter().partition(|nickname| pinned.contains(nickname));
        let libraries: Vec<LibraryEntry> =
            pinned_matches.into_iter().map(|name| LibraryEntry { name: name.clone(), pinned: true }).chain(other_matches.into_iter().map(|name| LibraryEntry { name: name.clone(), pinned: false })).collect();
        let viewer = tool(self);
        viewer.libraries = libraries;
        if viewer.library_index().is_some() {
            return;
        }
        match viewer.libraries.first().map(|entry| entry.name.clone()) {
            Some(first) => self.fpv_click_library(&first),
            None => {
                viewer.library.clear();
                viewer.footprint.clear();
                viewer.footprints.clear();
                self.fpv_preview();
            }
        }
    }

    pub fn fpv_click_library(&mut self, name: &str) {
        let viewer = tool(self);
        if viewer.library == name {
            return;
        }
        viewer.library = name.to_owned();
        viewer.footprint.clear();
        viewer.reveal = true;
        self.fpv_recreate_footprints();
    }

    pub fn fpv_recreate_footprints(&mut self) {
        let Some(engine) = self.engine.as_ref() else { return };
        let viewer = self.footprint_viewer.as_ref().expect("the footprint viewer is open");
        let library = viewer.library.clone();
        let filter = viewer.footprint_filter.text.clone();
        let loaded = (!library.is_empty()).then(|| engine.libraries().footprint_library(&library).ok()).flatten();
        let mut listed = Vec::new();
        if let Some(loaded) = loaded {
            let matchers: Vec<(String, CombinedMatcher)> = terms(&filter).map(|term| (term.clone(), CombinedMatcher::new(&term))).collect();
            for (info, search_terms) in loaded.infos.iter().zip(&loaded.terms) {
                let excluded = matchers.iter().any(|(term, matcher)| {
                    let mut matched = matcher.score_terms(search_terms).0;
                    if term.parse::<f64>().is_ok() && atoi(term) == info.pad_count as i64 {
                        matched += 1;
                    }
                    matched == 0
                });
                if !excluded {
                    listed.push(FootprintEntry { name: info.name.clone(), pads: info.pad_count, description: info.description.clone(), keywords: info.keywords.clone() });
                }
            }
        }
        let viewer = tool(self);
        viewer.footprints = listed;
        if viewer.library.is_empty() {
            viewer.footprint.clear();
        }
        if viewer.footprint_index().is_some() {
            return;
        }
        match viewer.footprints.first().map(|entry| entry.name.clone()) {
            Some(first) => self.fpv_click_footprint(&first),
            None => {
                viewer.footprint.clear();
                self.fpv_preview();
            }
        }
    }

    pub fn fpv_click_footprint(&mut self, name: &str) {
        let viewer = tool(self);
        if viewer.footprints.is_empty() || viewer.footprint.eq_ignore_ascii_case(name) && !viewer.footprint.is_empty() {
            return;
        }
        viewer.footprint = name.to_owned();
        viewer.reveal = true;
        self.fpv_preview();
    }

    pub fn fpv_step_library(&mut self, down: bool) {
        let viewer = tool(self);
        let Some(at) = viewer.library_index() else { return };
        let next = if down { at + 1 } else { at.wrapping_sub(1) };
        if let Some(name) = viewer.libraries.get(next).map(|entry| entry.name.clone()) {
            self.fpv_click_library(&name);
        }
    }

    pub fn fpv_step_footprint(&mut self, down: bool) {
        let viewer = tool(self);
        let Some(at) = viewer.footprint_index() else { return };
        let next = if down { at + 1 } else { at.wrapping_sub(1) };
        if let Some(name) = viewer.footprints.get(next).map(|entry| entry.name.clone()) {
            self.fpv_click_footprint(&name);
        }
    }

    pub fn fpv_show_3d(&mut self, on: bool) {
        tool(self).tab3d = on;
        self.fpv_preview();
    }

    fn fpv_preview(&mut self) {
        let viewer = self.footprint_viewer.as_ref().expect("the footprint viewer is open");
        let (lib_id, tab3d) = (viewer.lib_id(), viewer.tab3d);
        let palette = self.ui.layer_colors.board(self.theme.c.appearance);
        if let Some(lib_id) = lib_id.as_ref().filter(|_| tab3d) {
            self.start_footprint_3d(lib_id);
        }
        let shown = lib_id.zip(self.engine.as_ref()).and_then(|(lib_id, engine)| engine.libraries().footprint(&lib_id).ok()).and_then(|footprint| footprint_preview(&footprint, palette, PREVIEW_SIZE));
        let drawn = shown.is_some();
        if let Some(shown) = shown {
            let canvas = &mut self.canvases[PREVIEW];
            canvas.scene = shown.scene;
            canvas.jump_to((shown.camera.center, shown.camera.pixels_per_nm));
        }
        tool(self).drawn = drawn;
    }

    pub fn fpv_add_to_board(&mut self) {
        let Some(lib_id) = self.footprint_viewer.as_ref().and_then(|viewer| viewer.lib_id()) else { return };
        if self.engine.as_ref().is_none_or(|engine| engine.design().board.is_none()) {
            self.toast(TITLE, "No board currently open.", false);
            return;
        }
        self.footprint_viewer = None;
        self.set_view(View::Board);
        tools::footprint_chosen(self, lib_id);
    }
}

fn atoi(text: &str) -> i64 {
    let trimmed = text.trim_start();
    let (sign, digits) = match trimmed.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, trimmed.strip_prefix('+').unwrap_or(trimmed)),
    };
    sign * digits.chars().take_while(char::is_ascii_digit).collect::<String>().parse::<i64>().unwrap_or(0)
}
