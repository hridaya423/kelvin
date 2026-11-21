// Port of KiCad 10.0.8 eeschema/sim/simulator_frame_ui.cpp (SIGNALS_GRID_TRICKS::showPopupMenu and doPopupSelection, MEASUREMENTS_GRID_TRICKS::showPopupMenu and doPopupSelection).

use rune::Tx;

use super::{Bottom, sim};
use crate::shell::State;
use crate::shell::palette::menu::{Menu, Pick, Row};

#[derive(Clone, Debug, PartialEq)]
pub enum SimPick {
    Measure(&'static str, String),
    Fourier(String),
    CopyName(String),
    FormatMeasurement(usize),
    DeleteMeasurement(usize),
    FormatCursor(usize),
}

fn item(label: &str, pick: SimPick) -> Row {
    Row::Item { label: label.to_owned(), keys: Vec::new(), pick: Pick::Simulator(pick), disabled: None, checked: None }
}

fn offered(analysis: &str) -> bool {
    matches!(analysis, "TRAN" | "AC" | "DC" | "SP")
}

pub fn signal_rows(analysis: &str, signal: &str) -> Vec<Row> {
    let mut rows = Vec::new();
    if offered(analysis) {
        let frequency = matches!(analysis, "AC" | "SP");
        let measures: [(&str, &'static str); 8] = [
            ("Measure Min", "MIN"),
            ("Measure Max", "MAX"),
            ("Measure Average", "AVG"),
            ("Measure RMS", "RMS"),
            ("Measure Peak-to-peak", "PP"),
            (if frequency { "Measure Frequency of Min" } else { "Measure Time of Min" }, "MIN_AT"),
            (if frequency { "Measure Frequency of Max" } else { "Measure Time of Max" }, "MAX_AT"),
            ("Measure Integral", "INTEG"),
        ];
        rows.extend(measures.into_iter().map(|(label, function)| item(label, SimPick::Measure(function, signal.to_owned()))));
        if analysis == "TRAN" {
            rows.push(Row::Separator);
            rows.push(item("Perform Fourier Analysis...", SimPick::Fourier(signal.to_owned())));
        }
        rows.push(Row::Separator);
    }
    rows.push(item("Copy Signal Name", SimPick::CopyName(signal.to_owned())));
    rows
}

pub fn cursor_rows(axis: usize, label: &str) -> Vec<Row> {
    vec![item(&format!("Format {label}..."), SimPick::FormatCursor(axis))]
}

pub fn measurement_rows(row: usize) -> Vec<Row> {
    vec![item("Format value...", SimPick::FormatMeasurement(row)), item("Delete measurement", SimPick::DeleteMeasurement(row))]
}

impl State {
    pub fn simulator_signal_menu(&mut self, signal: &str, at: [f32; 2]) {
        let analysis = sim(self).run.as_ref().map(|run| run.kind.clone()).unwrap_or_default();
        self.palette.menu = Some(Menu { at, rows: signal_rows(&analysis, signal), open: None, open_sub: None, clear: None });
    }

    pub fn simulator_measurement_menu(&mut self, row: usize, at: [f32; 2]) {
        self.palette.menu = Some(Menu { at, rows: measurement_rows(row), open: None, open_sub: None, clear: None });
    }

    pub fn simulator_cursor_menu(&mut self, axis: usize, label: &str, at: [f32; 2]) {
        self.palette.menu = Some(Menu { at, rows: cursor_rows(axis, label), open: None, open_sub: None, clear: None });
    }

    pub fn simulator_pick(&mut self, pick: &SimPick, tx: &mut Tx) {
        match pick {
            SimPick::Measure(function, signal) => self.simulator_add_measurement_of(function, signal),
            SimPick::Fourier(signal) => {
                let simulator = sim(self);
                simulator.bottom = Bottom::Measurements;
                simulator.measure_input = rune::TextEdit::new(&format!("FOURIER {signal} 1K"));
            }
            SimPick::CopyName(signal) => tx.copy(signal.clone()),
            SimPick::FormatMeasurement(row) => self.simulator_format_open(*row),
            SimPick::DeleteMeasurement(row) => self.simulator_remove_measurement(*row),
            SimPick::FormatCursor(axis) => self.simulator_format_open_cursor(*axis),
        }
    }
}
