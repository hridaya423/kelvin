use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};

use kelvin_engine::kiid::Kiid;
use kelvin_engine::properties::Value;
use kelvin_engine::properties::value::Rgba;
use kelvin_engine::sch::items::LineLayer;
use kelvin_engine::sch::screen::SchItem;
use rune::{TextEdit, Tx};

use super::super::keymap::Action;
use super::super::model::PropValue;
use super::super::{State, View, open};
use super::color::Channel;
use super::edit::Popup;

const SHEET: &str = r#"(kicad_sch
	(version 20260101)
	(generator "eeschema")
	(generator_version "10.0")
	(uuid "bbbbbbbb-1111-4222-8333-444444444444")
	(paper "A4")
	(lib_symbols)
	(junction
		(at 40.64 25.4)
		(diameter 0)
		(color 0 0 0 0)
		(uuid "bbbbbbbb-0000-4000-8000-000000000003")
	)
	(wire
		(pts
			(xy 20.32 25.4) (xy 40.64 25.4)
		)
		(stroke
			(width 0)
			(type default)
		)
		(uuid "bbbbbbbb-0000-4000-8000-000000000001")
	)
	(bus
		(pts
			(xy 20.32 38.1) (xy 40.64 38.1)
		)
		(stroke
			(width 0)
			(type default)
		)
		(uuid "bbbbbbbb-0000-4000-8000-000000000002")
	)
	(polyline
		(pts
			(xy 60.96 25.4) (xy 81.28 38.1)
		)
		(stroke
			(width 0)
			(type default)
		)
		(uuid "bbbbbbbb-0000-4000-8000-000000000004")
	)
	(image
		(at 101.6 50.8)
		(scale 1)
		(uuid "bbbbbbbb-0000-4000-8000-000000000005")
		(data "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==")
	)
	(sheet_instances
		(path "/"
			(page "1")
		)
	)
	(embedded_fonts no)
)
"#;

fn opened() -> Option<State> {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let directory = std::env::temp_dir().join(format!("kelvin-item-dialog-{}-{}", std::process::id(), COUNT.fetch_add(1, Ordering::SeqCst)));
    std::fs::create_dir_all(&directory).ok()?;
    std::fs::write(directory.join("items.kicad_sch"), SHEET).ok()?;
    std::fs::write(directory.join("items.kicad_pro"), r#"{"meta": {"filename": "items.kicad_pro", "version": 3}}"#).ok()?;
    let mut s = State::blank();
    s.install(open::open(&directory.join("items.kicad_pro"), s.look(), None).unwrap());
    s.set_view(View::Schematic);
    let _ = std::fs::remove_dir_all(&directory);
    Some(s)
}

fn first(s: &State, wanted: impl Fn(&SchItem) -> bool) -> Kiid {
    let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
    s.sheets.as_ref().unwrap().screen(schematic).items.iter().find(|item| wanted(item)).map(SchItem::uuid).unwrap()
}

fn junction(s: &State) -> Kiid {
    first(s, |item| matches!(item, SchItem::Junction(_)))
}

fn wire(s: &State) -> Kiid {
    first(s, |item| matches!(item, SchItem::Line(line) if line.layer == LineLayer::Wire))
}

fn bus(s: &State) -> Kiid {
    first(s, |item| matches!(item, SchItem::Line(line) if line.layer == LineLayer::Bus))
}

fn graphic_line(s: &State) -> Kiid {
    first(s, |item| matches!(item, SchItem::Line(line) if line.layer == LineLayer::Notes))
}

fn image(s: &State) -> Kiid {
    first(s, |item| matches!(item, SchItem::Bitmap(_)))
}

fn select(s: &mut State, ids: &[Kiid]) {
    s.set_selection(ids.iter().copied().collect::<HashSet<_>>());
}

fn type_in(s: &mut State, name: &str, text: &str) {
    let mut tx = Tx::default();
    s.begin_edit(name, &mut tx);
    s.ui.inspect.field = TextEdit::new(text);
    s.ui.inspect.field.focused = true;
    assert!(s.commit_edit(&mut tx), "{name}: {:?}", s.ui.inspect.error);
}

fn pick_choice(s: &mut State, name: &str, value: i32) {
    let mut tx = Tx::default();
    s.begin_edit(name, &mut tx);
    s.choose(value, &mut tx);
    assert!(s.ui.inspect.error.is_none(), "{name}: {:?}", s.ui.inspect.error);
}

fn pick_colour(s: &mut State, name: &str, hex: &str) {
    let mut tx = Tx::default();
    s.begin_edit(name, &mut tx);
    let Some(Popup::Color(picker)) = &mut s.ui.inspect.popup else { panic!("{name} opens the colour picker") };
    *picker.field(Channel::Hex) = TextEdit::new(hex);
    picker.edited(Channel::Hex);
    s.apply_color(&mut tx);
    assert!(s.ui.inspect.error.is_none(), "{name}: {:?}", s.ui.inspect.error);
}

fn int(s: &mut State, name: &str) -> i32 {
    s.ui.inspect.ids = s.shown_selection();
    match s.front_value(name) {
        Some(Value::Int(value)) => value,
        other => panic!("{name} is not an integer: {other:?}"),
    }
}

fn enumerated(s: &mut State, name: &str) -> i32 {
    s.ui.inspect.ids = s.shown_selection();
    match s.front_value(name) {
        Some(Value::Enum(value)) => value,
        other => panic!("{name} is not a choice: {other:?}"),
    }
}

fn colour(s: &mut State, name: &str) -> Rgba {
    s.ui.inspect.ids = s.shown_selection();
    match s.front_value(name) {
        Some(Value::Color(value)) => value,
        other => panic!("{name} is not a colour: {other:?}"),
    }
}

fn rows(s: &State) -> Vec<String> {
    s.doc.selection.as_ref().unwrap().groups.iter().flat_map(|group| group.props.iter().map(|p| p.name.clone())).collect()
}

fn near(value: f64, wanted: f64) -> bool {
    (value - wanted).abs() < 0.005
}

#[test]
fn junction_properties_diameter_sets_the_dot_size_and_zero_selects_the_schematic_size() {
    let Some(mut s) = opened() else { return };
    let dot = junction(&s);
    select(&mut s, &[dot]);
    assert!(rows(&s).contains(&"Diameter".to_owned()));
    type_in(&mut s, "Diameter", "0.9");
    assert_eq!(int(&mut s, "Diameter"), 9000);
    type_in(&mut s, "Diameter", "0");
    assert_eq!(int(&mut s, "Diameter"), 0, "zero stores the default size");
    assert!(matches!(s.inspected("Diameter").unwrap().value, PropValue::Distance { iu: 0, .. }));
}

#[test]
fn junction_properties_colour_sets_the_dot_colour_and_clearing_it_selects_the_editor_colour() {
    let Some(mut s) = opened() else { return };
    let dot = junction(&s);
    select(&mut s, &[dot]);
    pick_colour(&mut s, "Color", "#336699");
    let set = colour(&mut s, "Color");
    assert!(near(set.r, 0.2) && near(set.g, 0.4) && near(set.b, 0.6) && near(set.a, 1.0), "{set:?}");
    pick_colour(&mut s, "Color", "#00000000");
    assert!(near(colour(&mut s, "Color").a, 0.0), "a transparent colour is the editor colour");
}

#[test]
fn line_properties_width_sets_the_stroke_and_zero_selects_the_schematic_width() {
    let Some(mut s) = opened() else { return };
    let line = graphic_line(&s);
    select(&mut s, &[line]);
    type_in(&mut s, "Line Width", "0.3");
    assert_eq!(int(&mut s, "Line Width"), 3000);
    type_in(&mut s, "Line Width", "0");
    assert_eq!(int(&mut s, "Line Width"), 0);
}

#[test]
fn line_properties_colour_sets_the_stroke_colour_and_clearing_it_selects_the_editor_colour() {
    let Some(mut s) = opened() else { return };
    let line = graphic_line(&s);
    select(&mut s, &[line]);
    pick_colour(&mut s, "Color", "#cc3300");
    assert!(near(colour(&mut s, "Color").r, 0.8));
    pick_colour(&mut s, "Color", "#00000000");
    assert!(near(colour(&mut s, "Color").a, 0.0));
}

#[test]
fn line_properties_style_picks_each_of_the_dash_styles() {
    let Some(mut s) = opened() else { return };
    let line = graphic_line(&s);
    select(&mut s, &[line]);
    for style in [1, 2, 3, 4, 0] {
        pick_choice(&mut s, "Line Style", style);
        assert_eq!(enumerated(&mut s, "Line Style"), style);
    }
}

#[test]
fn wire_and_bus_properties_width_sets_a_wire_and_a_bus_together() {
    let Some(mut s) = opened() else { return };
    let (wire, bus) = (wire(&s), bus(&s));
    select(&mut s, &[wire, bus]);
    type_in(&mut s, "Line Width", "0.25");
    for id in [wire, bus] {
        select(&mut s, &[id]);
        assert_eq!(int(&mut s, "Line Width"), 2500);
    }
    select(&mut s, &[wire, bus]);
    type_in(&mut s, "Line Width", "0");
    for id in [wire, bus] {
        select(&mut s, &[id]);
        assert_eq!(int(&mut s, "Line Width"), 0, "zero selects the netclass width");
    }
}

#[test]
fn wire_and_bus_properties_colour_sets_a_wire_a_bus_and_a_junction_together() {
    let Some(mut s) = opened() else { return };
    let (wire, bus, dot) = (wire(&s), bus(&s), junction(&s));
    select(&mut s, &[wire, bus, dot]);
    assert!(rows(&s).contains(&"Color".to_owned()), "{:?}", rows(&s));
    assert!(!rows(&s).contains(&"Diameter".to_owned()), "a wire and a junction share only the rows of both");
    pick_colour(&mut s, "Color", "#336699");
    for id in [wire, bus, dot] {
        select(&mut s, &[id]);
        assert!(near(colour(&mut s, "Color").b, 0.6), "{id}");
    }
}

#[test]
fn wire_and_bus_properties_style_sets_a_wire_and_a_bus_together() {
    let Some(mut s) = opened() else { return };
    let (wire, bus) = (wire(&s), bus(&s));
    select(&mut s, &[wire, bus]);
    pick_choice(&mut s, "Wire Style", 2);
    for id in [wire, bus] {
        select(&mut s, &[id]);
        assert_eq!(enumerated(&mut s, "Wire Style"), 2);
    }
}

#[test]
fn wire_and_bus_properties_junction_size_sets_the_dots_of_the_selection() {
    let Some(mut s) = opened() else { return };
    let dot = junction(&s);
    select(&mut s, &[dot]);
    type_in(&mut s, "Diameter", "1.2");
    assert_eq!(int(&mut s, "Diameter"), 12000);
}

#[test]
fn image_properties_position_sets_x_and_y_of_the_picture() {
    let Some(mut s) = opened() else { return };
    let picture = image(&s);
    select(&mut s, &[picture]);
    type_in(&mut s, "Position X", "100");
    type_in(&mut s, "Position Y", "50.8");
    assert_eq!(int(&mut s, "Position X"), 1_000_000);
    assert_eq!(int(&mut s, "Position Y"), 508_000);
    s.run(Action::Undo);
    s.run(Action::Undo);
    assert_ne!(int(&mut s, "Position X"), 1_000_000, "each edit is one undo step");
}
