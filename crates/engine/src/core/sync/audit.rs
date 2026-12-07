use serde_json::{Value, json};

use crate::core::args::{ArgDef, ArgKind, Args};
use crate::core::queries::QueryDef;
use crate::core::{CommandError, Engine, ReadScope};

pub(in crate::core) const DESIGN_AUDIT: QueryDef = QueryDef {
    name: "design.audit",
    effects: &[],
    scope: ReadScope::Both,
    title: "Audit the design across schematic and board",
    description: "Cross-checks the schematic and the board and lists what disagrees. check rail_mismatch with net lists every pad \
                  that the schematic puts on the net and the board puts elsewhere, or the board puts on it and the schematic \
                  elsewhere, as rows {ref, pin, schematic_net, board_net}. check missing_3d lists the footprints that have no 3D \
                  model, or whose model path starts with ${KIPRJMOD}/ and names a file that the project folder does not hold, as \
                  rows {ref, reason}; models of KiCad's stock libraries are not looked for. Nothing changes.",
    args: &[
        ArgDef::new("check", ArgKind::Text, "What to audit.").required().values(&["rail_mismatch", "missing_3d"]),
        ArgDef::new("net", ArgKind::Text, "The rail for rail_mismatch, such as VCC."),
    ],
    run: audit,
};

fn audit(engine: &Engine, args: &Args) -> Result<Value, CommandError> {
    match args.text("check") {
        "rail_mismatch" => {
            let net = args.opt_text("net").filter(|net| !net.is_empty()).ok_or_else(|| CommandError::argument("net", "rail_mismatch needs the rail, such as VCC".to_owned()))?;
            rail_mismatch(engine, net)
        }
        _ => missing_3d(engine),
    }
}

fn rail_mismatch(engine: &Engine, rail: &str) -> Result<Value, CommandError> {
    let design = engine.design();
    let Some((_, board)) = &design.board else { return Err(CommandError::Refused("the project has no board".to_owned())) };
    let netlist = super::netlist_of_schematic(design, engine.project.as_ref())?;
    let mut rows: Vec<(String, String, String, String)> = Vec::new();
    for footprint in board.footprints.iter() {
        let Some(component) = netlist.component_by_reference(footprint.reference()) else { continue };
        for pad in footprint.pads.iter().filter(|pad| !pad.number.is_empty()) {
            let Some(net) = component.net(&pad.number) else { continue };
            let board_net = board.net_name(pad.net);
            if (net.net_name == rail) != (board_net == rail) {
                rows.push((footprint.reference().to_owned(), pad.number.clone(), net.net_name.clone(), board_net.to_owned()));
            }
        }
    }
    rows.sort();
    rows.dedup();
    Ok(json!({ "check": "rail_mismatch", "net": rail, "rows": rows.into_iter().map(|(reference, pin, schematic_net, board_net)| json!({ "ref": reference, "pin": pin, "schematic_net": schematic_net, "board_net": board_net })).collect::<Vec<_>>() }))
}

fn missing_3d(engine: &Engine) -> Result<Value, CommandError> {
    let design = engine.design();
    let Some((_, board)) = &design.board else { return Err(CommandError::Refused("the project has no board".to_owned())) };
    let mut rows: Vec<(String, String)> = Vec::new();
    for footprint in board.footprints.iter() {
        if footprint.models.is_empty() {
            rows.push((footprint.reference().to_owned(), "no 3D model".to_owned()));
            continue;
        }
        for model in &footprint.models {
            if let Some(inside) = model.filename.strip_prefix("${KIPRJMOD}/")
                && !design.dir.join(inside).exists()
            {
                rows.push((footprint.reference().to_owned(), format!("{} is not in the project folder", model.filename)));
            }
        }
    }
    rows.sort();
    rows.dedup();
    Ok(json!({ "check": "missing_3d", "rows": rows.into_iter().map(|(reference, reason)| json!({ "ref": reference, "reason": reason })).collect::<Vec<_>>() }))
}
