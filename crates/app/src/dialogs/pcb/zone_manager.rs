// Port of KiCad 10.0.8 pcbnew/zone_manager/dialog_zone_manager.cpp (the overview of the copper zones with their priorities, Auto-Assign and the zone fill) and pcbnew/zone_manager/model_zones_overview.cpp (the order of the rows).

use kelvin_engine::core::{ArgDef, ArgKind, Call};
use kelvin_engine::pcb::board::Board;
use kelvin_engine::pcb::layer::{Lset, PcbLayerId};
use kelvin_engine::pcb::zone::{TeardropType, Zone};
use serde_json::{Value, json};

use crate::dialogs::{Button, Control, Dialog, Values, no_check, no_close, title_key, unchanged};
use crate::shell::State;
use crate::shell::palette::form::{Form, Pick};

const ROWS: usize = 100;
const NAMES: [&str; ROWS] = ["zone_priority_0", "zone_priority_1", "zone_priority_2", "zone_priority_3", "zone_priority_4", "zone_priority_5", "zone_priority_6", "zone_priority_7", "zone_priority_8", "zone_priority_9", "zone_priority_10", "zone_priority_11", "zone_priority_12", "zone_priority_13", "zone_priority_14", "zone_priority_15", "zone_priority_16", "zone_priority_17", "zone_priority_18", "zone_priority_19", "zone_priority_20", "zone_priority_21", "zone_priority_22", "zone_priority_23", "zone_priority_24", "zone_priority_25", "zone_priority_26", "zone_priority_27", "zone_priority_28", "zone_priority_29", "zone_priority_30", "zone_priority_31", "zone_priority_32", "zone_priority_33", "zone_priority_34", "zone_priority_35", "zone_priority_36", "zone_priority_37", "zone_priority_38", "zone_priority_39", "zone_priority_40", "zone_priority_41", "zone_priority_42", "zone_priority_43", "zone_priority_44", "zone_priority_45", "zone_priority_46", "zone_priority_47", "zone_priority_48", "zone_priority_49", "zone_priority_50", "zone_priority_51", "zone_priority_52", "zone_priority_53", "zone_priority_54", "zone_priority_55", "zone_priority_56", "zone_priority_57", "zone_priority_58", "zone_priority_59", "zone_priority_60", "zone_priority_61", "zone_priority_62", "zone_priority_63", "zone_priority_64", "zone_priority_65", "zone_priority_66", "zone_priority_67", "zone_priority_68", "zone_priority_69", "zone_priority_70", "zone_priority_71", "zone_priority_72", "zone_priority_73", "zone_priority_74", "zone_priority_75", "zone_priority_76", "zone_priority_77", "zone_priority_78", "zone_priority_79", "zone_priority_80", "zone_priority_81", "zone_priority_82", "zone_priority_83", "zone_priority_84", "zone_priority_85", "zone_priority_86", "zone_priority_87", "zone_priority_88", "zone_priority_89", "zone_priority_90", "zone_priority_91", "zone_priority_92", "zone_priority_93", "zone_priority_94", "zone_priority_95", "zone_priority_96", "zone_priority_97", "zone_priority_98", "zone_priority_99"];
const FIXED: usize = 1;
const COUNT: usize = FIXED + ROWS;

const fn controls() -> [Control; COUNT] {
    let mut controls = [Control::new(ArgDef::new("zone_count", ArgKind::Integer, ""), "", "Zones"); COUNT];
    let mut at = 0;
    while at < ROWS {
        controls[FIXED + at] = Control::new(ArgDef::new(NAMES[at], ArgKind::Integer, "A whole number from 0. The zone with the higher number is filled first."), "", "Zones").zone(at);
        at += 1;
    }
    controls
}

static CONTROLS: [Control; COUNT] = controls();

static BUTTONS: [Button; 2] = [Button { label: "Auto-assign priorities", press: auto_assign }, Button { label: "Refill all zones", press: refill }];

pub static ZONE_MANAGER: Dialog = Dialog {
    report: "",
    idle: "",
    title: "Zone Manager",
    command: "zone.set_priorities",
    controls: &CONTROLS,
    args,
    renamed: &[],
    shown,
    changed: unchanged,
    key: title_key,
    check: no_check,
    apply: "OK",
    buttons: &BUTTONS,
    default: None,
    modeless: false,
    selection: false,
    load,
    closed: no_close,
};

pub fn manager_zones(board: &Board) -> Vec<&Zone> {
    let mut zones: Vec<&Zone> = board.zones.iter().filter(|zone| !zone.is_rule_area && zone.teardrop_type == TeardropType::None && zone.layers.and(Lset::all_cu()).any()).collect();
    zones.sort_by(|left, right| right.priority.cmp(&left.priority).then_with(|| right.uuid.to_string().cmp(&left.uuid.to_string())));
    zones.truncate(ROWS);
    zones
}

fn board(s: &State) -> Option<&Board> {
    s.engine.as_ref()?.design().board.as_ref().map(|(_, board)| board)
}

pub fn pick(s: &State, row: usize) -> Option<Pick> {
    let board = board(s)?;
    let zone = *manager_zones(board).get(row)?;
    let layers: Vec<_> = s.doc.layers.iter().filter(|layer| zone.layers.contains(PcbLayerId(i32::from(layer.id.0)))).collect();
    let name = if zone.name.is_empty() { "(unnamed)" } else { zone.name.as_str() };
    let net = board.net_name(zone.net);
    let net = if net.is_empty() { "no net" } else { net };
    let label = format!("{name}  \u{b7}  {net}  \u{b7}  {}", layers.iter().map(|layer| layer.name.as_str()).collect::<Vec<_>>().join(", "));
    Some(Pick { value: zone.uuid.to_string(), label, color: layers.first().map(|layer| s.layer_color(layer.id)) })
}

fn shown(values: &Values, name: &str) -> bool {
    match NAMES.iter().position(|row| *row == name) {
        Some(at) => at < values.get("zone_count").and_then(Value::as_u64).unwrap_or(0) as usize,
        None => name != "zone_count",
    }
}

fn load(s: &State, form: &mut Form) {
    let Some(board) = board(s) else { return };
    let zones = manager_zones(board);
    form.fill("zone_count", &zones.len().to_string());
    for (at, zone) in zones.iter().enumerate() {
        form.fill(NAMES[at], &zone.priority.to_string());
    }
}

fn args(values: &Values, form: &Form) -> Values {
    let mut priorities = serde_json::Map::new();
    for name in NAMES.iter().filter(|name| shown(values, name)) {
        let id = form.fields.iter().find(|field| field.def.name == *name).and_then(|field| field.source.as_ref()).map(|source| source.value.clone());
        if let (Some(id), Some(priority)) = (id, values.get(*name).filter(|value| value.is_u64())) {
            priorities.insert(id, priority.clone());
        }
    }
    let mut args = Values::new();
    args.insert("priorities".into(), Value::Object(priorities));
    args
}

fn auto_assign(s: &mut State) {
    s.engine_call(Call { command: "zone.auto_assign_priorities".into(), args: json!({}) });
    crate::dialogs::open(s, &ZONE_MANAGER);
}

fn refill(s: &mut State) {
    s.engine_call(Call { command: "zone.fill".into(), args: json!({}) });
}
