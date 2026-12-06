// Port of KiCad 10.0.8 common/dialogs/dialog_page_settings.cpp (SavePageSettings) and pcbnew/dialogs/dialog_pcb_page_settings.cpp: the paper and the title block of the board.

use crate::core::FileArg;
use serde_json::json;

use crate::pcb::page::{PageInfo, PageSizeType};
use crate::project::embedded_sheet::embedded_sheet_path;
use crate::project::{EMBED_PREFIX, read_drawing_sheet};

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::CommandError;

const MIN_USER_SIZE_MM: f64 = 25.4;
const MAX_USER_SIZE_MM: f64 = 48_000.0 * 0.0254;
const COMMENTS: [&str; 9] = ["comment1", "comment2", "comment3", "comment4", "comment5", "comment6", "comment7", "comment8", "comment9"];

pub(super) const SET_PAGE_SETTINGS: CommandDef = CommandDef {
    name: "board.set_page_settings",
    effects: &[],
    title: "Set the paper and the title block of the board",
    description: "Sets the paper size and orientation and the title block of the board, as KiCad's Page Settings dialog does. \
                  An argument that is absent leaves its setting as it is.",
    args: &[
        ArgDef::new("paper", ArgKind::Text, "The paper size.").values(&["A5", "A4", "A3", "A2", "A1", "A0", "A", "B", "C", "D", "E", "USLetter", "USLegal", "USLedger", "User"]),
        ArgDef::new("width", ArgKind::Number, "The width of a User paper, 25.4 mm to 1219.2 mm, in millimetres."),
        ArgDef::new("height", ArgKind::Number, "The height of a User paper, 25.4 mm to 1219.2 mm, in millimetres."),
        ArgDef::new("portrait", ArgKind::Bool, "Portrait orientation."),
        ArgDef::new("title", ArgKind::Text, "The title."),
        ArgDef::new("date", ArgKind::Text, "The issue date."),
        ArgDef::new("revision", ArgKind::Text, "The revision."),
        ArgDef::new("company", ArgKind::Text, "The company."),
        ArgDef::new("comment1", ArgKind::Text, "Comment 1."),
        ArgDef::new("comment2", ArgKind::Text, "Comment 2."),
        ArgDef::new("comment3", ArgKind::Text, "Comment 3."),
        ArgDef::new("comment4", ArgKind::Text, "Comment 4."),
        ArgDef::new("comment5", ArgKind::Text, "Comment 5."),
        ArgDef::new("comment6", ArgKind::Text, "Comment 6."),
        ArgDef::new("comment7", ArgKind::Text, "Comment 7."),
        ArgDef::new("comment8", ArgKind::Text, "Comment 8."),
        ArgDef::new("comment9", ArgKind::Text, "Comment 9."),
        ArgDef::new("drawing_sheet", ArgKind::Text, "The drawing sheet file of the project, relative to the project folder, or kicad-embed://<name> for a file in the embedded files of the board; empty text selects the default drawing sheet.").file(FileArg::Worksheet),
        ArgDef::new("drawing_sheet_embed", ArgKind::Text, "A .kicad_wks file to embed in the board; the drawing sheet of the project becomes the embedded copy. Overrides drawing_sheet.").file(FileArg::Reads),
    ],
    kicad_actions: &[],
    run: set_page_settings,
};

const BOARD_KEY: &str = "pcbnew.page_layout_descr_file";

pub(super) fn set_drawing_sheet_file(commit: &mut Commit, key: &str, name: &str) -> Result<(), CommandError> {
    if commit.project_file().ok().and_then(|file| file.get(key)).and_then(|value| value.as_str()).unwrap_or_default() == name {
        return Ok(());
    }
    if !name.is_empty() {
        let project = commit.project().ok_or_else(|| CommandError::Refused("the design has no project file (.kicad_pro), so it has no drawing sheet file".to_string()))?;
        let path = match name.strip_prefix(EMBED_PREFIX) {
            Some(embedded) => {
                let design = commit.design();
                let found = embedded_sheet_path(name, |wanted| {
                    if key == BOARD_KEY {
                        design.board.as_ref()?.1.embedded_files.get(wanted).map(|file| (file.data_hash.clone(), file.compressed_encoded_data.clone()))
                    } else {
                        design.schematic.as_ref()?.embedded_files.0.get(wanted).map(|file| (file.data_hash.clone(), file.compressed_encoded_data.clone()))
                    }
                });
                let (_, path) = found.ok_or_else(|| CommandError::argument("drawing_sheet", format!("there is no embedded file {embedded}")))?;
                Some(path)
            }
            None => project.drawing_sheet_path(name),
        };
        read_drawing_sheet(path.as_deref()).map_err(|error| CommandError::argument("drawing_sheet", format!("the drawing sheet {name} does not load: {error}")))?;
    }
    commit.edit_project(|file| {
        file.set(key, json!(name));
        Ok(())
    })
}

fn set_page_settings(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    if let Some(file) = args.opt_text("drawing_sheet_embed") {
        let name = super::pcb_embedded::embed_board_file(commit, file)?;
        set_drawing_sheet_file(commit, BOARD_KEY, &format!("{EMBED_PREFIX}{name}"))?;
    } else if let Some(name) = args.opt_text("drawing_sheet") {
        set_drawing_sheet_file(commit, BOARD_KEY, name)?;
    }
    commit.edit_board_settings(|settings| {
        let current = settings.page.clone();
        let portrait = args.opt_bool("portrait").unwrap_or(current.portrait);
        if let Some(name) = args.opt_text("paper") {
            let mut page = PageInfo::from_name(name).ok_or_else(|| CommandError::argument("paper", format!("{name} is not a paper size")))?;
            if page.page_type == PageSizeType::User {
                let size = |name: &str, old: f64| args.opt_number(name).unwrap_or(old * 0.0254).clamp(MIN_USER_SIZE_MM, MAX_USER_SIZE_MM) * 1000.0 / 25.4;
                page.set_width_mils(size("width", current.width_mils));
                page.set_height_mils(size("height", current.height_mils));
            } else {
                page.set_portrait(portrait);
            }
            settings.page = page;
        } else if args.opt_bool("portrait").is_some() {
            settings.page.set_portrait(portrait);
        }
        let block = &mut settings.title_block;
        let set = |name: &str, field: &mut String| {
            if let Some(value) = args.opt_text(name) {
                *field = value.to_string();
            }
        };
        set("title", &mut block.title);
        set("date", &mut block.date);
        set("revision", &mut block.revision);
        set("company", &mut block.company);
        for (index, name) in COMMENTS.into_iter().enumerate() {
            set(name, &mut block.comments[index]);
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::super::pcb_tests::{board, call};

    #[test]
    fn the_board_page_settings_set_the_paper_and_the_title_block_and_undo_as_one_step() {
        let mut engine = board("pcb-page", "");
        let before = engine.design().board.as_ref().unwrap().1.page.clone();
        engine.apply_batch(&[call("board.set_page_settings", json!({ "paper": "A3", "portrait": true, "title": "Filter", "comment2": "checked" }))]).unwrap();
        let (_, board) = engine.design().board.as_ref().unwrap();
        assert_eq!((board.page.type_name(), board.page.portrait, board.page.width_mils), ("A3", true, 11693.0));
        assert_eq!((board.title_block.title.as_str(), board.title_block.comments[1].as_str()), ("Filter", "checked"));
        engine.apply_batch(&[call("board.set_page_settings", json!({ "paper": "User", "width": 100.0, "height": 50.0 }))]).unwrap();
        let (_, board) = engine.design().board.as_ref().unwrap();
        assert_eq!((board.page.type_name(), board.page.portrait), ("User", false));
        assert!((board.page.width_mils - 3937.007874).abs() < 1e-3);
        assert_eq!(board.title_block.title, "Filter");
        engine.undo().unwrap();
        engine.undo().unwrap();
        assert_eq!(engine.design().board.as_ref().unwrap().1.page, before);
    }
}
