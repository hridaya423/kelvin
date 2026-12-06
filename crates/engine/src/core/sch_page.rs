// Port of KiCad 10.0.8 common/dialogs/dialog_page_settings.cpp (SavePageSettings) and
// eeschema/dialogs/dialog_eeschema_page_settings.cpp (onSavePageSettings: the settings that go to the other sheets).

use crate::core::FileArg;
use crate::project::EMBED_PREFIX;
use crate::sch::screen::{PageInfo, PageType, TitleBlock};

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::design::DocId;
use super::sch_create::screen_document;
use super::CommandError;

const SCHEMATIC_KEY: &str = "schematic.page_layout_descr_file";
const MIN_USER_SIZE_MM: f64 = 25.4;
const MAX_USER_SIZE_MM: f64 = 120_000.0 * 0.0254;
const EXPORTS: [&str; 14] = ["paper", "title", "date", "revision", "company", "comment1", "comment2", "comment3", "comment4", "comment5", "comment6", "comment7", "comment8", "comment9"];

pub(super) const SET_PAGE_SETTINGS: CommandDef = CommandDef {
    name: "schematic.set_page_settings",
    effects: &[],
    title: "Set the paper and the title block of a schematic sheet",
    description: "Sets the paper size and orientation and the title block of the schematic document, as KiCad's Page Settings \
                  dialog does. An argument that is absent leaves its setting as it is. With export, the named settings \
                  (paper, title, date, revision, company, comment1 to comment9) also go to every other schematic \
                  document, as the dialog's Export to other sheets boxes do.",
    args: &[
        ArgDef::new("document", ArgKind::Text, "The schematic document; without it, the root schematic."),
        ArgDef::new("paper", ArgKind::Text, "The paper size.").values(&["A5", "A4", "A3", "A2", "A1", "A0", "A", "B", "C", "D", "E", "USLetter", "USLegal", "USLedger", "User"]),
        ArgDef::new("width", ArgKind::Number, "The width of a User paper, 25.4 mm to 3048 mm, in millimetres."),
        ArgDef::new("height", ArgKind::Number, "The height of a User paper, 25.4 mm to 3048 mm, in millimetres."),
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
        ArgDef::new("drawing_sheet", ArgKind::Text, "The drawing sheet file of the project, relative to the project folder, or kicad-embed://<name> for a file in the embedded files of the schematic; empty text selects the default drawing sheet.").file(FileArg::Worksheet),
        ArgDef::new("drawing_sheet_embed", ArgKind::Text, "A .kicad_wks file to embed in the schematic; the drawing sheet of the project becomes the embedded copy. Overrides drawing_sheet.").file(FileArg::Reads),
        ArgDef::new("export", ArgKind::Texts, "The settings to copy to every other schematic document.").values(&EXPORTS),
    ],
    kicad_actions: &[],
    run: set_page_settings,
};

fn set_page_settings(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    if let Some(file) = args.opt_text("drawing_sheet_embed") {
        let name = super::sch_embedded::embed_schematic_file(commit, file)?;
        super::pcb_page::set_drawing_sheet_file(commit, SCHEMATIC_KEY, &format!("{EMBED_PREFIX}{name}"))?;
    } else if let Some(name) = args.opt_text("drawing_sheet") {
        super::pcb_page::set_drawing_sheet_file(commit, SCHEMATIC_KEY, name)?;
    }
    let doc = match args.opt_text("document") {
        Some(name) => screen_document(commit.design(), name)?,
        None => DocId::Screen(0),
    };
    let DocId::Screen(index) = doc else { unreachable!("screen_document returns a screen") };
    let current = commit.design().screen_settings(index);
    let mut page = current.page.clone();
    if let Some(name) = args.opt_text("paper") {
        let kind = PageType::parse(name).ok_or_else(|| CommandError::argument("paper", format!("{name} is not a paper size")))?;
        let portrait = args.opt_bool("portrait").unwrap_or(page.portrait);
        page = PageInfo::new(kind);
        if kind == PageType::User {
            let size = |name: &str, old: f64| args.opt_number(name).unwrap_or(old * 0.0254).clamp(MIN_USER_SIZE_MM, MAX_USER_SIZE_MM);
            page.set_user_size_mm(size("width", current.page.width_mils), size("height", current.page.height_mils));
        }
        page.set_portrait(portrait);
    } else if let Some(portrait) = args.opt_bool("portrait") {
        page.set_portrait(portrait);
    }
    let texts = |block: &mut TitleBlock| {
        let set = |name: &str, field: &mut String| {
            if let Some(value) = args.opt_text(name) {
                *field = value.to_string();
            }
        };
        set("title", &mut block.title);
        set("date", &mut block.date);
        set("revision", &mut block.revision);
        set("company", &mut block.company);
        for (number, name) in EXPORTS[5..].iter().enumerate() {
            set(name, &mut block.comments[number]);
        }
    };
    let mut block = current.title_block.clone();
    texts(&mut block);
    commit.edit_screen_settings(index, |settings| {
        settings.page = page.clone();
        settings.title_block = block.clone();
        Ok(())
    })?;
    let exported: Vec<&str> = args.opt_texts("export").unwrap_or_default().iter().map(String::as_str).collect();
    let others = commit.design().schematic().screens.len();
    for other in (0..others).filter(|&other| other != index) {
        commit.edit_screen_settings(other, |settings| {
            if exported.contains(&"paper") {
                settings.page = page.clone();
            }
            let (title, date, revision, company) = (&mut settings.title_block.title, &mut settings.title_block.date, &mut settings.title_block.revision, &mut settings.title_block.company);
            for (name, field, value) in [("title", title, &block.title), ("date", date, &block.date), ("revision", revision, &block.revision), ("company", company, &block.company)] {
                if exported.contains(&name) {
                    *field = value.clone();
                }
            }
            for number in 0..9 {
                if exported.contains(&EXPORTS[5 + number]) {
                    settings.title_block.comments[number] = block.comments[number].clone();
                }
            }
            Ok(())
        })?;
    }
    Ok(())
}
