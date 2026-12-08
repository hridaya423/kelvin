use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::geom::V2;
use crate::pcb::board::Board;
use crate::router::pns_kicad_iface::{BoardChange, net_handle};

use super::pcb_route::RouterInputs;
use super::pcb_route_auto::{Connection, layers_of};
use super::pcb_route_limits::apply_to_board;

const ESCAPE_REACH: f64 = 800_000.0;
const VIA_REACH: i32 = 1_500_000;
const VIA_GRID: i32 = 250_000;

pub(super) fn explain(inputs: &RouterInputs, base: &Board, kept: &[BoardChange], connections: &[Connection], failed: &BTreeMap<usize, String>) -> BTreeMap<usize, Value> {
    let mut board = base.clone();
    apply_to_board(&mut board, kept);
    let Ok(mut tool) = inputs.build(&board) else { return BTreeMap::new() };
    tool.use_command_settings();
    let copper = board.enabled_layers.cu_stack();
    let mut found = BTreeMap::new();
    for &index in failed.keys() {
        let connection = &connections[index];
        let net = net_handle(connection.net);
        let layers = layers_of(&board, connection.source);
        tool.reset_sizes();
        tool.set_active_layer(layers.first().copied().unwrap_or(copper[0]));
        let started = tool.start(connection.from, net).is_ok();
        let (width, diameter, drill) = tool.route_sizes();
        tool.abort();
        if !started {
            found.insert(index, json!({ "pad_start": false }));
            continue;
        }
        let mut ends = Vec::new();
        for (at, item) in [(connection.from, connection.source), (connection.to, connection.target)] {
            let pad_layers = layers_of(&board, item);
            let mut free_layers = Vec::new();
            for &layer in &pad_layers {
                let open = (0..8).any(|k| {
                    let angle = f64::from(k) * std::f64::consts::FRAC_PI_4;
                    let to = V2::new((f64::from(at.x) + ESCAPE_REACH * angle.cos()).round() as i32, (f64::from(at.y) + ESCAPE_REACH * angle.sin()).round() as i32);
                    tool.segment_free(at, to, layer, net, width)
                });
                if open {
                    free_layers.push(layer.0);
                }
            }
            let mut via_sites = 0;
            let mut dx = -VIA_REACH;
            while dx <= VIA_REACH {
                let mut dy = -VIA_REACH;
                while dy <= VIA_REACH {
                    if tool.via_free(V2::new(at.x + dx, at.y + dy), net, diameter, drill) {
                        via_sites += 1;
                    }
                    dy += VIA_GRID;
                }
                dx += VIA_GRID;
            }
            ends.push(json!({ "escape_layers": free_layers, "pad_layers": pad_layers.iter().map(|layer| layer.0).collect::<Vec<_>>(), "via_sites": via_sites }));
        }
        found.insert(index, json!({ "start": ends[0], "end": ends[1] }));
    }
    found
}
