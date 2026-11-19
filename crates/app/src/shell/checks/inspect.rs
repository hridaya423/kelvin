// Port of KiCad 10.0.8 pcbnew/tools/board_inspection_tool.cpp for the checks panel: the book reporter dialogs of
// InspectDRCError, InspectClearance and InspectConstraints, as a report under the marker detail.

use kelvin_engine::pcb::drc::code::DrcCode;
use kelvin_engine::pcb::drc::inspection::{InspectKind, Inspector};
use serde_json::{Value, json};

use super::super::model::Units;
use super::super::{State, View};
use super::Checker;

/// One line of KiCad's HTML report box, without the markup.
#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    /// `<h7>`: the title of a part of the report.
    Heading(String),
    /// `<li>`: an item that the part reports on.
    Item(String),
    Text(String),
    /// `<a href='$TARGET'>`: a link to a place of the program.
    Link { before: String, label: String, target: String },
    Gap,
}

#[derive(Clone, Debug, PartialEq)]
pub struct InspectPage {
    pub title: String,
    pub blocks: Vec<Block>,
    /// The pages that the user picks a layer for, as the layer choice of the clearance report.
    pub layers: Vec<(String, Vec<Block>)>,
}

impl InspectPage {
    /// The blocks that the page shows with the layer chosen.
    pub fn shown(&self, layer: usize) -> &[Block] {
        self.layers.get(layer).map_or(&self.blocks, |(_, blocks)| blocks)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Inspection {
    pub title: String,
    pub pages: Vec<InspectPage>,
    pub page: usize,
    pub layer: usize,
    /// The marker that the report explains, when it came from one.
    pub marker: Option<u32>,
}

impl Inspection {
    pub fn shown(&self) -> Option<&InspectPage> {
        self.pages.get(self.page)
    }

    /// The lines that answer the question of the report: what the rules resolve to.
    pub fn answer(&self) -> Vec<String> {
        const STARTS: [&str; 7] = ["Resolved", "Items belong", "Min clearance", "No '", "Item ", "Zone clearance", "Assertion"];
        let Some(page) = self.shown().filter(|page| page.title != "Summary") else { return Vec::new() };
        page.shown(self.layer)
            .iter()
            .filter_map(|block| match block {
                Block::Text(text) if STARTS.iter().any(|start| text.starts_with(start)) => Some(text.clone()),
                _ => None,
            })
            .collect()
    }
}

fn unescape(text: &str) -> String {
    text.replace("&nbsp;", " ").replace("&nbsp", " ").replace("&quot;", "\"").replace("&apos;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

fn strip_tags(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut in_tag = false;
    for c in text.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if !in_tag => plain.push(c),
            _ => {}
        }
    }
    unescape(&plain)
}

/// The blocks of the lines that `REPORTER::Report` received: the small HTML subset of the report box.
pub fn blocks(lines: &[String]) -> Vec<Block> {
    let mut blocks = Vec::new();
    for line in lines {
        if line.is_empty() {
            if !matches!(blocks.last(), Some(Block::Gap) | None) {
                blocks.push(Block::Gap);
            }
        } else if let Some(title) = line.strip_prefix("<h7>").and_then(|rest| rest.strip_suffix("</h7>")) {
            blocks.push(Block::Heading(strip_tags(title)));
        } else if line.starts_with("<ul>") {
            blocks.extend(line.split("<li>").skip(1).map(|item| Block::Item(strip_tags(item.split("</li>").next().unwrap_or("")))));
        } else if let Some((before, rest)) = line.split_once("<a href='$") {
            let (target, rest) = rest.split_once("'>").unwrap_or((rest, ""));
            let label = rest.split("</a>").next().unwrap_or("");
            blocks.push(Block::Link { before: strip_tags(before).trim().to_owned(), label: strip_tags(label), target: target.to_owned() });
        } else {
            blocks.push(Block::Text(strip_tags(line)));
        }
    }
    while matches!(blocks.last(), Some(Block::Gap)) {
        blocks.pop();
    }
    blocks
}

/// The pages of an engine reply.
pub fn pages(reply: &Value) -> Vec<InspectPage> {
    let lines = |value: &Value| -> Vec<String> { value.as_array().map(|lines| lines.iter().filter_map(|l| l.as_str().map(str::to_owned)).collect()).unwrap_or_default() };
    reply["pages"]
        .as_array()
        .map(|pages| {
            pages
                .iter()
                .map(|page| InspectPage {
                    title: page["title"].as_str().unwrap_or_default().to_owned(),
                    blocks: blocks(&lines(&page["lines"])),
                    layers: page["layers"]
                        .as_array()
                        .map(|layers| layers.iter().map(|l| (l["name"].as_str().unwrap_or_default().to_owned(), blocks(&lines(&l["lines"])))).collect())
                        .unwrap_or_default(),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// What the inspection of a violation offers, by the test of the violation: `InspectDRCErrorMenuText`.
pub fn kind_of(code: &str) -> Option<&'static str> {
    match Inspector::inspect_menu_kind(DrcCode::from_settings_key(code)?)? {
        InspectKind::Clearance => Some("Clearance Resolution"),
        InspectKind::Constraints => Some("Constraints Resolution"),
        InspectKind::DiffFootprint => Some("Compare Footprint with Library"),
    }
}

impl State {
    fn inspect_args(&self) -> Value {
        let layer = self.doc.layer(self.doc.active_layer).map(|l| l.name.clone()).unwrap_or_else(|| "F.Cu".to_owned());
        json!({ "layer": layer, "units": if self.doc.cursor.units == Units::Mil { "mils" } else { "mm" } })
    }

    fn show_inspection(&mut self, title: &str, query: &str, mut args: Value, marker: Option<u32>) {
        let (Some(engine), Some(extra)) = (self.engine.as_ref(), self.inspect_args().as_object().cloned()) else { return };
        args.as_object_mut().expect("the arguments are an object").extend(extra);
        match engine.query(query, &args) {
            Ok(reply) => {
                let pages = pages(&reply);
                self.ui.checks_open = true;
                self.checks.inspection = Some(Inspection { title: title.to_owned(), pages, page: 0, layer: 0, marker });
            }
            Err(error) => self.toast("No report", error.to_string(), false),
        }
    }

    /// `InspectDRCError` for the violation `id` of the DRC.
    pub fn inspect_violation(&mut self, id: u32) {
        let Some(subject) = self.checks.subject(id) else { return };
        let Some(kind) = kind_of(subject.code) else { return };
        if self.checks.shown != Checker::Design {
            return;
        }
        let Some(violation) = self.doc.violations.iter().find(|v| v.id == id) else { return };
        let items: Vec<String> = violation.ids.iter().map(|id| id.to_string()).collect();
        if kind == "Compare Footprint with Library" {
            if let Some(first) = violation.ids.first() {
                self.diff_footprint(*first, Some(id));
            }
            return;
        }
        self.show_inspection(kind, "board.inspect_violation", json!({ "code": subject.code, "items": items }), Some(id));
    }

    /// `InspectClearance` for the two selected items.
    pub fn inspect_clearance(&mut self) {
        if self.ui.view != View::Board {
            return;
        }
        let ids: Vec<String> = self.selected.iter().map(|id| id.to_string()).collect();
        if ids.len() != 2 {
            self.toast("Clearance resolution", "Select two items, then run Clearance Resolution.", false);
            return;
        }
        self.show_inspection("Clearance Resolution", "board.inspect_clearance", json!({ "a": ids[0], "b": ids[1] }), None);
    }

    /// `InspectConstraints` for the one selected item.
    pub fn inspect_constraints(&mut self) {
        if self.ui.view != View::Board {
            return;
        }
        let ids: Vec<String> = self.selected.iter().map(|id| id.to_string()).collect();
        if ids.len() != 1 {
            self.toast("Constraints resolution", "Select a single item, then run Constraints Resolution.", false);
            return;
        }
        self.show_inspection("Constraints Resolution", "board.inspect_constraints", json!({ "item": ids[0] }), None);
    }

    /// `DiffFootprint` for the footprint `id`.
    pub fn diff_footprint(&mut self, footprint: kelvin_engine::kiid::Kiid, marker: Option<u32>) {
        self.show_inspection("Compare Footprint with Library", "board.diff_footprint", json!({ "item": footprint.to_string() }), marker);
    }
}

impl State {
    /// `DiffFootprint` for the one selected footprint.
    pub fn diff_selected_footprint(&mut self) {
        let ids: Vec<kelvin_engine::kiid::Kiid> = self.selected.iter().copied().collect();
        if self.ui.view != View::Board || ids.len() != 1 {
            self.toast("Compare footprint", "Select a footprint to diff with its library equivalent.", false);
            return;
        }
        self.diff_footprint(ids[0], None);
    }
}
