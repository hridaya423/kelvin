use crate::core::pcb_item::move_footprint;
use crate::geom::V2;
use crate::pcb::board::Board;
use crate::pcb::footprint_flip::flip_footprint;
use crate::pcb::footprint_rotate::set_footprint_orientation;
use crate::pcb::trigo::EdaAngle;
use crate::vcs::review::{NewPin, Review};
use crate::vcs::tests::{git_in, repository, write, Temp};

use super::*;

const FOOTPRINT: &str = "(footprint \"R\" (layer \"F.Cu\") (uuid \"11111111-0000-4000-8000-000000000001\") (at 10 10)
 (property \"Reference\" \"R1\" (at 0 -2 0) (layer \"F.SilkS\") (uuid \"11111111-0000-4000-8000-000000000002\") (effects (font (size 1 1) (thickness 0.15))))
 (property \"Value\" \"10k\" (at 0 2 0) (layer \"F.Fab\") (uuid \"11111111-0000-4000-8000-000000000003\") (effects (font (size 1 1) (thickness 0.15))))
 (fp_line (start -1 -1) (end 1 -1) (stroke (width 0.12) (type solid)) (layer \"F.SilkS\") (uuid \"11111111-0000-4000-8000-000000000004\"))
 (pad \"1\" smd rect (at -1 0) (size 0.8 0.9) (layers \"F.Cu\" \"F.Mask\") (net \"GND\") (uuid \"11111111-0000-4000-8000-000000000005\"))
 (pad \"2\" smd rect (at 1 0) (size 0.8 0.9) (layers \"F.Cu\" \"F.Mask\") (net \"SIG\") (uuid \"11111111-0000-4000-8000-000000000006\")))";
const GROUND: &str = "(segment (start 9 10) (end 5 10) (width 0.25) (layer \"F.Cu\") (net \"GND\") (uuid \"22222222-0000-4000-8000-000000000001\"))";
const INNER: &str = "(segment (start 11 10) (end 20 10) (width 0.25) (layer \"In1.Cu\") (net \"SIG\") (uuid \"22222222-0000-4000-8000-000000000002\"))";

fn board_text(items: &[&str]) -> String {
    let empty = crate::pcb::write_board(&Board::default());
    let open = empty.trim_end().strip_suffix(')').expect("a board is one list");
    format!("{open}\n{}\n)\n", items.join("\n"))
}

fn board(items: &[&str]) -> Board {
    crate::pcb::parse_board(&board_text(items)).expect("the test board parses")
}

fn base() -> Board {
    board(&[FOOTPRINT, GROUND, INNER])
}

fn reread(board: &Board) -> Board {
    crate::pcb::parse_board(&crate::pcb::write_board(board)).expect("a written board parses")
}

#[test]
fn a_board_compared_with_itself_has_no_changes() {
    let diff = diff_boards(&base(), &reread(&base()));
    assert!(diff.is_empty(), "{:?}", diff.changes);
    assert_eq!(diff.headline(), report::NO_CHANGES);
}

#[test]
fn a_moved_and_rotated_footprint_is_one_move_with_offset_and_angle() {
    let mut after = base();
    let max_error = after.design.max_error;
    let footprint = &mut after.footprints[0];
    set_footprint_orientation(footprint, EdaAngle(90.0), max_error);
    move_footprint(footprint, V2::new(5_000_000, 0));
    let diff = diff_boards(&base(), &reread(&after));
    assert_eq!(diff.entries.len(), 1, "{:?}", diff.changes);
    let change = &diff.changes[0];
    assert_eq!((change.status, change.name.as_str()), (Status::Moved, "R1"));
    let motion = change.motion.expect("a move has a motion");
    assert_eq!((motion.by(), motion.turn, motion.flipped), (V2::new(5_000_000, 0), 90.0, false));
    assert!(change.properties.is_empty(), "{:?}", change.properties);
    assert_eq!(diff.entries[0].headline, "moved 5 mm, rotated 90\u{b0}");
}

#[test]
fn a_flipped_footprint_is_a_move_to_the_other_side() {
    let mut after = base();
    let board = after.clone();
    flip_footprint(&board, &mut after.footprints[0]);
    let diff = diff_boards(&base(), &reread(&after));
    assert_eq!(diff.entries.len(), 1, "{:?}", diff.changes);
    assert_eq!(diff.entries[0].status, Status::Moved);
    assert!(diff.entries[0].headline.starts_with("flipped to back"), "{}", diff.entries[0].headline);
}

#[test]
fn a_new_value_names_the_property() {
    let after = board(&[&FOOTPRINT.replace("\"10k\"", "\"4k7\""), GROUND, INNER]);
    let diff = diff_boards(&base(), &after);
    assert_eq!(diff.entries.len(), 1, "{:?}", diff.changes);
    assert_eq!((diff.entries[0].status, diff.entries[0].headline.as_str()), (Status::Changed, "value 10k \u{2192} 4k7"));
}

#[test]
fn a_deleted_track_on_an_inner_layer_names_the_layer_and_the_net() {
    let diff = diff_boards(&base(), &board(&[FOOTPRINT, GROUND]));
    assert_eq!(diff.entries.len(), 1, "{:?}", diff.changes);
    let entry = &diff.entries[0];
    assert_eq!((entry.status, entry.category, entry.name.as_str()), (Status::Removed, Category::Routing, "SIG"));
    assert_eq!(entry.headline, "1 track segment removed on In1.Cu");
}

#[test]
fn a_deleted_net_is_listed_with_the_pads_it_connected() {
    let footprint = FOOTPRINT.replace(" (net \"SIG\")", "");
    let diff = diff_boards(&base(), &board(&[&footprint, GROUND]));
    let net = diff.entries.iter().find(|entry| entry.category == Category::Net).expect("the net is listed");
    assert_eq!((net.status, net.name.as_str()), (Status::Removed, "SIG"));
    assert!(net.details.iter().any(|detail| detail == "connected R1.2"), "{:?}", net.details);
}

#[test]
fn a_track_drawn_again_with_the_same_geometry_is_not_a_change() {
    let again = INNER.replace("000000000002", "000000000009");
    assert!(diff_boards(&base(), &board(&[FOOTPRINT, GROUND, &again])).is_empty());
}

const TEARDROP: &str = "(zone (net \"SIG\") (layer \"F.Cu\") (uuid \"44444444-0000-4000-8000-000000000001\") (name \"$teardrop_padvia$\") (hatch edge 0.5) (priority 30000)
 (attr (teardrop (type padvia))) (connect_pads yes (clearance 0)) (min_thickness 0.0254) (filled_areas_thickness no) (fill yes (thermal_gap 0.5) (thermal_bridge_width 0.5))
 (polygon (pts (xy 11 10) (xy 12 10.5) (xy 12 9.5))))";

#[test]
fn a_teardrop_drawn_again_is_not_a_change_and_a_lost_one_has_no_place_of_its_own() {
    let before = board(&[FOOTPRINT, GROUND, INNER, TEARDROP]);
    let again = TEARDROP.replace("44444444-0000-4000-8000-000000000001", "44444444-0000-4000-8000-000000000002");
    assert!(diff_boards(&before, &board(&[FOOTPRINT, GROUND, INNER, &again])).is_empty());
    let diff = diff_boards(&before, &base());
    assert_eq!(diff.entries.len(), 1, "{:?}", diff.changes);
    assert_eq!((diff.entries[0].name.as_str(), diff.entries[0].status, diff.entries[0].area), ("Teardrops", Status::Removed, None));
}

#[test]
fn a_font_outline_cache_is_not_a_change() {
    let text = |x: &str| format!("(gr_text \"BAT\" (at 20 20) (layer \"F.SilkS\") (uuid \"55555555-0000-4000-8000-000000000001\") (effects (font (face \"Ubuntu Sans\") (size 1 1))) (render_cache \"BAT\" 0 (polygon (pts (xy {x} 19) (xy 21 19) (xy 21 21)))))");
    let diff = diff_boards(&board(&[&text("19")]), &board(&[&text("19.5")]));
    assert!(diff.is_empty(), "{:?}", diff.changes);
}

const ROOT: &str = "33333333-0000-4000-8000-0000000000ff";
const WIRE: &str = "(wire (pts (xy 50.8 46.99) (xy 63.5 46.99)) (stroke (width 0) (type default)) (uuid \"33333333-0000-4000-8000-000000000010\"))";
const LABEL: &str = "(label \"SIG\" (at 55.88 46.99 0) (effects (font (size 1.27 1.27)) (justify left bottom)) (uuid \"33333333-0000-4000-8000-000000000011\"))";

fn resistor(index: u32, x: f64, value: &str) -> String {
    format!(
        "(symbol (lib_id \"Device:R\") (at {x} 50.8 0) (unit 1) (uuid \"33333333-0000-4000-8000-00000000000{index}\")
         (property \"Reference\" \"R{index}\" (at {x} 50.8 0) (effects (font (size 1.27 1.27))))
         (property \"Value\" \"{value}\" (at {x} 52.8 0) (effects (font (size 1.27 1.27))))
         (pin \"1\" (uuid \"33333333-0000-4000-8000-0000000001{index}1\")) (pin \"2\" (uuid \"33333333-0000-4000-8000-0000000001{index}2\"))
         (instances (project \"t\" (path \"/{ROOT}\" (reference \"R{index}\") (unit 1)))))"
    )
}

fn schematic_text(items: &[&str]) -> String {
    format!(
        "(kicad_sch (version 20260306) (generator \"eeschema\") (generator_version \"10.0\") (uuid \"{ROOT}\") (paper \"A4\")
         (lib_symbols (symbol \"Device:R\" (symbol \"R_1_1\"
           (pin passive line (at 0 3.81 270) (length 1.27) (name \"~\") (number \"1\"))
           (pin passive line (at 0 -3.81 90) (length 1.27) (name \"~\") (number \"2\")))))
         {}
         (sheet_instances (path \"/\" (page \"1\"))) (embedded_fonts no))\n",
        items.join("\n")
    )
}

fn schematic_diff(before: &[&str], after: &[&str]) -> Diff {
    let temp = Temp::new();
    let load = |name: &str, items: &[&str]| {
        write(temp.path(), &format!("{name}/t.kicad_sch"), &schematic_text(items));
        crate::sch::eeschema_helpers::load_schematic(&temp.path().join(name).join("t.kicad_sch")).expect("the test schematic loads")
    };
    diff_schematics(&load("before", before), &load("after", after)).expect("the schematics compare")
}

#[test]
fn a_removed_wire_removes_the_wiring_and_its_net() {
    let (one, two) = (resistor(1, 50.8, "10k"), resistor(2, 63.5, "10k"));
    assert!(schematic_diff(&[&one, &two, WIRE, LABEL], &[&one, &two, WIRE, LABEL]).is_empty());
    let diff = schematic_diff(&[&one, &two, WIRE, LABEL], &[&one, &two, LABEL]);
    let net = diff.entries.iter().find(|entry| entry.category == Category::Net).expect("the net is listed");
    assert_eq!((net.status, net.name.as_str()), (Status::Removed, "/SIG"));
    assert_eq!(net.headline, "connected R1.1, R2.1");
    assert!(diff.entries.iter().any(|entry| entry.name == "Wiring" && entry.status == Status::Removed), "{:?}", diff.entries);
}

#[test]
fn a_new_symbol_value_and_a_moved_symbol_are_told_apart() {
    let (one, two) = (resistor(1, 50.8, "10k"), resistor(2, 63.5, "10k"));
    let diff = schematic_diff(&[&one, &two], &[&resistor(1, 50.8, "4k7"), &resistor(2, 76.2, "10k")]);
    let by_name = |name: &str| diff.entries.iter().find(|entry| entry.name == name).unwrap_or_else(|| panic!("{name} in {:?}", diff.entries));
    assert_eq!((by_name("R1").status, by_name("R1").headline.as_str()), (Status::Changed, "value 10k \u{2192} 4k7"));
    assert_eq!((by_name("R2").status, by_name("R2").headline.as_str()), (Status::Moved, "moved 12.7 mm"));
}

#[test]
fn versions_resolve_from_git_and_from_files() {
    let temp = Temp::new();
    repository(temp.path(), &[("hw/b.kicad_pcb", &board_text(&[FOOTPRINT, GROUND, INNER]))]);
    write(temp.path(), "hw/b.kicad_pcb", &board_text(&[FOOTPRINT, GROUND]));
    let here = temp.path().join("hw");
    let resolve = |args: &[&str]| resolve_pair(DocKind::Board, &args.iter().map(|arg| arg.to_string()).collect::<Vec<_>>(), &here);
    let working = resolve(&["b.kicad_pcb"]).unwrap();
    assert_eq!((working.after.label().as_str(), working.diff().unwrap().entries.len()), ("working tree", 1));
    assert!(working.before.label().ends_with(" first"), "{}", working.before.label());
    git_in(temp.path(), &["commit", "-q", "-am", "second"]);
    assert_eq!(resolve(&["HEAD~1", "b.kicad_pcb"]).unwrap().diff().unwrap().entries.len(), 1);
    assert_eq!(resolve(&["HEAD~1..HEAD", "b.kicad_pcb"]).unwrap().diff().unwrap().entries.len(), 1);
    assert_eq!(resolve(&["HEAD~1", "HEAD", "b.kicad_pro"]).unwrap().diff().unwrap().entries.len(), 1);
    assert!(resolve(&["HEAD~1:b.kicad_pcb"]).unwrap().diff().unwrap().entries.len() == 1);
    write(temp.path(), "hw/copy.kicad_pcb", &board_text(&[FOOTPRINT, GROUND]));
    assert!(resolve(&["b.kicad_pcb", "copy.kicad_pcb"]).unwrap().diff().unwrap().is_empty());
    assert!(resolve(&["nope", "b.kicad_pcb"]).unwrap_err().to_string().contains("is not a commit"));
    assert!(resolve(&["HEAD", "copy.kicad_pcb"]).unwrap_err().to_string().contains("does not exist in HEAD"));
}

#[test]
fn review_pins_live_beside_the_project_and_leave_no_file_behind() {
    let temp = Temp::new();
    let path = Review::sidecar(temp.path(), "t");
    let mut review = Review::load(&path).unwrap();
    let pin = NewPin { file: "t.kicad_pcb".into(), x_mm: 12.5, y_mm: 7.25, author: "Ada".into(), note: " check the clearance ".into() };
    let id = review.add(pin.clone()).unwrap();
    assert!(review.add(NewPin { note: "  ".into(), ..pin }).is_err());
    review.resolve(id, true).unwrap();
    review.save().unwrap();
    let read = Review::load(&path).unwrap();
    assert_eq!((read.pins.len(), read.pins[0].note.as_str(), read.pins[0].resolved), (1, "check the clearance", true));
    review.remove(id).unwrap();
    review.save().unwrap();
    assert!(!path.exists());
}
