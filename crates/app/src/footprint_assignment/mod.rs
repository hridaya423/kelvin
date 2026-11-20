// Port of KiCad 10.0.8 cvpcb/cvpcb_mainframe.cpp (the symbol, footprint and library lists, the filters, the status line,
// SaveFootprintAssociation) and cvpcb/tools/cvpcb_association_tool.cpp over the engine's footprint assignment model.

pub mod scenes;
mod view;

use kelvin_engine::core::Call;
use kelvin_engine::core::sch_cvpcb::{auto_associate, filter_status, footprint_list, footprint_reader, read_components};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Duration;

use kelvin_engine::sch::cvpcb::associate::{Assignments, Association, FilterOptions};
use kelvin_engine::sch::cvpcb::footprints::FootprintList;
use kelvin_engine::sch::lib_symbol::str_num_cmp_ignore_case;
use kelvin_render::library::footprint_preview;
use rune::TextEdit;
use rune_kit::Kit;
use serde_json::json;

pub use view::view;

use crate::shell::{PREVIEW, State};
use crate::theme::kit;

pub const TITLE: &str = "Assign Footprints";
const LIMIT: usize = 400;
const REPAINT: Duration = Duration::from_millis(100);
const PREVIEW_SIZE: (u32, u32) = (360, 140);

pub struct Row {
    pub id: String,
    pub name: String,
    pub library: String,
    pub pads: u32,
    pub description: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    DeleteAll,
    Discard,
}

pub struct Assign {
    pub model: Assignments,
    pub original: Vec<String>,
    pub cursor: usize,
    pub filters: FilterOptions,
    pub library: String,
    pub libraries: Vec<(String, usize)>,
    pub search: TextEdit,
    pub candidates: Vec<Row>,
    pub total: usize,
    pub chosen: usize,
    pub status: String,
    pub message: Option<String>,
    pub drawn: bool,
    pub ask: Option<Ask>,
    pub reveal: bool,
    pub loading: Option<Receiver<FootprintList>>,
    pub kit: Kit,
}

impl Assign {
    pub fn changes(&self) -> usize {
        self.model.netlist.components.iter().zip(&self.original).filter(|(component, original)| component.fpid.format() != **original).count()
    }

    pub fn unassigned(&self) -> usize {
        self.model.netlist.components.iter().filter(|component| component.fpid.is_empty()).count()
    }

    pub fn missing(&self, index: usize) -> bool {
        self.model.missing_footprints().contains(&index)
    }
}

fn tool(s: &mut State) -> &mut Assign {
    s.assign.as_mut().expect("the footprint assignment tool is open")
}

impl State {
    pub fn open_footprint_assignment(&mut self) {
        let Some(engine) = self.engine.as_ref() else { return };
        let reader = footprint_reader(engine);
        let (send, receive) = channel();
        let waker = self.waker.clone();
        if !self.start_footprint_assignment(Some(receive)) {
            return;
        }
        std::thread::Builder::new()
            .name("kelvin-footprint-list".into())
            .spawn(move || {
                let _ = send.send(footprint_list(&reader));
                if let Some(waker) = waker {
                    waker();
                }
            })
            .expect("the footprint list thread starts");
        if rune::is_headless() || cfg!(test) {
            self.fp_wait();
        }
    }

    pub fn open_footprint_assignment_with(&mut self, list: FootprintList) {
        if self.start_footprint_assignment(None) {
            self.fp_loaded(list);
        }
    }

    fn start_footprint_assignment(&mut self, loading: Option<Receiver<FootprintList>>) -> bool {
        let Some(engine) = self.engine.as_ref() else { return false };
        let netlist = match read_components(engine) {
            Ok(netlist) => netlist,
            Err(error) => {
                self.toast(TITLE, error.to_string(), false);
                return false;
            }
        };
        if netlist.components.is_empty() {
            self.toast(TITLE, "The schematic has no symbol to assign a footprint to.", false);
            return false;
        }
        let original = netlist.components.iter().map(|component| component.fpid.format()).collect();
        let model = Assignments::new(netlist, FootprintList::default());
        let kit = kit(&self.theme.c);
        self.assign = Some(Box::new(Assign {
            model,
            original,
            cursor: 0,
            filters: FilterOptions::default(),
            library: String::new(),
            libraries: Vec::new(),
            search: TextEdit::new(""),
            candidates: Vec::new(),
            total: 0,
            chosen: 0,
            status: String::new(),
            message: None,
            drawn: false,
            ask: None,
            reveal: true,
            loading,
            kit,
        }));
        self.fp_select(0);
        true
    }

    pub fn fp_wait(&mut self) {
        let Some(assign) = self.assign.as_ref().and_then(|assign| assign.loading.as_ref()) else { return };
        let list = assign.recv().unwrap_or_default();
        self.fp_loaded(list);
    }

    pub fn take_footprints(&mut self, tx: &mut rune::Tx) -> bool {
        let Some(loading) = self.assign.as_ref().and_then(|assign| assign.loading.as_ref()) else { return false };
        let list = match loading.try_recv() {
            Ok(list) => list,
            Err(TryRecvError::Empty) => {
                tx.wake_after(REPAINT);
                return true;
            }
            Err(TryRecvError::Disconnected) => FootprintList::default(),
        };
        self.fp_loaded(list);
        true
    }

    fn fp_loaded(&mut self, list: FootprintList) {
        let assign = tool(self);
        assign.loading = None;
        let mut libraries: Vec<(String, usize)> = Vec::new();
        for info in list.items() {
            match libraries.last_mut().filter(|(nickname, _)| *nickname == info.nickname) {
                Some((_, count)) => *count += 1,
                None => libraries.push((info.nickname.clone(), 1)),
            }
        }
        libraries.sort_by(|a, b| str_num_cmp_ignore_case(&a.0, &b.0));
        if !list.errors.is_empty() {
            assign.message = Some(format!("{} footprint libraries or files did not read.", list.errors.len()));
        }
        assign.model.footprints = list;
        assign.libraries = libraries;
        self.fp_refresh(true);
    }

    pub fn fp_close(&mut self) {
        let Some(assign) = self.assign.as_mut() else { return };
        if assign.changes() > 0 && assign.ask != Some(Ask::Discard) {
            assign.ask = Some(Ask::Discard);
            return;
        }
        self.assign = None;
    }

    pub fn fp_select(&mut self, index: usize) {
        let assign = tool(self);
        assign.cursor = index.min(assign.model.netlist.components.len().saturating_sub(1));
        assign.ask = None;
        self.fp_refresh(true);
    }

    pub fn fp_refresh(&mut self, follow_assignment: bool) {
        let assign = tool(self);
        let component = assign.model.netlist.components.get(assign.cursor);
        let text = assign.search.text.trim().to_owned();
        let found = assign.model.candidates(component, &assign.library, &text, assign.filters);
        assign.total = found.len();
        assign.status = if assign.loading.is_some() { "Reading the footprint libraries\u{2026}".to_owned() } else { filter_status(assign.filters, component, &assign.library, &text, found.len()) };
        assign.candidates = found
            .iter()
            .take(LIMIT)
            .map(|info| Row { id: info.lib_id(), name: info.name.clone(), library: info.nickname.clone(), pads: info.unique_pad_count(), description: info.description().to_owned() })
            .collect();
        let current = component.map(|component| component.fpid.format()).unwrap_or_default();
        let at = assign.candidates.iter().position(|row| row.id == current);
        assign.chosen = match (follow_assignment, at) {
            (true, Some(at)) => at,
            (true, None) => 0,
            (false, _) => assign.chosen.min(assign.candidates.len().saturating_sub(1)),
        };
        assign.reveal = true;
        self.fp_preview();
    }

    pub fn reveal_assignment(&mut self, tx: &mut rune::Tx) {
        let Some(assign) = self.assign.as_mut() else { return };
        if !std::mem::take(&mut assign.reveal) {
            return;
        }
        tx.scroll_into_view(view::symbol_row_key(assign, assign.cursor));
        tx.scroll_into_view(view::candidate_row_key(assign, assign.chosen));
    }

    pub fn fp_choose(&mut self, index: usize) {
        let assign = tool(self);
        assign.chosen = index.min(assign.candidates.len().saturating_sub(1));
        assign.reveal = true;
        self.fp_preview();
    }

    fn fp_preview(&mut self) {
        let id = self.assign.as_ref().and_then(|assign| assign.candidates.get(assign.chosen)).map(|row| row.id.clone());
        let shown = id.zip(self.engine.as_ref()).and_then(|(id, engine)| engine.libraries().footprint(&id).ok()).and_then(|footprint| footprint_preview(&footprint, PREVIEW_SIZE));
        let drawn = shown.is_some();
        if let Some(shown) = shown {
            let canvas = &mut self.canvases[PREVIEW];
            canvas.scene = shown.scene;
            canvas.jump_to((shown.camera.center, shown.camera.pixels_per_nm));
        }
        tool(self).drawn = drawn;
    }

    pub fn fp_toggle_filter(&mut self, which: usize) {
        let assign = tool(self);
        match which {
            0 => assign.filters.by_footprint_filters = !assign.filters.by_footprint_filters,
            1 => assign.filters.by_pin_count = !assign.filters.by_pin_count,
            _ => assign.filters.by_library = !assign.filters.by_library,
        }
        self.fp_refresh(false);
    }

    pub fn fp_pick_library(&mut self, library: &str) {
        let assign = tool(self);
        assign.library = if assign.library == library { String::new() } else { library.to_owned() };
        self.fp_refresh(false);
    }

    fn fp_associate(&mut self, index: usize, footprint: &str, first: bool) {
        let assign = tool(self);
        if let Err(message) = assign.model.associate_footprint(&Association::new(index, footprint), first, true) {
            assign.message = Some(message);
        }
    }

    pub fn fp_assign(&mut self) {
        let assign = tool(self);
        let Some(id) = assign.candidates.get(assign.chosen).map(|row| row.id.clone()) else { return };
        let cursor = assign.cursor;
        self.fp_associate(cursor, &id, true);
        self.fp_step_unassigned(true);
    }

    pub fn fp_delete(&mut self) {
        let cursor = tool(self).cursor;
        self.fp_associate(cursor, "", true);
        self.fp_refresh(true);
    }

    pub fn fp_ask_delete_all(&mut self) {
        tool(self).ask = Some(Ask::DeleteAll);
    }

    pub fn fp_delete_all(&mut self) {
        let count = tool(self).model.netlist.components.len();
        for index in 0..count {
            self.fp_associate(index, "", index == 0);
        }
        tool(self).ask = None;
        self.fp_select(0);
    }

    pub fn fp_step_unassigned(&mut self, forward: bool) {
        let found = {
            let assign = tool(self);
            let count = assign.model.netlist.components.len();
            (1..count).map(|step| if forward { (assign.cursor + step) % count } else { (assign.cursor + count - step) % count }).find(|&index| assign.model.netlist.components[index].fpid.is_empty())
        };
        match found {
            Some(index) => self.fp_select(index),
            None => self.fp_refresh(true),
        }
    }

    pub fn fp_undo(&mut self, redo: bool) {
        let assign = tool(self);
        if redo {
            assign.model.redo_association();
        } else {
            assign.model.undo_association();
        }
        self.fp_refresh(true);
    }

    pub fn fp_auto(&mut self) {
        let Some(engine) = self.engine.as_ref() else { return };
        let assign = self.assign.as_mut().expect("the footprint assignment tool is open");
        let (found, load_errors) = auto_associate(engine, &mut assign.model);
        let mut message = format!("{} footprint/symbol equivalences found.", found.equivalences_found);
        for line in load_errors.iter().chain(&found.errors) {
            message.push(' ');
            message.push_str(line);
        }
        assign.message = Some(message);
        self.fp_refresh(true);
    }

    pub fn fp_save(&mut self, and_file: bool) -> bool {
        let assign = tool(self);
        let list: Vec<_> = assign
            .model
            .netlist
            .components
            .iter()
            .zip(&assign.original)
            .filter(|(component, original)| component.fpid.format() != **original)
            .map(|(component, _)| json!({ "reference": component.reference, "footprint": component.fpid.format() }))
            .collect();
        if !list.is_empty() {
            let call = Call { command: "symbol.assign_footprints".into(), args: json!({ "assignments": list }) };
            if let Err(error) = self.engine_apply(call) {
                tool(self).message = Some(error);
                return false;
            }
        }
        let assign = tool(self);
        assign.original = assign.model.netlist.components.iter().map(|component| component.fpid.format()).collect();
        assign.model.modified = false;
        assign.ask = None;
        assign.message = Some("The footprint assignments are in the schematic.".to_owned());
        if and_file {
            self.run(crate::shell::keymap::Action::Save);
        }
        true
    }

    pub fn fp_save_and_close(&mut self) {
        if self.fp_save(false) {
            self.assign = None;
        }
    }

    pub fn fp_discard(&mut self) {
        self.assign = None;
    }

    pub fn fp_keep_editing(&mut self) {
        tool(self).ask = None;
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use kelvin_engine::core::Call;
    use kelvin_engine::core::sch_cvpcb::read_components;
    use kelvin_engine::library::footprint::FootprintLibrary;
    use kelvin_engine::library::tables::{LibraryRow, LibraryScopeName};
    use kelvin_engine::sch::cvpcb::footprints::FootprintList;
    use serde_json::json;

    use super::Ask;
    use crate::shell::palette::form::sheet_of;
    use crate::shell::{State, View};

    fn footprint(name: &str, pads: usize) -> String {
        let pads: String = (1..=pads).map(|n| format!("(pad \"{n}\" smd rect (at {} 0) (size 1 1) (layers \"F.Cu\" \"F.Mask\" \"F.Paste\"))\n", n as f64 - 2.0)).collect();
        format!("(footprint \"{name}\" (version 20241229) (generator \"pcbnew\") (layer \"F.Cu\") (descr \"{name} part\") (tags \"mini\")\n{pads})\n")
    }

    #[test]
    fn the_tool_filters_assigns_undoes_and_saves_to_the_schematic() {
        let dir = std::env::temp_dir().join(format!("kelvin-footprint-assignment-the_tool_filters-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let pretty = dir.join("Mini.pretty");
        std::fs::create_dir_all(&pretty).unwrap();
        std::fs::write(pretty.join("R_Mini.kicad_mod"), footprint("R_Mini", 2)).unwrap();
        std::fs::write(pretty.join("Q_Mini.kicad_mod"), footprint("Q_Mini", 3)).unwrap();
        std::fs::write(dir.join("p.kicad_pro"), "{}\n").unwrap();
        std::fs::write(
            dir.join("p.kicad_sch"),
            "(kicad_sch (version 20260306) (generator \"eeschema\") (generator_version \"10.0\") (uuid \"dddddddd-0000-4000-8000-0000000000ff\") (paper \"A4\") (lib_symbols) (sheet_instances (path \"/\" (page \"1\"))) (embedded_fonts no))\n",
        )
        .unwrap();
        std::fs::write(dir.join("p.kicad_pcb"), kelvin_engine::pcb::write_board(&kelvin_engine::pcb::board::Board::default())).unwrap();
        let mut s = State::blank();
        s.install(crate::shell::open::open(&dir.join("p.kicad_pro"), s.look(), None).unwrap());
        s.set_view(View::Schematic);
        let document = sheet_of(&s).0.unwrap();
        for (lib_id, x) in [("Device:R", 50_000_000), ("Device:R", 80_000_000), ("Device:C", 110_000_000)] {
            s.engine_call(Call { command: "symbol.place".into(), args: json!({ "document": document, "lib_id": lib_id, "at": [x, 50_000_000], "annotate": true }) });
        }
        let row = LibraryRow {
            nickname: "Mini".into(),
            library_type: "KiCad".into(),
            uri: pretty.to_string_lossy().into_owned(),
            path: pretty.clone(),
            options: String::new(),
            description: String::new(),
            disabled: false,
            hidden: false,
            scope: LibraryScopeName::Project,
            table: std::path::PathBuf::new(),
        };
        let list = FootprintList::read(&[Ok(Arc::new(FootprintLibrary::load(&row).unwrap()))]);
        s.open_footprint_assignment_with(list);
        let tool = s.assign.as_ref().expect("the tool opens");
        assert_eq!(tool.model.netlist.components.iter().map(|component| component.reference.as_str()).collect::<Vec<_>>(), ["C1", "R1", "R2"]);
        assert_eq!(tool.libraries, [("Mini".to_owned(), 2)]);
        assert_eq!(tool.candidates.len(), 2);
        s.fp_toggle_filter(1);
        assert_eq!(s.assign.as_ref().unwrap().candidates.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(), ["Mini:R_Mini"], "the pin count of the capacitor");
        s.fp_toggle_filter(1);
        s.fp_select(1);
        assert_eq!(s.assign.as_ref().unwrap().candidates.len(), 2);
        s.fp_toggle_filter(1);
        s.fp_assign();
        let tool = s.assign.as_ref().unwrap();
        assert_eq!(tool.model.netlist.components[1].fpid.format(), "Mini:R_Mini");
        assert_eq!((tool.changes(), tool.unassigned(), tool.cursor), (1, 2, 2), "the assignment moves to the next symbol without a footprint");
        s.fp_undo(false);
        assert_eq!(s.assign.as_ref().unwrap().changes(), 0);
        s.fp_undo(true);
        assert!(s.fp_save(false));
        let saved = read_components(s.engine.as_ref().unwrap()).unwrap();
        assert_eq!(saved.components.iter().map(|component| component.fpid.format()).collect::<Vec<_>>(), ["", "Mini:R_Mini", ""]);
        assert_eq!(s.assign.as_ref().unwrap().changes(), 0);
        s.fp_ask_delete_all();
        assert!(s.assign.as_ref().unwrap().ask == Some(Ask::DeleteAll));
        s.fp_delete_all();
        assert_eq!(s.assign.as_ref().unwrap().unassigned(), 3);
        s.fp_close();
        assert!(s.assign.as_ref().is_some_and(|tool| tool.ask == Some(Ask::Discard)), "unsaved changes ask first");
        s.fp_discard();
        assert!(s.assign.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
