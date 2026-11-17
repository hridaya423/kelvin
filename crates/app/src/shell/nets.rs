use std::collections::{BTreeMap, HashMap, HashSet};

use kelvin_engine::kiid::Kiid;
use kelvin_engine::project::project_file::{NetClass, NetSettings};
use kelvin_engine::sch::common::LineStyle;
use kelvin_engine::sch::connectivity::design::Design;
use kelvin_engine::sch::connectivity::graph::ConnectionGraph;
use kelvin_engine::sch::connectivity::items::{ItemType, build_items};
use kelvin_engine::sch::connectivity::netclass::{NetClasses, label_assignments};
use kelvin_engine::sch::connectivity::rule_area::screen_rule_areas;
use kelvin_engine::sch::hierarchy::Schematic;
use kelvin_engine::sch::screen::SchItem;
use kelvin_engine::settings::color4d::Color4d;
use kelvin_render::sch::NetStyle;

const SCH_IU_PER_MIL: f64 = 254.0;

/// What the connection graph tells the painter about the items of one sheet of the hierarchy.
#[derive(Clone, Default)]
pub struct SheetNets {
    pub styles: HashMap<Kiid, NetStyle>,
    pub on_bus: HashSet<Kiid>,
}

pub struct NetInputs<'a> {
    pub settings: &'a NetSettings,
    pub aliases: HashMap<String, Vec<String>>,
    pub text_vars: BTreeMap<String, String>,
    pub top_names: Vec<String>,
    pub default: &'a NetStyle,
}

/// `SCH_ITEM::GetEffectiveNetClass` and `SCH_CONNECTION::IsBus` for every connected item, per entry of
/// `schematic.hierarchy`.
pub fn sheet_nets(schematic: &Schematic, inputs: NetInputs) -> Vec<SheetNets> {
    let design = Design::new(schematic, inputs.top_names, inputs.text_vars);
    let table = build_items(&design, inputs.default.wire_width, inputs.default.bus_width);
    let graph = ConnectionGraph::recalculate(&design, table, inputs.aliases);
    let rule_areas: Vec<_> = schematic.screens.iter().map(|s| screen_rule_areas(&s.screen.items)).collect();
    let classes = NetClasses::new(inputs.settings, label_assignments(&graph, &rule_areas));
    let mut styles: HashMap<String, NetStyle> = HashMap::new();
    let mut out = vec![SheetNets::default(); design.sheets.len()];
    for (sheet, nets) in out.iter_mut().enumerate() {
        let screen_index = design.sheets[sheet].screen;
        let screen = &schematic.screens[screen_index].screen;
        for (id, item) in graph.table.items.iter().enumerate().filter(|(_, item)| item.screen == screen_index) {
            let uuid = match (item.ty, &screen.items[item.index]) {
                (ItemType::Pin | ItemType::Notes, _) => continue,
                (ItemType::SheetPin, SchItem::Sheet(s)) => s.pins[item.sub].uuid,
                (_, other) => other.uuid(),
            };
            if item.ty == ItemType::Junction && item.bus_junction {
                nets.on_bus.insert(uuid);
            }
            let Some(conn) = graph.connection(id, sheet) else { continue };
            if matches!(item.ty, ItemType::Label(_) | ItemType::SheetPin) && graph.conns.is_bus(conn) {
                nets.on_bus.insert(uuid);
            }
            let class = classes.effective_name(graph.conns.name(conn, false));
            let style = styles.entry(class).or_insert_with_key(|names| effective_style(names, inputs.settings, inputs.default));
            nets.styles.insert(uuid, style.clone());
        }
    }
    out
}

fn line_style(style: i64) -> LineStyle {
    match style {
        0 => LineStyle::Solid,
        1 => LineStyle::Dash,
        2 => LineStyle::Dot,
        3 => LineStyle::DashDot,
        4 => LineStyle::DashDotDot,
        _ => LineStyle::Default,
    }
}

/// `NET_SETTINGS::makeEffectiveNetclass` for the schematic values: each value comes from the first class of the
/// priority-ordered names that has it.
fn effective_style(names: &str, settings: &NetSettings, default: &NetStyle) -> NetStyle {
    let classes: Vec<&NetClass> = names.split(',').filter_map(|name| settings.classes.iter().find(|c| c.name == name)).collect();
    let mils = |mils: f64| (mils * SCH_IU_PER_MIL).round() as i32;
    NetStyle {
        color: classes
            .iter()
            .filter_map(|c| c.schematic_color.as_deref().map(Color4d::from_string))
            .find(|color| *color != Color4d::UNSPECIFIED)
            .unwrap_or(Color4d::UNSPECIFIED),
        wire_width: classes.iter().find_map(|c| c.wire_width).map_or(default.wire_width, mils),
        bus_width: classes.iter().find_map(|c| c.bus_width).map_or(default.bus_width, mils),
        line_style: classes.iter().find_map(|c| c.line_style).map_or(default.line_style, line_style),
    }
}
