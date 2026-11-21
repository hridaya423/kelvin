// Port of KiCad 10.0.8 common/dialogs/panel_setup_netclasses.cpp (loadNetclasses, TransferDataFromWindow, Validate)
// with the reader and writer of common/project/net_settings.cpp.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::libeval::units::{EdaDataType, EdaUnits, PCB_IU_SCALE};
use crate::pcb::netclass;
use crate::pcb::units::mm_to_iu;
use crate::project::project_file::{NetClass, NetClassPattern, ProjectFile};
use crate::properties::units::string_from_value;
use crate::sch::connectivity::graph::wx_cmp;
use crate::sch::connectivity::netclass::for_each_bus_member;
use crate::settings::color4d::Color4d;

use super::super::args::Args;
use super::super::commit::Commit;
use super::super::CommandError;

pub const LINE_STYLES: [&str; 5] = ["Solid", "Dashed", "Dotted", "Dash-Dot", "Dash-Dot-Dot"];

const MAXIMUM_CLEARANCE: i64 = 500_000_000;
const NM_PER_SCH_IU: i64 = 100;
const SCH_IU_PER_MIL: f64 = 254.0;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NetClassRow {
    pub name: String,
    pub clearance: Option<i64>,
    pub track_width: Option<i64>,
    pub via_diameter: Option<i64>,
    pub via_drill: Option<i64>,
    pub microvia_diameter: Option<i64>,
    pub microvia_drill: Option<i64>,
    pub diff_pair_width: Option<i64>,
    pub diff_pair_gap: Option<i64>,
    pub tuning_profile: String,
    pub pcb_color: String,
    pub wire_width: Option<i64>,
    pub bus_width: Option<i64>,
    pub schematic_color: String,
    pub line_style: Option<i64>,
}

impl NetClassRow {
    pub fn is_default(&self) -> bool {
        self.name == netclass::DEFAULT
    }
}

fn unspecified() -> String {
    Color4d::new(0.0, 0.0, 0.0, 0.0).to_css_string()
}

fn css(text: &str) -> String {
    let mut color = Color4d::new(0.0, 0.0, 0.0, 0.0);
    if color.set_from_wx_string(text) { color.to_css_string() } else { unspecified() }
}

fn from_mm(mm: Option<f64>) -> Option<i64> {
    mm.map(|mm| i64::from(mm_to_iu(mm)))
}

fn from_mils(mils: Option<f64>) -> Option<i64> {
    mils.map(|mils| ((mils as i64) as f64 * SCH_IU_PER_MIL).round() as i64 * NM_PER_SCH_IU)
}

fn to_mm(iu: Option<i64>) -> Option<f64> {
    iu.map(|iu| iu as f64 / 1e6)
}

fn to_mils(nm: Option<i64>) -> Option<f64> {
    nm.map(|nm| ((nm as f64 / NM_PER_SCH_IU as f64).round() / SCH_IU_PER_MIL).round())
}

fn row_of(class: &NetClass) -> NetClassRow {
    NetClassRow {
        name: class.name.clone(),
        clearance: from_mm(class.clearance),
        track_width: from_mm(class.track_width),
        via_diameter: from_mm(class.via_diameter),
        via_drill: from_mm(class.via_drill),
        microvia_diameter: from_mm(class.microvia_diameter),
        microvia_drill: from_mm(class.microvia_drill),
        diff_pair_width: from_mm(class.diff_pair_width),
        diff_pair_gap: from_mm(class.diff_pair_gap),
        tuning_profile: class.tuning_profile.clone().unwrap_or_default(),
        pcb_color: class.pcb_color.as_deref().map_or_else(unspecified, css),
        wire_width: from_mils(class.wire_width),
        bus_width: from_mils(class.bus_width),
        schematic_color: class.schematic_color.as_deref().map_or_else(unspecified, css),
        line_style: class.line_style,
    }
}

fn built_in_default() -> NetClass {
    let mut defaults = netclass::NetClass::new(netclass::DEFAULT, true);
    defaults.priority = i32::MAX;
    project_net_class(&defaults)
}

pub(in crate::core) fn project_net_class(class: &netclass::NetClass) -> NetClass {
    let mm = |param: &netclass::Param| to_mm(param.value.map(i64::from));
    let mils = |param: &netclass::Param| param.value.map(|iu| (f64::from(iu) / SCH_IU_PER_MIL).round());
    NetClass {
        name: class.name(),
        priority: Some(i64::from(class.priority)),
        schematic_color: Some(class.schematic_color.to_css_string()),
        pcb_color: Some(class.pcb_color.to_css_string()),
        tuning_profile: Some(class.tuning_profile.clone()),
        wire_width: mils(&class.wire_width),
        bus_width: mils(&class.bus_width),
        line_style: class.line_style.value.map(i64::from),
        clearance: mm(&class.clearance),
        track_width: mm(&class.track_width),
        via_diameter: mm(&class.via_diameter),
        via_drill: mm(&class.via_drill),
        microvia_diameter: mm(&class.uvia_diameter),
        microvia_drill: mm(&class.uvia_drill),
        diff_pair_width: mm(&class.diff_pair_width),
        diff_pair_gap: mm(&class.diff_pair_gap),
        diff_pair_via_gap: mm(&class.diff_pair_via_gap),
    }
}

pub fn read(file: &ProjectFile) -> Value {
    let settings = file.net_settings();
    let mut others: Vec<&NetClass> = settings.classes.iter().filter(|class| !class.is_default()).collect();
    others.sort_by(|a, b| a.name.cmp(&b.name));
    others.sort_by_key(|class| class.priority.unwrap_or(-1));
    let default = settings.classes.iter().find(|class| class.is_default()).cloned().unwrap_or_else(built_in_default);
    let rows: Vec<NetClassRow> = others.into_iter().map(row_of).chain(std::iter::once(row_of(&default))).collect();
    json!({ "classes": rows, "patterns": settings.netclass_patterns })
}

pub fn check_net_classes(rows: &[NetClassRow], units: EdaUnits) -> Result<(), (usize, &'static str, String)> {
    for (row, class) in rows.iter().enumerate() {
        let name = class.name.trim();
        if name.is_empty() {
            return Err((row, "name", "Netclass must have a name.".to_string()));
        }
        let taken = rows.iter().enumerate().find(|(other, c)| *other != row && c.name.to_lowercase() == name.to_lowercase());
        if let Some((other, _)) = taken {
            return Err((other, "name", "Netclass name already in use.".to_string()));
        }
        if class.clearance.is_some_and(|clearance| clearance > MAXIMUM_CLEARANCE) {
            let most = string_from_value(&PCB_IU_SCALE, units, MAXIMUM_CLEARANCE as f64, true, EdaDataType::Distance);
            return Err((row, "clearance", format!("Clearance was too large.  It has been clipped to {most}.")));
        }
    }
    Ok(())
}

fn apply_row(class: &mut NetClass, row: &NetClassRow, priority: i64) {
    let default = class.is_default();
    class.priority = Some(priority);
    class.name = row.name.clone();
    class.tuning_profile = Some(row.tuning_profile.clone());
    class.wire_width = to_mils(row.wire_width);
    class.bus_width = to_mils(row.bus_width);
    class.line_style = row.line_style;
    class.clearance = to_mm(row.clearance);
    class.track_width = to_mm(row.track_width);
    class.via_diameter = to_mm(row.via_diameter);
    class.via_drill = to_mm(row.via_drill);
    class.microvia_diameter = to_mm(row.microvia_diameter);
    class.microvia_drill = to_mm(row.microvia_drill);
    class.diff_pair_width = to_mm(row.diff_pair_width);
    class.diff_pair_gap = to_mm(row.diff_pair_gap);
    class.schematic_color = Some(class.schematic_color.as_deref().map_or_else(unspecified, css));
    class.pcb_color = Some(class.pcb_color.as_deref().map_or_else(unspecified, css));
    if !default {
        class.pcb_color = Some(css(&row.pcb_color));
        class.schematic_color = Some(css(&row.schematic_color));
    }
}

pub(super) fn net_classes_set(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let given: Vec<NetClassRow> =
        serde_json::from_value(args.json("classes").clone()).map_err(|error| CommandError::argument("classes", error.to_string()))?;
    let patterns: Vec<NetClassPattern> =
        serde_json::from_value(args.json("patterns").clone()).map_err(|error| CommandError::argument("patterns", error.to_string()))?;
    if given.iter().filter(|row| row.is_default()).count() != 1 {
        return Err(CommandError::argument("classes", format!("the list holds the class {} once", netclass::DEFAULT)));
    }
    if let Some(style) = given.iter().filter_map(|row| row.line_style).find(|style| !(0..LINE_STYLES.len() as i64).contains(style)) {
        return Err(CommandError::argument("classes", format!("line style {style} is not between 0 and {}", LINE_STYLES.len() - 1)));
    }
    let mut rows: Vec<NetClassRow> = given.iter().filter(|row| !row.is_default()).cloned().collect();
    rows.extend(given.iter().find(|row| row.is_default()).cloned());
    check_net_classes(&rows, EdaUnits::Mm)
        .map_err(|(row, column, message)| CommandError::argument(&format!("classes[{row}].{column}"), message))?;
    commit.edit_project(|file| {
        let mut default = file.net_settings().classes.into_iter().find(NetClass::is_default).unwrap_or_else(built_in_default);
        let (default_row, others) = rows.split_last().expect("the default class is in the rows");
        apply_row(&mut default, default_row, i64::from(i32::MAX));
        let mut classes: Vec<NetClass> = others
            .iter()
            .enumerate()
            .map(|(priority, row)| {
                let mut class = NetClass::default();
                apply_row(&mut class, row, priority as i64);
                class
            })
            .collect();
        classes.sort_by(|a, b| a.name.cmp(&b.name));
        let mut assigned: Vec<NetClassPattern> = Vec::new();
        for given in &patterns {
            for_each_bus_member(&given.pattern, &mut |member: &str| {
                if !assigned.iter().any(|p| p.pattern == member && p.netclass == given.netclass) {
                    assigned.push(NetClassPattern { pattern: member.to_string(), netclass: given.netclass.clone() });
                }
            });
        }
        let classes: Vec<Value> =
            std::iter::once(default).chain(classes).map(|class| serde_json::to_value(class).expect("a net class is JSON")).collect();
        file.set("net_settings.classes", Value::Array(classes));
        file.set("net_settings.netclass_patterns", serde_json::to_value(assigned).expect("patterns are JSON"));
        Ok(())
    })
}

fn merge_entry(class: &mut NetClass, entry: &Value) {
    let nm = |key: &str| entry.get(key).and_then(Value::as_i64);
    class.priority = Some(entry.get("priority").and_then(Value::as_i64).unwrap_or(0));
    let mm = [
        ("clearance", &mut class.clearance),
        ("track_width", &mut class.track_width),
        ("diff_pair_width", &mut class.diff_pair_width),
        ("diff_pair_gap", &mut class.diff_pair_gap),
        ("diff_pair_via_gap", &mut class.diff_pair_via_gap),
        ("via_diameter", &mut class.via_diameter),
        ("via_drill", &mut class.via_drill),
    ];
    for (key, field) in mm {
        if let Some(value) = nm(key) {
            *field = to_mm(Some(value));
        }
    }
    let mils = [("wire_width", &mut class.wire_width), ("bus_width", &mut class.bus_width)];
    for (key, field) in mils {
        if let Some(value) = nm(key) {
            *field = Some((value as f64 / SCH_IU_PER_MIL).round());
        }
    }
    if let Some(text) = entry.get("pcb_color").and_then(Value::as_str) {
        class.pcb_color = Some(css(text));
    }
    if let Some(text) = entry.get("schematic_color").and_then(Value::as_str) {
        class.schematic_color = Some(css(text));
    }
    if let Some(text) = entry.get("tuning_profile").and_then(Value::as_str) {
        class.tuning_profile = Some(text.to_string());
    }
}

pub(super) fn net_classes_merge(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let given: Vec<Value> = serde_json::from_value(args.json("classes").clone()).map_err(|error| CommandError::argument("classes", error.to_string()))?;
    let replace = args.opt_bool("replace").unwrap_or(false);
    commit.edit_project(|file| {
        let mut classes = file.net_settings().classes;
        let mut default = classes.iter().position(NetClass::is_default).map(|at| classes.remove(at)).unwrap_or_else(built_in_default);
        if replace {
            classes.clear();
        }
        for entry in &given {
            let name = entry.get("name").and_then(Value::as_str).unwrap_or_default();
            if name == netclass::DEFAULT {
                merge_entry(&mut default, entry);
                continue;
            }
            let at = match classes.iter().position(|class| class.name == name) {
                Some(at) => at,
                None => {
                    classes.push(NetClass {
                        name: name.to_string(),
                        tuning_profile: Some(String::new()),
                        pcb_color: Some(unspecified()),
                        schematic_color: Some(unspecified()),
                        ..NetClass::default()
                    });
                    classes.len() - 1
                }
            };
            merge_entry(&mut classes[at], entry);
        }
        classes.sort_by(|a, b| wx_cmp(&a.name, &b.name));
        let classes: Vec<Value> = std::iter::once(default).chain(classes).map(|class| serde_json::to_value(class).expect("a net class is JSON")).collect();
        file.set("net_settings.classes", Value::Array(classes));
        Ok(())
    })
}

pub(super) fn netclass_assign(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let class = args.text("netclass").to_string();
    commit.edit_project(|file| {
        let mut settings = file.net_settings();
        if class != "Default" && !settings.classes.iter().any(|known| known.name == class) {
            return Err(CommandError::argument("netclass", format!("the project has no net class {class:?}")));
        }
        for pattern in args.texts("patterns") {
            for_each_bus_member(pattern, &mut |member| {
                if !settings.netclass_patterns.iter().any(|known| known.pattern == member && known.netclass == class) {
                    settings.netclass_patterns.push(NetClassPattern { pattern: member.to_string(), netclass: class.clone() });
                }
            });
        }
        file.set_net_settings(&settings);
        Ok(())
    })
}
