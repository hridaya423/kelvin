// Port of KiCad 10.0.8 qa/tests/pcbnew/test_zone_filler.cpp.

use std::path::PathBuf;

use crate::libeval::drc_rule::DrcConstraintType;

use super::super::drc::job::DrcBoard;
use super::super::expr::item::ItemId;
use super::super::layer::{F_CU, IN1_CU};
use super::super::units::mm_to_iu;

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

mod incremental {
    use std::path::PathBuf;
    use std::sync::Mutex;

    use super::super::super::board::Board;
    use super::super::super::track::BoardTrack;
    use super::super::fill_board_zones;
    use crate::geom::V2;

    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

    struct Random(u64);

    impl Random {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }

        fn below(&mut self, bound: usize) -> usize {
            (self.next() % bound.max(1) as u64) as usize
        }

        fn delta(&mut self) -> i32 {
            (self.next() % 2_400_001) as i32 - 1_200_000
        }
    }

    fn board_path(name: &str) -> PathBuf {
        let root = PathBuf::from(std::env::var("KELVIN_REF").expect("KELVIN_REF is set in .cargo/config.toml"));
        root.join("kicad/qa/data/pcbnew").join(format!("{name}.kicad_pcb"))
    }

    fn load(path: &PathBuf) -> Board {
        crate::pcb::parse_board(&std::fs::read_to_string(path).expect("the board exists")).expect("the board parses")
    }

    fn edit(board: &mut Board, random: &mut Random) {
        let shift = V2::new(random.delta(), random.delta());
        match random.below(5) {
            0 | 1 => {
                let at = random.below(board.tracks.len());
                if let BoardTrack::Track(track) = &mut board.tracks[at] {
                    track.start = track.start + shift;
                    track.end = track.end + shift;
                    if let Some(mid) = &mut track.mid {
                        *mid = *mid + shift;
                    }
                }
            }
            2 => {
                let at = random.below(board.tracks.len());
                board.tracks.remove(at);
            }
            3 => {
                let at = random.below(board.tracks.len());
                if let BoardTrack::Track(track) = board.tracks[at].clone() {
                    let mut copy = track;
                    copy.uuid = crate::kiid::Kiid::random();
                    copy.start = copy.start + shift;
                    copy.end = copy.end + shift;
                    copy.mid = None;
                    board.tracks.push(BoardTrack::Track(copy));
                }
            }
            _ => {
                let at = random.below(board.footprints.len());
                let moved = board.footprints[at].pos + shift;
                board.footprints[at].pos = moved;
            }
        }
    }

    #[test]
    fn a_refill_after_random_edits_equals_a_whole_refill() {
        let _guard = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        crate::geom::memo::set_min_vertices(1);
        for name in ["zone_filler", "notched_zones", "teardrop_qfn_thermal_pad_zone"] {
            let path = board_path(name);
            let base = load(&path);
            if base.zones.is_empty() || base.tracks.is_empty() || base.footprints.is_empty() {
                continue;
            }
            let mut random = Random(0x9E37_79B9_7F4A_7C15 ^ name.len() as u64);
            for round in 0..4 {
                super::super::memo::set_enabled(true);
                let mut seed = base.clone();
                fill_board_zones(&mut seed, &path);
                let mut edited = base.clone();
                for _ in 0..=round {
                    edit(&mut edited, &mut random);
                }
                let mut incremental = edited.clone();
                fill_board_zones(&mut incremental, &path);
                super::super::memo::set_enabled(false);
                super::super::memo::set_enabled(true);
                let mut whole = edited.clone();
                fill_board_zones(&mut whole, &path);
                assert_eq!(incremental.zones.len(), whole.zones.len(), "{name} round {round}");
                for (index, (a, b)) in incremental.zones.iter().zip(&whole.zones).enumerate() {
                    assert_eq!(a.fills, b.fills, "{name} round {round}: the fill of zone {index} differs after a memoized refill");
                    assert_eq!(a.is_filled, b.is_filled, "{name} round {round} zone {index}");
                }
            }
        }
        super::super::memo::set_enabled(false);
        crate::geom::memo::set_min_vertices(3000);
    }
}
