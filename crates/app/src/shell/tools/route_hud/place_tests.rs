use super::*;

const SIZE: [f32; 2] = [204.0, 64.0];

fn open() -> Around {
    Around { cursor: [700.0, 450.0], viewport: [1440.0, 872.0], heading: [60.0, 0.0], ..Around::default() }
}

fn placed(around: &Around, held: Option<Spot>) -> (Spot, Rect) {
    place(around, SIZE, held).expect("a place for the card")
}

#[test]
fn the_card_sits_beside_the_head_behind_the_direction_of_travel() {
    let around = open();
    let (_, r) = placed(&around, None);
    assert!(r[2] < around.cursor[0], "heading right, the card is behind: {r:?}");
    assert!(around.cursor[0] - r[2] <= 40.0 && (r[1] - around.cursor[1]).abs() <= 120.0, "and close: {r:?}");
}

#[test]
fn it_covers_neither_the_head_nor_the_track_just_drawn_nor_the_target_pads() {
    let mut around = open();
    around.track = vec![(vec![[300.0, 430.0], [700.0, 450.0]], 6.0), (vec![[300.0, 430.0], [300.0, 800.0]], 6.0)];
    around.targets = vec![[620.0, 480.0, 660.0, 520.0], [480.0, 300.0, 520.0, 340.0], [760.0, 440.0, 800.0, 480.0]];
    let (_, r) = placed(&around, None);
    for (points, half) in &around.track {
        assert!(!points.windows(2).any(|s| segment_meets(s[0], s[1], grown(r, *half))), "track under the card: {r:?}");
    }
    for pad in &around.targets {
        assert!(!overlaps(r, *pad), "target under the card: {r:?} {pad:?}");
    }
}

#[test]
fn a_floating_panel_is_never_covered_even_in_a_small_window() {
    let around = Around {
        cursor: [300.0, 330.0],
        viewport: [760.0, 532.0],
        heading: [40.0, 16.0],
        panels: vec![[12.0, 56.0, 252.0, 520.0], [145.0, 58.0, 615.0, 94.0], [470.0, 12.0, 748.0, 48.0], [608.0, 102.0, 748.0, 138.0]],
        track: vec![(vec![[247.0, 320.0], [280.0, 320.0], [300.0, 340.0]], 6.0)],
        ..Around::default()
    };
    let (_, r) = placed(&around, None);
    for panel in &around.panels {
        assert!(!overlaps(r, *panel), "panel under the card: {r:?} {panel:?}");
    }
    assert!(r[0] >= EDGE && r[2] <= around.viewport[0] - EDGE && r[3] <= around.viewport[1] - EDGE);
}

#[test]
fn it_keeps_its_place_while_the_cursor_wavers_and_leaves_it_when_it_must() {
    let mut around = open();
    let (held, first) = placed(&around, None);
    around.heading = [60.0, 5.0];
    around.cursor = [709.0, 450.0];
    let (spot, second) = placed(&around, Some(held));
    assert_eq!(spot, held);
    assert_eq!([second[0] - first[0], second[1] - first[1]], [9.0, 0.0], "it moves with the cursor");
    around.targets = vec![grown(second, -4.0)];
    let (_, third) = placed(&around, Some(held));
    assert!(!overlaps(third, around.targets[0]));
}

#[test]
fn pads_sliding_under_a_held_card_do_not_move_it() {
    let mut around = open();
    let (held, first) = placed(&around, None);
    around.pads = vec![grown(first, -8.0)];
    assert_eq!(placed(&around, Some(held)).0, held);
    assert_ne!(placed(&around, None).0, held, "a card with no place yet keeps off pads");
}

#[test]
fn with_every_place_taken_there_is_no_card_rather_than_one_over_the_head() {
    let mut around = open();
    around.panels = vec![[0.0, 0.0, 1440.0, 872.0]];
    assert_eq!(place(&around, SIZE, None), None);
}
