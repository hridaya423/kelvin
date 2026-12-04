use std::path::Path;

use super::{State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn opened(view: View) -> Option<State> {
    Path::new(PIC).is_file().then_some(())?;
    let mut s = State::blank();
    s.install(open::open(Path::new(PIC), s.look(), None).unwrap());
    s.canvases[super::BOARD].set_viewport([1200.0, 800.0]);
    s.canvases[super::SHEET].set_viewport([1200.0, 800.0]);
    s.set_view(view);
    Some(s)
}

#[test]
fn the_grid_preset_event_picks_the_grid_by_index_and_clamps_the_index_to_the_list() {
    let Some(mut s) = opened(View::Board) else { return crate::test_skip::skipped() };
    let last = s.ui.grids[super::BOARD].len() - 1;
    assert!(last >= 3);
    s.grid_preset(2);
    assert_eq!(s.ui.grid[super::BOARD], 2);
    assert_eq!(s.grid(), s.ui.grids[super::BOARD][2]);
    s.grid_preset(-4);
    assert_eq!(s.ui.grid[super::BOARD], 0);
    s.grid_preset(10_000);
    assert_eq!(s.ui.grid[super::BOARD], last);
}

#[test]
fn the_zoom_preset_event_zooms_to_the_listed_factor_and_the_first_entry_fits_the_screen() {
    for view in [View::Board, View::Schematic] {
        let Some(mut s) = opened(view) else { return crate::test_skip::skipped() };
        let factors = s.zoom_factors();
        assert!(factors.len() > 5, "{view:?} has the zoom list of its settings");
        let canvas = view.canvas();
        s.zoom_to_preset(3);
        let wanted = s.canvases[canvas].destination().1;
        assert!((s.zoom_indicator() - factors[2]).abs() / factors[2] < 1e-9, "{view:?}: entry 3 is the factor {}", factors[2]);
        s.zoom_to_preset(0);
        let fitted = s.canvases[canvas].destination().1;
        assert!((fitted - wanted).abs() / wanted > 1e-3, "{view:?}: entry 0 fits the contents and leaves the preset");
        s.zoom_to_preset(factors.len() + 5);
        assert_eq!(s.canvases[canvas].destination().1, fitted, "an index outside the list changes nothing");
    }
}

#[test]
fn zoom_in_and_zoom_out_step_to_the_next_entry_of_the_zoom_list_that_is_at_least_a_step_of_1_3() {
    for view in [View::Board, View::Schematic] {
        let Some(mut s) = opened(view) else { return crate::test_skip::skipped() };
        let factors = s.zoom_factors();
        let canvas = view.canvas();
        s.zoom_to_preset(4);
        let next = |s: &State| factors.iter().position(|&factor| (factor - s.zoom_indicator()).abs() / factor < 1e-6);
        let start = next(&s).expect("a preset zoom is a list entry");
        let factor = s.zoom_step_factor(true);
        let (center, zoom) = s.canvases[canvas].destination();
        s.canvases[canvas].jump_to((center, zoom * factor));
        let up = next(&s).expect("Zoom In lands on a list entry");
        assert!(up > start && factors[up] >= factors[start] * 1.3 - 1e-9 && (up == start + 1 || factors[up - 1] < factors[start] * 1.3), "{view:?}: Zoom In goes from entry {start} to the first entry that is at least 1.3 times larger, not further");
        let factor = s.zoom_step_factor(false);
        let (center, zoom) = s.canvases[canvas].destination();
        s.canvases[canvas].jump_to((center, zoom * factor));
        let down = next(&s).expect("Zoom Out lands on a list entry");
        assert!(down < up && factors[down] <= factors[up] / 1.3 + 1e-9, "{view:?}: Zoom Out goes down to an entry that is at most the current zoom over 1.3");
    }
}

#[test]
fn the_center_contents_event_moves_the_middle_of_the_contents_to_the_middle_of_the_view_without_a_zoom_change() {
    let Some(mut s) = opened(View::Board) else { return crate::test_skip::skipped() };
    let (lo, hi) = s.view_extent(View::Board).expect("the board has an extent");
    s.canvases[super::BOARD].jump_to(([0.0, 0.0], 2e-5));
    s.center_contents();
    let (center, zoom) = s.canvases[super::BOARD].destination();
    assert_eq!(zoom, 2e-5);
    assert_eq!(center, [(f64::from(lo.x) + f64::from(hi.x)) / 2.0, (f64::from(lo.y) + f64::from(hi.y)) / 2.0]);
}
