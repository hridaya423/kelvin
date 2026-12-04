use rune::{Mods, Tx};
use serde_json::json;

use super::super::palette::form;
use super::super::State;
use super::{Active, SymbolDrawKind, edit, world};
use crate::shell::symbol_editor::tests::editor;

fn texts(s: &State) -> Vec<(String, [i64; 2])> {
    let items = s.engine.as_ref().unwrap().query("lib_symbol.items", &json!({ "library": "Device", "symbol": "R" })).unwrap();
    items["items"].as_array().unwrap().iter().filter(|item| item["kind"] == "text").map(|item| (item["id"].as_str().unwrap_or_default().to_owned(), [item["at"][0].as_i64().unwrap(), item["at"][1].as_i64().unwrap()])).collect()
}

#[test]
fn a_symbol_text_follows_the_cursor_after_its_form_and_the_second_click_places_it_once() {
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.open_library_symbol("Device:R".into(), true);
    let known = texts(&s);
    let before = known.len();

    super::symbol_draw_scene(&mut s, SymbolDrawKind::Text, &[(5080, 5080)], (5080, 5080));
    super::finish_symbol_draw(&mut s, &mut Tx::default());
    assert!(s.palette.form.as_mut().unwrap().fill("text", "note"), "the form has a text field");
    form::check(&mut s);
    form::apply(&mut s);
    assert!(s.palette.form.is_none(), "OK closes the form");
    assert_eq!(texts(&s).len(), before + 1, "the text exists while it follows the cursor");
    assert!(matches!(&s.tools.active, Some(Active::Move(m)) if m.placed_command() == Some("lib_text.add")), "the text follows the cursor");

    let target = [640.0, 360.0];
    edit::moved(&mut s, target, Mods::default());
    edit::commit(&mut s);
    let placed = texts(&s);
    assert_eq!(placed.len(), before + 1, "the second click places the text once");
    let at = world(&s, target);
    let (_, [x, y]) = placed.iter().find(|(id, _)| !known.iter().any(|(old, _)| old == id)).expect("the new text is in the symbol");
    assert!((x - i64::from(at.x) * 100).abs() < 2_540_000 && (y - i64::from(at.y) * 100).abs() < 2_540_000, "the text is where the click put it: {x} {y} against {at:?}");
    assert!(matches!(&s.tools.active, Some(Active::SymbolDraw(d)) if d.kind() == SymbolDrawKind::Text), "the text tool stays for the next text");

    s.history_apply(false).unwrap();
    assert_eq!(texts(&s).len(), before, "one undo takes the text back");
}

#[test]
fn escape_while_a_symbol_text_follows_the_cursor_drops_the_text_and_keeps_the_tool() {
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.open_library_symbol("Device:R".into(), true);
    let before = texts(&s).len();
    super::symbol_draw_scene(&mut s, SymbolDrawKind::Text, &[(5080, 5080)], (5080, 5080));
    super::finish_symbol_draw(&mut s, &mut Tx::default());
    assert!(s.palette.form.as_mut().unwrap().fill("text", "note"));
    form::check(&mut s);
    form::apply(&mut s);
    assert_eq!(texts(&s).len(), before + 1);
    edit::cancel(&mut s);
    assert_eq!(texts(&s).len(), before, "Esc drops the text");
    assert!(matches!(&s.tools.active, Some(Active::SymbolDraw(d)) if d.kind() == SymbolDrawKind::Text), "the text tool stays");
}

#[test]
fn a_symbol_text_box_takes_its_corners_from_two_clicks_and_its_text_from_the_form() {
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.open_library_symbol("Device:R".into(), true);
    let count = |s: &State| s.engine.as_ref().unwrap().query("lib_symbol.items", &json!({ "library": "Device", "symbol": "R" })).unwrap()["items"].as_array().unwrap().iter().filter(|item| item["kind"] == "text_box").count();
    let before = count(&s);
    super::symbol_draw_scene(&mut s, SymbolDrawKind::TextBox, &[(5080, 5080), (12700, 10160)], (12700, 10160));
    super::finish_symbol_draw(&mut s, &mut Tx::default());
    assert!(s.palette.form.as_mut().unwrap().fill("text", "note"), "the form has a text field");
    form::check(&mut s);
    form::apply(&mut s);
    assert_eq!(count(&s), before + 1, "OK adds the text box once");
    s.history_apply(false).unwrap();
    assert_eq!(count(&s), before, "one undo takes it back");
}

#[test]
fn imported_graphics_of_the_symbol_editor_follow_the_pointer_and_the_click_places_them_in_one_step() {
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.open_library_symbol("Device:R".into(), true);
    let dir = std::env::temp_dir().join(format!("kelvin-import-symbol-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let svg = dir.join("box.svg");
    std::fs::write(&svg, r#"<svg xmlns="http://www.w3.org/2000/svg" width="20mm" height="10mm" viewBox="0 0 20 10"><rect x="0" y="0" width="20" height="10" fill="none" stroke="black" stroke-width="0.1"/><circle cx="10" cy="5" r="3" fill="none" stroke="black" stroke-width="0.1"/></svg>"#).unwrap();
    let count = |s: &State| s.engine.as_ref().unwrap().query("lib_symbol.items", &json!({ "library": "Device", "symbol": "R" })).unwrap()["items"].as_array().unwrap().len();
    let before = count(&s);
    s.ui.pointer = Some([700.0, 400.0]);
    crate::dialogs::open(&mut s, &crate::dialogs::sch::LIB_IMPORT_GRAPHICS);
    assert!(s.palette.form.as_mut().unwrap().fill("file", &svg.to_string_lossy()));
    form::check(&mut s);
    form::apply(&mut s);
    assert!(count(&s) > before, "the items exist while they follow the pointer");
    assert!(matches!(&s.tools.active, Some(Active::Move(m)) if m.placed_command() == Some("lib_graphics.import")), "the imported items follow the pointer");
    let target = [820.0, 470.0];
    edit::moved(&mut s, target, Mods::default());
    edit::commit(&mut s);
    assert!(count(&s) > before, "the click keeps the items");
    s.history_apply(false).unwrap();
    assert_eq!(count(&s), before, "one undo takes the whole import back");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_new_symbol_text_starts_with_the_default_text_size_of_the_symbol_editor_settings() {
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.open_library_symbol("Device:R".into(), true);
    s.ui.symbol_editor.defaults_text_size = 80;
    super::symbol_draw_scene(&mut s, SymbolDrawKind::Text, &[(5080, 5080)], (5080, 5080));
    super::finish_symbol_draw(&mut s, &mut Tx::default());
    let call = s.palette.form.as_ref().expect("the form opens").call();
    assert_eq!(call.args["size"], json!(80 * 25_400));
}
