// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_board_statistics.cpp (DIALOG_BOARD_STATISTICS: the three options, the report, saveReportClicked) and pcbnew/tools/board_inspection_tool.cpp (ShowBoardStatistics): Inspect > Board Statistics.

pub mod scenes;
mod view;

use std::path::PathBuf;

use kelvin_engine::core::DocId;
use rune::TextEdit;
use rune_kit::Kit;
use serde_json::json;

pub use view::view;

use crate::shell::model::Units;
use crate::shell::State;
use crate::theme::kit;

pub const TITLE: &str = "Board Statistics";

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct Options {
    pub exclude_footprints_without_pads: bool,
    pub subtract_holes_from_board: bool,
    pub subtract_holes_from_copper: bool,
}

pub struct BoardStatistics {
    pub options: Options,
    pub report: String,
    pub output: TextEdit,
    pub status: Option<(String, bool)>,
    pub kit: Kit,
}

fn statistics(s: &mut State) -> &mut BoardStatistics {
    s.board_statistics.as_mut().expect("the statistics panel is open")
}

impl State {
    pub fn open_board_statistics(&mut self) {
        let Some(board) = self.engine.as_ref().filter(|engine| engine.design().board.is_some()) else {
            self.toast(TITLE, "Open a project with a board first.", false);
            return;
        };
        let file = board.design().file(DocId::Board).to_path_buf();
        let name = file.file_stem().map(|stem| format!("{}_report.txt", stem.to_string_lossy())).unwrap_or_default();
        let output = file.with_file_name(name).to_string_lossy().into_owned();
        self.board_statistics = Some(Box::new(BoardStatistics { options: self.statistics_options, report: String::new(), output: TextEdit::new(output), status: None, kit: kit(&self.theme.c) }));
        self.ui.palette_open = false;
        self.board_statistics_refresh();
    }

    pub fn close_board_statistics(&mut self) {
        if let Some(panel) = self.board_statistics.take() {
            self.statistics_options = panel.options;
        }
    }

    pub fn board_statistics_option(&mut self, change: fn(&mut Options)) {
        change(&mut statistics(self).options);
        self.board_statistics_refresh();
    }

    fn board_statistics_refresh(&mut self) {
        let options = statistics(self).options;
        let units = if self.doc.cursor.units == Units::Mm { "mm" } else { "in" };
        let args = json!({
            "format": "text",
            "units": units,
            "exclude_footprints_without_pads": options.exclude_footprints_without_pads,
            "subtract_holes_from_board": options.subtract_holes_from_board,
            "subtract_holes_from_copper": options.subtract_holes_from_copper,
        });
        let answer = self.engine.as_ref().map(|engine| engine.query("board.statistics", &args));
        let panel = statistics(self);
        match answer {
            Some(Ok(answer)) => panel.report = answer["text"].as_str().unwrap_or_default().to_owned(),
            Some(Err(error)) => panel.status = Some((error.to_string(), true)),
            None => {}
        }
    }

    pub fn board_statistics_write(&mut self) {
        let panel = statistics(self);
        let path = PathBuf::from(panel.output.text.trim());
        if path.as_os_str().is_empty() {
            panel.status = Some(("No output file specified.".to_owned(), true));
            return;
        }
        panel.status = Some(match kelvin_engine::richio::write_text(&path, panel.report.as_bytes()) {
            Ok(()) => (format!("Wrote the report to '{}'", path.display()), false),
            Err(_) => (format!("Could not create the report '{}'.", path.display()), true),
        });
    }
}
