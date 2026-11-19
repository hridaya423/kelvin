// Port of KiCad 10.0.8 pcbnew/board_stackup_manager/panel_board_finish.cpp.

use kelvin_engine::core::setup::{EDGE_CONNECTORS, FINISHES};
use rune::{El, col};
use rune_kit::{Checkbox, Kit, Select};
use serde_json::{Value, json};

use super::fields::labelled;
use super::{Body, body_mut, dialog, toggle_menu};
use crate::shell::State;

const EDGE_LABELS: [&str; 3] = ["None", "Yes", "Yes, bevelled"];

pub struct Draft {
    finish: usize,
    edge: usize,
    plated: bool,
}

fn draft(s: &mut State) -> &mut Draft {
    match body_mut(s) {
        Body::Finish(d) => d,
        _ => unreachable!("the current page is Board Finish"),
    }
}

impl Draft {
    pub fn load(value: &Value) -> Draft {
        let finish = value["finish"].as_str().and_then(|name| FINISHES.iter().position(|f| *f == name)).unwrap_or(0);
        let edge = value["edge_connector"].as_str().and_then(|name| EDGE_CONNECTORS.iter().position(|e| *e == name)).unwrap_or(0);
        Draft { finish, edge, plated: value["edge_plating"].as_bool().unwrap_or(false) }
    }

    pub fn args(&self) -> Value {
        json!({ "finish": FINISHES[self.finish], "edge_connector": EDGE_CONNECTORS[self.edge], "edge_plating": self.plated })
    }

    pub fn view(&self, s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
        let c = &s.theme.c;
        let menu = s.setup.as_ref().and_then(|d| d.menu.clone());
        let finish = Select::new("finish", &FINISHES)
            .width(200.0)
            .current(Some(FINISHES[self.finish]))
            .label("Copper finish")
            .open(menu.as_deref() == Some("finish"))
            .on_toggle(|s: &mut State| toggle_menu(s, "finish"))
            .on_close(|s: &mut State| dialog(s).menu = None)
            .on_choose(|s: &mut State, picked, _| {
                dialog(s).menu = None;
                if let Some(index) = FINISHES.iter().position(|f| *f == picked) {
                    draft(s).finish = index;
                }
            })
            .build(k, layer);
        let edge = Select::new("edge-connector", &EDGE_LABELS)
            .width(200.0)
            .current(Some(EDGE_LABELS[self.edge]))
            .label("Edge card connectors")
            .open(menu.as_deref() == Some("edge-connector"))
            .on_toggle(|s: &mut State| toggle_menu(s, "edge-connector"))
            .on_close(|s: &mut State| dialog(s).menu = None)
            .on_choose(|s: &mut State, picked, _| {
                dialog(s).menu = None;
                if let Some(index) = EDGE_LABELS.iter().position(|e| *e == picked) {
                    draft(s).edge = index;
                }
            })
            .build(k, layer)
            .help("Options for edge card connectors.");
        let plated = Checkbox::new(self.plated)
            .label("Plated board edge")
            .on_toggle(|s: &mut State| {
                let d = draft(s);
                d.plated = !d.plated;
            })
            .build(k);
        col().gap(12.0).child(plated).child(labelled(c, "Copper finish:", finish, None)).child(labelled(c, "Edge card connectors:", edge, None))
    }
}
