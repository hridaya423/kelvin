use kelvin_engine::core::Call;
use serde_json::json;

use super::{State, View, tools};

impl State {
    pub fn open_sheet_import(&mut self) {
        match self.ui.view {
            View::Schematic => crate::dialogs::open(self, &crate::dialogs::sch::IMPORT_GRAPHICS),
            View::Symbol if self.symbol_editor.open.is_some() => crate::dialogs::open(self, &crate::dialogs::sch::LIB_IMPORT_GRAPHICS),
            _ => {}
        }
    }

    pub fn dropped_file(&mut self, file: &std::path::Path) {
        if self.ui.view == View::Board && file.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("kicad_pcb")) {
            self.append_board_file(file);
            return;
        }
        match self.ui.view {
            View::Board | View::Footprint => self.run(crate::shell::keymap::Action::ImportGraphics),
            View::Schematic | View::Symbol => self.run(crate::shell::keymap::Action::ImportSheetGraphics),
            _ => return,
        }
        if let Some(form) = self.palette.form.as_mut() {
            form.fill("file", &file.to_string_lossy());
            super::palette::form::check(self);
        }
    }

    pub fn import_sheet_graphics(&mut self, call: Call) {
        let mut args = call.args;
        if args.get("origin").is_none()
            && let Some(at) = tools::pointer_snapped(self)
        {
            args["at"] = json!([i64::from(at.x) * 100, i64::from(at.y) * 100]);
        }
        if call.command == "lib_graphics.import" {
            args["unit"] = json!(self.symbol_editor.unit);
            self.symbol_call(&call.command, args);
            return;
        }
        match self.engine_apply(Call { command: call.command, args }) {
            Ok(Some((description, _))) => {
                let count = self.last_added.len();
                self.toast(description, format!("{count} item{} imported.", if count == 1 { "" } else { "s" }), true);
            }
            Ok(None) => {}
            Err(error) => self.toast("Not done", error, false),
        }
        let added = std::mem::take(&mut self.last_added).into_iter().collect();
        self.set_selection(added);
    }
}

const SCENE_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="30mm" height="18mm" viewBox="0 0 30 18">
  <rect x="0.5" y="0.5" width="29" height="17" fill="none" stroke="#000000" stroke-width="0.3"/>
  <path d="M16 15 C 18 3, 24 3, 27 15" fill="none" stroke="#2c3e50" stroke-width="0.4"/>
  <circle cx="22" cy="12" r="2" fill="none" stroke="#2c3e50" stroke-width="0.3"/>
</svg>
"##;

pub fn scene(s: &mut State, placed: bool) {
    s.set_view(View::Schematic);
    let Some(dir) = s.engine.as_ref().map(|engine| engine.design().dir.clone()) else { return };
    let file = dir.join("logo.svg");
    if std::fs::write(&file, SCENE_SVG).is_err() {
        return;
    }
    s.run(crate::shell::keymap::Action::ImportSheetGraphics);
    if let Some(form) = s.palette.form.as_mut() {
        form.fill("file", "logo.svg");
        form.choose("placement", "position");
        form.fill("x", "50");
        form.fill("y", "40");
    }
    super::palette::form::check(s);
    if placed {
        super::palette::form::apply(s);
        s.zoom_to_selection(false);
    }
}

pub fn is_sheet_import(command: &str) -> bool {
    matches!(command, "graphics.import" | "lib_graphics.import")
}
