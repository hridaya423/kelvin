// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_footprint_checker.cpp (runChecks and the markers it adds, with the
// severities of the footprint editor's board).

use serde_json::{Value, json};

use crate::pcb::design_settings::BoardDesignSettings;
use crate::pcb::footprint_editor::checker::run_checks;

use super::super::args::{ArgDef, ArgKind, Args};
use super::super::queries::QueryDef;
use super::super::{CommandError, Engine};
use super::footprint_document;

pub(in super::super) const CHECK: QueryDef = QueryDef {
    name: "footprint.check",
    title: "Footprint checker",
    description: "Runs the footprint editor's checker on a library footprint: courtyard, footprint type, pads, \
                  shorting pads, net ties and clipped silk. Returns each marker with its code, title, severity, detail, \
                  the uuids of its items and its position in nanometres, in KiCad's order.",
    args: &[ArgDef::new("document", ArgKind::Text, "The footprint document, as Nickname:Name.").required()],
    run: check,
};

fn check(engine: &Engine, args: &Args) -> Result<Value, CommandError> {
    let design = engine.design();
    let doc = footprint_document(design, args.text("document"))?;
    let entry = design.library_footprint(doc);
    let original = entry.on_disk.as_ref().map(|(_, saved)| saved);
    let severities = BoardDesignSettings::load(None, &crate::pcb::board::Board::default());
    let markers: Vec<Value> = run_checks(design.footprint(doc), original, &design.footprint_editor.settings)
        .into_iter()
        .map(|marker| {
            json!({
                "code": marker.code.settings_key(),
                "title": marker.code.title(),
                "severity": format!("{:?}", severities.severity(marker.code)).to_lowercase(),
                "detail": marker.detail,
                "items": marker.items.iter().map(|id| id.to_string()).collect::<Vec<_>>(),
                "position": [marker.position.x, marker.position.y],
            })
        })
        .collect();
    Ok(json!({ "document": entry.lib_id(), "markers": markers }))
}
