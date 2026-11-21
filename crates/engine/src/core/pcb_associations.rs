// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_footprint_associations.cpp (TransferDataToWindow): the library association (library and footprint, each with its description) and the schematic association (the sheets and the symbol of the footprint path). The command changes nothing; the output holds the rows.

use serde_json::json;

use crate::library::LibraryKind;

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::CommandError;

pub(super) const FOOTPRINT_ASSOCIATIONS: CommandDef = CommandDef {
    name: "board.footprint_associations",
    title: "Footprint associations",
    description: "Lists the library and the schematic associations of a footprint as KiCad's Show Footprint Associations dialog \
                  does. The output report has the library and the footprint name with the description of each from the library, \
                  and one row for each sheet of the footprint path with the symbol last. The board does not change. The \
                  schematic editor is not asked for the name of the sheets: a row gives the uuid.",
    args: &[ArgDef::new("ids", ArgKind::Ids, "The footprint; the first one counts.").required()],
    kicad_actions: &["pcbnew.InspectionTool.ShowFootprintAssociations"],
    run: footprint_associations,
};

fn footprint_associations(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let id = args.ids("ids")[0];
    let design = commit.design();
    let footprint = design
        .pcb()
        .footprints
        .iter()
        .find(|footprint| footprint.uuid == id)
        .ok_or_else(|| CommandError::Refused("the item is not a footprint".to_string()))?;
    let (library, name) = (footprint.fpid.library.clone(), footprint.fpid.item.clone());
    let library_description = design.library_manager.row(LibraryKind::Footprint, &library).map(|row| row.description.clone()).unwrap_or_default();
    let footprint_description = design.library_manager.footprint(&footprint.fpid.format()).map(|loaded| loaded.lib_description).unwrap_or_default();
    let row = |severity: &str, message: String| json!({ "severity": severity, "message": message });
    let mut rows = vec![
        row("info", format!("Library: {library}  {library_description}").trim_end().to_owned()),
        row("info", format!("Footprint: {name}  {footprint_description}").trim_end().to_owned()),
    ];
    let path: Vec<&str> = footprint.path.split('/').filter(|part| !part.is_empty()).collect();
    for (index, part) in path.iter().enumerate() {
        rows.push(row("info", format!("{} {part}", if index + 1 == path.len() { "Symbol:" } else { "Sheet: " })));
    }
    if path.is_empty() {
        rows.push(row("warning", "The footprint has no link to a symbol.".to_owned()));
    }
    commit.output(json!({ "report": rows }));
    Ok(())
}
