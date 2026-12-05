// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_export_idf.cpp (BOARD_EDITOR_CONTROL::ExportIDF) and
// pcbnew/tools/board_editor_control.cpp (BOARD_EDITOR_CONTROL::ExportHyperlynx) and pcbnew/dialogs/dialog_export_vrml.cpp
// (BOARD_EDITOR_CONTROL::ExportVRML): File > Export opens the argument form of the export's query with the values that
// KiCad's dialogs open with and an output file beside the board; Enter writes the files.

use super::keymap::Action;
use super::palette::form::{ExportSpec, Form, always};
use super::State;
use serde_json::Value;

const UNSPECIFIED: (&str, &str) = ("include_unspecified", "Include 'Unspecified' components");
const DNP: (&str, &str) = ("include_dnp", "Include 'Do not populate' components");

const IDF: ExportSpec = ExportSpec {
    shown: always,
    job: None,
    query: "board.export_idf",
    files: &[("emn", "emn"), ("emp", "emp")],
    initial: &[],
    about: "Writes the board outline, its cutouts and the drilled holes as an IDFv3 board file, and the component outlines as the library file beside it.",
    labels: &[("units", "Output units"), ("reference_point", "Board reference point"), UNSPECIFIED, DNP],
    choices: &[("units", &["Millimeters", "Mils"])],
};

const HYPERLYNX: ExportSpec = ExportSpec {
    shown: always,
    job: None,
    query: "board.export_hyperlynx",
    files: &[("hyp", "text")],
    initial: &[],
    about: "Writes the board outline, the stackup, the devices and the copper of each net as a HyperLynx file, in inches.",
    labels: &[],
    choices: &[],
};

const SPECCTRA_DSN: ExportSpec = ExportSpec {
    shown: always,
    job: None,
    query: "board.export_specctra_dsn",
    files: &[("dsn", "text")],
    initial: &[],
    about: "Writes the board as a Specctra DSN file for an external autorouter such as Freerouting: the layers, the outline, the rules, the footprints, the nets and the wires that exist.",
    labels: &[],
    choices: &[],
};

fn vrml_shown(values: &Value, name: &str) -> bool {
    !matches!(name, "models_dir" | "relative_paths") || values["copy_models"].as_bool().unwrap_or(true)
}

const VRML: ExportSpec = ExportSpec {
    shown: vrml_shown,
    job: None,
    query: "board.export_vrml",
    files: &[("wrl", "text")],
    initial: &[("units", "m"), ("origin", "0, 0"), ("copy_models", "false"), ("models_dir", "shapes3D")],
    about: "Writes the board as it is now, with the edits that are not saved, and its 3D models as a VRML file.",
    labels: &[
        ("units", "Units"),
        ("origin", "User defined origin"),
        ("variant", "Design variant"),
        ("copy_models", "Copy 3D model files to 3D model path"),
        ("models_dir", "Footprint 3D model path"),
        ("relative_paths", "Use relative paths to model files in the VRML file"),
        UNSPECIFIED,
        DNP,
    ],
    choices: &[("units", &["mm", "meter", "0.1 inch", "inch"])],
};

fn spec_of(action: Action) -> Option<&'static ExportSpec> {
    match action {
        Action::ExportIdf => Some(&IDF),
        Action::ExportHyperlynx => Some(&HYPERLYNX),
        Action::ExportVrml => Some(&VRML),
        Action::ExportSpecctraDsn => Some(&SPECCTRA_DSN),
        _ => None,
    }
}

impl State {
    pub(super) fn export_board(&mut self, action: Action) {
        let Some(spec) = spec_of(action) else { return };
        let Some(form) = Form::of_export(self, spec) else {
            self.toast("Export", "The project has no board.", false);
            return;
        };
        self.ui.palette_open = true;
        self.palette.form = Some(form);
    }
}

pub mod scenes {
    use rune::TextEdit;

    use super::super::{State, View};
    use super::super::palette::form;
    use super::Action;

    fn open(s: &mut State, action: Action) {
        s.set_view(View::Board);
        s.export_board(action);
    }

    fn set_path(s: &mut State, path: &str) {
        if let Some(export) = s.palette.form.as_mut().and_then(|f| f.export.as_mut()) {
            export.path = TextEdit::new(path);
        }
        form::check(s);
    }

    pub fn idf(s: &mut State) {
        open(s, Action::ExportIdf);
    }

    pub fn vrml(s: &mut State) {
        open(s, Action::ExportVrml);
    }

    pub fn empty(s: &mut State) {
        open(s, Action::ExportIdf);
        set_path(s, "");
    }

    pub fn failed(s: &mut State) {
        open(s, Action::ExportHyperlynx);
        set_path(s, &std::env::temp_dir().join("kelvin-no-such-directory/board.hyp").to_string_lossy());
        form::apply(s);
    }
}
