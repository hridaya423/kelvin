use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};

use kelvin_engine::kiid::Kiid;
use kelvin_engine::properties::Value;
use kelvin_engine::properties::value::Rgba;
use kelvin_engine::sch::items::LineLayer;
use kelvin_engine::sch::label::LabelKind;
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
	(text "Note"
		(exclude_from_sim no)
		(at 20.32 63.5 0)
		(effects
			(font
				(size 1.27 1.27)
			)
			(justify left)
		)
		(uuid "bbbbbbbb-0000-4000-8000-000000000006")
	)
	(label "NET1"
		(at 20.32 76.2 0)
		(effects
			(font
				(size 1.27 1.27)
			)
			(justify left bottom)
		)
		(uuid "bbbbbbbb-0000-4000-8000-000000000007")
	)
	(global_label "G1"
		(shape input)
		(at 40.64 76.2 0)
		(fields_autoplaced yes)
		(effects
			(font
				(size 1.27 1.27)
			)
			(justify left)
		)
		(uuid "bbbbbbbb-0000-4000-8000-000000000008")
		(property "Intersheetrefs" "${INTERSHEET_REFS}"
			(at 0 0 0)
			(effects
				(font
					(size 1.27 1.27)
				)
				(hide yes)
			)
		)
	)
	(rectangle
		(start 120.65 25.4)
		(end 139.7 38.1)
		(stroke
			(width 0)
			(type dash)
		)
		(fill
			(type none)
		)
		(uuid "bbbbbbbb-0000-4000-8000-000000000009")
	)
	(text_box "Box"
		(exclude_from_sim no)
		(at 120.65 50.8 0)
		(size 30.48 12.7)
		(margins 0.9525 0.9525 0.9525 0.9525)
		(stroke
			(width 0)
			(type default)
		)
		(fill
			(type none)
		)
		(effects
			(font
				(size 1.27 1.27)
			)
			(justify left top)
		)
		(uuid "bbbbbbbb-0000-4000-8000-00000000000a")
	)
	(sheet
		(at 20.32 88.9)
		(size 25.4 12.7)
		(exclude_from_sim no)
		(in_bom yes)
		(on_board yes)
		(dnp no)
		(fields_autoplaced yes)
		(stroke
			(width 0.1524)
			(type solid)
		)
		(fill
			(color 0 0 0 0.0000)
		)
		(uuid "bbbbbbbb-0000-4000-8000-00000000000b")
		(property "Sheetname" "Child"
			(at 20.32 88.1884 0)
			(effects
				(font
					(size 1.27 1.27)
				)
				(justify left bottom)
			)
		)
		(property "Sheetfile" "child.kicad_sch"
			(at 20.32 102.2096 0)
			(effects
				(font
					(size 1.27 1.27)
				)
				(justify left top)
			)
		)
		(pin "IN" input
			(at 20.32 93.98 180)
			(uuid "bbbbbbbb-0000-4000-8000-00000000000c")
			(effects
				(font
					(size 1.27 1.27)
				)
				(justify left)
			)
		)
	)
	(table
		(column_count 1)
		(border
			(external yes)
			(header yes)
			(stroke
				(width 0)
				(type solid)
			)
		)
		(separators
			(rows yes)
			(cols yes)
			(stroke
				(width 0)
				(type solid)
			)
		)
		(column_widths 22.86)
		(row_heights 5.08)
		(cells
			(table_cell "Cell"
				(exclude_from_sim no)
				(at 60.96 101.6 0)
				(size 22.86 5.08)
				(margins 0.9525 0.9525 0.9525 0.9525)
				(span 1 1)
				(fill
					(type none)
				)
				(effects
					(font
						(size 1.27 1.27)
					)
					(justify left top)
				)
				(uuid "bbbbbbbb-0000-4000-8000-00000000000e")
			)
		)
		(uuid "bbbbbbbb-0000-4000-8000-00000000000d")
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

fn text(s: &mut State, name: &str) -> String {
    s.ui.inspect.ids = s.shown_selection();
    match s.front_value(name) {
        Some(Value::Str(value)) => value,
        other => panic!("{name} is not a text: {other:?}"),
    }
}

fn flag(s: &mut State, name: &str) -> bool {
    s.ui.inspect.ids = s.shown_selection();
    match s.front_value(name) {
        Some(Value::Bool(value)) => value,
        other => panic!("{name} is not a flag: {other:?}"),
    }
}

fn toggle(s: &mut State, name: &str) {
    let mut tx = Tx::default();
    s.begin_edit(name, &mut tx);
    assert!(s.ui.inspect.error.is_none(), "{name}: {:?}", s.ui.inspect.error);
}

fn pick_label(s: &mut State, name: &str, label: &str) {
    let mut tx = Tx::default();
    s.begin_edit(name, &mut tx);
    let Some(Popup::Choice { options, .. }) = &s.ui.inspect.popup else { panic!("{name} opens a list") };
    let value = options.iter().find(|option| option.label == label).unwrap_or_else(|| panic!("{name} has no {label}: {:?}", options.iter().map(|o| &o.label).collect::<Vec<_>>())).value;
    s.choose(value, &mut tx);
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
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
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
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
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
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let line = graphic_line(&s);
    select(&mut s, &[line]);
    type_in(&mut s, "Line Width", "0.3");
    assert_eq!(int(&mut s, "Line Width"), 3000);
    type_in(&mut s, "Line Width", "0");
    assert_eq!(int(&mut s, "Line Width"), 0);
}

#[test]
fn line_properties_colour_sets_the_stroke_colour_and_clearing_it_selects_the_editor_colour() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let line = graphic_line(&s);
    select(&mut s, &[line]);
    pick_colour(&mut s, "Color", "#cc3300");
    assert!(near(colour(&mut s, "Color").r, 0.8));
    pick_colour(&mut s, "Color", "#00000000");
    assert!(near(colour(&mut s, "Color").a, 0.0));
}

#[test]
fn line_properties_style_picks_each_of_the_dash_styles() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let line = graphic_line(&s);
    select(&mut s, &[line]);
    for style in [1, 2, 3, 4, 0] {
        pick_choice(&mut s, "Line Style", style);
        assert_eq!(enumerated(&mut s, "Line Style"), style);
    }
}

#[test]
fn wire_and_bus_properties_width_sets_a_wire_and_a_bus_together() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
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
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let (wire, bus, dot) = (wire(&s), bus(&s), junction(&s));
    select(&mut s, &[wire, bus, dot]);
    assert!(rows(&s).contains(&"Color".to_owned()), "{:?}", rows(&s));
    assert!(rows(&s).contains(&"Diameter".to_owned()), "a wire and a junction in one selection show the rows of both, as the dialog does");
    pick_colour(&mut s, "Color", "#336699");
    for id in [wire, bus, dot] {
        select(&mut s, &[id]);
        assert!(near(colour(&mut s, "Color").b, 0.6), "{id}");
    }
}

#[test]
fn wire_and_bus_properties_style_sets_a_wire_and_a_bus_together() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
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
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let dot = junction(&s);
    select(&mut s, &[dot]);
    type_in(&mut s, "Diameter", "1.2");
    assert_eq!(int(&mut s, "Diameter"), 12000);
}

#[test]
fn wire_and_bus_properties_of_a_wire_and_a_junction_show_the_width_and_the_junction_size_and_each_edit_reaches_its_items() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let (wire, dot) = (wire(&s), junction(&s));
    select(&mut s, &[wire, dot]);
    let listed = rows(&s);
    for name in ["Line Width", "Diameter", "Color"] {
        assert!(listed.contains(&name.to_owned()), "{name} is a row of the mixed selection: {listed:?}");
    }
    type_in(&mut s, "Line Width", "0.25");
    type_in(&mut s, "Diameter", "1.1");
    select(&mut s, &[wire]);
    assert_eq!(int(&mut s, "Line Width"), 2500);
    select(&mut s, &[dot]);
    assert_eq!(int(&mut s, "Diameter"), 11000);
}

#[test]
fn image_properties_position_sets_x_and_y_of_the_picture() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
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

fn text_item(s: &State) -> Kiid {
    first(s, |item| matches!(item, SchItem::Text(_)))
}

fn local_label(s: &State) -> Kiid {
    first(s, |item| matches!(item, SchItem::Label(label) if label.kind == LabelKind::Local))
}

fn global_label(s: &State) -> Kiid {
    first(s, |item| matches!(item, SchItem::Label(label) if label.kind == LabelKind::Global))
}

fn rectangle(s: &State) -> Kiid {
    first(s, |item| matches!(item, SchItem::Shape(_)))
}

fn text_box(s: &State) -> Kiid {
    first(s, |item| matches!(item, SchItem::TextBox(_)))
}

fn sheet(s: &State) -> Kiid {
    first(s, |item| matches!(item, SchItem::Sheet(_)))
}

fn table(s: &State) -> Kiid {
    first(s, |item| matches!(item, SchItem::Table(_)))
}

#[test]
fn text_properties_text_sets_the_words_and_the_link_sets_the_hyperlink() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let note = text_item(&s);
    select(&mut s, &[note]);
    type_in(&mut s, "Text", "Check the supply");
    assert_eq!(text(&mut s, "Text"), "Check the supply");
    type_in(&mut s, "Hyperlink", "https://example.org/supply");
    assert_eq!(text(&mut s, "Hyperlink"), "https://example.org/supply");
}

#[test]
fn text_properties_exclude_from_simulation_of_a_text_and_a_text_box_but_not_of_a_label() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let excluded = |s: &State| s.inspected("Exclude From Simulation").map(|row| row.value.clone());
    let note = text_item(&s);
    let boxed = text_box(&s);
    for id in [note, boxed] {
        select(&mut s, &[id]);
        assert_eq!(excluded(&s), Some(PropValue::Flag(false)));
        toggle(&mut s, "Exclude From Simulation");
        assert_eq!(excluded(&s), Some(PropValue::Flag(true)));
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        let on = schematic.screens.iter().flat_map(|screen| &screen.screen.items).any(|item| match item {
            SchItem::Text(text) => text.uuid == id && text.excluded_from_sim,
            SchItem::TextBox(text_box) => text_box.uuid == id && text_box.excluded_from_sim,
            _ => false,
        });
        assert!(on, "the item in the engine is excluded");
        toggle(&mut s, "Exclude From Simulation");
        assert_eq!(excluded(&s), Some(PropValue::Flag(false)));
    }
    let label = local_label(&s);
    select(&mut s, &[label]);
    assert_eq!(excluded(&s), None, "the label dialog of KiCad has no such box");
}

#[test]
fn text_properties_font_text_size_and_colour_format_the_text() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let note = text_item(&s);
    select(&mut s, &[note]);
    type_in(&mut s, "Font", "Arial");
    assert_eq!(text(&mut s, "Font"), "Arial");
    type_in(&mut s, "Text Size", "2");
    assert_eq!(int(&mut s, "Text Size"), 20000);
    pick_colour(&mut s, "Color", "#336699");
    assert!(near(colour(&mut s, "Color").b, 0.6));
    toggle(&mut s, "Bold");
    assert!(flag(&mut s, "Bold"));
    toggle(&mut s, "Italic");
    assert!(flag(&mut s, "Italic"));
}

#[test]
fn text_properties_border_width_style_and_colour_of_a_text_box() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let boxed = text_box(&s);
    select(&mut s, &[boxed]);
    type_in(&mut s, "Line Width", "0.2");
    assert_eq!(int(&mut s, "Line Width"), 2000);
    pick_label(&mut s, "Line Style", "Dashed");
    assert_eq!(enumerated(&mut s, "Line Style"), 1);
    pick_colour(&mut s, "Line Color", "#cc3300");
    assert!(near(colour(&mut s, "Line Color").r, 0.8));
    assert_eq!(enumerated(&mut s, "Fill"), 0, "a text box starts without a fill");
    pick_label(&mut s, "Fill", "Solid");
    assert_eq!(enumerated(&mut s, "Fill"), 1);
    pick_colour(&mut s, "Fill Color", "#ffff96");
    assert!(near(colour(&mut s, "Fill Color").g, 1.0));
}

#[test]
fn label_properties_text_sets_the_name_of_the_label() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let label = local_label(&s);
    select(&mut s, &[label]);
    type_in(&mut s, "Text", "SUPPLY_OK");
    assert_eq!(text(&mut s, "Text"), "SUPPLY_OK");
}

#[test]
fn label_properties_shape_picks_each_of_the_label_shapes() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let label = global_label(&s);
    select(&mut s, &[label]);
    for shape in ["Output", "Bidirectional", "Tri-state", "Passive", "Input"] {
        pick_label(&mut s, "Shape", shape);
    }
}

#[test]
fn label_properties_formatting_sets_the_font_the_auto_thickness_the_size_and_the_colour() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let label = local_label(&s);
    select(&mut s, &[label]);
    type_in(&mut s, "Font", "Arial");
    assert_eq!(text(&mut s, "Font"), "Arial");
    let before = flag(&mut s, "Auto Thickness");
    toggle(&mut s, "Auto Thickness");
    assert_ne!(flag(&mut s, "Auto Thickness"), before);
    type_in(&mut s, "Text Size", "1.5");
    assert_eq!(int(&mut s, "Text Size"), 15000);
    pick_colour(&mut s, "Color", "#336699");
    assert!(near(colour(&mut s, "Color").b, 0.6));
}

#[test]
fn shape_properties_border_width_colour_and_style_of_a_rectangle() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let shape = rectangle(&s);
    select(&mut s, &[shape]);
    type_in(&mut s, "Line Width", "0.25");
    assert_eq!(int(&mut s, "Line Width"), 2500);
    pick_colour(&mut s, "Line Color", "#336699");
    assert!(near(colour(&mut s, "Line Color").b, 0.6));
    pick_label(&mut s, "Line Style", "Dotted");
    assert_eq!(enumerated(&mut s, "Line Style"), 2);
}

#[test]
fn shape_properties_fill_and_fill_colour_of_a_rectangle() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let shape = rectangle(&s);
    select(&mut s, &[shape]);
    pick_label(&mut s, "Fill", "Solid");
    pick_colour(&mut s, "Fill Color", "#ffff96");
    assert!(near(colour(&mut s, "Fill Color").g, 1.0));
}

#[test]
fn a_selected_sheet_shows_its_hierarchical_path_as_the_dialog_does_and_follows_a_rename() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let sheet = sheet(&s);
    select(&mut s, &[sheet]);
    let shown = |s: &State| {
        let selection = s.doc.selection.as_ref().unwrap();
        let row = selection.groups.iter().flat_map(|group| &group.props).find(|row| row.name == crate::shell::props::HIERARCHICAL_PATH).expect("a sheet has the row");
        match row {
            crate::shell::model::Property { value: crate::shell::model::PropValue::Text(text), edit: crate::shell::props::Edit::ReadOnly(_), .. } => text.clone(),
            other => panic!("{other:?}"),
        }
    };
    let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
    let root = schematic.screens[schematic.top_levels[0].screen].file.file_stem().unwrap().to_string_lossy().into_owned();
    let name = item_fields(&s, sheet)[0].1.clone();
    assert_eq!(shown(&s), format!("{root}/{name}"));
    edit_field(&mut s, "Sheetname", "Power");
    assert_eq!(shown(&s), format!("{root}/Power"));
}

#[test]
fn sheet_pin_properties_colour_of_a_sheet_pin_is_set_and_cleared() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let pin_id = {
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        schematic.screens.iter().flat_map(|screen| &screen.screen.items).find_map(|item| match item {
            SchItem::Sheet(sheet) => sheet.pins.first().map(|pin| pin.uuid),
            _ => None,
        })
    }
    .expect("the sheet has a pin");
    select(&mut s, &[pin_id]);
    pick_colour(&mut s, "Color", "#336699");
    let pin_colour = |s: &State| {
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        schematic.screens.iter().flat_map(|screen| &screen.screen.items).find_map(|item| match item {
            SchItem::Sheet(sheet) => sheet.pins.iter().find(|pin| pin.uuid == pin_id).map(|pin| pin.text.color),
            _ => None,
        })
        .unwrap()
    };
    assert!(near(pin_colour(&s).b, 0.6) && near(pin_colour(&s).r, 0.2));
    pick_colour(&mut s, "Color", "#00000000");
    assert_eq!(pin_colour(&s).a, 0.0);
    assert_eq!(s.inspected("Color").map(|row| row.value.clone()), Some(PropValue::Color { css: "Default".into(), hex: "#00000000".into() }));
}

#[test]
fn sheet_properties_attributes_and_the_border_of_a_sheet() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let sheet = sheet(&s);
    select(&mut s, &[sheet]);
    for name in ["Exclude From Simulation", "Exclude From Bill of Materials", "Exclude From Board", "Do not Populate"] {
        toggle(&mut s, name);
        assert!(flag(&mut s, name), "{name} was off in the file");
    }
    type_in(&mut s, "Border Width", "0.3");
    assert_eq!(int(&mut s, "Border Width"), 3000);
    pick_colour(&mut s, "Border Color", "#336699");
    assert!(near(colour(&mut s, "Border Color").b, 0.6));
    pick_colour(&mut s, "Background Color", "#ffff96");
    assert!(near(colour(&mut s, "Background Color").g, 1.0));
    type_in(&mut s, "Sheet Name", "Renamed");
    assert_eq!(text(&mut s, "Sheet Name"), "Renamed");
}

#[test]
fn table_properties_borders_separators_and_the_line_of_a_table() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let table = table(&s);
    select(&mut s, &[table]);
    for name in ["External Border", "Header Border", "Row Separators", "Cell Separators"] {
        toggle(&mut s, name);
        assert!(!flag(&mut s, name), "{name} was on in the file");
    }
    type_in(&mut s, "Border Width", "0.2");
    assert_eq!(int(&mut s, "Border Width"), 2000);
    pick_colour(&mut s, "Border Color", "#336699");
    assert!(near(colour(&mut s, "Border Color").b, 0.6));
    pick_label(&mut s, "Border Style", "Dashed");
    assert_eq!(enumerated(&mut s, "Border Style"), 1);
}

fn item_fields(s: &State, id: Kiid) -> Vec<(String, String)> {
    let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
    match s.sheets.as_ref().unwrap().screen(schematic).items.iter().find(|item| item.uuid() == id).unwrap() {
        SchItem::Sheet(sheet) => sheet.fields.iter().map(|field| (field.display_name(), field.text.text.clone())).collect(),
        SchItem::Label(label) => label.fields.iter().map(|field| (field.display_name(), field.text.text.clone())).collect(),
        _ => unreachable!(),
    }
}

fn edit_field(s: &mut State, field: &str, text: &str) {
    s.item_action(super::super::model::ItemAction::FieldProperties);
    let form = s.palette.form.as_mut().expect("the fields dialog opens");
    form.choose("field", field);
    let dialog = form.dialog.unwrap();
    (dialog.changed)(form, "field");
    form.fill("text", text);
    super::super::palette::form::check(s);
    super::super::palette::form::apply(s);
    let why = s.palette.form.as_ref().map(|form| form.fields.iter().filter_map(|f| f.error.clone()).collect::<Vec<_>>());
    assert!(s.palette.form.is_none(), "{field}: {why:?} {:?}", s.ui.toasts.last().map(|t| t.detail.clone()));
}

#[test]
fn the_fields_grid_of_a_sheet_and_of_a_global_label_edits_each_field_and_adds_a_user_field() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let sheet = sheet(&s);
    select(&mut s, &[sheet]);
    assert!(s.doc.selection.as_ref().unwrap().actions.contains(&super::super::model::ItemAction::FieldProperties));
    let before = item_fields(&s, sheet);
    assert_eq!(before.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(), ["Sheetname", "Sheetfile"]);
    edit_field(&mut s, "Sheetname", "Power");
    assert_eq!(item_fields(&s, sheet)[0], ("Sheetname".to_owned(), "Power".to_owned()));
    s.item_action(super::super::model::ItemAction::FieldProperties);
    let dialog = s.palette.form.as_ref().unwrap().dialog.unwrap();
    (dialog.buttons.iter().find(|button| button.label == "Add Field").unwrap().press)(&mut s);
    assert_eq!(item_fields(&s, sheet).len(), 3, "the sheet has a user field now");
    assert_eq!(s.palette.form.as_ref().unwrap().values().get("field"), Some(&serde_json::json!("Field2")), "the new field is the chosen one");
    (dialog.buttons.iter().find(|button| button.label == "Delete Field").unwrap().press)(&mut s);
    assert_eq!(item_fields(&s, sheet).len(), 2, "Delete Field takes it away");
    s.palette.form = None;
    assert!(s.doc.selection.as_ref().unwrap().actions.contains(&super::super::model::ItemAction::PageNumber));
    s.item_action(super::super::model::ItemAction::PageNumber);
    s.palette.form.as_mut().expect("the page number form opens").fill("page", "7");
    super::super::palette::form::apply(&mut s);
    let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
    let pages: Vec<String> = schematic.hierarchy.iter().map(|path| path.page_number.clone()).collect();
    assert!(pages.contains(&"7".to_owned()), "{pages:?}");
    let label = global_label(&s);
    select(&mut s, &[label]);
    edit_field(&mut s, "Intersheetrefs", "${INTERSHEET_REFS} x");
    assert_eq!(item_fields(&s, label)[0], ("Intersheetrefs".to_owned(), "${INTERSHEET_REFS} x".to_owned()));
    s.item_action(super::super::model::ItemAction::FieldProperties);
    let dialog = s.palette.form.as_ref().unwrap().dialog.unwrap();
    (dialog.buttons.iter().find(|button| button.label == "Add Field").unwrap().press)(&mut s);
    assert_eq!(item_fields(&s, label).last().unwrap().0, "Net Class");
    assert_eq!(s.palette.form.as_ref().unwrap().values().get("field"), Some(&serde_json::json!("Netclass")));
    s.palette.form.as_mut().unwrap().choose("field", "Intersheetrefs");
    (dialog.buttons.iter().find(|button| button.label == "Delete Field").unwrap().press)(&mut s);
    assert_eq!(item_fields(&s, label).len(), 2, "the sheet references stay: {:?}", s.ui.toasts.last().map(|t| t.detail.clone()));
    assert!(s.ui.toasts.last().is_some_and(|t| t.detail.contains("The first field is mandatory.")));
}

#[test]
fn move_up_and_move_down_swap_user_fields_of_a_sheet_but_never_cross_the_mandatory_ones_and_a_symbol_has_neither() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let sheet = sheet(&s);
    select(&mut s, &[sheet]);
    s.item_action(super::super::model::ItemAction::FieldProperties);
    let dialog = s.palette.form.as_ref().unwrap().dialog.unwrap();
    let press = |s: &mut State, label: &str| (dialog.buttons.iter().find(|button| button.label == label).unwrap().press)(s);
    press(&mut s, "Add Field");
    press(&mut s, "Add Field");
    let names = |s: &State| item_fields(s, sheet).into_iter().map(|(name, _)| name).collect::<Vec<_>>();
    assert_eq!(names(&s), ["Sheetname", "Sheetfile", "Field2", "Field3"]);
    s.palette.form.as_mut().unwrap().choose("field", "Field3");
    press(&mut s, "Move Up");
    assert_eq!(names(&s), ["Sheetname", "Sheetfile", "Field3", "Field2"]);
    assert_eq!(s.palette.form.as_ref().unwrap().values().get("field"), Some(&serde_json::json!("Field3")), "the moved row stays chosen");
    press(&mut s, "Move Up");
    assert_eq!(names(&s), ["Sheetname", "Sheetfile", "Field3", "Field2"], "the first user row cannot move above the mandatory rows");
    press(&mut s, "Move Down");
    assert_eq!(names(&s), ["Sheetname", "Sheetfile", "Field2", "Field3"]);
    press(&mut s, "Move Down");
    assert_eq!(names(&s), ["Sheetname", "Sheetfile", "Field2", "Field3"], "the last row cannot move down");
    s.palette.form.as_mut().unwrap().choose("field", "Sheetfile");
    press(&mut s, "Move Down");
    assert_eq!(names(&s), ["Sheetname", "Sheetfile", "Field2", "Field3"], "a mandatory row cannot move");
    s.palette.form = None;
    s.engine_call(kelvin_engine::core::Call { command: "symbol.place".into(), args: serde_json::json!({ "document": "items.kicad_sch", "lib_id": "Device:R", "at": [50_800_000, 25_400_000] }) });
    let symbol = first(&s, |item| matches!(item, SchItem::Symbol(_)));
    select(&mut s, &[symbol]);
    s.item_action(super::super::model::ItemAction::FieldProperties);
    let dialog = s.palette.form.as_ref().unwrap().dialog.unwrap();
    assert!(dialog.buttons.iter().all(|button| !button.label.starts_with("Move")), "KiCad's symbol dialog has no Move buttons");
}

#[test]
fn shape_properties_attribute_checkboxes_belong_to_a_rule_area_and_each_toggles() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let document = "items.kicad_sch";
    s.engine_call(kelvin_engine::core::Call {
        command: "rule_area.add".into(),
        args: serde_json::json!({ "document": document, "points": [[10_000_000, 10_000_000], [30_000_000, 10_000_000], [30_000_000, 30_000_000], [10_000_000, 30_000_000], [10_000_000, 10_000_000]] }),
    });
    let area = first(&s, |item| matches!(item, SchItem::RuleArea(_)));
    select(&mut s, &[area]);
    for name in ["Exclude From Simulation", "Exclude From Bill of Materials", "Exclude From Board", "Do not Populate"] {
        let before = flag(&mut s, name);
        toggle(&mut s, name);
        assert_ne!(flag(&mut s, name), before, "{name} toggles");
    }
    let rectangle = rectangle(&s);
    select(&mut s, &[rectangle]);
    s.ui.inspect.ids = s.shown_selection();
    assert!(s.front_value("Exclude From Simulation").is_none(), "a plain shape has no attribute rows, as in KiCad");
}

#[test]
fn a_selected_label_offers_the_syntax_help_of_schematic_text_and_the_button_opens_its_window() {
    use super::super::model::ItemAction;
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let label = global_label(&s);
    select(&mut s, &[label]);
    assert!(s.doc.selection.as_ref().unwrap().actions.contains(&ItemAction::SyntaxHelp));
    assert!(!ItemAction::SyntaxHelp.is_properties_dialog(), "E opens no help window");
    s.item_action(ItemAction::SyntaxHelp);
    let window = s.syntax_help.as_ref().expect("the window opens");
    assert_eq!(window.document.title(), "Syntax Help");
    assert!(window.document.lines().iter().any(|line| matches!(line, crate::syntax_help::Line::Row("^{superscript}", _))));
}

#[test]
fn label_properties_shape_of_a_directive_label_picks_dot_circle_diamond_and_rectangle() {
    use kelvin_engine::core::Call;
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    s.engine_call(Call { command: "label.add".into(), args: serde_json::json!({ "document": "items.kicad_sch", "kind": "netclass_flag", "text": "Power", "at": [150_000_000, 150_000_000] }) });
    let flag = first(&s, |item| matches!(item, SchItem::Label(label) if label.kind == LabelKind::Directive));
    select(&mut s, &[flag]);
    let shape = |s: &State| {
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        s.sheets.as_ref().unwrap().screen(schematic).items.iter().find_map(|item| match item {
            SchItem::Label(label) if label.uuid == flag => Some(label.shape),
            _ => None,
        }).unwrap()
    };
    let mut seen = Vec::new();
    for name in ["Dot", "Circle", "Diamond", "Rectangle"] {
        pick_label(&mut s, "Shape", name);
        seen.push(shape(&s));
    }
    assert_eq!(seen.len(), 4);
    assert!(seen.iter().enumerate().all(|(index, one)| seen.iter().skip(index + 1).all(|other| other != one)), "each pick stores another shape: {seen:?}");
}
