// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_export_2581.cpp (DIALOG_EXPORT_2581::TransferDataFromWindow: the BOM columns that the project file keeps as board.ipc2581.*).

use serde_json::json;

use super::args::{ArgDef, ArgKind, Args};
use super::CommandError;
use super::commands::CommandDef;
use super::commit::Commit;

const KEYS: [(&str, &str); 6] = [("internal_id", "board.ipc2581.internal_id"), ("mpn", "board.ipc2581.mpn"), ("mfg", "board.ipc2581.mfg"), ("distpn", "board.ipc2581.distpn"), ("dist", "board.ipc2581.dist"), ("bom_rev", "board.ipc2581.bom_rev")];

pub(super) const PROJECT_SET_IPC2581_BOM: CommandDef = CommandDef {
    name: "project.set_ipc2581_bom",
    effects: &[],
    title: "Set the IPC-2581 BOM columns",
    description: "Keeps the symbol fields that the IPC-2581 export reads for the internal ID, the manufacturer part number, the manufacturer, the distributor part number and the distributor, and the BOM revision, in the project file as the Export IPC-2581 dialog does when it closes with OK. An argument that is left out is stored empty.",
    args: &[
        ArgDef::new("internal_id", ArgKind::Text, "The field of the internal part number."),
        ArgDef::new("mpn", ArgKind::Text, "The field of the manufacturer part number."),
        ArgDef::new("mfg", ArgKind::Text, "The field of the manufacturer."),
        ArgDef::new("distpn", ArgKind::Text, "The field of the distributor part number."),
        ArgDef::new("dist", ArgKind::Text, "The distributor."),
        ArgDef::new("bom_rev", ArgKind::Text, "The revision of the bill of materials."),
    ],
    kicad_actions: &[],
    run: project_set_ipc2581_bom,
};

fn project_set_ipc2581_bom(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    commit.edit_project(|file| {
        for (name, path) in KEYS {
            file.set(path, json!(args.opt_text(name).unwrap_or_default()));
        }
        Ok(())
    })
}
