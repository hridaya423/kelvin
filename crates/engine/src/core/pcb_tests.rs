use serde_json::{Value, json};

use crate::geom::V2;
use crate::geom::shape::FlipDirection;
use crate::pcb::item::{Drawing, PCB_PAD_T};
use crate::pcb::padstack::PadstackMode;
use crate::pcb::trigo::EdaAngle;

use super::pcb_item::{BoardItem, move_item, position};
use super::pcb_transform::{FlipContext, flip_item, refusal, rotate_item};
use super::*;

const FOOTPRINT: &str = "cccccccc-0000-4000-8000-000000000001";
const PAD: &str = "cccccccc-0000-4000-8000-000000000002";

fn call(command: &str, args: Value) -> Call {
    Call { command: command.to_string(), args }
}

fn footprint(pads: &str) -> String {
    format!(
        "(footprint \"R\" (layer \"F.Cu\") (uuid \"{FOOTPRINT}\") (at 10 10) \
         (property \"Reference\" \"R1\" (at 0 -2 0) (layer \"F.Fab\") (uuid \"cccccccc-0000-4000-8000-000000000004\") (effects (font (size 1 1) (thickness 0.15)))) \
         (property \"Value\" \"10k\" (at 0 2 0) (layer \"F.Fab\") (uuid \"cccccccc-0000-4000-8000-000000000005\") (effects (font (size 1 1) (thickness 0.15)))) {pads})"
    )
}

/// An engine on an empty board file in a fresh directory, with `text` added as one undo entry.
fn board(name: &str, text: &str) -> Engine {
    let dir = std::env::temp_dir().join(format!("kelvin-pcb-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("b.kicad_pcb");
    std::fs::write(&file, crate::pcb::write_board(&crate::pcb::board::Board::default())).unwrap();
    let mut engine = Engine::open(&file).unwrap();
    engine.apply_batch(&[call("item.add", json!({ "document": "b.kicad_pcb", "text": text }))]).unwrap();
    engine
}

fn net_pads(engine: &Engine, net: &str) -> usize {
    let design = engine.design();
    let code = design.pcb().find_net_by_name(net).unwrap();
    design.connectivity().unwrap().net_items(code, &[PCB_PAD_T]).len()
}

#[test]
fn command_names_are_unique() {
    let mut names: Vec<&str> = commands::COMMANDS.iter().map(|def| def.name).collect();
    names.sort_unstable();
    let count = names.len();
    names.dedup();
    assert_eq!(names.len(), count, "two commands share a name");
}

#[test]
fn removed_footprint_child_leaves_connectivity() {
    let pad = format!("(pad \"1\" smd rect (at -1 0) (size 1 1) (layers \"F.Cu\") (net \"N1\") (uuid \"{PAD}\"))");
    let mut engine = board("child", &footprint(&pad));
    assert_eq!(net_pads(&engine, "N1"), 1);
    engine.apply_batch(&[call("item.replace", json!({ "id": FOOTPRINT, "text": footprint("") }))]).unwrap();
    assert_eq!(net_pads(&engine, "N1"), 0);
    engine.undo().unwrap();
    assert_eq!(net_pads(&engine, "N1"), 1);
}

/// The top-level items of `qa/data/pcbnew/api_kitchen_sink.kicad_pcb`, which holds every board item kind, with the
/// zones unfilled as a new zone is, and the board.
fn kitchen_sink() -> (crate::pcb::board::Board, Vec<BoardItem>) {
    let reference = std::env::var("KELVIN_REF").expect("KELVIN_REF names the reference directory");
    let path = std::path::Path::new(&reference).join("kicad/qa/data/pcbnew/api_kitchen_sink.kicad_pcb");
    let board = crate::pcb::parse_board(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut items: Vec<BoardItem> = Vec::new();
    items.extend(board.footprints.iter().cloned().map(BoardItem::Footprint));
    items.extend(board.drawings.iter().cloned().map(BoardItem::Drawing));
    items.extend(board.tracks.iter().cloned().map(BoardItem::Track));
    items.extend(board.zones.iter().cloned().map(|mut zone| {
        zone.is_filled = false;
        zone.fills.clear();
        BoardItem::Zone(zone)
    }));
    items.extend(board.points.iter().cloned().map(BoardItem::Point));
    (board, items)
}

/// The item as `CompareItems` sees it: without render caches, which KiCad regenerates, and with a barcode's angle
/// normalized, as its property reads it.
fn compared(item: &BoardItem) -> BoardItem {
    let mut item = item.clone();
    let clear_drawing = |drawing: &mut Drawing| match drawing {
        Drawing::Text(text) => text.base.render_cache = None,
        Drawing::TextBox(text_box) => text_box.text.render_cache = None,
        Drawing::Dimension(dimension) => dimension.text.base.render_cache = None,
        Drawing::Barcode(barcode) => barcode.angle = barcode.angle.normalized(),
        _ => {}
    };
    match &mut item {
        BoardItem::Footprint(footprint) => {
            footprint.fields.iter_mut().for_each(|field| field.text.base.render_cache = None);
            footprint.drawings.iter_mut().for_each(clear_drawing);
        }
        BoardItem::Drawing(drawing) => clear_drawing(drawing),
        _ => {}
    }
    item
}

/// The positions and references of `IterateOverPositionsAndReferences` (`qa/qa_utils/eda_item_test_utils.h`).
fn positions_and_references() -> Vec<(V2, V2)> {
    let steps = |step: i32| [-step, 0, step];
    let points: Vec<V2> = steps(1_000_000).into_iter().flat_map(|x| steps(500_000).into_iter().map(move |y| V2::new(x, y))).collect();
    points.iter().flat_map(|&at| points.iter().map(move |&reference| (at, reference))).collect()
}

/// `Move`, `Rotate`, `FlipLeftRight` and `FlipUpDown` of `qa/tests/pcbnew/test_board_item.cpp`, for each item of the
/// kitchen sink board at each position and reference: a move and its inverse, four turns of 90 degrees, and two equal
/// flips keep the position. KiCad compares the position and the bounding box; the port compares the whole item, after
/// one cycle, which turns a field that `KeepUpright` corrects. Tables and reference images are refused by the port.
#[test]
fn board_item_transforms_are_identities() {
    let (board, items) = kitchen_sink();
    let context = FlipContext::new(&board);
    let mut checked = 0;
    for item in items.into_iter().filter(|item| refusal(item, Some(EdaAngle(90.0))).is_none()) {
        let Some(start) = position(item.as_ref()) else { continue };
        for (at, reference) in positions_and_references() {
            let mut original = item.clone();
            move_item(&mut original, at - start);
            let kind = original.as_ref().kind();
            let mut moved = original.clone();
            move_item(&mut moved, reference);
            assert_eq!(position(moved.as_ref()), Some(at + reference), "{kind} moves to {reference:?}");
            move_item(&mut moved, V2::ZERO - reference);
            assert_eq!(compared(&moved), compared(&original), "{kind} moves back");
            let check = |cycle: &str, transform: &dyn Fn(&mut BoardItem)| {
                let mut once = original.clone();
                transform(&mut once);
                assert_eq!(position(once.as_ref()), Some(at), "{kind} at {at:?}: {cycle} about {reference:?}");
                let mut twice = once.clone();
                transform(&mut twice);
                assert_eq!(compared(&twice), compared(&once), "{kind} at {at:?}: {cycle} about {reference:?}, twice");
            };
            check("four turns", &|item| (0..4).for_each(|_| rotate_item(item, reference, EdaAngle(90.0))));
            for direction in [FlipDirection::LeftRight, FlipDirection::TopBottom] {
                check(&format!("two flips {direction:?}"), &|item| {
                    flip_item(item, reference, direction, &context);
                    flip_item(item, reference, direction, &context);
                });
            }
            checked += 1;
        }
    }
    assert!(checked > 40 * 81, "{checked} checks");
}

/// `Issue23234_CustomPadstackFlip` (`test_board_item.cpp`): a pad whose custom padstack has only F.Cu flips to B.Cu,
/// and its shape is still found for every layer.
#[test]
fn custom_padstack_flip_keeps_a_shape() {
    let pad = "(pad \"1\" smd circle (at 0 0) (size 0.5 0.5) (layers \"F.Cu\") (uuid \"cccccccc-0000-4000-8000-000000000002\"))";
    let board = crate::pcb::board::Board::default();
    let (mut items, _) = super::pcb_item::parse_text(&board, &footprint(pad)).unwrap();
    let BoardItem::Footprint(footprint) = &mut items[0] else { panic!("a footprint") };
    footprint.pads[0].padstack.mode = PadstackMode::Custom;
    flip_item(&mut items[0], V2::ZERO, FlipDirection::TopBottom, &FlipContext::new(&board));
    let BoardItem::Footprint(footprint) = &items[0] else { panic!("a footprint") };
    let padstack = &footprint.pads[0].padstack;
    assert_eq!(padstack.copper_props.keys().copied().collect::<Vec<_>>(), vec![crate::pcb::layer::B_CU]);
    assert_eq!(padstack.effective_layer_for(crate::pcb::layer::F_CU), crate::pcb::layer::B_CU);
    assert_eq!(padstack.copper_layer(crate::pcb::layer::F_CU).shape.shape, crate::pcb::padstack::PadShape::Circle);
}
