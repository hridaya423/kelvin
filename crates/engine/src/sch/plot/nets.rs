// Port of KiCad 10.0.8 eeschema/sch_item.cpp (SCH_ITEM::Connection, SCH_ITEM::GetEffectiveNetClass),
// common/project/net_settings.cpp (makeEffectiveNetclass, addMissingDefaults) and common/netclass.cpp
// (GetHumanReadableName, GetSchematicColor): what the schematic plot reads from the connection graph.

use std::collections::HashMap;

use crate::project::project_file::{NetClass, NetSettings};
use crate::sch::connectivity::graph::ConnectionGraph;
use crate::sch::connectivity::items::{ItemType, build_items};
use crate::sch::connectivity::netclass::{DEFAULT, NetClasses, label_assignments};
use crate::sch::connectivity::rule_area::screen_rule_areas;
use crate::sch::eeschema_helpers::LoadedSchematic;
use crate::sch::netlist::{DEFAULT_BUS_WIDTH, DEFAULT_WIRE_WIDTH, bus_aliases, load_item_orders, new_design};
use crate::sch::screen::SchItem;
use crate::settings::color4d::Color4d;

use super::{Connectivity, NetClassStyle, NetInfo, line_style_of};

/// `NETCLASS::GetHumanReadableName` of the net class made of `constituents`.
fn human_readable_name(constituents: &[String]) -> String {
    match constituents {
        [one] => one.clone(),
        [a, b] => format!("{a} and {b}"),
        [a, b, c] => format!("{a}, {b} and {c}"),
        [a, b, rest @ ..] => format!("{a}, {b} and {} more", rest.len()),
        [] => String::new(),
    }
}

/// The style of `NET_SETTINGS::GetEffectiveNetClass`: one class as it is, or a composite that takes each parameter from
/// the highest-priority constituent that has it and the missing widths from `Default`. `default` is the `Default`
/// class, which has every parameter and no schematic colour.
fn effective_style(constituents: &[String], classes: &[NetClass], default: &NetClassStyle) -> NetClassStyle {
    let mils = |value: f64| crate::geom::util::ki_round(value * super::MILS as f64);
    let mut style = NetClassStyle { wire_width: default.wire_width, bus_width: default.bus_width, color: Color4d::UNSPECIFIED, line_style: line_style_of(0) };
    for name in constituents.iter().rev() {
        if name == DEFAULT {
            style.wire_width = default.wire_width;
            style.bus_width = default.bus_width;
            style.line_style = default.line_style;
            continue;
        }
        let Some(class) = classes.iter().find(|class| class.name == *name) else { continue };
        if let Some(width) = class.wire_width {
            style.wire_width = mils(width);
        }
        if let Some(width) = class.bus_width {
            style.bus_width = mils(width);
        }
        if let Some(line_style) = class.line_style {
            style.line_style = line_style_of(line_style);
        }
        let color = class.schematic_color.as_deref().map(Color4d::from_string).unwrap_or(Color4d::UNSPECIFIED);
        if color != Color4d::UNSPECIFIED {
            style.color = color;
        }
    }
    style
}

/// The project's `Default` net class. `GetSchematicColor` of the default class is unspecified.
pub fn default_net_class_style(settings: &NetSettings) -> NetClassStyle {
    let style = settings.classes.iter().find(|class| class.name == DEFAULT).map_or_else(NetClassStyle::default, NetClassStyle::from_net_class);
    NetClassStyle { color: Color4d::UNSPECIFIED, ..style }
}

/// The connection of each connectable item on each sheet, by sheet index of `SCHEMATIC::Hierarchy()` (the order of
/// `loaded.hierarchy`) and item UUID, from the connection graph that `LoadSchematic` leaves.
pub fn plot_connectivity(loaded: &LoadedSchematic) -> Connectivity {
    let design = new_design(loaded);
    let table = build_items(&design, DEFAULT_WIRE_WIDTH, DEFAULT_BUS_WIDTH);
    let graph = ConnectionGraph::recalculate(&design, table, bus_aliases(loaded), load_item_orders(loaded));
    let rule_areas: Vec<_> = loaded.schematic.screens.iter().map(|screen| screen_rule_areas(&screen.screen.items)).collect();
    let net_settings = loaded.project.as_ref().map(|project| project.net_settings()).unwrap_or_default();
    let default_net_class = default_net_class_style(&net_settings);
    let net_classes = NetClasses::new(&net_settings, label_assignments(&graph, &rule_areas));
    let mut styles: HashMap<String, (String, String, NetClassStyle)> = HashMap::new();
    let mut items = HashMap::new();
    for (plot_sheet, &sheet) in loaded.hierarchy.iter().enumerate() {
        let screen_index = design.sheets[sheet].screen;
        let screen = &loaded.schematic.screens[screen_index].screen;
        for (id, item) in graph.table.items.iter().enumerate() {
            if item.screen != screen_index {
                continue;
            }
            let uuid = match (&screen.items[item.index], item.ty) {
                (SchItem::Sheet(sheet_item), ItemType::SheetPin) => sheet_item.pins[item.sub].uuid,
                (SchItem::Symbol(symbol), ItemType::Pin) => symbol.pins[item.sub].uuid,
                (other, _) => other.uuid(),
            };
            let connection = graph.connection(id, sheet);
            let net = connection.map(|conn| graph.conns.name(conn, false).to_string());
            let (net_class, net_class_name, style) = styles
                .entry(net.clone().unwrap_or_default())
                .or_insert_with(|| {
                    let constituents = match &net {
                        Some(net) => net_classes.effective_constituents(net),
                        None => vec![DEFAULT.to_string()],
                    };
                    let style = effective_style(&constituents, &net_settings.classes, &default_net_class);
                    (human_readable_name(&constituents), constituents.join(","), style)
                })
                .clone();
            let local_name = connection.map(|conn| graph.conns.get(conn).local_name.clone()).unwrap_or_default();
            let bus = connection.is_some_and(|conn| graph.conns.is_bus(conn));
            let members = connection
                .map(|conn| graph.conns.members(conn).into_iter().map(|member| graph.conns.name(member, false).to_string()).collect())
                .unwrap_or_default();
            let info = NetInfo { net, local_name, bus, members, net_class, net_class_name, style, bus_junction: item.bus_junction };
            items.insert((plot_sheet, uuid), info);
        }
    }
    Connectivity { default_net_class, items }
}
