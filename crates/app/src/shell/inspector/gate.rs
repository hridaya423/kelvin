use std::collections::HashSet;
use std::path::Path;

use kelvin_engine::core::{Call, Engine};
use kelvin_engine::kiid::Kiid;
use kelvin_engine::libeval::units::EdaUnits;
use kelvin_engine::pcb::item::Drawing;
use kelvin_engine::pcb::layer::{B_CU, F_CU};
use kelvin_engine::pcb::track::BoardTrack;
use kelvin_engine::properties::Value;
use kelvin_engine::properties::value::Rgba;
use kelvin_engine::sch::label::LabelKind;
use kelvin_engine::sch::screen::SchItem;
use serde_json::{Value as Json, json};

use super::super::props;
use super::edit;
use super::value::{self, Doc};

const VIDEO: &str = "D:/kelvin/ref/kicad/demos/video/video.kicad_pro";

/// What the user does in a row: types text into a field, or picks a toggle state, a list entry or a colour.
enum Input {
    Typed(&'static str),
    Picked(Value),
}

struct Case {
    item: Kiid,
    schematic: bool,
    property: &'static str,
    input: Input,
    json: Json,
}

fn first_track(engine: &Engine) -> (Kiid, i32, i32) {
    let (_, board) = engine.design().board.as_ref().unwrap();
    board.tracks.iter().find_map(|t| if let BoardTrack::Track(t) = t { Some((t.uuid, t.net, t.layer.0)) } else { None }).unwrap()
}

fn cases(engine: &Engine) -> Vec<Case> {
    let (_, board) = engine.design().board.as_ref().unwrap();
    let (track, net, layer) = first_track(engine);
    let via = board.tracks.iter().find_map(|t| if let BoardTrack::Via(v) = t { Some(v.uuid) } else { None }).unwrap();
    let footprint = super::scenes::lone_footprint(board, engine.design().schematic.as_ref()).unwrap();
    let zone = board.zones[0].uuid;
    let text = board.drawings.iter().find(|d| matches!(d, Drawing::Text(_))).map(Drawing::uuid).unwrap();
    let schematic = engine.design().schematic.as_ref().unwrap();
    let screen = &schematic.screens[schematic.hierarchy[0].screen].screen;
    let on_screen = |wanted: fn(&SchItem) -> bool| screen.items.iter().find(|i| wanted(i)).map(SchItem::uuid).unwrap();
    let footprints: HashSet<Kiid> = board.footprints.iter().map(|f| f.uuid).collect();
    let symbol = screen
        .items
        .iter()
        .find(|i| matches!(i, SchItem::Symbol(s) if !s.prefix.starts_with('#') && !footprints.contains(&s.uuid)))
        .map(SchItem::uuid)
        .unwrap();
    let label = on_screen(|i| matches!(i, SchItem::Label(_)));
    let sheet = on_screen(|i| matches!(i, SchItem::Sheet(_)));
    let new_net = if net == 1 { 2 } else { 1 };
    let new_layer = if layer == F_CU.0 { B_CU.0 } else { F_CU.0 };
    let color = Rgba { r: 0.2, g: 0.4, b: 0.6, a: 1.0 };
    let color_json = json!({ "r": 0.2, "g": 0.4, "b": 0.6, "a": 1.0 });
    let pcb = |item, property, input, json| Case { item, schematic: false, property, input, json };
    let sch = |item, property, input, json| Case { item, schematic: true, property, input, json };
    use Input::{Picked, Typed};
    vec![
        pcb(track, "Width", Typed("0.25"), json!(250_000)),
        pcb(track, "Start X", Typed("10mm + 2"), json!(12_000_000)),
        pcb(track, "End Y", Typed("100 mil"), json!(2_540_000)),
        pcb(track, "Soldermask", Picked(Value::Bool(true)), json!(true)),
        pcb(track, "Net", Picked(Value::Enum(new_net)), json!(new_net)),
        pcb(track, "Layer", Picked(Value::Enum(new_layer)), json!(new_layer)),
        pcb(via, "Diameter", Typed("0.8"), json!(800_000)),
        pcb(via, "Hole", Typed("0.5 mm"), json!(500_000)),
        pcb(footprint, "Solderpaste Margin Override", Typed("-0.05"), json!(-50_000)),
        pcb(footprint, "Do not Populate", Picked(Value::Bool(true)), json!(true)),
        pcb(footprint, "Clearance Override", Typed("0.2"), json!(200_000)),
        pcb(zone, "Priority", Typed("3"), json!(3)),
        pcb(zone, "Name", Typed("Kelvin fill"), json!("Kelvin fill")),
        pcb(text, "Text", Typed("Kelvin"), json!("Kelvin")),
        pcb(text, "Height", Typed("1.5"), json!(1_500_000)),
        sch(symbol, "Value", Typed("10k"), json!("10k")),
        sch(label, "Text", Typed("KELVIN_NET"), json!("KELVIN_NET")),
        sch(label, "Color", Picked(Value::Color(color)), color_json.clone()),
        sch(sheet, "Border Width", Typed("0.2"), json!(200_000)),
        sch(sheet, "Background Color", Picked(Value::Color(color)), color_json),
    ]
}

/// The inspector's path: the row's value from the user's input, the front item's validator, one transaction.
fn through_inspector(engine: &mut Engine, case: &Case) {
    let doc = Doc { schematic: case.schematic, units: EdaUnits::Mm };
    let ids = [case.item];
    let tx = {
        let design = engine.design();
        let picked = if case.schematic {
            let schematic = design.schematic.as_ref().unwrap();
            props::screen_items(&schematic.screens[schematic.hierarchy[0].screen].screen, &ids, &schematic.hierarchy[0].path)
        } else {
            props::board_items(&design.board.as_ref().unwrap().1, &ids.iter().copied().collect::<HashSet<_>>())
        };
        let make = |prop: &'static kelvin_engine::properties::Property| match &case.input {
            Input::Typed(text) => value::parse(prop, text, doc),
            Input::Picked(v) => Ok(v.clone()),
        };
        edit::prepare(&picked, &ids, case.property, doc, make)
    };
    let tx = tx.unwrap_or_else(|e| panic!("{}: refused: {e}", case.property)).unwrap_or_else(|| panic!("{}: no change", case.property));
    assert_eq!(tx.label, edit::LABEL);
    engine.apply(tx).unwrap_or_else(|e| panic!("{}: {}", case.property, e.error));
}

/// The path of `kelvin` and its MCP `item_set` tool: one `item.set` call as a batch.
fn through_kelvin(engine: &mut Engine, case: &Case) {
    let call = Call { command: "item.set".into(), args: json!({ "id": case.item.to_string(), "property": case.property, "value": case.json }) };
    let applied = engine.apply_batch(&[call]).unwrap_or_else(|e| panic!("{}: {}", case.property, e.error));
    assert!(!applied.diff.is_empty(), "{}: kelvin changed nothing", case.property);
}

#[test]
fn item_set_through_the_inspector_writes_the_bytes_kelvin_writes() {
    if !Path::new(VIDEO).exists() {
        return;
    }
    let mut inspector = Engine::open(Path::new(VIDEO)).unwrap();
    let mut kelvin = Engine::open(Path::new(VIDEO)).unwrap();
    let cases = cases(&inspector);
    assert_eq!(cases.len(), 20);
    for case in &cases {
        through_inspector(&mut inspector, case);
        through_kelvin(&mut kelvin, case);
        assert_eq!(inspector.modified(), kelvin.modified(), "{}", case.property);
        for &doc in inspector.modified() {
            assert!(inspector.design().render(doc) == kelvin.design().render(doc), "{}: the files differ", case.property);
        }
    }
}

#[test]
fn a_row_whose_choices_differ_between_the_selected_types_is_hidden() {
    let path = Path::new("D:/kelvin/ref/kicad/demos/jetson-agx-thor-baseboard/jetson-agx-thor-baseboard.kicad_pro");
    if !path.exists() {
        return;
    }
    let engine = Engine::open(path).unwrap();
    let schematic = engine.design().schematic.as_ref().unwrap();
    let label = |items: &[SchItem], kind: LabelKind| items.iter().find(|i| matches!(i, SchItem::Label(l) if l.kind == kind)).map(SchItem::uuid);
    let (screen, hierarchical, directive) = schematic
        .screens
        .iter()
        .enumerate()
        .find_map(|(k, s)| Some((k, label(&s.screen.items, LabelKind::Hierarchical)?, label(&s.screen.items, LabelKind::Directive)?)))
        .unwrap();
    let sheet = schematic.hierarchy.iter().find(|h| h.screen == screen).unwrap();
    let shows_shape = |ids: &[Kiid]| {
        props::groups(&props::screen_items(&schematic.screens[screen].screen, ids, &sheet.path), None).iter().flat_map(|g| &g.props).any(|p| p.name == "Shape")
    };
    assert!(shows_shape(&[hierarchical]));
    assert!(shows_shape(&[directive]));
    assert!(!shows_shape(&[hierarchical, directive]));
}

#[test]
fn footprint_fields_show_as_rows_after_the_reference() {
    if !Path::new(VIDEO).exists() {
        return;
    }
    let engine = Engine::open(Path::new(VIDEO)).unwrap();
    let (_, board) = engine.design().board.as_ref().unwrap();
    let footprint = super::scenes::lone_footprint(board, engine.design().schematic.as_ref()).unwrap();
    let other = board.footprints.iter().find(|f| f.uuid != footprint && f.value() != board.footprints.iter().find(|g| g.uuid == footprint).unwrap().value()).unwrap().uuid;
    let fields = |ids: &[Kiid]| {
        let groups = props::groups(&props::board_items(board, &ids.iter().copied().collect()), Some(board));
        groups.into_iter().find(|g| g.title == "Fields").unwrap().props
    };
    let one = fields(&[footprint]);
    assert_eq!(one[0].name, "Reference");
    assert_eq!(one[1].name, "Value");
    assert!(matches!(one[1].value, super::super::model::PropValue::Text(_)));
    assert!(one[1..].iter().all(|p| matches!(p.edit, props::Edit::ReadOnly(Some(_)))));
    let two = fields(&[footprint, other]);
    assert_eq!(two[1].value, super::super::model::PropValue::Mixed);
}

#[test]
fn a_mixed_edit_is_one_undo_step() {
    if !Path::new(VIDEO).exists() {
        return;
    }
    let mut engine = Engine::open(Path::new(VIDEO)).unwrap();
    let widths = |engine: &Engine, ids: &[Kiid]| -> Vec<i32> {
        let (_, board) = engine.design().board.as_ref().unwrap();
        ids.iter().map(|id| board.tracks.iter().find_map(|t| if let BoardTrack::Track(t) = t { (t.uuid == *id).then_some(t.width) } else { None }).unwrap()).collect()
    };
    let ids: Vec<Kiid> = {
        let (_, board) = engine.design().board.as_ref().unwrap();
        let tracks: Vec<(Kiid, i32)> = board.tracks.iter().filter_map(|t| if let BoardTrack::Track(t) = t { Some((t.uuid, t.width)) } else { None }).collect();
        let first = tracks[0];
        let other = tracks.iter().find(|t| t.1 != first.1 && t.1 != 250_000 && first.1 != 250_000).unwrap();
        vec![first.0, other.0]
    };
    let before = widths(&engine, &ids);
    let doc = Doc { schematic: false, units: EdaUnits::Mm };
    let tx = {
        let (_, board) = engine.design().board.as_ref().unwrap();
        let picked = props::board_items(board, &ids.iter().copied().collect::<HashSet<_>>());
        edit::prepare(&picked, &ids, "Width", doc, |prop| value::parse(prop, "0.25", doc)).unwrap().unwrap()
    };
    engine.apply(tx).unwrap();
    assert_eq!(widths(&engine, &ids), vec![250_000, 250_000]);
    engine.undo().unwrap();
    assert_eq!(widths(&engine, &ids), before);
    assert!(!engine.can_undo());
}
