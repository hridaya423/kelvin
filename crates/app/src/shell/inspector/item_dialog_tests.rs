use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};

use kelvin_engine::kiid::Kiid;
use kelvin_engine::properties::Value;
use kelvin_engine::sch::screen::SchItem;
use rune::{TextEdit, Tx};

use super::super::keymap::Action;
use super::super::{State, View, open};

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

fn opened() -> State {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let directory = std::env::temp_dir().join(format!("kelvin-item-dialog-{}-{}", std::process::id(), COUNT.fetch_add(1, Ordering::SeqCst)));
    std::fs::create_dir_all(&directory).ok().unwrap();
    std::fs::write(directory.join("items.kicad_sch"), SHEET).ok().unwrap();
    std::fs::write(directory.join("items.kicad_pro"), r#"{"meta": {"filename": "items.kicad_pro", "version": 3}}"#).ok().unwrap();
    let mut s = State::blank();
    s.install(open::open(&directory.join("items.kicad_pro"), s.look(), None).unwrap());
    s.set_view(View::Schematic);
    let _ = std::fs::remove_dir_all(&directory);
    s
}

fn first(s: &State, wanted: impl Fn(&SchItem) -> bool) -> Kiid {
    let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
    s.sheets.as_ref().unwrap().screen(schematic).items.iter().find(|item| wanted(item)).map(SchItem::uuid).unwrap()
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

fn int(s: &mut State, name: &str) -> i32 {
    s.ui.inspect.ids = s.shown_selection();
    match s.front_value(name) {
        Some(Value::Int(value)) => value,
        other => panic!("{name} is not an integer: {other:?}"),
    }
}

#[test]
fn image_properties_position_sets_x_and_y_of_the_picture() {
    let mut s = opened();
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

fn sheet(s: &State) -> Kiid {
    first(s, |item| matches!(item, SchItem::Sheet(_)))
}

fn item_fields(s: &State, id: Kiid) -> Vec<(String, String)> {
    let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
    match s.sheets.as_ref().unwrap().screen(schematic).items.iter().find(|item| item.uuid() == id).unwrap() {
        SchItem::Sheet(sheet) => sheet.fields.iter().map(|field| (field.display_name(), field.text.text.clone())).collect(),
        SchItem::Label(label) => label.fields.iter().map(|field| (field.display_name(), field.text.text.clone())).collect(),
        _ => unreachable!(),
    }
}

#[test]
fn move_up_and_move_down_swap_user_fields_of_a_sheet_but_never_cross_the_mandatory_ones_and_a_symbol_has_neither() {
    let mut s = opened();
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

