use crate::pcb::layer::{Lset, PcbLayerId, B_CU, F_CU, IN1_CU};

use super::*;

#[test]
fn the_default_two_layer_board_reads_as_microstrip_over_the_other_side() {
    let board = Board::default();
    let track = track_impedance(&board, F_CU, 2_900_000, None).expect("two copper layers");
    assert_eq!((track.model, track.references.as_slice(), track.stackup_from_board), (LineModel::Microstrip, [B_CU].as_slice(), false));
    assert!((45.0..55.0).contains(&track.ohms), "a 2.9 mm track over 1.5 mm of FR4 is about 50 ohm, got {}", track.ohms);
    let narrow = track_impedance(&board, F_CU, 250_000, None).expect("two copper layers");
    assert!(narrow.ohms > 100.0, "a 0.25 mm track over 1.5 mm is far above 50 ohm, got {}", narrow.ohms);
}

#[test]
fn an_inner_layer_reads_as_stripline_between_its_neighbours_and_a_pair_reads_differential() {
    let mut board = Board::default();
    board.set_enabled_layers(Lset::all_cu_mask(4));
    board.set_copper_layer_count(4);
    let single = track_impedance(&board, IN1_CU, 200_000, None).expect("an inner layer of four");
    assert_eq!((single.model, single.references.as_slice()), (LineModel::Stripline, [F_CU, PcbLayerId(6)].as_slice()));
    assert!((20.0..120.0).contains(&single.ohms), "got {}", single.ohms);
    let pair = track_impedance(&board, IN1_CU, 200_000, Some(200_000)).expect("a pair on the same layer");
    assert!(pair.ohms > single.ohms && pair.ohms < 2.1 * single.ohms, "single {} differential {}", single.ohms, pair.ohms);
    let outer = track_impedance(&board, F_CU, 200_000, Some(200_000)).expect("an outer pair");
    assert_eq!((outer.model, outer.references.as_slice()), (LineModel::Microstrip, [IN1_CU].as_slice()));
}

#[test]
fn a_layer_outside_the_stackup_has_no_impedance() {
    assert_eq!(track_impedance(&Board::default(), IN1_CU, 200_000, None), None);
}
