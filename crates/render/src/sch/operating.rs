// Port of KiCad 10.0.8 eeschema/sch_edit_frame.cpp (SCH_EDIT_FRAME::RefreshOperatingPointDisplay: the voltage of each net on its longest wire, the current of a two-pin symbol on its first pin) with eeschema/schematic.cpp (SCHEMATIC::GetOperatingPoint).

use std::collections::HashMap;

use kelvin_engine::kiid::Kiid;
use kelvin_engine::project::project_file::ProjectFile;
use kelvin_engine::sch::connectivity::items::ItemType;
use kelvin_engine::sch::field::FieldId;
use kelvin_engine::sch::hierarchy::Schematic;
use kelvin_engine::sch::netlist::spice::convert_to_spice_markup;
use kelvin_engine::sch::screen::SchItem;
use kelvin_engine::sim::spice_value::{PFX_NONE, SpiceValue, SpiceValueFormat};

use super::nets::with_graph;
use super::settings::SchematicSettings;

const PRECISION: i32 = 3;

fn get_operating_point(values: &HashMap<String, f64>, name: &str, range: &str) -> String {
    let spice_name = convert_to_spice_markup(&name.to_lowercase());
    if spice_name == "gnd" || spice_name == "0" {
        return String::new();
    }
    match values.get(&spice_name) {
        Some(&value) => SpiceValue::new(value, PFX_NONE).to_formatted_string(&SpiceValueFormat { precision: PRECISION, range: range.to_owned() }),
        None if values.is_empty() => "--".to_owned(),
        None => "?".to_owned(),
    }
}

fn shown(text: &str) -> bool {
    !text.is_empty() && text != "--" && text != "?"
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct OperatingOverlay {
    pub voltages: HashMap<Kiid, String>,
    pub currents: HashMap<Kiid, String>,
}

pub fn operating_point_overlay(schematic: &Schematic, project: Option<&ProjectFile>, settings: &SchematicSettings, values: &HashMap<String, f64>) -> Vec<OperatingOverlay> {
    with_graph(schematic, project, settings, |graph| {
        let design = graph.design;
        let mut sheets = vec![OperatingOverlay::default(); design.sheets.len()];
        for (sheet, overlay) in sheets.iter_mut().enumerate() {
            let screen = design.screen(design.sheets[sheet].screen);
            for item in &screen.items {
                let SchItem::Symbol(symbol) = item else { continue };
                let reference = symbol.fields.iter().find(|field| field.id == FieldId::Reference).map(|field| field.text.text.as_str()).unwrap_or_default();
                if reference.starts_with('#') || symbol.excluded_from_sim || symbol.pins.len() != 2 {
                    continue;
                }
                let text = get_operating_point(values, reference, "~A");
                if shown(&text) {
                    overlay.currents.insert(symbol.pins[0].uuid, text);
                }
            }
        }
        for (name, subgraphs) in &graph.net_name_to_subgraphs {
            let text = get_operating_point(values, name, "~V");
            if !shown(&text) {
                continue;
            }
            for &sg in subgraphs {
                let subgraph = &graph.subgraphs[sg];
                let mut longest: Option<(f64, Kiid)> = None;
                for &id in &subgraph.items {
                    let entry = &graph.table.items[id];
                    if entry.ty != ItemType::Wire {
                        continue;
                    }
                    let Some(SchItem::Line(line)) = design.screen(entry.screen).items.get(entry.index) else { continue };
                    let (dx, dy) = (f64::from(line.end.x) - f64::from(line.start.x), f64::from(line.end.y) - f64::from(line.start.y));
                    let length = dx.hypot(dy).round();
                    if longest.is_none_or(|(best, _)| length > best) {
                        longest = Some((length, line.uuid));
                    }
                }
                if let (Some((_, uuid)), Some(overlay)) = (longest, sheets.get_mut(subgraph.sheet)) {
                    overlay.voltages.insert(uuid, text.clone());
                }
            }
        }
        sheets
    })
}
