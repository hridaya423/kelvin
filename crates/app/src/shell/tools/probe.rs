// Port of KiCad 10.0.8 eeschema/tools/sch_editor_control.cpp (SimProbe: a click on a wire or a pin adds the signal to the simulator; SimTune: a click on a symbol adds its tuner).

use rune::{Drag, Phase};
use serde_json::json;

use super::select::{self, ACCURACY_PIXELS, Modifiers};
use super::{Active, editor, per_point, world};
use crate::shell::{State, View};

pub fn start(s: &mut State, tool: Active) {
    if s.simulator.is_some() && matches!(s.ui.view, View::Schematic) {
        s.tools.select.cancel();
        s.tools.active = Some(tool);
    }
}

pub fn primary(s: &mut State, d: &Drag, tune: bool) {
    if matches!(d.phase, Phase::Up) && !d.cancelled() && d.dx.hypot(d.dy) <= select::DRAG_SLOP {
        if tune { tune_click(s, [d.x, d.y]) } else { click(s, [d.x, d.y]) }
    }
}

pub fn moved(s: &mut State, point: [f32; 2]) -> bool {
    crate::shell::sch_highlight::hover_net_at(s, point);
    true
}

pub fn cancel(s: &mut State) {
    s.tools.active = None;
    crate::shell::sch_highlight::clear(s);
}

pub(super) fn click(s: &mut State, point: [f32; 2]) {
    let at = world(s, point);
    let threshold = (ACCURACY_PIXELS * per_point(s)).round() as i64;
    let mut args = json!({ "x": at.x, "y": at.y, "threshold": threshold });
    if let Some(document) = crate::shell::palette::form::sheet_of(s).0 {
        args["document"] = json!(document);
    }
    let Some(reply) = s.engine.as_ref().and_then(|engine| engine.query("sim.probe", &args).ok()) else { return };
    if let Some(signal) = reply["signal"].as_str() {
        s.simulator_probe(signal);
    }
}

fn tune_click(s: &mut State, point: [f32; 2]) {
    let at = world(s, point);
    let picked = editor(s).point(s, at, ACCURACY_PIXELS * per_point(s), Modifiers::default());
    let found = picked.kept.iter().find_map(|candidate| s.doc.components.iter().find(|component| component.symbols.iter().any(|symbol| symbol.id == candidate.id)).map(|component| (component.reference.clone(), candidate.id)));
    if let Some((reference, id)) = found {
        s.simulator_tune(&reference, Some(id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_probe_click_on_a_sheet_below_the_root_adds_the_net_of_that_sheet() {
        let source = std::path::Path::new("D:/kelvin/ref/kicad/demos/simulation/subsheets");
        if !source.is_dir() || kelvin_engine::sim::simulator::ngspice::Ngspice::locate().is_err() {
            return crate::test_skip::skipped();
        }
        let directory = std::env::temp_dir().join(format!("kelvin-probe-sheet-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        for entry in std::fs::read_dir(source).unwrap().filter_map(Result::ok).filter(|e| e.path().is_file()) {
            std::fs::copy(entry.path(), directory.join(entry.file_name())).unwrap();
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(&directory.join("mainsheet.kicad_pro"), s.look(), None).unwrap());
        s.set_view(View::Schematic);
        let below = s.sheets.as_ref().and_then(|sheets| sheets.entries.iter().position(|entry| entry.depth == 1)).expect("the design has a sheet below the root");
        s.go_to_sheet(below);
        s.open_simulator();
        s.canvases[crate::shell::SHEET].points_per_nm = 0.01;
        start(&mut s, Active::Probe);
        assert!(matches!(s.tools.active, Some(Active::Probe)));
        let before = s.simulator.as_ref().unwrap().chosen.len();
        let at = super::super::screen(&s, kelvin_engine::geom::V2::new(1_593_850, 876_300));
        let highlighted = |s: &State| s.sheets.as_ref().unwrap().highlighted.clone();
        assert!(highlighted(&s).is_empty());
        moved(&mut s, at);
        let net = highlighted(&s);
        assert!(!net.is_empty(), "the pointer over a wire highlights its net");
        moved(&mut s, at);
        assert_eq!(highlighted(&s), net, "a motion over the same net keeps the highlight");
        let away = super::super::screen(&s, kelvin_engine::geom::V2::new(100_000, 100_000));
        moved(&mut s, away);
        assert!(highlighted(&s).is_empty(), "a motion away from every wire clears it");
        moved(&mut s, at);
        super::super::cancel(&mut s);
        assert!(s.tools.active.is_none() && highlighted(&s).is_empty(), "ending the tool clears the highlight");
        start(&mut s, Active::Probe);
        click(&mut s, at);
        assert!(s.simulator.as_ref().unwrap().chosen.len() > before, "the click on a wire of the sheet adds its net");
        start(&mut s, Active::Tune);
        let at = super::super::screen(&s, kelvin_engine::geom::V2::new(1_612_900, 952_500));
        tune_click(&mut s, at);
        assert!(s.simulator.as_ref().unwrap().tuners.iter().any(|tuner| tuner.reference == "C2"), "the click on a symbol of the sheet adds its tuner");
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn shift_p_starts_the_probe_and_shift_t_the_tuner_pick_in_the_schematic() {
        use rune::{Key, KeyEvent, Mods, Tx};
        let source = std::path::Path::new("D:/kelvin/ref/kicad/demos/simulation/subsheets");
        if !source.is_dir() {
            return crate::test_skip::skipped();
        }
        let directory = std::env::temp_dir().join(format!("kelvin-probe-keys-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        for entry in std::fs::read_dir(source).unwrap().filter_map(Result::ok).filter(|e| e.path().is_file()) {
            std::fs::copy(entry.path(), directory.join(entry.file_name())).unwrap();
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(&directory.join("mainsheet.kicad_pro"), s.look(), None).unwrap());
        s.set_view(View::Schematic);
        s.open_simulator();
        s.keymap = crate::shell::keymap::Keymap::new(crate::shell::keymap::Preset::KiCad);
        let press = |s: &mut State, letter: &str| crate::shell::on_key(s, &KeyEvent { key: Key::Text(letter.to_owned()), mods: Mods { shift: true, ..Mods::default() } }, &mut Tx::default());
        assert!(press(&mut s, "p"));
        assert!(matches!(s.tools.active, Some(Active::Probe)), "Shift+P starts the probe");
        super::super::cancel(&mut s);
        assert!(press(&mut s, "t"));
        assert!(matches!(s.tools.active, Some(Active::Tune)), "Shift+T starts the tuner pick");
        let _ = std::fs::remove_dir_all(&directory);
    }
}
