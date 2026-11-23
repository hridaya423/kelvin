// Port of KiCad 10.0.8 pcbnew/widgets/search_handlers.cpp (FOOTPRINT_SEARCH_HANDLER, ZONE_SEARCH_HANDLER, NETS_SEARCH_HANDLER, TEXT_SEARCH_HANDLER: Search and getResultCell) as the query board.search.

use serde_json::{Value as Json, json};

use crate::font::strings::unescape_string;
use crate::libeval::units::{EdaDataType, EdaUnits, PCB_IU_SCALE};
use crate::library::pattern::CombinedMatcher;
use crate::pcb::board::Board;
use crate::pcb::item::Drawing;
use crate::pcb::net_settings::NetSettings;
use crate::pcb::text::{Field, FieldId};
use crate::pcb::zone::Zone;
use crate::properties::units::message_text_from_value;
use crate::geom::V2;

use super::args::{ArgDef, ArgKind, Args};
use super::queries::QueryDef;
use super::{CommandError, Engine};

pub(super) const SEARCH: QueryDef = QueryDef {
    name: "board.search",
    title: "Search pane",
    description: "Returns one tab of the search pane of the board editor: the column names and one row for each hit. The \
                  tab is footprints, zones, nets or text. The query matches as the pane does (a substring, a wildcard \
                  pattern with * and ?, a regular expression between slashes, or a relation such as w>1mm), ignoring \
                  case; an empty query lists every item. A footprint matches by the text of any of its fields; hidden \
                  fields only with search_hidden_fields; with search_metadata also by its library link, description and \
                  keywords. A row has the id of the item (net: the net code) and its cells, written in the units \
                  (mm, mil or in).",
    args: &[
        ArgDef::new("tab", ArgKind::Text, "The tab of the pane.").values(&["footprints", "zones", "nets", "text"]).default("\"footprints\""),
        ArgDef::new("query", ArgKind::Text, "The text to search."),
        ArgDef::new("units", ArgKind::Text, "The units of the coordinates and areas.").values(&["mm", "mil", "in"]).default("\"mm\""),
        ArgDef::new("search_hidden_fields", ArgKind::Bool, "Also search the hidden fields of the footprints."),
        ArgDef::new("search_metadata", ArgKind::Bool, "Also search the library link, the description and the keywords of the footprints."),
    ],
    run: search,
};

struct Pane<'a> {
    matcher: Option<CombinedMatcher>,
    units: EdaUnits,
    board: &'a Board,
}

impl Pane<'_> {
    fn matches(&self, text: &str) -> bool {
        match &self.matcher {
            None => true,
            Some(matcher) => matcher.find(&text.to_uppercase()).is_some(),
        }
    }

    fn coordinate(&self, value: i32) -> String {
        message_text_from_value(&PCB_IU_SCALE, self.units, f64::from(value), true, EdaDataType::Distance)
    }

    fn at(&self, at: V2) -> [String; 2] {
        [self.coordinate(at.x), self.coordinate(at.y)]
    }

    fn field_matches(&self, field: &Field, all_fields: bool) -> bool {
        (field.text.base.visible || all_fields) && self.matches(&unescape_string(&field.text.base.text))
    }
}

fn row(id: String, cells: Vec<String>) -> Json {
    json!({ "id": id, "cells": cells })
}

fn footprints(pane: &Pane, all_fields: bool, metadata: bool) -> (Vec<&'static str>, Vec<Json>) {
    let rows = pane
        .board
        .footprints
        .iter()
        .filter(|footprint| {
            pane.matcher.is_none()
                || (metadata && [footprint.fpid.format(), footprint.lib_description.clone(), footprint.keywords.clone()].iter().any(|text| pane.matches(text)))
                || footprint.fields.iter().any(|field| pane.field_matches(field, all_fields))
        })
        .map(|footprint| {
            let [x, y] = pane.at(footprint.pos);
            let value = footprint.fields.iter().find(|field| field.id == FieldId::Value).map_or(String::new(), |field| unescape_string(&field.text.base.text));
            row(
                footprint.uuid.to_string(),
                vec![footprint.reference().to_string(), value, pane.board.layer_name(footprint.layer), x, y, footprint.fpid.format(), footprint.lib_description.clone()],
            )
        })
        .collect();
    (vec!["Reference", "Value", "Layer", "X", "Y", "Library Link", "Library Description"], rows)
}

fn zone_layers(pane: &Pane, zone: &Zone) -> String {
    zone.layers.ui_order().into_iter().filter(|layer| pane.board.is_layer_enabled(*layer)).map(|layer| pane.board.layer_name(layer)).collect::<Vec<_>>().join(",")
}

fn zone_area(zone: &Zone) -> f64 {
    if zone.is_rule_area {
        let mut poly = crate::geom::shape_poly_set::ShapePolySet::new();
        for outline in &zone.outline {
            poly.add_outline(&crate::pcb::shape_geom::geom_chain(outline));
        }
        return poly.area();
    }
    zone.layers.seq().into_iter().map(|layer| zone.fill_poly_set(layer).area()).sum()
}

fn zones(pane: &Pane) -> (Vec<&'static str>, Vec<Json>) {
    let rows = pane
        .board
        .zones
        .iter()
        .filter(|zone| pane.matches(&zone.name))
        .map(|zone| {
            let at = zone.outline.first().and_then(|chain| chain.points.first().copied()).unwrap_or_default();
            let [x, y] = pane.at(at);
            let area = message_text_from_value(&PCB_IU_SCALE, pane.units, zone_area(zone), true, EdaDataType::Area);
            let net = unescape_string(pane.board.net_name(zone.net));
            row(zone.uuid.to_string(), vec![zone.name.clone(), net, zone_layers(pane, zone), zone.priority.to_string(), x, y, area])
        })
        .collect();
    (vec!["Name", "Net", "Layer", "Priority", "X", "Y", "Area"], rows)
}

fn nets(pane: &Pane, engine: &Engine) -> (Vec<&'static str>, Vec<Json>) {
    let project = engine.project.as_ref().map(|project| &project.file);
    let settings = NetSettings::load(project, &pane.board.legacy);
    let rows = (0..pane.board.net_count() as i32)
        .filter(|code| pane.matcher.is_none() || pane.matches(pane.board.net_name(*code)))
        .map(|code| {
            let name = pane.board.net_name(code);
            let cells = if code == 0 { vec!["No Net".to_string(), String::new()] } else { vec![unescape_string(name), settings.effective_net_class(name).name().to_string()] };
            row(code.to_string(), cells)
        })
        .collect();
    (vec!["Name", "Class"], rows)
}

fn texts(pane: &Pane) -> (Vec<&'static str>, Vec<Json>) {
    let rows = pane
        .board
        .drawings
        .iter()
        .filter_map(|drawing| {
            let (kind, text, layer, at, id) = match drawing {
                Drawing::Text(text) => ("Text", &text.base.text, text.layer, text.base.pos, text.uuid),
                Drawing::TextBox(text_box) => ("Textbox", &text_box.text.text, text_box.layer, super::pcb_item::shape_position(&text_box.shape)?, text_box.uuid),
                Drawing::Dimension(dimension) => ("Dimension", &dimension.text.base.text, dimension.text.layer, dimension.start, dimension.text.uuid),
                _ => return None,
            };
            let shown = unescape_string(text);
            pane.matches(&shown).then(|| {
                let [x, y] = pane.at(at);
                row(id.to_string(), vec![kind.to_string(), shown, pane.board.layer_name(layer), x, y])
            })
        })
        .collect();
    (vec!["Type", "Text", "Layer", "X", "Y"], rows)
}

fn search(engine: &Engine, args: &Args) -> Result<Json, CommandError> {
    let design = engine.design();
    if design.board.is_none() {
        return Err(CommandError::Refused("the design has no board".to_string()));
    }
    let query = args.opt_text("query").unwrap_or_default();
    let units = match args.opt_text("units").unwrap_or("mm") {
        "mil" => EdaUnits::Mils,
        "in" => EdaUnits::Inch,
        _ => EdaUnits::Mm,
    };
    let pane = Pane { matcher: (!query.is_empty()).then(|| CombinedMatcher::new(&query.to_uppercase())), units, board: design.pcb() };
    let (hidden, metadata) = (args.opt_bool("search_hidden_fields").unwrap_or(false), args.opt_bool("search_metadata").unwrap_or(false));
    let (columns, rows) = match args.opt_text("tab").unwrap_or("footprints") {
        "zones" => zones(&pane),
        "nets" => nets(&pane, engine),
        "text" => texts(&pane),
        _ => footprints(&pane, hidden, metadata),
    };
    Ok(json!({ "columns": columns, "rows": rows }))
}
