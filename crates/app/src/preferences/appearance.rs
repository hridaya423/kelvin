use std::path::Path;

use serde_json::{Value, json};

use crate::dialogs::session_only;
use crate::shell::State;
use crate::theme::{Appearance, Theme};

pub(super) const FILE: &str = "kelvin.json";

fn setting(appearance: Appearance) -> &'static str {
    match appearance {
        Appearance::Porcelain => "light",
        Appearance::Cold => "dark",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Light,
    Dark,
    System,
}

impl Choice {
    pub const ALL: [Choice; 3] = [Choice::Light, Choice::Dark, Choice::System];

    pub fn name(self) -> &'static str {
        match self {
            Choice::Light => "Light",
            Choice::Dark => "Dark",
            Choice::System => "Follow the system",
        }
    }

    pub fn appearance(self, system_dark: bool) -> Appearance {
        match self {
            Choice::Light => Appearance::Porcelain,
            Choice::Dark => Appearance::Cold,
            Choice::System if system_dark => Appearance::Cold,
            Choice::System => Appearance::Porcelain,
        }
    }
}

pub(super) fn read(dir: &Path) -> Value {
    std::fs::read_to_string(dir.join(FILE)).ok().and_then(|text| serde_json::from_str(&text).ok()).filter(Value::is_object).unwrap_or_else(|| json!({}))
}

pub fn load(dir: &Path) -> Appearance {
    match read(dir).pointer("/appearance/theme").and_then(Value::as_str) {
        Some("dark") => Appearance::Cold,
        _ => Appearance::Porcelain,
    }
}

pub fn follows_system(dir: &Path) -> bool {
    read(dir).pointer("/appearance/theme").and_then(Value::as_str) == Some("system")
}

pub fn save(dir: &Path, appearance: Appearance) -> std::io::Result<()> {
    store(dir, setting(appearance))
}

pub fn save_choice(dir: &Path, choice: Choice) -> std::io::Result<()> {
    match choice {
        Choice::System => store(dir, "system"),
        Choice::Light => save(dir, Appearance::Porcelain),
        Choice::Dark => save(dir, Appearance::Cold),
    }
}

fn store(dir: &Path, theme: &str) -> std::io::Result<()> {
    let mut settings = read(dir);
    settings["appearance"] = json!({ "theme": theme });
    std::fs::create_dir_all(dir)?;
    kelvin_engine::atomic_file::write(&dir.join(FILE), serde_json::to_string_pretty(&settings).expect("a JSON value serializes").as_bytes())
}

pub fn follows_system_at_start() -> bool {
    !session_only() && kelvin_engine::project::user_settings_dir().is_some_and(|dir| follows_system(&dir))
}

pub fn at_start() -> Appearance {
    if session_only() {
        return Appearance::default();
    }
    kelvin_engine::project::user_settings_dir().map_or_else(Appearance::default, |dir| load(&dir))
}

impl State {
    pub fn show_appearance_of_app(&mut self, appearance: Appearance) {
        if self.theme.c.appearance == appearance {
            return;
        }
        self.theme = Theme::of(appearance);
        let kit = crate::theme::kit(&self.theme.c);
        let open = [
            self.preferences.as_mut().map(|open| &mut open.kit),
            self.start_wizard.as_mut().map(|open| &mut open.kit),
            self.setup.as_mut().map(|open| &mut open.kit),
            self.rule_editor.as_mut().map(|open| &mut open.kit),
            self.fields_table.as_mut().map(|open| &mut open.kit),
            self.pin_table.as_mut().map(|open| &mut open.kit),
            self.symbol_checker.as_mut().map(|open| &mut open.kit),
            self.lib_properties.as_mut().map(|open| &mut open.kit),
            self.pad_table.as_mut().map(|open| &mut open.kit),
            self.fp_fields.as_mut().map(|open| &mut open.kit),
            self.lib_links.as_mut().map(|open| &mut open.kit),
            self.lib_fields.as_mut().map(|open| &mut open.kit),
            self.simulator.as_mut().map(|open| &mut open.kit),
            self.assign.as_mut().map(|open| &mut open.kit),
            self.footprint_viewer.as_mut().map(|open| &mut open.kit),
            self.symbol_viewer.as_mut().map(|open| &mut open.kit),
            self.board_statistics.as_mut().map(|open| &mut open.kit),
            self.embedded_files.as_mut().map(|open| &mut open.kit),
            self.generators_dialog.as_mut().map(|open| &mut open.kit),
            self.database_settings.as_mut().map(|open| &mut open.kit),
            self.syntax_help.as_mut().map(|open| &mut open.kit),
            self.image_converter.as_mut().map(|open| &mut open.kit),
            self.pcm.as_mut().map(|open| &mut open.kit),
            self.remote_symbols.as_mut().map(|open| &mut open.kit),
            self.remote_panel.as_mut().map(|open| &mut open.kit),
            self.check_job.as_mut().map(|open| &mut open.kit),
            self.render_job.as_mut().map(|open| &mut open.kit),
            self.job_settings.as_mut().map(|open| &mut open.kit),
            self.destination_dialog.as_mut().map(|open| &mut open.kit),
            self.library_tables.as_mut().map(|open| &mut open.kit),
            self.configure_paths.as_mut().map(|open| &mut open.kit),
            self.edit_advanced_config.as_mut().map(|open| &mut open.kit),
            self.bom_dialog.as_mut().map(|open| &mut open.kit),
            self.sim_model_dialog.as_mut().map(|open| &mut open.kit),
            self.viewer3d.export_dialog.as_mut().map(|open| &mut open.kit),
        ];
        for open in open.into_iter().flatten() {
            *open = kit.clone();
        }
        if let Some(panel) = self.viewer3d.models_panel.as_mut() {
            if let Some(select) = panel.select.as_mut() {
                select.kit = kit.clone();
            }
            panel.kit = kit;
        }
        self.recolor_3d();
        self.show_layers();
        self.rebuild_sheet();
        self.sync_gerber_theme();
        self.redraw_footprint();
        if self.symbol_editor.open.is_some() {
            self.rebuild_symbol(false);
        }
    }

    pub(crate) fn take_the_theme_of_a_snapshot(&mut self, theme: Option<&str>) {
        if theme == Some("dark") {
            self.show_appearance_of_app(Appearance::Cold);
        }
    }

    pub fn set_appearance_of_app(&mut self, appearance: Appearance) {
        self.choose_appearance(if appearance == Appearance::Cold { Choice::Dark } else { Choice::Light });
    }

    pub fn appearance_choice(&self) -> Choice {
        match self.theme.c.appearance {
            _ if self.follow_system => Choice::System,
            Appearance::Porcelain => Choice::Light,
            Appearance::Cold => Choice::Dark,
        }
    }

    pub fn show_appearance_choice(&mut self, choice: Choice) {
        self.follow_system = choice == Choice::System;
        if let Some(open) = self.preferences.as_mut() {
            open.appearance = choice;
        }
        let system_dark = self.system_dark.get().unwrap_or(false);
        self.show_appearance_of_app(choice.appearance(system_dark));
    }

    pub fn choose_appearance(&mut self, choice: Choice) {
        self.show_appearance_choice(choice);
        if !session_only()
            && let Some(dir) = kelvin_engine::project::user_settings_dir()
            && save_choice(&dir, choice).is_err()
        {
            self.toast("Appearance", "The choice could not be saved to kelvin.json.", false);
        }
    }

    pub(crate) fn follow_system_appearance(&mut self) -> bool {
        let Some(system_dark) = self.system_dark.get().filter(|_| self.follow_system) else { return false };
        let wanted = Choice::System.appearance(system_dark);
        let changes = wanted != self.theme.c.appearance;
        self.show_appearance_of_app(wanted);
        changes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("kelvin-appearance-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn light_is_the_appearance_until_the_user_chooses_dark() {
        let dir = scratch("default");
        assert_eq!(load(&dir), Appearance::Porcelain);
        save(&dir, Appearance::Cold).unwrap();
        assert_eq!(load(&dir), Appearance::Cold);
        save(&dir, Appearance::Porcelain).unwrap();
        assert_eq!(load(&dir), Appearance::Porcelain);
    }

    #[test]
    fn follow_the_system_is_remembered_and_takes_the_system_s_theme() {
        let dir = scratch("system");
        save_choice(&dir, Choice::System).unwrap();
        assert!(follows_system(&dir));
        let mut s = State::blank();
        s.system_dark.set(Some(true));
        s.show_appearance_choice(Choice::System);
        assert_eq!((s.theme.c.appearance, s.appearance_choice()), (Appearance::Cold, Choice::System));
        s.system_dark.set(Some(false));
        assert!(s.follow_system_appearance());
        assert_eq!(s.theme.c.appearance, Appearance::Porcelain);
        s.show_appearance_choice(Choice::Dark);
        assert!(!s.follow_system_appearance(), "a fixed choice stays");
        save_choice(&dir, Choice::Dark).unwrap();
        assert!(!follows_system(&dir));
        assert_eq!(load(&dir), Appearance::Cold);
    }

    #[test]
    fn the_choice_keeps_the_other_settings_of_the_file() {
        let dir = scratch("keeps");
        super::super::adapter::save(&dir, &super::super::adapter::Adapter::HighPerformance).unwrap();
        save(&dir, Appearance::Cold).unwrap();
        assert_eq!(super::super::adapter::load(&dir), super::super::adapter::Adapter::HighPerformance);
        assert_eq!(load(&dir), Appearance::Cold);
    }

    #[test]
    fn a_change_of_appearance_recolours_the_interface_and_the_canvases() {
        let mut s = State::blank();
        assert_eq!(s.theme.c.appearance, Appearance::Porcelain);
        s.show_appearance_of_app(Appearance::Cold);
        assert_eq!(s.theme.c, crate::theme::Colors::cold());
        assert_eq!(s.ui.layer_colors.board(s.theme.c.appearance), kelvin_render::pcb::Palette::Kelvin);
        s.show_appearance_of_app(Appearance::Porcelain);
        assert_eq!(s.ui.layer_colors.board(s.theme.c.appearance), kelvin_render::pcb::Palette::Porcelain);
    }

    #[test]
    fn the_theme_argument_of_a_snapshot_turns_the_dark_theme_on_and_nothing_else_does() {
        let mut s = State::blank();
        for theme in [None, Some("light")] {
            s.take_the_theme_of_a_snapshot(theme);
            assert_eq!(s.theme.c.appearance, Appearance::Porcelain);
        }
        s.take_the_theme_of_a_snapshot(Some("dark"));
        assert_eq!(s.theme.c.appearance, Appearance::Cold);
    }

    #[test]
    fn a_dialog_that_is_open_takes_the_new_appearance() {
        let mut s = State::blank();
        s.open_syntax_help(crate::syntax_help::Document::PcbText);
        let light = s.syntax_help.as_ref().unwrap().kit.c.bg_icon_button_contrast;
        assert_eq!(light, crate::theme::Colors::porcelain().primary);
        s.show_appearance_of_app(Appearance::Cold);
        let dark = s.syntax_help.as_ref().unwrap().kit.c.bg_icon_button_contrast;
        assert_eq!(dark, crate::theme::Colors::cold().primary);
        assert_ne!(light, dark);
    }
}
