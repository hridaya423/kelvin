use std::path::Path;

use kelvin_engine::kiid::Kiid;

use super::sync_selection::{footprint_spec, parse};
use super::{State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";
const HIERARCHY: &str = "D:/kelvin/shell/projects/complex_hierarchy/complex_hierarchy.kicad_pro";

fn opened(project: &str, view: View) -> Option<State> {
    Path::new(project).is_file().then_some(())?;
    let mut s = State::blank();
    s.install(open::open(Path::new(project), s.look(), None).unwrap());
    s.canvases[super::BOARD].set_viewport([1200.0, 800.0]);
    s.canvases[super::SHEET].set_viewport([1200.0, 800.0]);
    s.set_view(view);
    Some(s)
}

fn footprints(s: &State) -> Vec<(String, Kiid, usize)> {
    let board = s.engine.as_ref().unwrap().design().pcb();
    board.footprints.iter().map(|footprint| (footprint.reference().to_owned(), footprint.uuid, footprint.pads.len())).collect()
}

fn track_ids(s: &State) -> Vec<Kiid> {
    s.engine.as_ref().unwrap().design().pcb().tracks.iter().map(|track| track.uuid()).collect()
}

#[test]
fn the_mail_names_the_mode_and_the_parts() {
    let mail = parse("$SELECT: 1,F{comma}R1,PU1/3").expect("a select mail");
    assert!(mail.with_nets);
    assert_eq!(mail.spec, "F{comma}R1,PU1/3");
    assert!(!parse("$SELECT: 0,FR1").unwrap().with_nets);
    assert!(parse("$CLEAR").is_none());
    assert_eq!(footprint_spec("R,1"), "FR{comma}1");
}

#[test]
fn sync_selection_selects_the_footprint_or_the_pad_that_the_schematic_names_and_replaces_the_selection() {
    let Some(mut s) = opened(PIC, View::Board) else { return crate::test_skip::skipped() };
    let found = footprints(&s);
    let (first, second) = (&found[0], &found[1]);
    s.mail_to_board(&format!("$SELECT: 0,{}", footprint_spec(&first.0)));
    assert!(s.selected.contains(&first.1), "the footprint {} is selected", first.0);
    s.mail_to_board(&format!("$SELECT: 0,{}", footprint_spec(&second.0)));
    assert!(s.selected.contains(&second.1) && !s.selected.contains(&first.1), "the next list replaces the selection");

    let board = s.engine.as_ref().unwrap().design().pcb();
    let (reference, pad) = board.footprints.iter().find(|footprint| footprint.pads.iter().any(|pad| pad.net > 0)).map(|footprint| (footprint.reference().to_owned(), footprint.pads.iter().find(|pad| pad.net > 0).unwrap().clone())).unwrap();
    let pad_id = pad.uuid;
    s.mail_to_board(&format!("$SELECT: 0,P{}/{}", kelvin_engine::font::strings::escape_string(&reference, kelvin_engine::font::strings::EscapeContext::Ipc), pad.number));
    assert!(s.selected.contains(&pad_id), "the pad {reference}/{} is selected", pad.number);
    s.mail_to_board("$SELECT: 0,FNOSUCH");
    assert!(s.selected.is_empty(), "a list without a match clears the selection");
}

#[test]
fn sync_selection_with_nets_adds_the_tracks_that_leave_the_pads_and_the_nets_that_the_footprints_own() {
    let Some(mut s) = opened(PIC, View::Board) else { return crate::test_skip::skipped() };
    let tracks = track_ids(&s);
    let all: Vec<String> = footprints(&s).iter().map(|(reference, ..)| footprint_spec(reference)).collect();
    s.mail_to_board(&format!("$SELECT: 0,{}", all.join(",")));
    let without = s.selected.len();
    assert!(!s.selected.iter().any(|id| tracks.contains(id)), "the plain sync selects no track");
    s.mail_to_board(&format!("$SELECT: 1,{}", all.join(",")));
    let reached = s.selected.iter().filter(|id| tracks.contains(id)).count();
    assert!(reached > 100, "with every footprint chosen the connections follow: {reached} tracks");
    assert!(s.selected.len() > without);

    let one = &footprints(&s)[0].0;
    s.mail_to_board(&format!("$SELECT: 1,{}", footprint_spec(one)));
    let single = s.selected.iter().filter(|id| tracks.contains(id)).count();
    s.mail_to_board(&format!("$SELECT: 0,{}", footprint_spec(one)));
    assert!(single < reached, "one footprint reaches fewer tracks than all footprints");
}

#[test]
fn sync_selection_on_the_schematic_opens_the_sheet_of_the_symbol_and_selects_it() {
    let Some(mut s) = opened(HIERARCHY, View::Schematic) else { return crate::test_skip::skipped() };
    let sheets = s.sheets.as_ref().unwrap().entries.len();
    assert!(sheets > 1, "the project has {sheets} sheets");
    let elsewhere = s.doc.components.iter().find(|component| component.symbols.iter().all(|symbol| symbol.sheet != s.sheets.as_ref().unwrap().current) && !component.symbols.is_empty()).expect("a symbol on another sheet").clone();
    s.mail_to_schematic(&format!("$SELECT: 0,{}", footprint_spec(&elsewhere.reference)));
    let current = s.sheets.as_ref().unwrap().current;
    assert_eq!(current, elsewhere.symbols[0].sheet, "the sheet of the symbol is open");
    assert!(elsewhere.symbols.iter().filter(|symbol| symbol.sheet == current).all(|symbol| s.selected.contains(&symbol.id)));
    s.mail_to_schematic("$SELECT: 0,FNOSUCH");
    assert!(s.selected.is_empty());
}
