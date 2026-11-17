// Port of KiCad 10.0.8 qa/tests/pcbnew/test_zone_filler.cpp.

use std::path::PathBuf;

use crate::libeval::drc_rule::DrcConstraintType;

use super::super::drc::job::DrcBoard;
use super::super::expr::item::ItemId;
use super::super::layer::{F_CU, IN1_CU};
use super::super::units::mm_to_iu;

/// `KI_TEST::LoadBoard`: a board of `qa/data/pcbnew` with its project.
fn qa_board(name: &str) -> DrcBoard {
    let root = PathBuf::from(std::env::var("KELVIN_REF").expect("KELVIN_REF is set in .cargo/config.toml"));
    let path = root.join("kicad/qa/data/pcbnew").join(format!("{name}.kicad_pcb"));
    DrcBoard::load(&path).unwrap_or_else(|error| panic!("{name}: {error}"))
}

fn zone_by_net(drc: &DrcBoard, net_name: &str) -> ItemId {
    let net = drc.board.nets.iter().position(|name| name == net_name).expect("the net exists") as i32;
    let index = drc.board.zones.iter().position(|zone| zone.net == net).expect("a zone has the net");
    ItemId::Zone(index as u32)
}

#[test]
fn zone_layer_specific_rules() {
    let mut drc = qa_board("issue23339_zone_layer_rules");
    drc.rebuild_connectivity();
    let (hv, lv) = (zone_by_net(&drc, "HV_NET"), zone_by_net(&drc, "LV_NET"));
    let board = drc.expr_board();
    let engine = drc.engine(&board);
    let outer = engine.eval_rules(&board, DrcConstraintType::Clearance, Some(hv), Some(lv), F_CU);
    assert_eq!(outer.value.min(), mm_to_iu(4.6));
    let inner = engine.eval_rules(&board, DrcConstraintType::Clearance, Some(hv), Some(lv), IN1_CU);
    assert_eq!(inner.value.min(), mm_to_iu(2.3));
}
