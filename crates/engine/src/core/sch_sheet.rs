// Port of KiCad 10.0.8 eeschema/tools/sch_edit_tool.cpp (EditPageNumber for a selected sheet, CleanupSheetPins), with
// SCH_SHEET_PATH::SetPageNumber (eeschema/sch_sheet_path.cpp) and SCH_SHEET::HasUndefinedPins and CleanupSheet
// (eeschema/sch_sheet.cpp).

use crate::kiid::Kiid;
use crate::sch::common::KiidPath;
use crate::sch::label::LabelKind;
use crate::sch::screen::SchItem;
use crate::sch::sheet::{Sheet, SheetInstance};

use super::CommandError;
use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::design::{Design, DocId, Item};
use super::sch_properties::current_sheet;

pub(super) const SHEET_SET_PAGE_NUMBER: CommandDef = CommandDef {
    name: "sheet.set_page_number",
    title: "Set a sheet's page number",
    description: "Sets the page number of a sheet under the sheet path that the document is edited on, as KiCad's page \
                  number dialog does for a selected sheet. A page number holds letters and digits only. The root \
                  sheet's page number is not set by this command.",
    args: &[
        ArgDef::new("id", ArgKind::Id, "The sheet.").required(),
        ArgDef::new("page", ArgKind::Text, "The new page number.").required(),
    ],
    kicad_actions: &["eeschema.EditorControl.editPageNumber"],
    run: sheet_set_page_number,
};

pub(super) const SHEET_CLEANUP_PINS: CommandDef = CommandDef {
    name: "sheet.cleanup_pins",
    title: "Delete unreferenced sheet pins",
    description: "Deletes the pins of a sheet that no hierarchical label in the sheet's schematic matches, as KiCad's \
                  sheet pin cleanup does when its question is answered yes. The match ignores case. When every pin has \
                  a label of the same text and case, the sheet stays as it is.",
    args: &[ArgDef::new("id", ArgKind::Id, "The sheet.").required()],
    kicad_actions: &["eeschema.InteractiveEdit.cleanupSheetPins"],
    run: sheet_cleanup_pins,
};

fn sheet_of<'a>(commit: &'a Commit, id: Kiid) -> Result<(DocId, &'a Sheet), CommandError> {
    let doc = commit.find(id)?;
    let found = match doc {
        DocId::Screen(_) => commit.design().screen(doc).items.iter().find(|item| item.uuid() == id),
        DocId::Board | DocId::DrawingSheet | DocId::SymbolLib(_) => None,
    };
    match found {
        Some(SchItem::Sheet(sheet)) => Ok((doc, sheet)),
        _ => Err(CommandError::argument("id", format!("{id} is not a schematic sheet"))),
    }
}

fn current_path(design: &Design, doc: DocId) -> Result<KiidPath, CommandError> {
    current_sheet(design, doc).map(|sheet| sheet.path.clone()).ok_or_else(|| CommandError::Refused("the document is on no sheet path".to_string()))
}

/// `SCH_EDIT_TOOL::EditPageNumber` with a selected sheet: the dialog's `wxFILTER_ALPHANUMERIC`, then
/// `SCH_SHEET_PATH::SetPageNumber` on the current sheet path with the sheet appended.
fn sheet_set_page_number(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let id = args.id("id");
    let page = args.text("page");
    if let Some(bad) = page.chars().find(|c| !c.is_alphanumeric()) {
        return Err(CommandError::argument("page", format!("{bad:?} is not a letter or a digit")));
    }
    let (doc, sheet) = sheet_of(commit, id)?;
    let parent = current_path(commit.design(), doc)?;
    if sheet.page_number(&parent) == page {
        return Ok(());
    }
    let project_name = commit.design().schematic().project_name.clone();
    commit.modify(doc, id, |item| {
        let Item::Sch(SchItem::Sheet(sheet)) = item else { return };
        if !sheet.instances.iter().any(|instance| instance.path == parent) {
            sheet.instances.push(SheetInstance { path: parent.clone(), page_number: String::new(), project_name, variants: Default::default() });
        }
        if let Some(instance) = sheet.instances.iter_mut().find(|instance| instance.path == parent) {
            instance.page_number = page.to_string();
        }
    })
}

/// `wxString::CmpNoCase( b ) == 0`.
fn eq_no_case(a: &str, b: &str) -> bool {
    a.chars().flat_map(char::to_lowercase).eq(b.chars().flat_map(char::to_lowercase))
}

/// `SCH_EDIT_TOOL::CleanupSheetPins`: `HasUndefinedPins` matches with case, `CleanupSheet` without.
fn sheet_cleanup_pins(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let id = args.id("id");
    let (doc, sheet) = sheet_of(commit, id)?;
    let design = commit.design();
    let mut path = current_path(design, doc)?;
    path.0.push(id);
    let schematic = design.schematic();
    let screen = schematic
        .hierarchy
        .iter()
        .find(|sheet_path| sheet_path.path == path)
        .map(|sheet_path| &schematic.screens[sheet_path.screen].screen)
        .ok_or_else(|| CommandError::Refused("the sheet's schematic is not loaded".to_string()))?;
    let labels: Vec<&str> = screen
        .items
        .iter()
        .filter_map(|item| match item {
            SchItem::Label(label) if label.kind == LabelKind::Hierarchical => Some(label.text.text.as_str()),
            _ => None,
        })
        .collect();
    if sheet.pins.iter().all(|pin| labels.contains(&pin.text.text.as_str())) {
        return Ok(());
    }
    let kept: Vec<bool> = sheet.pins.iter().map(|pin| labels.iter().any(|label| eq_no_case(&pin.text.text, label))).collect();
    commit.modify(doc, id, |item| {
        let Item::Sch(SchItem::Sheet(sheet)) = item else { return };
        let mut index = 0;
        sheet.pins.retain(|_| {
            index += 1;
            kept[index - 1]
        });
    })
}
