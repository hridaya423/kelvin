// Port of KiCad 10.0.8 pcbnew/tools/board_editor_control.cpp (ExportIDF, ExportHyperlynx, ExportVRML, ExportSpecctraDSN): the file dialog of File > Export and its output file, as the output field of the argument form of the export's query.

use std::path::{Path, PathBuf};

use kelvin_engine::core::args::schema;
use kelvin_engine::core::find_query;
use rune::{El, Key, TextEdit, col, edit_access, row, text, text_input};
use serde_json::{Map, Value};

use super::super::State;
use super::form::{Export, ExportSpec, Field, Form, Outcome};
use crate::theme::{Colors, radius, text as ty};

const FIELD_H: f32 = 32.0;
const OUTPUT_KEY: &str = "arg-output";

fn files_of(spec: &ExportSpec, first: &Path) -> Vec<PathBuf> {
    spec.files.iter().map(|(extension, _)| first.with_extension(extension)).collect()
}

fn names(paths: &[PathBuf]) -> String {
    let names: Vec<String> = paths.iter().filter_map(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).collect();
    match names.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [init @ .., last] => format!("{} and {last}", init.join(", ")),
    }
}

impl Form {
    /// The form of an export query: the query's arguments with KiCad's first values, and the output file beside the board.
    /// `None` when the project has no board.
    pub fn of_export(s: &State, spec: &'static ExportSpec) -> Option<Form> {
        let query = find_query(spec.query)?;
        let (board, _) = s.engine.as_ref()?.design().board.as_ref()?;
        let properties = schema(query.args)["properties"].clone();
        let fields = query
            .args
            .iter()
            .filter(|def| def.name != "path")
            .map(|def| {
                let mut field = Field::new(def, properties[def.name].clone());
                if let Some((_, label)) = spec.labels.iter().find(|(name, _)| *name == def.name) {
                    field.label = label;
                }
                if let Some((_, labels)) = spec.choices.iter().find(|(name, _)| *name == def.name) {
                    field.choice_labels = labels;
                }
                field
            })
            .collect();
        let mut form = Form {
            name: query.name,
            title: query.title,
            description: spec.about,
            fields,
            units: s.doc.cursor.units,
            outcome: Outcome::Ready(String::new()),
            dialog: None,
            ids: Vec::new(),
            document: None,
            page: None,
            export: Some(Export { spec, path: TextEdit::new(board.with_extension(spec.files[0].0).to_string_lossy().as_ref()), replace: false }),
        };
        for (name, value) in spec.initial {
            if !form.fill(name, value) {
                form.choose(name, value);
            }
        }
        check(&mut form);
        Some(form)
    }

    fn query_args(&self, first: &Path) -> Value {
        let mut args: Map<String, Value> = self.fields.iter().filter_map(|f| Some((f.def.name.to_owned(), f.value(self.units)?))).collect();
        if find_query(self.name).is_some_and(|query| query.args.iter().any(|def| def.name == "path")) {
            args.insert("path".into(), Value::String(first.to_string_lossy().into_owned()));
        }
        Value::Object(args)
    }
}

/// The verdict of the form without running the export: a required argument or the output file that is empty, else what
/// Enter writes.
pub fn check(form: &mut Form) {
    for field in &mut form.fields {
        field.error = None;
    }
    let Some(export) = form.export.as_ref() else { return };
    let mut missing = form.missing();
    if export.path.text.trim().is_empty() {
        missing.push("Output file");
    }
    form.outcome = if missing.is_empty() {
        Outcome::Ready(format!("Writes {}.", names(&files_of(export.spec, Path::new(export.path.text.trim())))))
    } else {
        Outcome::Missing(missing)
    };
}

/// Enter: the query runs and its files are written. A file that exists outside the board's directory is replaced at the
/// second Enter, because the engine cannot undo a write there. A refusal or a failed write leaves the form open with its
/// input and says what failed in the footer.
pub fn run(s: &mut State) {
    let (Some(form), Some(engine)) = (s.palette.form.as_mut(), s.engine.as_ref()) else { return };
    check(form);
    if !matches!(form.outcome, Outcome::Ready(_)) {
        return;
    }
    let Some(export) = form.export.as_mut() else { return };
    let spec = export.spec;
    let first = PathBuf::from(export.path.text.trim());
    let paths = files_of(spec, &first);
    let board_directory = engine.design().board.as_ref().and_then(|(board, _)| board.parent().map(Path::to_path_buf));
    if !export.replace
        && let Some(existing) = paths.iter().find(|p| p.exists() && p.parent().map(Path::to_path_buf) != board_directory)
    {
        export.replace = true;
        let name = existing.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        form.outcome = Outcome::Failed(format!("{name} exists outside the project. Press Enter again to replace it."));
        return;
    }
    let args = form.query_args(&first);
    let written = engine.query(spec.query, &args).map_err(|error| error.to_string()).and_then(|out| {
        for ((_, field), path) in spec.files.iter().zip(&paths) {
            std::fs::write(path, out[*field].as_str().unwrap_or_default()).map_err(|error| format!("Failed to create file '{}': {error}. Type another output file.", path.display()))?;
        }
        let notes: Vec<String> = out["errors"].as_array().into_iter().chain(out["messages"].as_array()).flatten().filter_map(|e| e.as_str().map(str::to_owned)).collect();
        Ok(notes)
    });
    match written {
        Ok(notes) => {
            let title = form.title;
            let wrote = format!("Wrote {}.", names(&paths));
            s.palette.form = None;
            s.ui.palette_open = false;
            s.toast(title, if notes.is_empty() { wrote } else { format!("{wrote} {}", notes.join(" ")) }, false);
        }
        Err(message) => form.outcome = Outcome::Failed(message),
    }
}

/// The output file above the arguments.
pub fn output_field(form: &Form, c: &Colors) -> Option<El> {
    let export = form.export.as_ref()?;
    let input = text_input(&export.path, ty::BODY)
        .key(OUTPUT_KEY)
        .label("Output file")
        .single_line()
        .grow(1.0)
        .min_w(0.0)
        .placeholder("Path of the file to write", c.ink_muted)
        .caret(c.accent, c.accent_wash)
        .on_edit(edit_access(|s: &mut State| match s.palette.form.as_mut().and_then(|f| f.export.as_mut()) {
            Some(export) => &mut export.path,
            None => &mut s.palette.spare,
        }))
        .on_input_change(|s: &mut State, _| {
            if let Some(form) = s.palette.form.as_mut() {
                if let Some(export) = form.export.as_mut() {
                    export.replace = false;
                }
                check(form);
            }
        })
        .on_input_key(|s: &mut State, ev, tx| match ev.key {
            Key::Enter => {
                tx.instant();
                super::form::enter(s);
                true
            }
            Key::Escape => {
                tx.instant();
                super::form::close(s);
                true
            }
            _ => false,
        });
    let boxed = row()
        .key("arg-box-output")
        .h(FIELD_H)
        .w_full()
        .px(10.0)
        .gap(8.0)
        .items_center()
        .fill(c.well)
        .radius(radius::ROW)
        .border(0.5, c.edge)
        .focus_within_ring(1.0, -1.0, c.accent)
        .child(input);
    let also = &export.spec.files[1..];
    let note = if also.is_empty() { "The file that the export writes.".to_owned() } else { format!("The file that the export writes; {} take its name.", also.iter().map(|(extension, _)| format!(".{extension}")).collect::<Vec<_>>().join(" and ")) };
    let head = row().gap(6.0).items_center().child(text("Output file").font(ty::LABEL_STRONG).color(c.ink));
    Some(col().key("field-output").gap(6.0).w_full().child(head).child(boxed).child(text(note).font(ty::LABEL).color(c.ink_muted).wrap()))
}
