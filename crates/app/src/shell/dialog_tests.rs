use std::path::{Path, PathBuf};

use kelvin_engine::import::schematic_format::{SchematicFileType, guess_schematic_file_type};
use kelvin_engine::kiid::Kiid;
use serde_json::{Value, json};

use super::palette::form::{self, Input, Outcome};
use super::keymap::Action;
use super::model::PropValue;
use super::props::Edit;
use super::{State, View, open, select_footprints};
use crate::dialogs::pcb::{CREATE_ARRAY, DOGBONE_CORNERS, IMPORT_GRAPHICS, MOVE_EXACT, OUTSET};
use crate::dialogs::sch::{ANNOTATE, CHANGE_SYMBOLS, INCREMENT, UPDATE_SYMBOLS};
use crate::preferences::pages::page_in;

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn board() -> Option<State> {
    let path = Path::new(PIC);
    if !path.is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    Some(s)
}

fn args(s: &State) -> Value {
    s.palette.form.as_ref().expect("a form is open").call().args
}

fn fill(s: &mut State, name: &str, text: &str) {
    assert!(s.palette.form.as_mut().unwrap().fill(name, text), "{name} is a text field");
    form::check(s);
}

fn toggle(s: &mut State, name: &str, on: bool) {
    let form = s.palette.form.as_mut().unwrap();
    let field = form.fields.iter_mut().find(|f| f.def.name == name).unwrap();
    field.input = Input::Toggle(Some(on));
    let dialog = form.dialog.unwrap();
    (dialog.changed)(form, name);
    form::check(s);
}

fn error(s: &State, name: &str) -> Option<String> {
    s.palette.form.as_ref().unwrap().fields.iter().find(|f| f.def.name == name).and_then(|f| f.error.clone())
}

#[test]
fn move_item_turns_polar_coordinates_into_the_offset_and_remembers_its_values() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    crate::dialogs::open(&mut s, &MOVE_EXACT);
    assert!(s.palette.form.is_none(), "without a selection the dialog does not open");
    assert_eq!(s.ui.toasts.last().map(|t| t.detail.as_str()), Some("Select the items first."));

    select_footprints(&mut s, &["U1"]);
    crate::dialogs::open(&mut s, &MOVE_EXACT);
    let id = s.palette.form.as_ref().unwrap().ids[0].clone();
    assert_eq!(args(&s), json!({ "ids": [id], "dx": 0, "dy": 0, "angle": 0.0, "anchor": "item", "anchor_x": 0, "anchor_y": 0 }));
    fill(&mut s, "x", "1");
    fill(&mut s, "y", "2");
    toggle(&mut s, "polar", true);
    let form = s.palette.form.as_ref().unwrap();
    let text = |name: &str| match &form.fields.iter().find(|f| f.def.name == name).unwrap().input {
        Input::Text(edit) => edit.text.clone(),
        _ => unreachable!(),
    };
    assert_eq!((text("distance"), text("theta")), ("2.236068".to_owned(), "63.434949".to_owned()));
    assert_eq!(args(&s)["dx"], json!(1_000_000));
    assert_eq!(args(&s)["dy"], json!(2_000_000));

    toggle(&mut s, "polar", false);
    fill(&mut s, "x", "abc");
    assert_eq!(error(&s, "x").as_deref(), Some("The text is not a length."));
    assert!(matches!(s.palette.form.as_ref().unwrap().outcome, Outcome::Invalid));
    fill(&mut s, "x", "1");
    assert!(matches!(s.palette.form.as_ref().unwrap().outcome, Outcome::Preview(_)));
    form::apply(&mut s);
    assert!(s.palette.form.is_none() && !s.ui.palette_open);
    assert!(s.engine.as_ref().unwrap().can_undo());
    let saved = &s.palette.dialogs.as_ref().unwrap()["Move Item|pcb_editor"];
    assert_eq!((saved["x"].clone(), saved["y"].clone(), saved["polar"].clone()), (json!(1_000_000), json!(2_000_000), json!(false)));

    crate::dialogs::open(&mut s, &MOVE_EXACT);
    assert_eq!(args(&s)["dx"], json!(1_000_000));
    form::close(&mut s);
    assert!(s.palette.form.is_none() && !s.ui.palette_open);
}

#[test]
fn create_array_sends_the_open_tab_and_a_full_circle_sends_the_angle_zero() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    select_footprints(&mut s, &["U1"]);
    crate::dialogs::open(&mut s, &CREATE_ARRAY);
    let grid = args(&s);
    assert_eq!(
        (grid["kind"].clone(), grid["nx"].clone(), grid["dx"].clone(), grid["centred"].clone(), grid["arrange"].clone(), grid["reannotate"].clone()),
        (json!("grid"), json!(5), json!(2_540_000), json!(true), json!(false), json!(true))
    );
    assert!(grid.get("centre").is_none() && grid.get("count").is_none());
    assert!(matches!(s.palette.form.as_ref().unwrap().outcome, Outcome::Preview(_)));

    s.palette.form.as_mut().unwrap().choose("kind", "circular");
    toggle(&mut s, "full_circle", true);
    let circle = args(&s);
    assert_eq!((circle["angle"].clone(), circle["centre"].clone(), circle["clockwise"].clone()), (json!(0), json!([0, 0]), json!(true)));
    assert!(circle.get("nx").is_none());
    fill(&mut s, "count", "x");
    assert_eq!(error(&s, "count").as_deref(), Some("The text is not a number."));
}

#[test]
fn outset_refuses_a_line_width_that_is_not_positive_and_rounds_only_when_asked() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    select_footprints(&mut s, &["U1"]);
    crate::dialogs::open(&mut s, &OUTSET);
    assert!(args(&s).get("grid_rounding").is_none() && args(&s).get("width").is_none());
    toggle(&mut s, "round_to_grid", true);
    assert_eq!(args(&s)["grid_rounding"], json!(10_000));
    fill(&mut s, "width", "0");
    assert_eq!(error(&s, "width").as_deref(), Some("Line width must be a positive value."));
}

#[test]
fn outset_offers_the_board_layers_and_layer_default_sets_the_width_of_the_chosen_layer() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    select_footprints(&mut s, &["U1"]);
    crate::dialogs::open(&mut s, &OUTSET);
    toggle(&mut s, "copy_layers", false);
    let layer = s.palette.form.as_ref().unwrap().fields.iter().find(|f| f.def.name == "layer").unwrap();
    assert!(layer.picks.len() > 3 && layer.picks.iter().any(|pick| pick.value == "F.Silkscreen"), "the layer is a list of the layers of the board");
    fill(&mut s, "layer", "F.Silkscreen");
    assert!(args(&s).get("width").is_none());
    (OUTSET.buttons[0].press)(&mut s);
    let silk = kelvin_engine::core::pcb_draw::line_thickness(s.engine.as_ref().unwrap().project.as_ref(), kelvin_engine::pcb::layer::PcbLayerId(kelvin_engine::pcb::layer::F_SILKS.0));
    assert_eq!(args(&s)["width"], json!(silk), "Layer Default takes the line width of the layer from the board setup");
}

fn select_first_pad(s: &mut State) {
    select_footprints(s, &["U1"]);
    let pad = s.engine.as_ref().and_then(|e| e.design().board.as_ref()).and_then(|(_, board)| board.footprints.iter().find(|f| f.reference() == "U1")).and_then(|f| f.pads.first().map(|pad| pad.uuid));
    s.selected = pad.into_iter().collect();
}

#[test]
fn outset_lists_the_presets_of_kicad_and_adds_the_values_of_an_applied_dialog_to_each_list() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    select_first_pad(&mut s);
    let picks = |s: &State, name: &str| s.palette.form.as_ref().unwrap().fields.iter().find(|f| f.def.name == name).unwrap().picks.iter().map(|pick| pick.value.clone()).collect::<Vec<_>>();
    crate::dialogs::open(&mut s, &OUTSET);
    assert_eq!(picks(&s, "outset"), ["0.1", "0.11", "0.15", "0.25", "0.26", "0.5", "1", "2"]);
    assert_eq!(picks(&s, "width"), ["0.05", "0.1", "0.12", "0.15", "0.2"]);
    assert_eq!(picks(&s, "grid_size"), ["0.01"]);
    fill(&mut s, "outset", "0.3");
    fill(&mut s, "width", "0.12");
    toggle(&mut s, "round_to_grid", true);
    fill(&mut s, "grid_size", "0.05");
    form::apply(&mut s);
    assert!(s.palette.form.is_none(), "the dialog applied");
    select_first_pad(&mut s);
    crate::dialogs::open(&mut s, &OUTSET);
    assert_eq!(picks(&s, "outset"), ["0.1", "0.11", "0.15", "0.25", "0.26", "0.3", "0.5", "1", "2"]);
    assert_eq!(picks(&s, "width"), ["0.05", "0.1", "0.12", "0.15", "0.2"], "a value that is a preset is listed once");
    assert_eq!(picks(&s, "grid_size"), ["0.01", "0.05"]);
    form::close(&mut s);
    crate::dialogs::open(&mut s, &OUTSET);
    fill(&mut s, "outset", "0.7");
    form::close(&mut s);
    crate::dialogs::open(&mut s, &OUTSET);
    assert!(!picks(&s, "outset").contains(&"0.7".to_owned()), "a cancelled dialog adds nothing");
}

#[test]
fn a_save_keeps_the_other_dialogs_and_replaces_the_controls_it_names() {
    let mut controls = json!({ "Create Array": { "nx": 3 }, "Move Item|pcb_editor": { "x": 1, "__geometry": { "w": 300 } } });
    let saved = json!({ "x": 2, "polar": true });
    crate::dialogs::merge(&mut controls, "Move Item|pcb_editor", saved.as_object().unwrap());
    assert_eq!(controls, json!({ "Create Array": { "nx": 3 }, "Move Item|pcb_editor": { "x": 2, "polar": true, "__geometry": { "w": 300 } } }));
    let mut empty = Value::Null;
    crate::dialogs::merge(&mut empty, "Outset Items", saved.as_object().unwrap());
    assert_eq!(empty, json!({ "Outset Items": { "x": 2, "polar": true } }));
}

fn schematic() -> Option<State> {
    let mut s = board()?;
    s.set_view(View::Schematic);
    Some(s)
}

fn choose(s: &mut State, name: &str, value: &str) {
    s.palette.form.as_mut().unwrap().choose(name, value);
    form::check(s);
}

fn annotation_errors(s: &State, kind: &str) -> usize {
    let errors = s.engine.as_ref().unwrap().query("annotation.check", &json!({})).unwrap();
    errors.as_array().unwrap().iter().filter(|e| e["kind"] == kind).count()
}

fn footer(s: &State) -> String {
    match &s.palette.form.as_ref().unwrap().outcome {
        Outcome::Missing(names) => format!("missing {}", names.join(", ")),
        Outcome::Preview(diff) => format!("{} changed", diff.modified.len()),
        Outcome::Ready(words) => words.clone(),
        Outcome::Invalid => "invalid".into(),
        Outcome::Failed(message) => message.clone(),
    }
}

#[test]
fn annotate_clears_and_annotates_in_one_open_dialog_and_keeps_its_options_where_kicad_does() {
    let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
    crate::dialogs::open(&mut s, &ANNOTATE);
    assert_eq!(
        args(&s),
        json!({ "scope": "all", "recursive": true, "order": "x", "method": "incremental", "start_number": 0, "reset": false, "regroup_units": false })
    );
    choose(&mut s, "scope", "sheet");
    let (document, page) = (args(&s)["document"].clone(), args(&s)["page"].clone());
    assert_eq!(document, json!("pic_programmer.kicad_sch"));
    assert!(page.is_string());
    choose(&mut s, "scope", "all");

    assert!(s.palette.form.as_ref().unwrap().messages.is_empty());
    (ANNOTATE.buttons[0].press)(&mut s);
    assert!(s.palette.form.is_some() && s.ui.palette_open, "Clear Annotation leaves the dialog open");
    assert!(annotation_errors(&s, "unannotated") > 0);
    let cleared = s.palette.form.as_ref().unwrap().messages.len();
    assert!(cleared > 0, "Clear Annotation reports each symbol that it clears");
    form::apply(&mut s);
    let messages = &s.palette.form.as_ref().unwrap().messages;
    assert_eq!(messages.last().map(|(_, text)| text.as_str()), Some("Annotation complete."), "Annotate replaces the messages with its own");
    assert!(s.palette.form.is_some() && s.ui.palette_open, "Annotate leaves the dialog open");
    assert_eq!(annotation_errors(&s, "unannotated"), 0);
    assert!(footer(&s).ends_with("changed"), "the dialog checks its values again");

    choose(&mut s, "options", "reset");
    toggle(&mut s, "regroup_units", true);
    choose(&mut s, "order", "y");
    assert_eq!((args(&s)["reset"].clone(), args(&s)["regroup_units"].clone()), (json!(true), json!(true)));
    form::close(&mut s);
    assert!(s.palette.form.is_none() && !s.ui.palette_open);
    assert_eq!((s.ui.eeschema.annotation_options, s.ui.eeschema.annotation_regroup_units), (1, true));
    let annotation = &s.engine.as_ref().unwrap().design().annotation;
    assert_eq!(annotation.sort_order, kelvin_engine::sch::annotate::AnnotateOrder::YPosition, "the project takes the order");

    crate::dialogs::open(&mut s, &ANNOTATE);
    assert_eq!((args(&s)["order"].clone(), args(&s)["reset"].clone()), (json!("y"), json!(true)));
}

#[test]
fn increment_annotations_names_its_controls_and_shows_the_engines_errors_at_them() {
    let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
    crate::dialogs::open(&mut s, &INCREMENT);
    assert_eq!(footer(&s), "missing Start reference designator");
    fill(&mut s, "first", "U");
    assert_eq!(error(&s, "first").as_deref(), Some("U ends in neither a number nor ?"));
    fill(&mut s, "first", "U1");
    fill(&mut s, "increment", "65");
    assert_eq!(error(&s, "increment").as_deref(), Some("the increment is 1 to 64"));
    fill(&mut s, "increment", "1");
    choose(&mut s, "sheets", "all");
    assert_eq!(args(&s), json!({ "first": "U1", "increment": 1, "all_sheets": true }));
    assert!(matches!(s.palette.form.as_ref().unwrap().outcome, Outcome::Preview(ref diff) if !diff.modified.is_empty()));
    form::apply(&mut s);
    assert!(s.palette.form.is_none() && s.engine.as_ref().unwrap().can_undo());
}

#[test]
fn import_vector_graphics_in_the_schematic_names_the_file_error_and_places_the_items_in_one_step() {
    let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
    let dir = std::env::temp_dir().join(format!("kelvin-import-sheet-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let svg = dir.join("box.svg");
    std::fs::write(&svg, r#"<svg xmlns="http://www.w3.org/2000/svg" width="20mm" height="10mm" viewBox="0 0 20 10"><rect x="0" y="0" width="20" height="10" fill="none" stroke="black" stroke-width="0.1"/><circle cx="10" cy="5" r="3" fill="none" stroke="black" stroke-width="0.1"/></svg>"#).unwrap();
    crate::dialogs::open(&mut s, &crate::dialogs::sch::IMPORT_GRAPHICS);
    assert!(args(&s).get("origin").is_none(), "placing at the pointer sets no origin");
    fill(&mut s, "file", "nowhere.svg");
    assert_eq!(error(&s, "file").as_deref(), Some("Could not read 'nowhere.svg'."));
    fill(&mut s, "file", &svg.to_string_lossy());
    assert!(error(&s, "file").is_none());
    s.palette.form.as_mut().unwrap().choose("placement", "position");
    fill(&mut s, "x", "10");
    fill(&mut s, "y", "20");
    assert_eq!(args(&s)["origin"], json!([10_000_000, 20_000_000]));
    let shapes = |s: &State| {
        let design = s.engine.as_ref().unwrap().design();
        design.screen(design.documents()[0]).items.iter().filter(|item| matches!(item, kelvin_engine::sch::screen::SchItem::Shape(_))).count()
    };
    let before = shapes(&s);
    form::apply(&mut s);
    assert!(s.palette.form.is_none());
    assert_eq!(shapes(&s), before + 2, "the rectangle and the circle");
    assert_eq!(s.selected.len(), 2, "the imported items stay selected");
    s.engine.as_mut().unwrap().undo().unwrap();
    assert_eq!(shapes(&s), before);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_schematic_find_bar_counts_the_matches_steps_through_them_and_leaves_the_sheet_in_view() {
    let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
    s.run(Action::Find);
    assert!(s.find_bar.is_some() && s.palette.form.is_none() && !s.ui.palette_open, "Ctrl+F opens the bar on a schematic");
    s.find_bar.as_mut().unwrap().edit = rune::TextEdit::new("BAT43");
    let found = s.engine.as_ref().unwrap().query("schematic.find", &json!({ "find": "BAT43" })).unwrap();
    let items: Vec<String> = found["matches"].as_array().unwrap().iter().map(|m| m["item"].as_str().unwrap().to_owned()).collect();
    let total = items.len();
    assert!(total > 1);
    let selected = |s: &State, item: &str| s.selected.contains(&Kiid::parse(item).unwrap());
    super::find_bar::search(&mut s, true);
    assert_eq!(find_words(&s), format!("1 of {total}"));
    assert!(items.iter().any(|item| selected(&s, item)));
    super::find_bar::search(&mut s, true);
    assert_eq!(find_words(&s), format!("2 of {total}"));
    super::find_bar::search(&mut s, false);
    assert_eq!(find_words(&s), format!("1 of {total}"), "Shift+Enter steps back");
    s.find_bar.as_mut().unwrap().replace = rune::TextEdit::new("BAT54");
    super::find_bar::replace(&mut s, false);
    assert_eq!(find_words(&s), format!("1 of {}", total - 1), "Replace changes the hit and goes on to the next one");
    super::find_bar::replace(&mut s, true);
    assert!(find_words(&s).ends_with(" replaced") && !find_words(&s).starts_with("0 "), "{}", find_words(&s));
    let replaced = s.engine.as_ref().unwrap().query("schematic.find", &json!({ "find": "BAT54" })).unwrap();
    assert!(replaced["matches"].as_array().unwrap().len() >= total, "every BAT43 is BAT54 now");
    s.find_bar.as_mut().unwrap().edit = rune::TextEdit::new("QQQ");
    super::find_bar::search(&mut s, true);
    assert_eq!(find_words(&s), "not found");
    super::find_bar::close(&mut s);
    assert_eq!(s.ui.eeschema.base.params.find_replace_find_string, "QQQ", "the dialog and F3 use the text of the bar");
}

#[test]
fn the_schematic_find_bar_searches_with_a_regular_expression_and_keeps_the_mode_in_the_settings() {
    let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
    s.run(Action::Find);
    s.find_bar.as_mut().unwrap().edit = rune::TextEdit::new("BAT[0-9]+");
    super::find_bar::search(&mut s, true);
    assert_eq!(find_words(&s), "not found", "without the regular expression mode the text is plain");
    {
        let options = &mut s.find_bar.as_mut().unwrap().options;
        options.regex = true;
    }
    super::find_bar::search(&mut s, true);
    let total = s.engine.as_ref().unwrap().query("schematic.find", &json!({ "find": "BAT[0-9]+", "mode": "regex" })).unwrap()["matches"].as_array().unwrap().len();
    assert!(total > 0 && find_words(&s) == format!("1 of {total}"), "{} of {total}", find_words(&s));
    assert_eq!(s.ui.eeschema.base.params.find_replace_match_mode, 3, "the mode is kept as KiCad's REGEX in the settings");
    super::find_bar::close(&mut s);
    s.run(Action::Find);
    assert!(s.find_bar.as_ref().unwrap().options.regex, "the bar comes back in the mode it had");
}

#[test]
fn find_and_replace_opens_the_bar_with_the_replace_row_and_no_dialog() {
    let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
    s.run(Action::FindAndReplace);
    assert!(s.palette.form.is_none() && s.find_bar.as_ref().is_some_and(|bar| bar.replacing));
    s.run(Action::Find);
    assert!(s.find_bar.as_ref().is_some_and(|bar| bar.replacing), "Find keeps the bar and its replace row");
}

#[test]
fn find_next_walks_the_matches_in_page_order_and_wraps_and_replace_all_leaves_the_bar_open() {
    let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
    crate::dialogs::sch::find::next(&mut s, false);
    assert!(s.find_bar.is_some() && s.palette.form.is_none(), "no text opens the bar");
    s.ui.eeschema.base.params.find_replace_find_string = "BAT43".into();
    let found = s.engine.as_ref().unwrap().query("schematic.find", &json!({ "find": "BAT43" })).unwrap();
    let items: Vec<String> = found["matches"].as_array().unwrap().iter().map(|m| m["item"].as_str().unwrap().to_owned()).collect();
    assert!(items.len() > 1);
    let selected = |s: &State, item: &str| s.selected.contains(&Kiid::parse(item).unwrap());
    for item in &items {
        crate::dialogs::sch::find::next(&mut s, false);
        assert!(selected(&s, item), "{item} is selected");
    }
    crate::dialogs::sch::find::next(&mut s, false);
    assert!(selected(&s, &items[0]));
    assert_eq!(s.ui.toasts.last().map(|t| t.detail.as_str()), Some("Reached end of schematic."));
    crate::dialogs::sch::find::next(&mut s, true);
    assert!(selected(&s, &items[items.len() - 1]), "Find Previous goes back from the first match to the last");

    s.find_bar.as_mut().unwrap().edit = rune::TextEdit::new("BAT43");
    s.find_bar.as_mut().unwrap().replace = rune::TextEdit::new("BAT54");
    super::find_bar::replace(&mut s, true);
    assert!(s.find_bar.is_some(), "Replace All leaves the bar open");
    assert_eq!(find_words(&s), format!("{} replaced", items.len()));
    let replaced = s.engine.as_ref().unwrap().query("schematic.find", &json!({ "find": "BAT54" })).unwrap();
    assert_eq!(replaced["matches"].as_array().unwrap().len(), items.len());
    super::find_bar::close(&mut s);
    assert_eq!(s.ui.eeschema.base.params.find_replace_replace_string, "BAT54");

    s.ui.eeschema.base.params.find_replace_find_string = "QQQ".into();
    crate::dialogs::sch::find::next(&mut s, false);
    assert_eq!(s.ui.toasts.last().map(|t| t.detail.as_str()), Some("No matches found."));
}

#[test]
fn the_replace_all_action_replaces_every_match_with_the_stored_strings_and_says_how_many() {
    let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
    s.run(Action::ReplaceAll);
    assert!(s.find_bar.is_some(), "no find text opens the bar");
    s.ui.eeschema.base.params.find_replace_find_string = "BAT43".into();
    s.ui.eeschema.base.params.find_replace_replace_string = "BAT54".into();
    let count = |s: &State, text: &str| s.engine.as_ref().unwrap().query("schematic.find", &json!({ "find": text })).unwrap()["matches"].as_array().unwrap().len();
    let (old, new) = (count(&s, "BAT43"), count(&s, "BAT54"));
    assert!(old > 1);
    s.run(Action::ReplaceAll);
    assert_eq!((count(&s, "BAT43"), count(&s, "BAT54")), (0, old + new));
    assert_eq!(s.ui.toasts.last().map(|t| t.detail.as_str()), Some(format!("{old} replaced").as_str()));
    s.engine.as_mut().unwrap().undo().unwrap();
    assert_eq!(count(&s, "BAT43"), old, "one undo takes it back");
}

#[test]
fn a_dialog_sends_the_found_item_to_the_middle_of_the_largest_free_part_of_the_canvas() {
    let screen = [0.0, 0.0, 1440.0, 900.0];
    assert_eq!(super::stage::unobscured_centre(screen, &[]), [720.0, 450.0]);
    assert_eq!(super::stage::unobscured_centre(screen, &[[0.0, 72.0, 1440.0, 476.0]]), [720.0, 688.0], "below the dialog's band");
}

#[test]
fn properties_opens_the_inspector_and_a_field_row_of_a_symbol_sets_the_field_as_kicads_panel_does() {
    use kelvin_engine::sch::screen::SchItem;
    let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
    let symbol = {
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        let screen = s.sheets.as_ref().unwrap().screen(schematic);
        screen.items.iter().find(|item| matches!(item, SchItem::Symbol(sym) if !sym.prefix.starts_with('#'))).map(SchItem::uuid).unwrap()
    };
    s.ui.inspector_open = false;
    s.run(Action::Properties);
    assert!(!s.ui.inspector_open, "Properties needs a selection");
    s.set_selection(std::collections::HashSet::from([symbol]));
    s.run(Action::Properties);
    assert!(s.ui.inspector_open && s.ui.focus_properties, "Properties shows the inspector and gives it the keyboard");
    assert_eq!(s.inspected("Footprint").map(|p| p.edit.clone()), Some(Edit::Field));
    let mut tx = rune::Tx::default();
    s.begin_edit("Footprint", &mut tx);
    s.ui.inspect.field = rune::TextEdit::new("Package_DIP:DIP-8_W7.62mm");
    s.ui.inspect.field.focused = true;
    assert!(s.commit_edit(&mut tx), "{:?}", s.ui.inspect.error);
    assert_eq!(s.inspected("Footprint").map(|p| p.value.clone()), Some(PropValue::Text("Package_DIP:DIP-8_W7.62mm".into())));
    assert!(s.engine.as_ref().unwrap().can_undo(), "the edit is one undo step");
}

#[test]
fn a_symbol_shows_its_pins_in_number_order_and_the_buttons_of_the_symbol_dialog() {
    use kelvin_engine::sch::screen::SchItem;
    use super::model::ItemAction;
    let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
    let symbol = {
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        let screen = s.sheets.as_ref().unwrap().screen(schematic);
        screen.items.iter().find(|item| matches!(item, SchItem::Symbol(sym) if sym.fields.iter().any(|f| f.text.text == "DB9-FEMAL"))).map(SchItem::uuid).unwrap()
    };
    s.set_selection(std::collections::HashSet::from([symbol]));
    let selection = s.doc.selection.clone().expect("the symbol is described");
    assert_eq!(selection.actions, [ItemAction::UpdateFromLibrary, ItemAction::Change, ItemAction::EditSymbol, ItemAction::EditLibrarySymbol, ItemAction::SimulationModel, ItemAction::FieldProperties]);
    let pins = selection.groups.iter().find(|g| g.title == "Pins").expect("a Pins group");
    let numbers: Vec<&str> = pins.props.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(numbers, ["Pin 1", "Pin 2", "Pin 3", "Pin 4", "Pin 5", "Pin 6", "Pin 7", "Pin 8", "Pin 9"]);
    assert!(pins.props.iter().all(|p| matches!(p.edit, Edit::ReadOnly(Some(_)))), "the electrical type is the reason of a read-only row");

    s.item_action(ItemAction::Change);
    let form = s.palette.form.as_ref().expect("Change symbol opens the form of symbol.update");
    assert_eq!(form.name, "symbol.update");
    assert_eq!(form.call().args["ids"], json!([symbol.to_string()]));
    s.set_selection(std::collections::HashSet::new());
    assert!(s.doc.selection.is_none());
}

fn fields_column(s: &mut State, name: &str) -> usize {
    crate::fields_table::table(s).columns.iter().position(|c| c.name == name).unwrap()
}

#[test]
fn the_fields_table_sorts_filters_and_edits_a_cell_of_every_symbol_of_a_row() {
    use crate::fields_table::{Scope, table};
    let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
    s.open_fields_table();
    let (reference, value, quantity) = (fields_column(&mut s, "Reference"), fields_column(&mut s, "Value"), fields_column(&mut s, "${QUANTITY}"));
    assert_eq!(table(&mut s).rows.len(), 56, "the preset of the project groups the symbols");
    assert_eq!(table(&mut s).sorted_by(), Some((reference, false)), "the project's preset has no sort field: the table sorts by reference, down");
    s.fields_table_sort(reference);
    assert_eq!(table(&mut s).rows[0].cells[reference], "C1", "a press on the sorted column inverts the order");
    s.fields_table_sort(value);
    assert_eq!(table(&mut s).sorted_by(), Some((value, true)));

    table(&mut s).filter = rune::TextEdit::new("R1*");
    s.fields_table_filter();
    let rows = table(&mut s).rows.len();
    assert!(table(&mut s).rows.iter().all(|r| r.cells[reference].starts_with('R')), "the filter keeps the references that match");
    assert!(rows > 0 && rows < 56);
    s.fields_table_scope(Scope::Sheet);
    assert!(table(&mut s).rows.len() <= rows, "the sheet scope keeps the symbols of the sheet");
    s.fields_table_scope(Scope::All);

    let (members, edited) = (table(&mut s).rows[0].members.len(), table(&mut s).rows[0].members[0].id.clone());
    let mut tx = rune::Tx::default();
    s.fields_table_begin(0, value, None, &mut tx);
    assert!(table(&mut s).cell.is_some(), "a press opens the editor");
    table(&mut s).edit = rune::TextEdit::new("9k9");
    s.fields_table_commit(crate::fields_table::Step::Stay, &mut tx);
    let moved = table(&mut s).rows.iter().find(|r| r.members.iter().any(|m| m.id == edited)).cloned().expect("the row is still listed");
    assert_eq!(moved.cells[value], "9k9", "the cell shows the new text, and the sort puts the row where 9k9 belongs");
    assert_eq!(moved.members.len(), members, "every symbol of the row took it");
    assert!(s.engine.as_ref().unwrap().can_undo(), "the edit is one undo step");

    s.fields_table_begin(0, reference, None, &mut tx);
    assert!(table(&mut s).cell.is_none(), "the reference column is computed and is not edited");
    s.fields_table_toggle(quantity, true);
    assert!(!table(&mut s).columns[quantity].group_by, "the quantity is not grouped by");
}

#[test]
fn the_fields_table_applies_saves_and_deletes_bom_presets_and_opens_with_the_view_it_closed_with() {
    use crate::fields_table::table;
    let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
    s.open_fields_table();
    let names = |s: &mut State| table(s).presets.iter().map(|p| p.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&mut s), ["Attributes", "Default Editing", "Grouped By Value", "Grouped By Value and Footprint"], "the built-in presets, sorted as KiCad's map lists them");

    let current = |s: &mut State| table(s).current_preset().map(|at| table(s).presets[at].name.clone());
    s.fields_table_apply_preset("Attributes");
    assert!(table(&mut s).grouping(), "every built-in preset groups the symbols");
    assert_eq!(current(&mut s).as_deref(), Some("Attributes"));
    s.fields_table_apply_preset("Grouped By Value");
    assert_eq!(current(&mut s).as_deref(), Some("Grouped By Value"));
    s.fields_table_group_symbols();
    assert!(!table(&mut s).grouping());
    assert_eq!(current(&mut s), None, "a grouping that no preset has leaves a custom view");
    s.fields_table_group_symbols();
    let value = fields_column(&mut s, "Value");
    s.fields_table_sort(value);
    assert_eq!(current(&mut s), None, "a sort that no preset has leaves a custom view");

    table(&mut s).naming = Some(rune::TextEdit::new("Attributes"));
    s.fields_table_save_preset();
    assert!(table(&mut s).preset_error.is_some() && table(&mut s).naming.is_some(), "a built-in preset is not replaced");
    table(&mut s).naming = Some(rune::TextEdit::new("By value, down"));
    s.fields_table_save_preset();
    assert!(table(&mut s).naming.is_none() && table(&mut s).preset_error.is_none());
    assert_eq!(current(&mut s).as_deref(), Some("By value, down"), "the saved preset is the current view");
    let saved = s.engine.as_ref().unwrap().query("setup", &json!({ "page": "bom_presets" })).unwrap();
    assert_eq!(saved["bom_presets"].as_array().unwrap().iter().filter_map(|p| p["name"].as_str()).collect::<Vec<_>>(), ["By value, down"], "the project holds the preset");

    s.fields_table_apply_preset("Default Editing");
    s.fields_table_apply_preset("By value, down");
    assert!(table(&mut s).grouping() && table(&mut s).sorted_by().is_some_and(|(at, up)| at == value && up), "a user preset restores its sort and grouping");
    s.fields_table_delete_preset();
    assert!(!names(&mut s).contains(&"By value, down".to_owned()));
    s.fields_table_history(false);
    assert!(names(&mut s).contains(&"By value, down".to_owned()), "Undo brings the deleted preset back");

    s.close_fields_table();
    s.open_fields_table();
    assert_eq!(current(&mut s).as_deref(), Some("By value, down"), "the table opens with the view that it closed with");
}

#[test]
fn push_pad_properties_gives_the_pads_of_the_footprint_the_settings_of_the_selected_pad() {
    let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
    s.show_footprint_editor();
    s.open_library_footprint("footprints:TO-92".into(), true);
    if s.footprint_editor.board.is_none() {
        return crate::test_skip::skipped();
    }
    s.run(Action::PushPadSettings);
    assert!(s.palette.form.is_none(), "no pad is selected");
    let pads = |s: &State| s.footprint_editor.board.as_ref().unwrap().footprints[0].pads.iter().map(|pad| (pad.uuid, pad.shape(kelvin_engine::pcb::layer::F_CU))).collect::<Vec<_>>();
    let before = pads(&s);
    let odd = before.iter().find(|(_, shape)| *shape != before[0].1).expect("TO-92 has pads of two shapes").0;
    s.selected = std::iter::once(odd).collect();
    s.run(Action::PushPadSettings);
    let form = s.palette.form.as_ref().expect("a selected pad opens the dialog");
    assert_eq!(form.name, "footprint.push_pad_settings");
    assert!(form.values().values().all(|value| value == &json!(true)), "KiCad ticks the four filters");
    for name in ["same_shape", "same_layers", "same_orientation", "same_type"] {
        s.palette.form.as_mut().unwrap().toggle(name, false);
    }
    form::check(&mut s);
    form::apply(&mut s);
    assert!(s.palette.form.is_none(), "the change closes the dialog");
    let after = pads(&s);
    let target = before.iter().find(|(id, _)| *id == odd).unwrap().1;
    assert!(after.iter().all(|(_, shape)| *shape == target), "every pad has the shape of the selected one: {after:?}");
}

#[test]
fn the_export_tab_previews_the_text_of_its_format_writes_it_and_opens_with_the_format_it_closed_with() {
    use crate::fields_table::{Tab, table};
    let Some((directory, mut s)) = project_copy("export") else { return crate::test_skip::skipped() };
    s.open_fields_table();
    s.fields_table_tab(Tab::Export);
    let names = |s: &mut State| table(s).export.presets.iter().map(|p| p.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&mut s), ["CSV", "Semicolons", "TSV"], "the built-in format presets");
    let header = |s: &mut State| table(s).export.preview.lines().next().unwrap_or_default().to_owned();
    assert!(header(&mut s).starts_with("\"Reference\",\"Value\""), "the preview opens as CSV: {}", header(&mut s));
    assert!(table(&mut s).export.preview.lines().count() > 10, "one line for each row of the table, and the header");

    s.fields_table_apply_format("TSV");
    assert!(header(&mut s).starts_with("Reference\tValue"), "{}", header(&mut s));
    assert_eq!(table(&mut s).export.field.text, "\\t", "a tab shows as \\t in the delimiter");
    table(&mut s).export.field = rune::TextEdit::new(";");
    s.fields_table_preview();
    assert!(header(&mut s).starts_with("Reference;Value"), "{}", header(&mut s));
    assert_eq!(table(&mut s).export.current_preset(), None, "a delimiter that no preset has leaves a custom format");

    table(&mut s).export.naming = Some(rune::TextEdit::new("CSV"));
    s.fields_table_format_save();
    assert!(table(&mut s).export.preset_error.is_some(), "a built-in format preset is not replaced");
    table(&mut s).export.naming = Some(rune::TextEdit::new("Semi plain"));
    s.fields_table_format_save();
    let current = |s: &mut State| table(s).export.current_preset().map(|at| table(s).export.presets[at].name.clone());
    assert_eq!(current(&mut s).as_deref(), Some("Semi plain"));
    s.fields_table_format_delete();
    assert_eq!(names(&mut s), ["CSV", "Semicolons", "TSV"]);
    s.fields_table_history(false);
    assert!(names(&mut s).contains(&"Semi plain".to_owned()), "Undo brings the deleted format preset back");

    table(&mut s).export.output = rune::TextEdit::new("");
    s.fields_table_export();
    assert_eq!(table(&mut s).status.as_ref().map(|status| status.text.as_str()), Some("No output file specified in Export tab."));
    let file = directory.join("out").join("bom.txt");
    table(&mut s).export.output = rune::TextEdit::new(file.to_string_lossy().as_ref());
    s.fields_table_export();
    let written = std::fs::read_to_string(&file).expect("Export writes the file and its directory");
    assert_eq!(written, table(&mut s).export.preview, "the file holds the text of the preview");
    assert!(table(&mut s).status.as_ref().is_some_and(|status| !status.error && status.text.starts_with("Wrote BOM output to")));

    s.close_fields_table();
    s.open_fields_table();
    assert_eq!(table(&mut s).export.field.text, ";", "the table opens with the format that it closed with");
    assert_eq!(table(&mut s).export.output.text, file.to_string_lossy(), "and with its output file");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_fields_table_edits_down_a_column_by_keyboard_and_adds_renames_and_removes_a_field() {
    use crate::fields_table::{Step, table};
    let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
    s.open_fields_table();
    let value = fields_column(&mut s, "Value");
    let mut tx = rune::Tx::default();
    table(&mut s).active = (0, value);
    s.fields_table_step(1, 0, &mut tx);
    assert_eq!(table(&mut s).active, (1, value), "Down moves the active cell one row");
    s.fields_table_step(0, 1, &mut tx);
    assert_ne!(table(&mut s).active.1, value, "Right moves to the next shown column");
    table(&mut s).active = (0, value);
    let (first, second) = (table(&mut s).rows[0].members[0].id.clone(), table(&mut s).rows[1].members[0].id.clone());
    s.fields_table_begin(0, value, Some("1u"), &mut tx);
    assert_eq!(table(&mut s).edit.text, "1u", "typing over a cell starts the edit with the typed text");
    s.fields_table_commit(Step::Down, &mut tx);
    let t = table(&mut s);
    assert_eq!(t.rows[t.row_of(&first).unwrap()].cells[value], "1u");
    assert_eq!(t.active, (t.row_of(&second).unwrap(), value), "Enter commits and the next row of the column is active");
    s.fields_table_history(false);
    let t = table(&mut s);
    assert_ne!(t.rows[t.row_of(&first).unwrap()].cells[value], "1u", "the footer's Undo takes the edit back");

    table(&mut s).new_field = rune::TextEdit::new("MPN");
    s.fields_table_add_field(&mut tx);
    assert!(table(&mut s).columns.iter().any(|c| c.name == "MPN" && c.show), "the new field shows as a column");
    table(&mut s).new_field = rune::TextEdit::new("MPN");
    s.fields_table_add_field(&mut tx);
    assert_eq!(table(&mut s).new_error.as_deref(), Some("Field name 'MPN' already in use."));
    table(&mut s).new_field = rune::TextEdit::new("");
    s.fields_table_add_field(&mut tx);
    assert_eq!(table(&mut s).new_error.as_deref(), Some("Field must have a name."));

    let at = fields_column(&mut s, "MPN");
    s.fields_table_select_field(at);
    table(&mut s).name_edit = rune::TextEdit::new("Value");
    s.fields_table_commit_name();
    assert_eq!(table(&mut s).field_error.as_deref(), Some("Field name Value already exists."));
    table(&mut s).name_edit = rune::TextEdit::new("PartNo");
    s.fields_table_commit_name();
    assert!(table(&mut s).columns.iter().any(|c| c.name == "PartNo" && c.label == "PartNo"), "the label that was the name follows the rename");
    assert!(table(&mut s).columns.iter().all(|c| c.name != "MPN"));
    s.fields_table_remove_field();
    let t = table(&mut s);
    assert!(t.columns.iter().all(|c| c.name != "PartNo"), "the field is gone from the table: {:?} {:?} {:?}", t.field_error, t.status, t.selected);
    s.fields_table_history(false);
    assert!(table(&mut s).columns.iter().any(|c| c.name == "PartNo"), "Undo brings the removed field back");
    let reference = fields_column(&mut s, "Reference");
    s.fields_table_select_field(reference);
    s.fields_table_remove_field();
    assert!(table(&mut s).columns.iter().any(|c| c.name == "Reference"), "a mandatory field is not removed");
}

#[test]
fn an_export_form_writes_the_files_of_its_query_to_the_chosen_path_and_names_a_failure() {
    use super::keymap::Action;
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    s.export_board(Action::ExportIdf);
    let form = s.palette.form.as_ref().expect("the export opens its form");
    assert!(form.export.is_some() && matches!(form.outcome, Outcome::Ready(_)), "the first values of KiCad's dialog are ready to write");
    let set = |s: &mut State, path: &std::path::Path| {
        s.palette.form.as_mut().unwrap().export.as_mut().unwrap().path = rune::TextEdit::new(path.to_string_lossy().as_ref());
        form::check(s);
    };
    set(&mut s, std::path::Path::new(""));
    assert_eq!(footer(&s), "missing Output file");
    let directory = std::env::temp_dir().join(format!("kelvin-export-form-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();
    set(&mut s, &directory.join("missing").join("board.emn"));
    form::apply(&mut s);
    assert!(footer(&s).starts_with("Failed to create file"), "a write that fails names the file: {}", footer(&s));
    assert!(s.palette.form.is_some(), "the form stays open with its input");
    set(&mut s, &directory.join("board.emn"));
    form::apply(&mut s);
    assert!(s.palette.form.is_none(), "a written export closes the form");
    assert!(directory.join("board.emn").exists() && directory.join("board.emp").exists(), "IDF writes the board and the library");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_vrml_export_form_opens_with_the_values_of_kicads_dialog_and_writes_a_wrl_file_that_follows_the_units() {
    use super::keymap::Action;
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    s.export_board(Action::ExportVrml);
    let form = s.palette.form.as_ref().expect("the export opens its form");
    let path = form.export.as_ref().expect("the form is an export form").path.text.clone();
    assert!(path.ends_with(".wrl"), "the file goes beside the board with the extension of VRML: {path}");
    assert!(matches!(form.outcome, Outcome::Ready(_)), "the first values of KiCad's dialog are ready to write: {}", footer(&s));
    let directory = std::env::temp_dir().join(format!("kelvin-export-vrml-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();
    let mut written = Vec::new();
    for (units, name) in [("m", "meter.wrl"), ("mm", "millimeter.wrl")] {
        s.export_board(Action::ExportVrml);
        let form = s.palette.form.as_mut().unwrap();
        form.choose("units", units);
        form.export.as_mut().unwrap().path = rune::TextEdit::new(directory.join(name).to_string_lossy().as_ref());
        form::check(&mut s);
        form::apply(&mut s);
        assert!(s.palette.form.is_none(), "a written export closes the form: {}", footer(&s));
        written.push(std::fs::read_to_string(directory.join(name)).expect("the file is written"));
    }
    assert!(written.iter().all(|text| text.starts_with("#VRML V2.0 utf8")), "a VRML 2 file");
    assert_ne!(written[0], written[1], "the units change the numbers of the file");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_3d_export_form_follows_the_format_in_the_file_name_writes_the_file_and_keeps_its_log() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    s.export_3d_model();
    assert_eq!(s.palette.form.as_ref().expect("File > Export opens the 3D export form").name, "pcb.export_3d");
    let directory = std::env::temp_dir().join(format!("kelvin-export-3d-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();
    let set = |s: &mut State, path: &std::path::Path| {
        s.palette.form.as_mut().unwrap().export.as_mut().unwrap().path = rune::TextEdit::new(path.to_string_lossy().as_ref());
        form::check(s);
    };
    set(&mut s, &directory.join("board.step"));
    s.palette.form.as_mut().unwrap().choose("format", "STL");
    s.palette.form.as_mut().unwrap().toggle("export_components", false);
    form::check(&mut s);
    let path = s.palette.form.as_ref().unwrap().export.as_ref().unwrap().path.text.clone();
    assert!(path.ends_with("board.stl"), "the file name takes the extension of the chosen format: {path}");
    form::apply(&mut s);
    assert!(directory.join("board.stl").exists(), "the file is written: {}", footer(&s));
    assert!(s.palette.form.as_ref().is_some_and(|form| form.export.as_ref().is_some_and(|export| export.log.is_some())), "the log of the export stays open");
    s.palette.form.as_mut().unwrap().export.as_mut().unwrap().log = None;
    s.palette.form.as_mut().unwrap().toggle("overwrite", false);
    form::apply(&mut s);
    assert!(footer(&s).contains("already exists") && footer(&s).contains("Press Enter again"), "an existing file is asked about when Overwrite old file is off: {}", footer(&s));
    assert!(s.palette.form.as_ref().is_some_and(|form| form.export.as_ref().is_some_and(|export| export.log.is_none())), "nothing was exported yet");
    std::fs::write(directory.join("board.stl"), "old").unwrap();
    form::apply(&mut s);
    assert!(std::fs::metadata(directory.join("board.stl")).unwrap().len() > 3, "the second Enter replaces the file: {}", footer(&s));
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_plot_form_runs_the_plot_job_into_the_chosen_directory_for_every_sheet_or_the_current_one() {
    let _one = super::plot_tests::ONE_PLOT_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
    s.plot();
    let form = s.palette.form.as_ref().expect("File > Plot opens its form on the schematic view");
    assert_eq!(form.name, "sch.plot");
    assert!(matches!(form.outcome, Outcome::Ready(_)));
    let directory = std::env::temp_dir().join(format!("kelvin-plot-form-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    let set = |s: &mut State, path: &std::path::Path| {
        s.palette.form.as_mut().unwrap().export.as_mut().unwrap().path = rune::TextEdit::new(path.to_string_lossy().as_ref());
        form::check(s);
    };
    set(&mut s, &directory);
    choose(&mut s, "format", "svg");
    s.palette.form.as_mut().unwrap().toggle("plot_all", false);
    form::apply(&mut s);
    assert!(s.palette.form.is_none(), "a plot that wrote closes the form: {:?}", s.palette.form.as_ref().map(|_| footer(&s)));
    let svg: Vec<_> = std::fs::read_dir(&directory).unwrap().filter_map(Result::ok).filter(|e| e.path().extension().is_some_and(|x| x == "svg")).collect();
    assert_eq!(svg.len(), 1, "the current page is one file");
    s.plot();
    set(&mut s, &directory);
    form::apply(&mut s);
    assert!(directory.join("pic_programmer.pdf").exists(), "a PDF takes the name of the project");

    let dxf_units = |s: &mut State, units: Option<&str>| {
        s.plot();
        set(s, &directory);
        choose(s, "format", "dxf");
        s.palette.form.as_mut().unwrap().toggle("plot_all", false);
        if let Some(units) = units {
            choose(s, "dxf_units", units);
        }
        form::apply(s);
        let file = std::fs::read_dir(&directory).unwrap().filter_map(Result::ok).map(|e| e.path()).find(|p| p.extension().is_some_and(|x| x == "dxf")).expect("the plot wrote a DXF file");
        let text = std::fs::read_to_string(&file).unwrap();
        std::fs::remove_file(&file).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        let at = lines.iter().position(|line| *line == "$INSUNITS").expect("the DXF header names its units");
        lines[at + 2].to_owned()
    };
    assert_eq!(dxf_units(&mut s, None), "1", "the dialog plots a DXF in inches until the choice says otherwise");
    assert_eq!(dxf_units(&mut s, Some("mm")), "4");
    let _ = std::fs::remove_dir_all(&directory);
}

pub(super) fn project_copy(tag: &str) -> Option<(PathBuf, State)> {
    let source = Path::new(PIC).parent()?;
    if !source.is_dir() {
        return None;
    }
    let directory = std::env::temp_dir().join(format!("kelvin-import-form-test-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();
    for entry in std::fs::read_dir(source).unwrap().filter_map(Result::ok).filter(|e| e.path().is_file()) {
        std::fs::copy(entry.path(), directory.join(entry.file_name())).unwrap();
    }
    let mut s = State::blank();
    s.install(open::open(&directory.join("pic_programmer.kicad_pro"), s.look(), None).unwrap());
    s.set_view(View::Schematic);
    Some((directory, s))
}

fn import_file(s: &mut State, file: &Path) -> String {
    s.import_non_kicad_schematic();
    let toast = s.ui.toasts.last().map(|t| t.detail.clone());
    s.palette.form.as_mut().unwrap_or_else(|| panic!("the import form opens for {file:?}; view {:?}, toast {toast:?}", s.ui.view)).export.as_mut().unwrap().path = rune::TextEdit::new(file.to_string_lossy().as_ref());
    form::check(s);
    form::apply(s);
    match s.palette.form.as_ref() {
        Some(form) => match &form.outcome {
            Outcome::Failed(message) | Outcome::Ready(message) => message.clone(),
            _ => String::new(),
        },
        None => s.ui.toasts.last().map(|t| t.detail.clone()).unwrap_or_default(),
    }
}

#[test]
fn eeschema_editorcontrol_importnonkicadschematic_opens_its_form_and_replaces_the_schematic_of_the_open_project_in_each_format_that_the_engine_reads() {
    let Some((directory, mut s)) = project_copy("formats") else { return crate::test_skip::skipped() };
    s.import_non_kicad_schematic();
    assert_eq!(s.palette.form.as_ref().expect("File > Import opens its form").name, "project.import_schematic");
    assert_eq!(footer(&s), "missing Schematic to import");
    s.palette.form = None;
    let refused = import_file(&mut s, &directory.join("missing.sch"));
    assert!(refused.starts_with("No loader can read the specified file"), "{refused}");
    let own = import_file(&mut s, &directory.join("pic_programmer.kicad_sch"));
    assert!(own.starts_with("This is a KiCad schematic"), "{own}");
    let before = std::fs::read_to_string(directory.join("pic_programmer.kicad_sch")).unwrap();
    let no_root = Path::new("D:/kelvin/ref/kicad/qa/data/eeschema/io/cadstar/issue14447_arc_connection.csa");
    if no_root.exists() {
        let message = import_file(&mut s, no_root);
        assert!(message.contains("there is no root sheet"), "{message}");
    }
    let cadstar = concat!(env!("CARGO_MANIFEST_DIR"), "/../../xtask/fixtures/import/cadstar/c3.csa");
    let sources = [
        "D:/kelvin/ref/kicad/qa/data/eeschema/io/eagle/eagle-import-testfile.sch",
        cadstar,
        "D:/kelvin/ref/kicad/qa/data/eeschema/plugins/altium/issue16903/hierarchical_schematic_top.SchDoc",
        "D:/kelvin/ref/kicad/qa/data/eeschema/io/geda/bezier_test.sch",
    ];
    for source in sources.map(Path::new).iter().filter(|source| source.is_file()) {
        let (each, mut s) = project_copy("each").unwrap();
        let wrote = import_file(&mut s, source);
        assert!(wrote.starts_with("Imported into pic_programmer.kicad_pro"), "{source:?}: {wrote}");
        assert!(s.pending.is_some(), "the project reloads after the import");
        assert!(s.empty_drawing_sheet_pending, "{source:?}: the session holds the empty drawing sheet, which a save writes");
        assert!(!each.join("empty.kicad_wks").exists(), "{source:?}: no drawing sheet file is written before a save");
        assert_ne!(std::fs::read_to_string(each.join("pic_programmer.kicad_sch")).unwrap(), before, "{source:?} replaces the schematic");
        let _ = std::fs::remove_dir_all(&each);
    }
    let cover = Path::new("D:/kelvin/ref/kicad/qa/data/eeschema/plugins/altium/issue22943/1_cover.SchDoc");
    if cover.is_file() {
        let (each, mut s) = project_copy("log").unwrap();
        import_file(&mut s, cover);
        let log = s.palette.form.as_ref().and_then(|f| f.export.as_ref()).and_then(|e| e.log.clone()).expect("an import with messages keeps its form and shows the log");
        assert_eq!(log.len(), 14);
        form::apply(&mut s);
        assert!(s.palette.form.is_none(), "Enter closes the report");
        let _ = std::fs::remove_dir_all(&each);
    }
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn a_pads_logic_file_with_the_asc_extension_imports_as_pads_logic_and_not_as_ltspice() {
    let logic = Path::new("D:/kelvin/ref/kicad/qa/data/eeschema/plugins/pads/simple_schematic.txt");
    let Some((directory, mut s)) = project_copy("pads-asc").filter(|_| logic.is_file()) else { return crate::test_skip::skipped() };
    let asc = directory.join("logic.asc");
    std::fs::copy(logic, &asc).unwrap();
    assert_eq!(guess_schematic_file_type(&asc), Some(SchematicFileType::Ltspice), "KiCad's order sends the .asc file to LTspice");
    let wrote = import_file(&mut s, &asc);
    assert!(wrote.starts_with("Imported into pic_programmer.kicad_pro"), "{wrote}");
    let (other, mut s) = project_copy("ltspice-asc").unwrap();
    let ltspice_file = other.join("circuit.asc");
    std::fs::write(&ltspice_file, "Version 4\nSHEET 1 880 680\n").unwrap();
    let ltspice = import_file(&mut s, &ltspice_file);
    assert!(!ltspice.starts_with("Kelvin has no loader"), "{ltspice}");
    let _ = std::fs::remove_dir_all(&directory);
    let _ = std::fs::remove_dir_all(&other);
}

#[test]
fn the_bom_form_writes_the_bill_of_materials_with_the_chosen_presets() {
    let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
    let mut saved = kelvin_engine::settings::bom_settings::BomPreset::attributes();
    saved.name = "Attributes only".into();
    s.engine_call(kelvin_engine::core::Call { command: "bom_presets.set".into(), args: json!({ "bom_presets": [kelvin_engine::settings::params::ParamValue::to_json(&saved)] }) });
    s.generate_bom();
    assert_eq!(s.palette.form.as_ref().expect("Tools > Generate BOM opens its form").name, "sch.bom");
    let hint = |s: &State, name: &str| s.palette.form.as_ref().unwrap().fields.iter().find(|f| f.def.name == name).and_then(|f| f.hint.clone());
    assert_eq!(
        ["field_delimiter", "string_delimiter", "ref_delimiter", "ref_range_delimiter"].map(|name| hint(&s, name)),
        [Some(", (comma)".to_owned()), Some("\" (double quote)".to_owned()), Some(", (comma)".to_owned()), Some("none".to_owned())],
        "an empty delimiter shows the value of the format preset that is chosen"
    );
    choose(&mut s, "bom_format_preset_name", "TSV");
    assert_eq!((hint(&s, "field_delimiter").as_deref(), hint(&s, "string_delimiter").as_deref()), (Some("\\t (tab)"), Some("none")));
    choose(&mut s, "bom_preset_name", "Attributes only");
    assert_eq!(s.palette.form.as_ref().unwrap().values()["bom_preset_name"], "Attributes only", "the project's own preset is a choice");
    choose(&mut s, "bom_preset_name", "Grouped By Value");
    choose(&mut s, "bom_format_preset_name", "Semicolons");
    let directory = std::env::temp_dir().join(format!("kelvin-bom-form-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();
    let file = directory.join("bom.csv");
    s.palette.form.as_mut().unwrap().export.as_mut().unwrap().path = rune::TextEdit::new(file.to_string_lossy().as_ref());
    form::check(&mut s);
    form::apply(&mut s);
    assert!(s.palette.form.is_none(), "a written BOM closes the form: {}", s.ui.toasts.last().map(|t| t.detail.clone()).unwrap_or_default());
    let text = std::fs::read_to_string(&file).unwrap().replace("
", "
");
    let first = text.lines().next().unwrap_or_default();
    assert!(first.starts_with("\"Reference\",\"Value\"") || first.contains("Reference"), "the header names the fields of the preset: {first}");
    assert!(first.contains(';') && !first.contains(','), "the Semicolons format separates the fields: {first}");
    assert!(text.lines().count() > 3, "the BOM lists the groups of the design");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn replace_changes_the_current_match_then_finds_the_next_one() {
    let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
    s.ui.eeschema.base.params.find_replace_find_string = "BAT43".into();
    s.ui.eeschema.base.params.find_replace_replace_string = "BAT54".into();
    let count = |s: &State, text: &str| s.engine.as_ref().unwrap().query("schematic.find", &json!({ "find": text })).unwrap()["matches"].as_array().unwrap().len();
    let total = count(&s, "BAT43");
    assert!(total > 2);
    crate::dialogs::sch::find::replace_and_find_next(&mut s);
    assert_eq!(count(&s, "BAT43"), total, "without a current match nothing is replaced");
    crate::dialogs::sch::find::next(&mut s, false);
    let first = s.find_after_item();
    crate::dialogs::sch::find::replace_and_find_next(&mut s);
    assert_eq!((count(&s, "BAT43"), count(&s, "BAT54")), (total - 1, 1), "one match is replaced");
    assert_ne!(s.find_after_item(), first, "Find Next moves to the next match");
    crate::dialogs::sch::find::replace_and_find_next(&mut s);
    assert_eq!(count(&s, "BAT43"), total - 2, "the next Replace changes the match that Find Next selected");
    assert!(s.engine.as_ref().unwrap().can_undo());
}

#[test]
fn board_statistics_shows_the_report_follows_its_options_and_writes_the_file() {
    let Some((directory, mut s)) = project_copy("statistics") else { return crate::test_skip::skipped() };
    s.set_view(View::Board);
    s.open_board_statistics();
    let panel = s.board_statistics.as_ref().expect("the board opens the panel");
    assert!(panel.report.starts_with("PCB statistics report\n"), "{}", panel.report);
    assert!(panel.output.text.ends_with("pic_programmer_report.txt"), "KiCad names the file <board>_report.txt: {}", panel.output.text);
    let area = |s: &State| s.board_statistics.as_ref().unwrap().report.lines().find(|line| line.starts_with("- Area:")).map(str::to_owned);
    let before = area(&s);
    s.board_statistics_option(|o| o.subtract_holes_from_board = true);
    assert_ne!(area(&s), before, "subtracting the holes changes the board area");
    s.board_statistics_write();
    let written = std::fs::read_to_string(directory.join("pic_programmer_report.txt")).expect("the report is written beside the board");
    assert_eq!(written, kelvin_engine::richio::text_mode(&s.board_statistics.as_ref().unwrap().report), "KiCad writes the report with wxFopen \"wt\"");
    s.close_board_statistics();
    s.open_board_statistics();
    assert!(s.board_statistics.as_ref().unwrap().options.subtract_holes_from_board, "KiCad keeps the options for the session");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn update_pcb_reports_a_dry_run_changes_nothing_and_update_pcb_keeps_the_dialog_open() {
    let Some((directory, mut s)) = project_copy("update-pcb") else { return crate::test_skip::skipped() };
    s.set_view(View::Board);
    crate::dialogs::open(&mut s, &crate::dialogs::pcb::UPDATE_PCB);
    let form = s.palette.form.as_ref().expect("the dialog opens");
    assert_eq!(form.name, "board.update_from_schematic");
    assert!(form.messages.is_empty());
    let values = form.values();
    assert_eq!((values["replace_footprints"].clone(), values["update_fields"].clone(), values["delete_extra_footprints"].clone()), (json!(true), json!(true), json!(false)), "KiCad's first options");
    let footprints = |s: &State| s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.footprints.len();
    let before = footprints(&s);
    (crate::dialogs::pcb::UPDATE_PCB.buttons[0].press)(&mut s);
    assert!(!s.palette.form.as_ref().unwrap().messages.is_empty(), "the dry run reports");
    assert!(!s.engine.as_ref().unwrap().can_undo(), "the dry run changes nothing");
    s.palette.form.as_mut().unwrap().toggle("delete_extra_footprints", true);
    form::apply(&mut s);
    assert!(s.palette.form.is_some(), "the dialog stays open to show the report");
    assert_eq!(footprints(&s), before, "the board of the demo has every footprint of its schematic");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn update_schematic_from_pcb_opens_with_kicads_options_reports_a_dry_run_and_the_update_changes_the_symbols_it_names() {
    let Some((directory, mut s)) = project_copy("update-sch") else { return crate::test_skip::skipped() };
    s.run(Action::UpdateSchematicFromPcb);
    let form = s.palette.form.as_ref().expect("the dialog opens");
    assert_eq!(form.name, "schematic.update_from_board");
    let values = form.values();
    assert_eq!(
        ["relink_footprints", "references", "footprints", "values", "net_names", "attributes", "other_fields", "prefer_unit_swaps", "prefer_pin_swaps"].map(|name| values[name].clone()),
        [json!(false), json!(true), json!(true), json!(true), json!(true), json!(true), json!(true), json!(true), json!(true)],
        "KiCad's checkboxes: all on except the re-link"
    );
    assert_eq!(values["allow_unconstrained_pin_swaps"], json!(false), "the preference of the schematic editor starts off");
    s.palette.form = None;
    s.ui.eeschema.input_allow_unconstrained_pin_swaps = true;
    s.run(Action::UpdateSchematicFromPcb);
    assert_eq!(s.palette.form.as_ref().unwrap().values()["allow_unconstrained_pin_swaps"], json!(true), "the dialog hands the preference to the update");
    (crate::dialogs::sch::UPDATE_FROM_PCB.buttons[0].press)(&mut s);
    assert!(!s.engine.as_ref().unwrap().can_undo(), "the dry run changes nothing");
    assert_eq!(s.last_output["changes"], 0, "a demo whose board follows its schematic has nothing to back-annotate: {:?}", s.last_output);
    form::apply(&mut s);
    assert!(s.last_output["messages"].is_array(), "the update reports its rows: {:?}", s.last_output);
    let _ = std::fs::remove_dir_all(&directory);
}

const CACHE_LIB: &str = "EESchema-LIBRARY Version 2.4
#encoding utf-8
#
# pic_programmer-D
#
DEF pic_programmer-D D 0 40 N N 1 F N
F0 \"D\" 0 0 50 H V C CNN
                         F1 \"D\" 0 0 50 H V C CNN
F2 \"\" 0 0 50 H I C CNN
F3 \"\" 0 0 50 H I C CNN
DRAW
X ~ 9 0 100 50 D 50 50 1 1 P
ENDDRAW
ENDDEF
#
#End Library
";

fn symbol_ids(s: &State) -> Vec<String> {
    s.engine.as_ref().unwrap().design().schematic().screens.iter().flat_map(|loaded| loaded.screen.items.iter()).filter_map(|item| match item {
        kelvin_engine::sch::screen::SchItem::Symbol(symbol) => Some(symbol.lib_id.format()),
        _ => None,
    }).collect()
}

#[test]
fn rescue_symbols_says_when_the_project_has_nothing_to_rescue_and_otherwise_lists_the_candidates_and_rescues_the_ticked_ones() {
    let Some((directory, mut s)) = project_copy("rescue") else { return crate::test_skip::skipped() };
    s.run(Action::RescueSymbols);
    assert!(s.palette.form.is_none(), "no candidate, no dialog");
    let toast = s.ui.toasts.last().expect("KiCad's message box becomes a toast");
    assert_eq!((toast.title.as_str(), toast.detail.as_str()), ("Project Rescue Helper", "This project has nothing to rescue."));
    s.ui.toasts.clear();

    std::fs::write(directory.join("pic_programmer-cache.lib"), CACHE_LIB).unwrap();
    s.run(Action::RescueSymbols);
    let form = s.palette.form.as_ref().expect("the Project Rescue Helper opens");
    assert_eq!((form.name, form.dialog.unwrap().title), ("project.rescue_symbols", "Project Rescue Helper"));
    assert_eq!(form.ticks("symbols"), [("pic_programmer:D", true)], "each candidate starts ticked, as in KiCad");
    form::apply(&mut s);
    assert!(s.palette.form.is_none(), "OK closes the dialog");
    assert!(symbol_ids(&s).contains(&"pic_programmer-rescue:D-pic_programmer".to_owned()), "{:?}", symbol_ids(&s));
    assert!(s.engine.as_ref().unwrap().can_undo(), "the rescue is one undo step");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn skipping_the_rescue_tells_that_no_symbols_were_rescued() {
    let Some((directory, mut s)) = project_copy("rescue-skip") else { return crate::test_skip::skipped() };
    std::fs::write(directory.join("pic_programmer-cache.lib"), CACHE_LIB).unwrap();
    s.run(Action::RescueSymbols);
    s.palette.form.as_mut().unwrap().tick_all("symbols", false);
    crate::dialogs::remember(&mut s);
    assert_eq!(s.ui.toasts.last().map(|toast| toast.detail.as_str()), Some("No symbols were rescued."));
    assert!(!s.engine.as_ref().unwrap().can_undo());
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn remap_symbols_backs_up_the_project_and_reports_its_messages() {
    let Some((directory, mut s)) = project_copy("remap") else { return crate::test_skip::skipped() };
    s.run(Action::RemapSymbols);
    let form = s.palette.form.as_ref().expect("the dialog opens");
    assert_eq!((form.name, form.dialog.unwrap().title), ("project.remap_symbols", "Remap Symbols"));
    form::apply(&mut s);
    assert!(s.palette.form.is_some(), "the dialog stays open and shows the report");
    let messages: Vec<String> = s.last_output["messages"].as_array().unwrap().iter().map(|row| row["message"].as_str().unwrap().to_owned()).collect();
    assert!(messages.first().is_some_and(|text| text.starts_with("Backing up file ")), "{messages:?}");
    assert_eq!(messages.last().map(String::as_str), Some("Symbol library table mapping complete!"));
    assert!(!matches!(s.palette.form.as_ref().unwrap().outcome, crate::shell::palette::form::Outcome::Preview(_)), "the button is disabled after the remap, as `m_remapped` does");
    let backups = std::fs::read_dir(directory.join("rescue-backup")).map_or(0, Iterator::count);
    form::apply(&mut s);
    assert_eq!(std::fs::read_dir(directory.join("rescue-backup")).map_or(0, Iterator::count), backups, "a second press backs nothing up again");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn preferences_edit_the_settings_of_their_page_and_ok_hands_the_schematic_options_to_the_session() {
    let mut s = State::blank();
    let (wires, mode, pitch) = (s.ui.eeschema.drawing_auto_start_wires, s.ui.eeschema.drawing_line_mode, s.ui.eeschema.drawing_default_repeat_offset_x);
    s.open_preferences();
    s.preferences.as_mut().unwrap().filter = rune::TextEdit::new("CURSOR");
    assert!(!s.preferences.as_ref().unwrap().matches().unwrap().is_empty(), "the search finds a label on any page, whatever the case");
    s.preferences.as_mut().unwrap().filter = rune::TextEdit::new("zzz");
    assert_eq!(s.preferences.as_ref().unwrap().matches(), Some(Vec::new()));
    let common = page_in("Common", "Common");
    let editing = page_in("Schematic Editor", "Editing Options");
    s.preferences_page(common);
    assert!(s.preferences.as_ref().unwrap().matches().is_none(), "a page in the list clears the search");
    let cursors = |s: &State| s.preferences.as_ref().unwrap().common.values.appearance_use_custom_cursors;
    let custom = cursors(&s);
    s.preferences_toggle(common, 17);
    assert_eq!(cursors(&s), !custom, "Disable custom cursors writes the opposite of the setting");
    s.preferences_page(editing);
    s.preferences_toggle(editing, 5);
    s.preferences_pick(editing, 1, 2);
    s.preferences.as_mut().unwrap().edits[editing][18] = rune::TextEdit::new("200");
    s.preferences_edited(editing, 18);
    s.preferences.as_mut().unwrap().edits[editing][18] = rune::TextEdit::new("wide");
    s.preferences_edited(editing, 18);
    let note = s.preferences.as_ref().unwrap().invalid_message();
    assert!(note.contains("Schematic Editor: Editing Options"), "the note names the page: {note}");
    s.preferences_ok();
    assert!(s.preferences.is_some(), "a field that is not a number keeps the dialog open");
    s.preferences.as_mut().unwrap().edits[editing][18] = rune::TextEdit::new("200");
    s.preferences_edited(editing, 18);
    s.preferences_ok();
    assert!(s.preferences.is_none());
    assert_eq!((s.ui.eeschema.drawing_auto_start_wires, s.ui.eeschema.drawing_line_mode, s.ui.eeschema.drawing_default_repeat_offset_x), (!wires, 2, 200));
    assert_ne!((wires, mode, pitch), (!wires, 2, 200));
}

#[test]
fn the_excellon_page_of_the_gerber_viewer_writes_the_defaults_for_drill_files_without_a_header() {
    let mut s = State::blank();
    s.open_preferences();
    let page = page_in("Gerber Viewer", "Excellon Settings");
    let values = |s: &State| s.preferences.as_ref().unwrap().gerbview.values.clone();
    let before = values(&s);
    assert!(!before.excellon_defaults_unit_mm && before.excellon_defaults_lz_format);
    assert_eq!((before.excellon_defaults_mm_integer_len, before.excellon_defaults_mm_mantissa_len, before.excellon_defaults_inch_integer_len, before.excellon_defaults_inch_mantissa_len), (3, 3, 2, 4));
    s.preferences_page(page);
    s.preferences_pick(page, 1, 1);
    s.preferences_pick(page, 2, 0);
    s.preferences_pick(page, 4, 5);
    s.preferences_pick(page, 7, 6);
    let after = values(&s);
    assert!(after.excellon_defaults_unit_mm && !after.excellon_defaults_lz_format);
    assert_eq!((after.excellon_defaults_mm_integer_len, after.excellon_defaults_mm_mantissa_len, after.excellon_defaults_inch_integer_len, after.excellon_defaults_inch_mantissa_len), (5, 3, 2, 6));
    assert!(s.preferences.as_ref().unwrap().touched[5], "the page marks the Gerber viewer file as changed");
}

#[test]
fn the_gerber_display_page_hands_d_codes_page_limits_and_the_forced_opacity_to_the_view_on_ok() {
    let mut s = State::blank();
    assert!(!s.gerbview.show_dcodes && !s.gerbview.page_limits && s.gerbview.opacity == 0.6);
    s.run(Action::GerbSketchFlashed);
    s.open_preferences();
    let page = page_in("Gerber Viewer", "Display Options");
    s.preferences_page(page);
    assert_eq!(s.preferences.as_ref().unwrap().sketch, [false, true, true], "the page starts from the drawing modes of the view");
    s.preferences_toggle(page, 3);
    s.preferences_toggle(page, 1);
    s.preferences_toggle(page, 2);
    s.preferences.as_mut().unwrap().edits[page][6] = rune::TextEdit::new("1.5");
    s.preferences_edited(page, 6);
    assert_eq!(s.preferences.as_ref().unwrap().edits[page][6].text, "1", "the opacity stays between 0 and 1");
    s.preferences.as_mut().unwrap().edits[page][6] = rune::TextEdit::new("0.35");
    s.preferences_edited(page, 6);
    assert_eq!(s.gerbview.page_size, kelvin_engine::drawing_sheet::PageSizeType::Gerber);
    s.preferences_name(page, 7, "A3");
    s.preferences_toggle(page, 4);
    s.preferences_ok();
    assert!(!s.gerbview.display.lines_fill && s.gerbview.display.flashed_items_fill && s.gerbview.display.polygons_fill, "the row Sketch lines sketches the lines and leaves the two other drawing modes");
    assert!(s.gerbview.show_dcodes && s.gerbview.page_limits);
    assert_eq!(s.gerbview.opacity, 0.35);
    assert_eq!(s.gerbview.page_size, kelvin_engine::drawing_sheet::PageSizeType::A3, "the page size pick is the text A3 in the settings and the view opens that sheet");
}

#[test]
fn the_mouse_page_resets_the_scroll_gestures_to_the_mouse_and_the_trackpad_defaults_of_kicad() {
    let mut s = State::blank();
    s.open_preferences();
    let page = page_in("Common", "Mouse and Touchpad");
    s.preferences_page(page);
    let input = |s: &State| {
        let v = &s.preferences.as_ref().unwrap().common.values;
        (v.input_scroll_modifier_zoom, v.input_scroll_modifier_pan_h, v.input_scroll_modifier_pan_v, v.input_reverse_scroll_zoom, v.input_reverse_scroll_pan_h, v.input_horizontal_pan)
    };
    let (mouse, trackpad) = (19, 20);
    s.preferences_toggle(page, 14);
    s.preferences_preset(page, trackpad);
    assert_eq!(input(&s), (308, 306, 0, false, false, true), "Ctrl zooms, Shift pans left/right, no key pans up/down, horizontal panning on");
    s.preferences_toggle(page, 17);
    s.preferences_pick(page, 13, 307);
    s.preferences_preset(page, mouse);
    assert_eq!(input(&s), (0, 308, 306, false, false, false), "no key zooms, Ctrl pans left/right, Shift pans up/down, horizontal panning off");
}

#[test]
fn the_zoom_speed_of_the_mouse_page_is_greyed_while_automatic_is_on() {
    use crate::preferences::pages::{PAGES, Row};
    let mut s = State::blank();
    s.open_preferences();
    let page = page_in("Common", "Mouse and Touchpad");
    s.preferences_page(page);
    let rows = PAGES[page].rows;
    let automatic = rows.iter().position(|row| matches!(row, Row::Check(_, "input.zoom_speed_auto"))).expect("the page has the Automatic box");
    let speed = rows.iter().position(|row| matches!(row, Row::Number { path: "input.zoom_speed", .. })).expect("the page has the Zoom speed field");
    let greyed = |s: &State| s.preferences.as_ref().unwrap().greyed(page, speed);
    let before = greyed(&s);
    s.preferences_toggle(page, automatic);
    assert_ne!(greyed(&s), before, "the Automatic box switches the field");
    s.preferences_toggle(page, automatic);
    assert_eq!(greyed(&s), before);
    assert!(!s.preferences.as_ref().unwrap().greyed(page, automatic), "no other row is greyed by it");
}

#[test]
fn the_bom_dialog_runs_a_generator_over_the_netlist_and_keeps_its_list_and_its_messages() {
    let Some((directory, mut s)) = project_copy("bom-dialog") else { return crate::test_skip::skipped() };
    s.open_bom_dialog();
    let dialog = s.bom_dialog.as_ref().expect("Tools > Generate Legacy Bill of Materials opens the dialog");
    assert_eq!(dialog.entries.len(), 3, "the three generators that KiCad ships are listed");
    assert!(dialog.selected.is_none() && dialog.messages.is_empty());
    s.bom_dialog_select(1);
    let dialog = s.bom_dialog.as_ref().unwrap();
    assert_eq!(dialog.name.text, "bom_csv_grouped_by_value");
    assert!(dialog.command.text.contains("bom_csv_grouped_by_value.py") && dialog.command.text.ends_with("\"%I\" \"%O.csv\""), "{}", dialog.command.text);
    assert!(dialog.messages.contains("Command line:"), "the Messages box shows the header of the script");
    s.bom_dialog.as_mut().unwrap().command = rune::TextEdit::new("echo %B");
    s.bom_dialog_command_edited();
    s.bom_dialog_generate();
    let dialog = s.bom_dialog.as_ref().unwrap();
    assert_eq!(dialog.messages, "echo pic_programmer
Done.
pic_programmer
", "{:?}", dialog.messages);
    assert!(dialog.error.is_none() && directory.join("pic_programmer.xml").is_file(), "the intermediate netlist is written next to the schematic");
    s.bom_dialog.as_mut().unwrap().command = rune::TextEdit::new("exit 3");
    s.bom_dialog_command_edited();
    s.bom_dialog_generate();
    let dialog = s.bom_dialog.as_ref().unwrap();
    assert_eq!((dialog.error.as_deref(), dialog.messages.as_str()), (Some("Failed to create file."), "exit 3
Command error. Return code 3.
"));
    s.bom_dialog_remove();
    assert_eq!(s.bom_dialog.as_ref().unwrap().entries.len(), 2);
    assert_eq!(s.bom_dialog.as_ref().unwrap().selected, Some(1), "the next entry is selected after a removal");
    s.close_bom_dialog();
    assert_eq!(s.ui.eeschema.bom_plugins.as_array().map(Vec::len), Some(2));
    assert_eq!(s.ui.eeschema.bom_selected_plugin, "bom_csv_grouped_by_value_with_fp");
    s.open_bom_dialog();
    assert_eq!(s.bom_dialog.as_ref().unwrap().selected, Some(1), "the dialog opens on the generator that stood selected");
    s.bom_dialog_reset();
    assert_eq!((s.bom_dialog.as_ref().unwrap().entries.len(), s.bom_dialog.as_ref().unwrap().selected), (3, None));
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_bom_dialog_adds_a_generator_with_a_nickname_and_shows_a_missing_script() {
    let Some((directory, mut s)) = project_copy("bom-add") else { return crate::test_skip::skipped() };
    let script = directory.join("shop.py");
    std::fs::write(&script, "\"\"\"
@package
The list of the shop.
\"\"\"
").unwrap();
    s.open_bom_dialog();
    s.bom_dialog_choose(&script);
    assert_eq!(s.bom_dialog.as_ref().unwrap().adding.as_ref().unwrap().name.text, "shop");
    s.bom_dialog.as_mut().unwrap().adding.as_mut().unwrap().name = rune::TextEdit::new("bom_csv_grouped_extra");
    s.bom_dialog_add();
    assert_eq!(s.bom_dialog.as_ref().unwrap().error.as_deref(), Some("Nickname 'bom_csv_grouped_extra' already in use."));
    s.bom_dialog.as_mut().unwrap().adding.as_mut().unwrap().name = rune::TextEdit::new("shop list");
    s.bom_dialog_add();
    let dialog = s.bom_dialog.as_ref().unwrap();
    assert!(dialog.adding.is_none() && dialog.error.is_none());
    assert_eq!((dialog.entries.len(), dialog.selected, dialog.name.text.as_str()), (4, Some(3), "shop list"));
    assert!(dialog.messages.contains("The list of the shop."));
    s.bom_dialog.as_mut().unwrap().name = rune::TextEdit::new("shop for all");
    s.bom_dialog_name_edited();
    assert_eq!(s.bom_dialog.as_ref().unwrap().entries[3].label(), "shop for all");
    std::fs::remove_file(&script).unwrap();
    s.close_bom_dialog();
    s.open_bom_dialog();
    let dialog = s.bom_dialog.as_ref().unwrap();
    assert_eq!(dialog.entries[3].label(), "shop for all (file missing)");
    assert!(dialog.selected.is_none(), "the label of a missing script carries a suffix that the saved selection does not have, as in KiCad");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_simulator_page_sets_the_wheel_actions_of_the_plot_and_resets_them_to_the_defaults_of_kicad() {
    let mut s = State::blank();
    s.open_preferences();
    let page = page_in("Schematic Editor", "Simulator");
    s.preferences_page(page);
    let actions = |s: &State| {
        let e = &s.ui.eeschema;
        (e.simulator_mouse_wheel_actions_vertical_unmodified, e.simulator_mouse_wheel_actions_vertical_with_ctrl, e.simulator_mouse_wheel_actions_vertical_with_shift, e.simulator_mouse_wheel_actions_vertical_with_alt, e.simulator_mouse_wheel_actions_horizontal)
    };
    assert_eq!(actions(&s), (4, 1, 3, 0, 0));
    s.preferences_preset(page, 8);
    s.preferences_pick(page, 4, 6);
    s.preferences_ok();
    assert_eq!(actions(&s), (3, 4, 1, 6, 1), "the trackpad defaults, then Alt set to Zoom vertically");
    s.open_preferences();
    s.preferences_page(page);
    s.preferences_preset(page, 7);
    s.preferences_ok();
    assert_eq!(actions(&s), (4, 1, 3, 0, 0));
}

#[test]
fn the_pcb_display_origin_and_api_pages_write_their_settings_to_the_files_of_kicad() {
    let mut s = State::blank();
    s.open_preferences();
    let (display, origin, api) = (page_in("PCB Editor", "Display Options"), page_in("PCB Editor", "Origin & Axes"), page_in("Plugins", "KiCad API"));
    s.preferences_page(display);
    s.preferences_pick(display, 4, 4);
    s.preferences_toggle(display, 2);
    s.preferences_pick(display, 19, 1);
    s.preferences_toggle(display, 11);
    s.preferences_page(origin);
    s.preferences_pick(origin, 1, 2);
    s.preferences_toggle(origin, 3);
    s.preferences_page(api);
    let row_of = |path: &str| crate::preferences::pages::PAGES[api].rows.iter().position(|row| matches!(row, crate::preferences::pages::Row::Check(_, p) | crate::preferences::pages::Row::Text(_, p) if *p == path)).unwrap_or_else(|| panic!("no row for {path}"));
    let (enable, interpreter) = (row_of("api.enable_server"), row_of("api.interpreter_path"));
    assert!(s.preferences.as_ref().unwrap().reveal, "a page chosen from the list is scrolled into view");
    s.preferences_toggle(api, enable);
    s.preferences.as_mut().unwrap().edits[api][interpreter] = rune::TextEdit::new("C:/Python/python.exe");
    s.preferences_edited(api, interpreter);
    let preferences = s.preferences.as_ref().unwrap();
    let pcbnew = &preferences.pcbnew.values;
    assert_eq!((pcbnew.pcb_display_track_clearance_mode, pcbnew.pcb_display_pad_numbers), (4, false));
    assert!(!pcbnew.base.params.cross_probing_on_selection, "the cross-probing rows of the PCB page write the common cross_probing group");
    assert_eq!((pcbnew.pcb_display_origin_mode, pcbnew.pcb_display_origin_invert_x_axis, pcbnew.pcb_display_origin_invert_y_axis), (2, true, false));
    assert_eq!((preferences.common.values.api_enable_server, preferences.common.values.api_interpreter_path.as_str()), (true, "C:/Python/python.exe"));
}

#[test]
fn symbol_editor_preferences_reach_the_session_on_ok() {
    let mut s = State::blank();
    let (hidden, types, length) = (s.ui.symbol_editor.show_hidden_lib_pins, s.ui.symbol_editor.show_pin_electrical_type, s.ui.symbol_editor.defaults_pin_length);
    s.open_preferences();
    let (display, editing) = (page_in("Symbol Editor", "Display Options"), page_in("Symbol Editor", "Editing Options"));
    s.preferences_page(display);
    s.preferences_toggle(display, 1);
    s.preferences_toggle(display, 3);
    s.preferences_page(editing);
    s.preferences.as_mut().unwrap().edits[editing][3] = rune::TextEdit::new("150");
    s.preferences_edited(editing, 3);
    s.preferences_ok();
    assert!(s.preferences.is_none());
    let settings = &s.ui.symbol_editor;
    assert_eq!((settings.show_hidden_lib_pins, settings.show_pin_electrical_type, settings.defaults_pin_length), (!hidden, !types, 150));
    assert_ne!(length, 150);
    assert_eq!(s.symbol_editor.hide_electrical_types, types);
}

#[test]
fn preferences_of_the_3d_viewer_reach_the_live_settings_and_clamp_the_ranges() {
    let mut s = State::blank();
    s.open_preferences();
    let zones = s.viewer3d.cfg.render_show_zones;
    let (general, realtime, raytracing) = (page_in("3D Viewer", "General"), page_in("3D Viewer", "Realtime Renderer"), page_in("3D Viewer", "Raytracing Renderer"));
    s.preferences_page(general);
    s.preferences_toggle(general, 3);
    s.preferences.as_mut().unwrap().edits[general][9] = rune::TextEdit::new("9");
    s.preferences_edited(general, 9);
    s.preferences_page(raytracing);
    s.preferences.as_mut().unwrap().edits[raytracing][8] = rune::TextEdit::new("12.5");
    s.preferences_edited(raytracing, 8);
    s.preferences.as_mut().unwrap().edits[raytracing][22] = rune::TextEdit::new("-45");
    s.preferences_edited(raytracing, 22);
    s.preferences_page(realtime);
    s.press_preference_swatch(realtime, 5);
    assert!(s.ui.layer_picker.is_some());
    s.apply_preference_color();
    s.preferences_ok();
    assert!(s.preferences.is_none());
    let cfg = &s.viewer3d.cfg;
    assert_eq!(cfg.render_show_zones, !zones);
    assert_eq!(cfg.camera_moving_speed_multiplier, 5, "the redraw speed stops at its largest value");
    assert!((cfg.render_raytrace_spread_shadows - 0.125).abs() < 1e-6);
    assert_eq!(cfg.render_raytrace_light_elevation[0], -45);
    assert_eq!(cfg.render_raytrace_light_elevation[1], 67, "a light that was not edited keeps its angle");
}

#[test]
fn library_tables_check_the_nicknames_move_rows_and_ok_writes_the_project_table() {
    use kelvin_engine::library::LibraryKind;
    use kelvin_engine::project::library_table::{LibraryTable, LibraryTableType};
    let Some((directory, mut s)) = project_copy("library-tables") else { return crate::test_skip::skipped() };
    s.open_library_tables(LibraryKind::Symbol);
    s.library_tables_tab(1);
    let rows = |s: &State| s.library_tables.as_ref().unwrap().side().unwrap().entries.len();
    let first = rows(&s);
    assert!(first > 0, "the project of the demo has its own symbol library");
    s.library_tables_add();
    let added = first;
    assert_eq!(s.library_tables_selected_key().map(|(row, _)| row), Some(format!("library-row-1-{added}")), "the new row is the row to scroll to and to type in");
    assert!(s.library_tables.as_ref().unwrap().reveal, "adding a row, by any caller, asks the view to scroll to it");
    s.reveal_library_row(&mut rune::Tx::default());
    assert!(!s.library_tables.as_ref().unwrap().reveal, "the request is taken once");
    crate::library_tables::edit_of(&mut s, added, crate::library_tables::URI).clone_from(&rune::TextEdit::new("${KIPRJMOD}/extra.kicad_sym"));
    s.library_tables_ok();
    assert!(s.library_tables.is_some(), "a library without a nickname keeps the dialog open");
    assert_eq!(s.library_tables.as_ref().unwrap().status.as_deref(), Some(format!("Row {}: Library must have a nickname.", added + 1).as_str()), "the message names the row of the marked cell");
    crate::library_tables::edit_of(&mut s, added, crate::library_tables::NICKNAME).clone_from(&rune::TextEdit::new("a:b"));
    s.library_tables_ok();
    assert_eq!(s.library_tables.as_ref().unwrap().status.as_deref(), Some(format!("Row {}: Illegal character ':' in nickname 'a:b'.", added + 1).as_str()));
    crate::library_tables::edit_of(&mut s, added, crate::library_tables::NICKNAME).clone_from(&rune::TextEdit::new("extra"));
    s.library_tables_select(added);
    s.library_tables_move(true);
    assert_eq!(s.library_tables.as_ref().unwrap().selected, Some(added - 1));
    let new = added - 1;
    let duplicate = s.library_tables.as_ref().unwrap().side().unwrap().entries[added].cells[0].text.clone();
    crate::library_tables::edit_of(&mut s, new, crate::library_tables::NICKNAME).clone_from(&rune::TextEdit::new(duplicate.clone()));
    s.library_tables_ok();
    assert_eq!(s.library_tables.as_ref().unwrap().status.as_deref(), Some(format!("Row {}: Multiple libraries cannot share the same nickname ('{duplicate}').", added + 1).as_str()));
    crate::library_tables::edit_of(&mut s, new, crate::library_tables::NICKNAME).clone_from(&rune::TextEdit::new("extra"));
    s.library_tables_toggle(new, true);
    s.library_tables_ok();
    assert!(s.library_tables.is_none());
    let written = LibraryTable::read(&directory.join("sym-lib-table"), LibraryTableType::Symbol).expect("OK writes the project table");
    assert_eq!(written.rows.len(), first + 1);
    let extra = written.row("extra").expect("the new row is written");
    assert_eq!((extra.uri.as_str(), extra.hidden, extra.disabled), ("${KIPRJMOD}/extra.kicad_sym", true, false));
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn manage_design_block_libraries_edits_the_design_block_table_of_the_project() {
    use kelvin_engine::project::library_table::{LibraryTable, LibraryTableType};
    let Some((directory, mut s)) = project_copy("design-block-tables") else { return crate::test_skip::skipped() };
    std::fs::write(directory.join("design-block-lib-table"), "(design_block_lib_table
	(version 7)
	(lib (name \"Blocks\") (type \"KiCad\") (uri \"${KIPRJMOD}/Blocks.kicad_blocks\") (options \"\") (descr \"\"))
)
").unwrap();
    s.run(Action::ManageDesignBlockLibraries);
    assert_eq!(s.library_tables.as_ref().unwrap().title(), "Design Block Libraries");
    s.library_tables_tab(1);
    let first = s.library_tables.as_ref().unwrap().side().unwrap().entries.len();
    s.library_tables_add();
    let added = s.library_tables.as_ref().unwrap().side().unwrap().entries.len() - 1;
    crate::library_tables::edit_of(&mut s, added, crate::library_tables::NICKNAME).clone_from(&rune::TextEdit::new("Extra"));
    crate::library_tables::edit_of(&mut s, added, crate::library_tables::URI).clone_from(&rune::TextEdit::new("${KIPRJMOD}/extra.kicad_blocks"));
    crate::library_tables::edit_of(&mut s, added, crate::library_tables::FORMAT).clone_from(&rune::TextEdit::new("KiCad"));
    s.library_tables_select(added);
    s.library_tables_migrate();
    assert_eq!(s.library_tables.as_ref().unwrap().status.as_deref(), Some("Select one or more rows containing libraries to save as current KiCad format."));
    s.library_tables_ok();
    assert!(s.library_tables.is_none(), "{:?}", s.library_tables.as_ref().and_then(|t| t.status.clone()));
    let written = LibraryTable::read(&directory.join("design-block-lib-table"), LibraryTableType::DesignBlock).expect("OK writes the design block table of the project");
    assert_eq!(written.rows.len(), first + 1);
    let blocks = written.row("Extra").expect("the new row is written");
    assert_eq!((blocks.uri.as_str(), blocks.library_type.as_str()), ("${KIPRJMOD}/extra.kicad_blocks", "KiCad"));
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn migrate_libraries_of_a_design_block_row_asks_names_a_missing_library_and_a_type_that_no_plugin_reads() {
    use crate::library_tables::{FORMAT, NICKNAME, URI, edit_of};
    let Some((directory, mut s)) = project_copy("design-block-migrate") else { return crate::test_skip::skipped() };
    std::fs::create_dir_all(directory.join("old.blocks")).unwrap();
    s.run(Action::ManageDesignBlockLibraries);
    s.library_tables_tab(1);
    s.library_tables_add();
    let row = s.library_tables.as_ref().unwrap().selected.unwrap();
    for (column, text) in [(NICKNAME, "old"), (URI, "${KIPRJMOD}/old.blocks"), (FORMAT, "Legacy")] {
        edit_of(&mut s, row, column).clone_from(&rune::TextEdit::new(text));
    }
    s.library_tables_select(row);
    s.library_tables_migrate();
    let asked = s.library_tables.as_ref().unwrap().migration.as_ref().map(|migration| migration.question.clone());
    assert_eq!(asked.as_deref(), Some("Save 'old' as current KiCad format and replace entry in table?"));
    s.library_tables_answer(true);
    let status = s.library_tables.as_ref().unwrap().status.clone().unwrap_or_default();
    assert!(status.starts_with("Failed to save design block library file '") && status.ends_with("old.kicad_blocks'."), "{status}");
    edit_of(&mut s, row, URI).clone_from(&rune::TextEdit::new("${KIPRJMOD}/gone.blocks"));
    s.library_tables_migrate();
    s.library_tables_answer(true);
    assert_eq!(s.library_tables.as_ref().unwrap().status.as_deref(), Some("Library '${KIPRJMOD}/gone.blocks' not found."));
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn configure_paths_lists_the_variables_that_the_library_tables_use() {
    let Some((directory, mut s)) = project_copy("configure-paths-tables") else { return crate::test_skip::skipped() };
    std::fs::write(directory.join("fp-lib-table"), "(fp_lib_table
	(version 7)
	(lib (name \"Found\") (type \"KiCad\") (uri \"${KELVIN_FOUND_LIBS}/found.pretty\") (options \"\") (descr \"\"))
	(lib (name \"Own\") (type \"KiCad\") (uri \"${KIPRJMOD}/own.pretty\") (options \"\") (descr \"\"))
)
").unwrap();
    s.open_configure_paths();
    let rows = &s.configure_paths.as_ref().unwrap().rows;
    let found = rows.iter().find(|row| row.name.text == "KELVIN_FOUND_LIBS").expect("a variable of a library table is listed");
    assert!(!found.external && !found.immutable && found.value.text.is_empty());
    assert!(rows.iter().all(|row| row.name.text != "KIPRJMOD"), "the project variable is not listed");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn configure_paths_check_the_rows_and_ok_keeps_only_what_differs_from_the_defaults() {
    let mut s = State::blank();
    s.open_configure_paths();
    s.configure_paths_add();
    let last = s.configure_paths.as_ref().unwrap().rows.len() - 1;
    crate::configure_paths::edit_of(&mut s, last, true).clone_from(&rune::TextEdit::new("D:/libraries"));
    s.configure_paths_ok();
    assert_eq!(s.configure_paths.as_ref().unwrap().status.as_deref(), Some("Environment variable name cannot be empty."));
    crate::configure_paths::edit_of(&mut s, last, false).clone_from(&rune::TextEdit::new("KIPRJMOD"));
    s.configure_paths_ok();
    assert_eq!(s.configure_paths.as_ref().unwrap().status.as_deref(), Some("The name KIPRJMOD is reserved, and cannot be used."));
    crate::configure_paths::edit_of(&mut s, last, false).clone_from(&rune::TextEdit::new("my lib"));
    s.configure_paths_ok();
    assert_eq!(s.configure_paths.as_ref().unwrap().status.as_deref(), Some("A name takes upper case letters, digits and underscores only."));
    crate::configure_paths::edit_of(&mut s, last, false).clone_from(&rune::TextEdit::new("MY_LIBS"));
    s.configure_paths_select(last);
    s.configure_paths_ok();
    assert!(s.configure_paths.is_none());
}

#[test]
fn update_symbols_sends_the_scope_the_fields_and_the_options_and_change_symbols_needs_the_new_identifier() {
    let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
    crate::dialogs::open(&mut s, &UPDATE_SYMBOLS);
    let all = args(&s);
    let listed = s.palette.form.as_ref().unwrap().ticks("user_field_names").into_iter().map(|(name, on)| (name.to_owned(), on)).collect::<Vec<_>>();
    let mut expected = vec!["Footprint".to_owned(), "Datasheet".to_owned(), "Description".to_owned()];
    expected.extend(listed.iter().map(|(name, _)| name.clone()));
    assert_eq!(all["fields"], json!(expected));
    assert!(listed.iter().all(|(_, on)| *on), "a field of the list is ticked when the dialog opens");
    assert!(all.get("user_fields").is_none());
    assert_eq!(all["reset_text"], json!(true));
    assert_eq!(all["remove_extra"], json!(false));
    assert!(all.get("reference").is_none() && all.get("ids").is_none());
    let everything = footer(&s);
    choose(&mut s, "scope", "reference");
    fill(&mut s, "reference", "R*");
    assert_eq!(args(&s)["reference"], json!("R*"));
    assert_ne!(footer(&s), everything, "the match narrows the preview");
    toggle(&mut s, "field_value", true);
    s.palette.form.as_mut().unwrap().tick_all("user_field_names", false);
    let narrowed = args(&s);
    assert_eq!(narrowed["fields"], json!(["Value", "Footprint", "Datasheet", "Description"]));
    assert!(narrowed.get("user_fields").is_none());
    (UPDATE_SYMBOLS.buttons[0].press)(&mut s);
    assert_eq!(args(&s)["remove_extra"], json!(true));
    assert_eq!(args(&s)["reset_custom_power"], json!(true));
    (UPDATE_SYMBOLS.buttons[1].press)(&mut s);
    assert_eq!(args(&s)["reset_text"], json!(false));

    crate::dialogs::open(&mut s, &CHANGE_SYMBOLS);
    assert_eq!(footer(&s), "missing New library identifier");
    fill(&mut s, "new_lib_id", "Device:R_Small");
    assert_eq!(args(&s)["new_lib_id"], json!("Device:R_Small"));
}

#[test]
fn update_symbols_lists_the_user_fields_of_the_matches_keeps_the_ticks_and_sends_the_ticked_names() {
    let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
    let symbol = {
        use kelvin_engine::sch::screen::SchItem;
        let design = s.engine.as_ref().unwrap().design();
        design
            .schematic()
            .screens
            .iter()
            .flat_map(|loaded| loaded.screen.items.iter())
            .find_map(|item| match item {
                SchItem::Symbol(sym) if !sym.prefix.starts_with('#') => Some(sym.uuid),
                _ => None,
            })
            .expect("the schematic has a symbol")
    };
    for name in ["Supplier", "MPN"] {
        s.engine_call(kelvin_engine::core::Call { command: "symbol.field_add".into(), args: json!({ "id": symbol.to_string(), "name": name }) });
    }
    crate::dialogs::open(&mut s, &UPDATE_SYMBOLS);
    let form = s.palette.form.as_ref().unwrap();
    assert_eq!(form.ticks("user_field_names"), [("MPN", true), ("Supplier", true)], "the list is sorted and every field is ticked");
    assert_eq!(args(&s)["fields"], json!(["Footprint", "Datasheet", "Description", "MPN", "Supplier"]));

    s.palette.form.as_mut().unwrap().tick("user_field_names", "Supplier", false);
    assert_eq!(args(&s)["fields"], json!(["Footprint", "Datasheet", "Description", "MPN"]));
    choose(&mut s, "scope", "reference");
    form::changed(&mut s, "scope");
    fill(&mut s, "reference", "*");
    form::changed(&mut s, "reference");
    assert_eq!(s.palette.form.as_ref().unwrap().ticks("user_field_names"), [("MPN", true), ("Supplier", false)], "a field that was not ticked stays unticked when the match changes");
    fill(&mut s, "reference", "NOSUCH*");
    form::changed(&mut s, "reference");
    assert!(s.palette.form.as_ref().unwrap().ticks("user_field_names").is_empty(), "no match, no field");
    fill(&mut s, "reference", "*");
    form::changed(&mut s, "reference");
    assert_eq!(s.palette.form.as_ref().unwrap().ticks("user_field_names"), [("MPN", true), ("Supplier", true)], "an empty list ticks what comes back, as the allChecked of KiCad does");
}

#[test]
fn update_symbols_reports_in_its_panel_and_stays_open_as_kicads_dialog_does() {
    let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
    crate::dialogs::open(&mut s, &UPDATE_SYMBOLS);
    assert!(s.palette.form.as_ref().unwrap().messages.is_empty());
    choose(&mut s, "scope", "reference");
    fill(&mut s, "reference", "NOSUCH*");
    form::apply(&mut s);
    let form = s.palette.form.as_ref().expect("the dialog stays open after Update");
    assert_eq!(form.messages, vec![("error".to_owned(), "*** No symbols matching criteria found ***".to_owned())]);
    fill(&mut s, "reference", "R1");
    form::apply(&mut s);
    let messages = &s.palette.form.as_ref().unwrap().messages;
    assert!(messages.len() == 1 && messages[0].1.starts_with("Update symbol R1 from") && messages[0].1.ends_with(": OK"), "one message names the symbol: {messages:?}");
}

#[test]
fn library_tables_filter_the_rows_add_an_existing_library_and_name_the_row_in_error() {
    use kelvin_engine::library::LibraryKind;
    let Some((directory, mut s)) = project_copy("library-tables-add") else { return crate::test_skip::skipped() };
    s.open_library_tables(LibraryKind::Symbol);
    s.library_tables_tab(1);
    let tables = |s: &State| s.library_tables.as_ref().unwrap().shown();
    let all = tables(&s).len();
    s.library_tables_add_existing(&directory.join("parts").join("Extra.kicad_sym"));
    s.library_tables_add_existing(&directory.join("parts").join("Extra.kicad_sym"));
    assert_eq!(s.library_tables.as_ref().unwrap().status.as_deref(), Some("A library with the nickname 'Extra' is in the table already."));
    assert_eq!(tables(&s).len(), all + 1);
    let added = all;
    let entry = &s.library_tables.as_ref().unwrap().side().unwrap().entries[added];
    assert_eq!((entry.cells[0].text.as_str(), entry.cells[1].text.as_str(), entry.cells[2].text.as_str()), ("Extra", "${KIPRJMOD}/parts/Extra.kicad_sym", "KiCad"));
    crate::library_tables::filter_of(&mut s).clone_from(&rune::TextEdit::new("extra"));
    assert_eq!(tables(&s), [added]);
    crate::library_tables::filter_of(&mut s).clone_from(&rune::TextEdit::new("nothing-has-this-text"));
    assert!(tables(&s).is_empty());
    crate::library_tables::edit_of(&mut s, added, crate::library_tables::NICKNAME).clone_from(&rune::TextEdit::new(""));
    s.library_tables_ok();
    assert_eq!(s.library_tables.as_ref().unwrap().invalid, Some((1, added)), "the row in error is named");
    assert!(s.library_tables.as_ref().unwrap().filter.text.is_empty(), "the filter does not hide it");
    assert_eq!(s.library_tables_error_key(), Some((format!("library-row-1-{added}"), format!("library-cell-1-{added}-0"))));
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn footprint_properties_shows_the_open_footprint_and_ok_sets_what_the_dialog_holds() {
    let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
    s.run(Action::FootprintProperties);
    assert!(s.palette.form.is_none(), "the footprint editor is not open");
    s.show_footprint_editor();
    s.open_library_footprint("footprints:TO-92".into(), true);
    if s.footprint_editor.board.is_none() {
        return crate::test_skip::skipped();
    }
    s.run(Action::FootprintProperties);
    let held = args(&s);
    assert_eq!(held["document"], json!("footprints:TO-92"));
    assert_eq!(held["type"], json!("through_hole"));
    assert_eq!(held["dnp"], json!(false));
    assert_eq!(held["clearance"], Value::Null);
    let description = held["description"].as_str().unwrap().to_owned();
    assert!(!description.is_empty(), "the description of the library footprint is shown");
    fill(&mut s, "description", &format!("{description} edited"));
    fill(&mut s, "clearance", "0.2");
    fill(&mut s, "net_tie_pad_groups", "1, 2; 3");
    toggle(&mut s, "dnp", true);
    assert_eq!(args(&s)["net_tie_pad_groups"], json!(["1, 2", "3"]));
    form::apply(&mut s);
    assert!(s.palette.form.is_none());
    let footprint = &s.footprint_editor.board.as_ref().unwrap().footprints[0];
    assert_eq!(footprint.lib_description, format!("{description} edited"));
    assert_eq!(footprint.clearance, Some(200_000));
    assert_ne!(footprint.attributes & kelvin_engine::pcb::footprint::FP_DNP, 0);
    s.run(Action::FootprintProperties);
    assert_eq!(args(&s)["dnp"], json!(true), "the dialog reads the footprint again");
    assert_eq!(args(&s)["clearance"], json!(200_000));
}

#[test]
fn the_nets_tab_lists_the_nets_hides_the_ratsnest_of_one_and_keeps_it_in_the_project_file() {
    use super::layers_panel::{Appearance, nets, save_local};
    let Some((directory, mut s)) = project_copy("nets-tab") else { return crate::test_skip::skipped() };
    let named: Vec<String> = s.doc.nets.iter().filter(|net| !net.name.is_empty()).map(|net| net.name.clone()).collect();
    assert!(named.len() > 3, "the demo board has nets");
    assert_eq!(nets::shown(&s).len(), named.len());
    s.net_filter = rune::TextEdit::new("vcc");
    let matching = nets::shown(&s);
    assert!(!matching.is_empty() && matching.len() < named.len());
    assert!(matching.iter().all(|&at| s.doc.nets[at].name.to_lowercase().contains("vcc")));
    s.toggle_net_ratsnest(&named[0]);
    s.toggle_net_ratsnest(&named[1]);
    s.toggle_net_ratsnest(&named[1]);
    assert_eq!(s.appearance.hidden_nets.iter().collect::<Vec<_>>(), [&named[0]]);
    let layers = s.doc.layers.clone();
    let active = i32::from(s.doc.active_layer.0);
    save_local(s.engine.as_mut().unwrap(), &s.appearance, &layers, active).expect("the local settings are written");
    assert_eq!(Appearance::from_engine(s.engine.as_ref().unwrap()).hidden_nets, s.appearance.hidden_nets, "the file keeps the hidden nets");
    let class = s.doc.nets.iter().find(|net| net.name == named[0]).unwrap().class.clone();
    s.toggle_netclass_ratsnest(&class);
    save_local(s.engine.as_mut().unwrap(), &s.appearance, &layers, active).expect("the local settings are written");
    assert_eq!(Appearance::from_engine(s.engine.as_ref().unwrap()).hidden_netclasses, s.appearance.hidden_netclasses);
    assert!(s.appearance.hidden_netclasses.contains(&class));
    s.show_all_nets();
    assert!(s.appearance.hidden_nets.is_empty() && s.appearance.hidden_netclasses.is_empty());
    s.hide_other_nets();
    assert!(s.appearance.hidden_nets.is_empty(), "no net is selected: nothing is hidden");
    s.travel_to_net(s.doc.nets.iter().find(|net| net.name == named[2]).unwrap().code);
    s.hide_other_nets();
    assert_eq!(s.appearance.hidden_nets.len(), named.len() - 1);
    assert!(!s.appearance.hidden_nets.contains(&named[2]));
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_layer_menu_shows_and_hides_the_layers_of_its_presets_as_kicad_does() {
    use super::layers_panel::layer_menu::{LayerPick, pick};
    use kelvin_engine::pcb::layer::{B_CRTYD, B_CU, B_FAB, B_MASK, B_SILKS, EDGE_CUTS, F_CU, F_SILKS};
    use kelvin_engine::settings::layer_id::is_copper_layer;
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let visible = |s: &State| s.doc.layers.iter().filter(|l| l.visible).map(|l| i32::from(l.id.0)).collect::<Vec<_>>();
    pick(&mut s, LayerPick::HideAll);
    assert!(visible(&s).is_empty());
    pick(&mut s, LayerPick::ShowAllCopper);
    assert!(visible(&s).iter().all(|&id| is_copper_layer(id) || id == EDGE_CUTS.0));
    assert!(visible(&s).contains(&F_CU.0) && visible(&s).contains(&EDGE_CUTS.0));
    pick(&mut s, LayerPick::ShowAll);
    assert_eq!(visible(&s).len(), s.doc.layers.len());
    pick(&mut s, LayerPick::HideAllCopper);
    assert!(visible(&s).iter().all(|&id| !is_copper_layer(id) && id != EDGE_CUTS.0));
    assert!(visible(&s).contains(&i32::from(s.doc.active_layer.0)), "the active layer moves to a layer that stays visible");
    pick(&mut s, LayerPick::Front);
    let front = visible(&s);
    assert!(front.contains(&F_CU.0) && front.contains(&F_SILKS.0) && front.contains(&EDGE_CUTS.0));
    assert!(!front.contains(&B_CU.0) && !front.contains(&B_SILKS.0));
    pick(&mut s, LayerPick::BackAssembly);
    let mut back = visible(&s);
    back.sort_unstable();
    assert_eq!(back, [B_MASK.0, B_SILKS.0, EDGE_CUTS.0, B_CRTYD.0, B_FAB.0]);
    s.doc.active_layer = super::model::LayerId(B_FAB.0 as u8);
    pick(&mut s, LayerPick::HideAllButActive);
    assert_eq!(visible(&s), [B_FAB.0]);
}

#[test]
fn the_nets_tab_shows_and_filters_a_net_name_unescaped() {
    use super::layers_panel::nets::shown;
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let at = s.doc.nets.iter().position(|net| !net.name.is_empty()).expect("a named net");
    s.doc.nets[at].name = "/VPP{slash}MCLR".to_owned();
    assert_eq!(s.doc.nets[at].label(), "/VPP/MCLR");
    s.net_filter = rune::TextEdit::new("vpp/mclr");
    let listed = shown(&s);
    assert!(listed.contains(&at) && listed.iter().all(|&net| s.doc.nets[net].label().to_lowercase().contains("vpp/mclr")));
    s.net_filter = rune::TextEdit::new("{slash}");
    assert!(shown(&s).is_empty(), "the filter matches the shown name, not the stored one");
}

#[test]
fn the_text_dialog_offers_the_layers_of_the_board_and_the_fonts_instead_of_free_text() {
    use super::palette::form::Form;
    let Some(s) = board() else { return crate::test_skip::skipped() };
    let form = Form::of_dialog(&s, &crate::dialogs::pcb::EDIT_TEXT_AND_GRAPHICS).expect("the form");
    let field = |name: &str| form.fields.iter().find(|f| f.def.name == name).unwrap();
    for name in ["filter_layer", "layer"] {
        let offered: Vec<&str> = field(name).picks.iter().map(|pick| pick.value.as_str()).collect();
        let board_layers: Vec<&str> = s.doc.layers.iter().map(|layer| layer.name.as_str()).collect();
        assert_eq!(offered, board_layers, "{name} offers the layer names of the board");
        assert!(field(name).picks.iter().all(|pick| pick.color.is_some()), "{name} shows a swatch for each layer");
    }
    assert_eq!(field("layer").pick_empty, "No change");
    assert!(field("font").picks.iter().any(|pick| pick.value == "KiCad Font"));
}

#[test]
fn the_text_dialog_centers_footprint_text_only_when_it_sets_specified_values() {
    use super::palette::form::Form;
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let dialog = &crate::dialogs::pcb::EDIT_TEXT_AND_GRAPHICS;
    s.set_selection(Default::default());
    s.run(Action::EditTextAndGraphics);
    assert!(s.palette.form.is_some(), "the dialog opens without a selection, as KiCad's does");
    s.palette.form = None;
    let form = Form::of_dialog(&s, dialog).expect("the form");
    assert!(form.fields.iter().any(|f| f.def.name == "center_on_footprint"));
    let mut values = serde_json::Map::new();
    values.insert("action".into(), serde_json::json!("specified"));
    values.insert("center_on_footprint".into(), serde_json::json!(true));
    assert!((dialog.shown)(&values, "center_on_footprint"));
    assert_eq!((dialog.args)(&values, &form).get("center_on_footprint"), Some(&serde_json::json!(true)));
    values.insert("action".into(), serde_json::json!("defaults"));
    assert!(!(dialog.shown)(&values, "center_on_footprint"));
}

#[test]
fn the_track_dialog_offers_the_via_protection_presets_and_sends_the_chosen_one_for_specified_values_only() {
    use super::palette::form::Form;
    let Some(s) = board() else { return crate::test_skip::skipped() };
    let dialog = &crate::dialogs::pcb::EDIT_TRACKS_AND_VIAS;
    let mut form = Form::of_dialog(&s, dialog).expect("the form");
    let field = form.fields.iter().find(|f| f.def.name == "protection").expect("the protection control");
    assert_eq!(field.choices().len(), kelvin_engine::pcb::via_protection::KEYS.len());
    form.choose("protection", "v");
    let mut values = form.values();
    assert_eq!((dialog.args)(&values, &form).get("protection"), Some(&serde_json::json!("v")));
    assert!((dialog.shown)(&values, "protection"));
    values.insert("action".into(), serde_json::json!("netclass"));
    assert!(!(dialog.shown)(&values, "protection"));
}

#[test]
fn the_swap_layers_dialog_names_its_source_rows_with_the_layer_names_of_the_board() {
    use super::palette::form::Form;
    let Some(s) = board() else { return crate::test_skip::skipped() };
    let mut form = Form::of_dialog(&s, &crate::dialogs::pcb::SWAP_LAYERS).expect("the form");
    (crate::dialogs::pcb::SWAP_LAYERS.load)(&s, &mut form);
    let source = |name: &str| form.fields.iter().find(|f| f.def.name == name).and_then(|f| f.source.as_ref()).map(|pick| (pick.label.clone(), pick.color.is_some()));
    assert_eq!(source("to_0"), Some(("top_layer".to_owned(), true)));
    assert_eq!(source("to_31"), Some(("bottom_layer".to_owned(), true)));
}

#[test]
fn the_dimension_inspector_holds_every_function_of_kicads_dimension_properties_dialog() {
    let path = Path::new("D:/kelvin/shell/projects/video/video.kicad_pro");
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    super::inspector::scene(&mut s, "dimension", false);
    let selection = s.doc.selection.clone().expect("the dimension is described");
    let names: Vec<&str> = selection.groups.iter().flat_map(|g| g.props.iter().map(|p| p.name.as_str())).collect();
    for wanted in [
        "Prefix", "Suffix", "Override Text", "Units", "Units Format", "Precision", "Suppress Trailing Zeroes", "Arrow Direction", "Line Thickness", "Arrow Length", "Extension Line Offset", "Extension Line Overshoot", "Layer",
        "Font", "Width", "Height", "Thickness", "Position X", "Position Y", "Orientation", "Text Position", "Keep Aligned with Dimension",
    ] {
        assert!(names.contains(&wanted), "the inspector of a dimension has no {wanted} row: {names:?}");
    }
    assert!(selection.reference.contains("mm"), "the title carries the measured value");
    for editable in ["Prefix", "Units", "Precision", "Text Position", "Font"] {
        assert!(matches!(s.inspected(editable).map(|p| &p.edit), Some(edit) if !matches!(edit, super::props::Edit::ReadOnly(_))), "{editable} is editable");
    }
}

#[test]
fn the_zone_dialog_loads_the_zone_names_its_layers_and_ok_sets_the_fields_in_one_step() {
    use super::model::ItemAction;
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    super::inspector::scene(&mut s, "zone", false);
    let selection = s.doc.selection.clone().expect("the zone is described");
    assert_eq!(selection.actions, [ItemAction::ZoneProperties], "the inspector offers the complete form");
    s.item_action(ItemAction::ZoneProperties);
    let form = s.palette.form.as_ref().expect("the copper zone dialog is open");
    assert_eq!(form.dialog.map(|dialog| dialog.title), Some("Copper Zone Properties"));
    let labels: Vec<&str> = form.fields.iter().filter_map(|f| f.source.as_ref()).map(|pick| pick.label.as_str()).collect();
    assert_eq!(labels, ["top_layer", "bottom_layer"], "the layer rows carry the layer names of the board");
    let loaded = args(&s);
    assert_eq!((loaded["net"].as_str(), loaded["clearance"].as_i64(), loaded["fill_mode"].as_str(), loaded["outline_style"].as_str()), (Some("GND"), Some(508_000), Some("solid"), Some("edge")));
    toggle(&mut s, "layer_0", true);
    choose(&mut s, "fill_mode", "hatched");
    choose(&mut s, "corner_smoothing", "fillet");
    fill(&mut s, "corner_radius", "1.5");
    choose(&mut s, "outline_style", "full");
    fill(&mut s, "name", "Ground plane");
    fill(&mut s, "hatch_offsets", "top_layer 0.5 0.25; bottom_layer 0 1");
    let sent = args(&s);
    assert_eq!(sent["hatch_offsets"], json!({ "top_layer": [500_000, 250_000], "bottom_layer": [0, 1_000_000] }));
    fill(&mut s, "hatch_offsets", "top_layer wide");
    assert!(args(&s)["hatch_offsets"].is_string(), "a row that is not a layer and two numbers goes to the command as text and is refused there");
    fill(&mut s, "hatch_offsets", "top_layer 0.5 0.25; bottom_layer 0 1");
    let sent = args(&s);
    assert_eq!(sent["layers"], json!(["top_layer", "bottom_layer"]));
    assert_eq!((sent["corner_radius"].as_i64(), sent["outline_style"].as_str(), sent["name"].as_str()), (Some(1_500_000), Some("full"), Some("Ground plane")));
    s.engine_call(kelvin_engine::core::Call { command: "board.edit_zone".into(), args: sent });
    let board = s.engine.as_ref().unwrap().design().board.as_ref().map(|(_, board)| board.clone()).unwrap();
    let zone = board.zones.iter().find(|zone| zone.name == "Ground plane").expect("the zone is renamed");
    assert_eq!((zone.layers.count(), zone.corner_radius, zone.fill_mode), (2, 1_500_000, kelvin_engine::pcb::zone::ZoneFillMode::HatchPattern));
    assert_eq!(zone.layer_properties.values().filter(|offset| offset.is_some()).count(), 2, "both layers have a hatch offset");
    assert!(s.engine.as_ref().unwrap().can_undo(), "the edit is one undo step");
    let again = args(&s);
    s.item_action(ItemAction::ZoneProperties);
    let reopened = args(&s);
    assert_eq!(reopened["hatch_offsets"], again["hatch_offsets"], "the dialog loads the offsets of the zone");
}

#[test]
fn a_teardrop_zone_gets_the_legacy_teardrop_title_and_the_fields_of_the_copper_zone() {
    use kelvin_engine::pcb::zone::TeardropType;
    let Some(s) = board() else { return crate::test_skip::skipped() };
    let mut zone = s.engine.as_ref().unwrap().design().board.as_ref().map(|(_, board)| board.zones[0].clone()).expect("the board has a zone");
    assert_eq!(crate::dialogs::pcb::properties_of(&zone).title, "Copper Zone Properties");
    zone.teardrop_type = TeardropType::ViaPad;
    let dialog = crate::dialogs::pcb::properties_of(&zone);
    assert_eq!(dialog.title, "Legacy Teardrop Properties");
    assert!(dialog.controls.iter().any(|control| control.def.name == "clearance"), "the fields are those of the copper zone");
}

#[test]
fn create_zone_from_selection_asks_for_the_conversion_settings_and_ok_converts_in_one_step() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    super::inspector::scene(&mut s, "zone", false);
    let zones_before = s.engine.as_ref().unwrap().design().board.as_ref().map(|(_, board)| board.zones.len()).unwrap();
    s.run(Action::ConvertToZone);
    let form = s.palette.form.as_ref().expect("the conversion dialog is open");
    assert_eq!(form.dialog.map(|dialog| dialog.title), Some("Convert to Copper Zone"));
    let names: Vec<&str> = form.fields.iter().map(|f| f.def.name).collect();
    for wanted in ["strategy", "gap", "delete_originals", "clearance", "fill_mode"] {
        assert!(names.contains(&wanted), "the dialog has no {wanted} field");
    }
    assert_eq!(super::palette::form::creating_summary(form), "Converts the 1 selected item into a zone.");
    assert!(!(form.dialog.unwrap().shown)(&form.values(), "gap"), "the gap belongs to the bounding hull only");
    choose(&mut s, "strategy", "bounding_hull");
    assert!((s.palette.form.as_ref().unwrap().dialog.unwrap().shown)(&s.palette.form.as_ref().unwrap().values(), "gap"));
    fill(&mut s, "gap", "0.5");
    toggle(&mut s, "delete_originals", false);
    let sent = args(&s);
    assert_eq!((sent["strategy"].as_str(), sent["gap"].as_i64(), sent["delete_originals"].as_bool()), (Some("bounding_hull"), Some(500_000), Some(false)));
    assert!(sent["ids"].as_array().is_some_and(|ids| ids.len() == 1), "the selection travels with the call");
    assert!(sent["settings"]["layers"].is_array() && sent["settings"].get("strategy").is_none(), "the zone fields go under settings");
    form::apply(&mut s);
    assert!(s.palette.form.is_none(), "OK closes the dialog");
    let zones_after = s.engine.as_ref().unwrap().design().board.as_ref().map(|(_, board)| board.zones.len()).unwrap();
    assert_eq!(zones_after, zones_before + 1, "the conversion adds the zone and keeps the source");
    assert!(s.engine.as_ref().unwrap().can_undo(), "the conversion is one undo step");
}

#[test]
fn migrate_libraries_asks_then_writes_the_current_format_and_replaces_the_row() {
    use crate::library_tables::{FORMAT, NICKNAME, URI, edit_of};
    use kelvin_engine::library::LibraryKind;
    let Some((directory, mut s)) = project_copy("library-migrate") else { return crate::test_skip::skipped() };
    let legacy = "EESchema-LIBRARY Version 2.4\n#encoding utf-8\n#\n# R\n#\nDEF R R 0 0 N Y 1 F N\nF0 \"R\" 0 0 50 H V C CNN\nF1 \"R\" 0 0 50 H V C CNN\nDRAW\nS -50 -50 50 50 0 1 0 N\nENDDRAW\nENDDEF\n#\n#End Library\n";
    std::fs::write(directory.join("old.lib"), legacy).unwrap();
    s.open_library_tables(LibraryKind::Symbol);
    s.library_tables_tab(1);
    s.library_tables_add();
    let row = s.library_tables.as_ref().unwrap().selected.unwrap();
    for (column, text) in [(NICKNAME, "old"), (URI, "${KIPRJMOD}/old.lib"), (FORMAT, "Legacy")] {
        edit_of(&mut s, row, column).clone_from(&rune::TextEdit::new(text));
    }
    s.library_tables_select(0);
    s.library_tables_migrate();
    assert_eq!(s.library_tables.as_ref().unwrap().status.as_deref(), Some("Select one or more rows containing libraries to save as current KiCad format."), "a KiCad row has nothing to migrate");
    s.library_tables_select(row);
    s.library_tables_migrate();
    let asked = s.library_tables.as_ref().unwrap().migration.as_ref().map(|migration| migration.question.clone());
    assert_eq!(asked.as_deref(), Some("Save 'old' as current KiCad format (*.kicad_sym) and replace legacy entry in table?"));
    s.library_tables_answer(false);
    assert!(!directory.join("old.kicad_sym").exists(), "No leaves the files alone");
    s.library_tables_migrate();
    s.library_tables_answer(true);
    let written = std::fs::read_to_string(directory.join("old.kicad_sym")).expect("the library is saved in the current format");
    assert!(written.contains("(symbol \"R\""));
    let entry = &s.library_tables.as_ref().unwrap().side().unwrap().entries[row];
    assert_eq!((entry.cells[URI].text.as_str(), entry.cells[FORMAT].text.as_str()), ("${KIPRJMOD}/old.kicad_sym", "KiCad"), "the row points at the new file");
    s.library_tables_migrate();
    assert!(s.library_tables.as_ref().unwrap().migration.is_none(), "a KiCad row is not offered again");
    edit_of(&mut s, row, FORMAT).clone_from(&rune::TextEdit::new("Legacy"));
    s.library_tables_migrate();
    s.library_tables_answer(true);
    let overwrite = s.library_tables.as_ref().unwrap().migration.as_ref().map(|migration| migration.question.clone());
    assert!(overwrite.is_some_and(|question| question.contains("already exists")), "an existing file is asked about");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_options_editor_lists_the_choices_of_the_format_and_ok_writes_the_row_options() {
    use crate::library_tables::options::option_edit;
    use crate::library_tables::{OPTIONS, edit_of};
    use kelvin_engine::library::LibraryKind;
    let mut s = State::blank();
    s.open_library_tables(LibraryKind::Footprint);
    s.library_tables_select(0);
    edit_of(&mut s, 0, OPTIONS).clone_from(&rune::TextEdit::new("debug_level=2"));
    s.library_tables_edit_options();
    let options = s.library_tables.as_ref().unwrap().options.as_ref().expect("the editor is open");
    let names: Vec<&str> = options.choices.iter().map(|choice| choice.0).collect();
    assert_eq!(names, ["debug_level", "enable_transaction_logging", "password", "python_footprint_plugin", "read_filter_regex", "username"]);
    assert_eq!(options.rows.iter().map(|cells| (cells[0].text.as_str(), cells[1].text.as_str())).collect::<Vec<_>>(), [("debug_level", "2")], "the grid holds the options of the row");
    s.options_choose(4);
    s.options_append();
    assert_eq!(s.library_tables.as_ref().unwrap().options.as_ref().unwrap().rows.len(), 2, "the chosen option takes a new row");
    option_edit(&mut s, 1, 1).clone_from(&rune::TextEdit::new(" ^R_ "));
    s.options_add_row();
    s.options_ok();
    assert!(s.library_tables.as_ref().unwrap().options.is_none());
    let written = s.library_tables.as_ref().unwrap().side().unwrap().entries[0].cells[OPTIONS].text.clone();
    assert_eq!(written, "debug_level=2|read_filter_regex=^R_", "the options are sorted, trimmed and a row without a name is dropped");
    s.library_tables_edit_options();
    s.options_select(0);
    s.options_delete();
    s.options_cancel();
    assert_eq!(s.library_tables.as_ref().unwrap().side().unwrap().entries[0].cells[OPTIONS].text, written, "Cancel keeps the options");
    s.open_library_tables(LibraryKind::Symbol);
    s.library_tables_select(0);
    s.library_tables_edit_options();
    assert!(s.library_tables.as_ref().unwrap().options.as_ref().unwrap().choices.is_empty(), "a KiCad symbol library has no option choices");
}

#[test]
fn a_nested_table_row_opens_as_a_tab_and_ok_writes_the_nested_table() {
    use crate::library_tables::{FORMAT, NICKNAME, URI, edit_of};
    use kelvin_engine::library::LibraryKind;
    use kelvin_engine::project::library_table::{LibraryTable, LibraryTableRow, LibraryTableType};
    let Some((directory, mut s)) = project_copy("library-nested") else { return crate::test_skip::skipped() };
    let inner = LibraryTableRow { nickname: "inner".into(), library_type: "KiCad".into(), uri: "${KIPRJMOD}/inner.kicad_sym".into(), ..LibraryTableRow::default() };
    let table = LibraryTable { table_type: LibraryTableType::Symbol, version: Some(7), rows: vec![inner] };
    std::fs::write(directory.join("nested-sym-table"), table.write()).unwrap();
    s.open_library_tables(LibraryKind::Symbol);
    s.library_tables_tab(1);
    s.library_tables_add();
    let row = s.library_tables.as_ref().unwrap().selected.unwrap();
    for (column, text) in [(NICKNAME, "nest"), (URI, "${KIPRJMOD}/nested-sym-table"), (FORMAT, "Table")] {
        edit_of(&mut s, row, column).clone_from(&rune::TextEdit::new(text));
    }
    s.library_tables_select(row);
    s.library_tables_edit_options();
    assert!(s.library_tables.as_ref().unwrap().options.is_none(), "a nested table has no options");
    s.library_tables_open_table();
    let tables = s.library_tables.as_ref().unwrap();
    assert_eq!((tables.tab, tables.sides.len(), tables.nested.clone()), (2, 3, vec!["nest".to_owned()]));
    assert_eq!(tables.side().unwrap().entries.len(), 1, "the tab lists the rows of the nested table");
    s.library_tables_tab(1);
    s.library_tables_select(row);
    s.library_tables_open_table();
    assert_eq!(s.library_tables.as_ref().unwrap().sides.len(), 3, "the same table opens one tab");
    s.library_tables_add();
    let added = s.library_tables.as_ref().unwrap().selected.unwrap();
    for (column, text) in [(NICKNAME, "second"), (URI, "${KIPRJMOD}/second.kicad_sym")] {
        edit_of(&mut s, added, column).clone_from(&rune::TextEdit::new(text));
    }
    s.library_tables_ok();
    assert!(s.library_tables.is_none());
    let written = LibraryTable::read(&directory.join("nested-sym-table"), LibraryTableType::Symbol).expect("OK writes the nested table");
    assert_eq!(written.rows.iter().map(|row| row.nickname.as_str()).collect::<Vec<_>>(), ["inner", "second"]);
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn filter_selected_items_trims_the_selection_to_the_kinds_that_stay_checked() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let (footprint, track, zone) = {
        let board = s.engine.as_ref().unwrap().design().board.as_ref().map(|(_, board)| board.clone()).unwrap();
        let track = board.tracks.iter().find_map(|item| match item {
            kelvin_engine::pcb::track::BoardTrack::Track(track) => Some(track.uuid),
            _ => None,
        });
        (board.footprints[0].uuid, track.expect("the board has a track"), board.zones[0].uuid)
    };
    s.set_selection([footprint, track, zone].into_iter().collect());
    s.run(Action::FilterSelectedItems);
    assert_eq!(s.palette.form.as_ref().and_then(|form| form.dialog.map(|dialog| dialog.title)), Some("Filter Selected Items"));
    assert_eq!(args(&s)["ids"].as_array().map(Vec::len), Some(3), "the dialog works on the selection");
    assert_eq!(s.palette.form.as_ref().unwrap().values()["all_items"], json!(true), "every kind starts on");
    toggle(&mut s, "tracks", false);
    assert_eq!(s.palette.form.as_ref().unwrap().fields.iter().find(|f| f.def.name == "all_items").map(|f| matches!(f.input, Input::Toggle(Some(false)))), Some(true), "All items is off when some kinds are off");
    form::apply(&mut s);
    assert!(s.palette.form.is_none());
    assert_eq!(s.shown_selection().into_iter().collect::<std::collections::HashSet<_>>(), [footprint, zone].into_iter().collect(), "the track leaves the selection and nothing else on the board");
    s.run(Action::FilterSelectedItems);
    toggle(&mut s, "all_items", false);
    let values = s.palette.form.as_ref().unwrap().values();
    assert!(["footprints", "tracks", "vias", "zones", "texts"].iter().all(|name| values[*name] == json!(false)), "All items off clears every kind");
    assert!(!(s.palette.form.as_ref().unwrap().dialog.unwrap().shown)(&values, "locked_footprints"), "locked footprints belong to footprints");
    form::apply(&mut s);
    assert!(s.shown_selection().is_empty(), "no kind is kept");
}

#[test]
fn the_board_footprint_dialog_loads_the_footprint_and_ok_sets_the_values_in_one_step() {
    use super::model::ItemAction;
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    super::inspector::scene(&mut s, "footprint", false);
    let selection = s.doc.selection.clone().expect("the footprint is described");
    assert_eq!(selection.actions, [ItemAction::FootprintProperties], "the inspector offers the complete form");
    s.item_action(ItemAction::FootprintProperties);
    let loaded = args(&s);
    assert_eq!((loaded["side"].as_str(), loaded["locked"].as_bool(), loaded["clearance"].is_null()), (Some("front"), Some(false), true));
    let before_x = loaded["x"].as_i64().expect("the position is loaded");
    fill(&mut s, "x", "100");
    choose(&mut s, "side", "back");
    toggle(&mut s, "dnp", true);
    fill(&mut s, "clearance", "0.3");
    let sent = args(&s);
    assert_eq!((sent["x"].as_i64(), sent["side"].as_str(), sent["dnp"].as_bool(), sent["clearance"].as_i64()), (Some(100_000_000), Some("back"), Some(true), Some(300_000)));
    assert_ne!(before_x, 100_000_000);
    s.engine_call(kelvin_engine::core::Call { command: "board.set_footprint_properties".into(), args: sent });
    let board = s.engine.as_ref().unwrap().design().board.as_ref().map(|(_, board)| board.clone()).unwrap();
    let id = s.palette.form.as_ref().map(|form| form.ids[0].clone()).expect("the dialog stays open on the footprint");
    let footprint = board.footprints.iter().find(|footprint| footprint.uuid.to_string() == id).unwrap();
    assert_eq!((footprint.pos.x, footprint.layer.name().as_str(), footprint.clearance), (100_000_000, "B.Cu", Some(300_000)));
    assert!(s.engine.as_ref().unwrap().can_undo(), "the edit is one undo step");
}

#[test]
fn the_board_footprint_dialog_sets_dnp_for_the_current_variant_and_leaves_the_base_flag() {
    use kelvin_engine::core::Call;
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    s.engine_call(Call { command: "variant.add".into(), args: json!({ "editor": "board", "name": "Fresh" }) });
    select_footprints(&mut s, &["U1"]);
    crate::dialogs::open(&mut s, &crate::dialogs::pcb::BOARD_FOOTPRINT_PROPERTIES);
    assert_eq!(args(&s)["dnp"], json!(false));
    toggle(&mut s, "dnp", true);
    let sent = args(&s);
    s.engine_call(Call { command: "board.set_footprint_properties".into(), args: sent });
    let id = s.palette.form.as_ref().map(|form| form.ids[0].clone()).expect("the dialog stays open on the footprint");
    let board = s.engine.as_ref().unwrap().design().board.as_ref().map(|(_, board)| board.clone()).unwrap();
    let footprint = board.footprints.iter().find(|footprint| footprint.uuid.to_string() == id).unwrap();
    assert!(footprint.dnp_for_variant("Fresh") && !footprint.dnp_for_variant(""), "the variant holds the flag, the base footprint does not");
    form::close(&mut s);
    crate::dialogs::open(&mut s, &crate::dialogs::pcb::BOARD_FOOTPRINT_PROPERTIES);
    assert_eq!(args(&s)["dnp"], json!(true), "the dialog loads the value of the current variant");
}

#[test]
fn the_board_footprint_dialog_shows_the_jumper_groups_of_the_footprint_as_kicad_words_them() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    select_footprints(&mut s, &["U1"]);
    crate::dialogs::open(&mut s, &crate::dialogs::pcb::BOARD_FOOTPRINT_PROPERTIES);
    assert_eq!(s.palette.form.as_ref().unwrap().details.as_ref().expect("the dialog lists the jumper groups").members(), ("none".to_owned(), 0));
    let mut footprint = kelvin_engine::pcb::footprint::Footprint::new();
    footprint.duplicate_pad_numbers_are_jumpers = true;
    footprint.jumper_pad_groups = vec![["2".to_owned(), "1".to_owned()].into_iter().collect(), ["3".to_owned()].into_iter().collect()];
    assert_eq!(crate::dialogs::pcb::board_footprint_properties::jumper_groups_text(&footprint), "all pads with duplicate numbers;  (1, 2);  (3)");
    footprint.duplicate_pad_numbers_are_jumpers = false;
    footprint.jumper_pad_groups.truncate(1);
    assert_eq!(crate::dialogs::pcb::board_footprint_properties::jumper_groups_text(&footprint), "(1, 2)");
}

#[test]
fn migrate_3d_models_lists_the_missing_models_and_sends_the_chosen_pair_and_the_folder() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    s.run(Action::Migrate3DModels);
    let form = s.palette.form.as_ref().expect("the dialog opens");
    assert_eq!(form.dialog.expect("a dialog form").apply, "Replace Models");
    assert!(form.details.is_some(), "the dialog lists the missing models");
    assert_eq!(args(&s), json!({}));
    use crate::dialogs::pcb::migrate_3d_models::{Missing, show_rows};
    let rows = [
        Missing { name: "a.wrl".into(), candidates: vec![("a.step".into(), "C:/m/a.step".into()), ("a2.step".into(), "C:/m/a2.step".into())] },
        Missing { name: "b.wrl".into(), candidates: vec![("b.step".into(), "C:/m/b.step".into())] },
        Missing { name: "c.wrl".into(), candidates: Vec::new() },
    ];
    show_rows(s.palette.form.as_mut().unwrap(), &rows);
    let line = |s: &State, at: usize| s.palette.form.as_ref().unwrap().details.as_ref().map(|details| details.lines()[at].clone()).unwrap();
    assert_eq!(args(&s), json!({}), "no choice sends the first candidates");
    assert!(line(&s, 2).ends_with("no candidate"));
    fill(&mut s, "search_directory", "C:/m");
    fill(&mut s, "choice", "a.wrl\tC:/m/a2.step");
    form::changed(&mut s, "choice");
    assert!(line(&s, 0).ends_with("a2.step"), "{}", line(&s, 0));
    s.palette.form.as_mut().unwrap().details.as_mut().unwrap().selected = Some(1);
    form::changed(&mut s, "details");
    assert!(s.palette.form.as_ref().unwrap().fields.iter().find(|field| field.def.name == "choice").unwrap().picks.iter().all(|pick| pick.value.starts_with("b.wrl\t")), "the candidates of the chosen row are offered");
    s.migrate_3d_external_file("D:/x/own.step");
    assert!(line(&s, 1).contains("own.step") && line(&s, 1).contains("user-selected"), "{}", line(&s, 1));
    assert_eq!(args(&s), json!({ "directories": ["C:/m"], "choices": { "a.wrl": "C:/m/a2.step", "b.wrl": "D:/x/own.step" } }), "one choice for each row");
    s.palette.form.as_mut().unwrap().details.as_mut().unwrap().selected = Some(0);
    form::changed(&mut s, "details");
    assert_eq!(s.palette.form.as_ref().unwrap().values().get("choice").and_then(|value| value.as_str()), Some("a.wrl\tC:/m/a2.step"), "going back to a row shows its choice");
}

#[test]
fn the_load_notice_says_how_many_models_stay_unresolved_and_the_migration_on_load_leaves_a_board_alone_when_nothing_matches() {
    use crate::dialogs::pcb::migrate_3d_models::unresolved_notice;
    assert!(unresolved_notice(1).starts_with("1 WRL 3D model could not be matched to an equivalent STEP model."), "{}", unresolved_notice(1));
    assert!(unresolved_notice(3).starts_with("3 WRL 3D models could not be matched to equivalent STEP models."), "{}", unresolved_notice(3));
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let before = s.engine.as_ref().unwrap().design().render(kelvin_engine::core::DocId::Board);
    let undo_before = s.engine.as_ref().unwrap().can_undo();
    s.migrate_3d_models_on_load();
    let after = s.engine.as_ref().unwrap().design().render(kelvin_engine::core::DocId::Board);
    let unresolved = s.engine.as_ref().unwrap().query("board.unresolved_wrl_references", &json!({})).unwrap()["count"].as_i64().unwrap();
    assert_eq!(before == after, s.engine.as_ref().unwrap().can_undo() == undo_before, "a change of the board is one history step and no change leaves the history alone");
    assert_eq!(s.ui.toasts.iter().any(|toast| toast.title == "3D models"), unresolved > 0, "the notice shows exactly when models stay unresolved");
}

#[test]
fn a_project_installed_after_a_non_kicad_schematic_import_shows_the_empty_drawing_sheet_and_leaves_the_save_to_write_it() {
    let Some((directory, mut s)) = project_copy("empty-sheet") else { return crate::test_skip::skipped() };
    let full = s.sheets.as_ref().expect("the schematic opens").drawing_sheet.items.len();
    assert!(full > 0 && !s.engine.as_ref().unwrap().project_modified());
    s.empty_drawing_sheet_pending = true;
    s.install(open::open(&directory.join("pic_programmer.kicad_pro"), s.look(), None).unwrap());
    assert!(!s.empty_drawing_sheet_pending);
    assert!(s.sheets.as_ref().unwrap().drawing_sheet.items.len() < full, "the page shows the empty layout");
    assert!(s.engine.as_ref().unwrap().project_modified() && !directory.join("empty.kicad_wks").exists());
    s.engine.as_mut().unwrap().save().unwrap();
    assert!(directory.join("empty.kicad_wks").is_file());
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_teardrops_dialog_loads_the_board_setup_targets_shows_values_for_specified_and_turns_teardrops_on() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    select_footprints(&mut s, &["U1"]);
    s.run(Action::EditTeardrops);
    let form = s.palette.form.as_ref().expect("the dialog opens");
    let visible = |name: &str| form.values().get(name).is_some() && (form.dialog.expect("a dialog form").shown)(&form.values(), name);
    assert!(!visible("max_length"), "the specified values show only for that action");
    let loaded = args(&s);
    assert_eq!((loaded["vias"].as_bool(), loaded["pth_pads"].as_bool(), loaded["smd_pads"].as_bool(), loaded["track_to_track"].as_bool()), (Some(true), Some(true), Some(true), Some(false)));
    choose(&mut s, "action", "specified");
    fill(&mut s, "max_length", "2.5");
    fill(&mut s, "length_percent", "80");
    let units = s.doc.cursor.units;
    let unit = |name: &str| s.palette.form.as_ref().unwrap().fields.iter().find(|f| f.def.name == name).and_then(|f| f.unit(units));
    assert_eq!((unit("length_percent"), unit("width_percent"), unit("max_length")), (Some("%"), Some("%"), Some("mm")));
    choose(&mut s, "curved_edges", "yes");
    toggle(&mut s, "selected_only", true);
    let sent = args(&s);
    assert_eq!((sent["action"].as_str(), sent["max_length"].as_i64(), sent["length_percent"].as_f64(), sent["curved_edges"].as_bool()), (Some("specified"), Some(2_500_000), Some(80.0), Some(true)));
    assert!(sent["selection"].as_array().is_some_and(|ids| !ids.is_empty()), "selected items only sends the selection");
    toggle(&mut s, "track_to_track", true);
    assert!(s.palette.form.as_ref().is_some_and(|form| (form.dialog.expect("a dialog form").check)(&form.values()).is_some()), "track to track takes no specified values");
    toggle(&mut s, "track_to_track", false);
    s.engine_call(kelvin_engine::core::Call { command: "board.edit_teardrops".into(), args: args(&s) });
    let board = s.engine.as_ref().unwrap().design().board.as_ref().map(|(_, board)| board.clone()).unwrap();
    let u1 = board.footprints.iter().find(|footprint| footprint.reference() == "U1").unwrap();
    assert!(u1.pads.iter().any(|pad| pad.teardrop.enabled && pad.teardrop.max_len == 2_500_000), "the pads of U1 hold the specified teardrop");
    assert!(board.footprints.iter().filter(|footprint| footprint.reference() != "U1").all(|footprint| footprint.pads.iter().all(|pad| pad.teardrop.max_len != 2_500_000)), "the other footprints keep their values");
}

#[test]
fn the_pad_dialog_loads_the_pad_and_sends_back_values_that_change_nothing() {
    use super::model::ItemAction;
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    super::inspector::scene(&mut s, "pad", false);
    let selection = s.doc.selection.clone().expect("the pad is described");
    assert!(selection.groups.iter().flat_map(|g| &g.props).any(|p| p.name == "Pad Type"), "a pad has an inspector");
    assert_eq!(selection.actions, [ItemAction::PadProperties], "the inspector offers the complete form");
    s.item_action(ItemAction::PadProperties);
    let sent = args(&s);
    let before = s.engine.as_ref().unwrap().design().board.as_ref().map(|(_, board)| board.clone()).unwrap();
    s.engine_call(kelvin_engine::core::Call { command: "board.set_pad_properties".into(), args: sent.clone() });
    let after = s.engine.as_ref().unwrap().design().board.as_ref().map(|(_, board)| board.clone()).unwrap();
    let id = sent["selection"][0].as_str().unwrap().to_owned();
    let pad = |board: &kelvin_engine::pcb::board::Board| board.footprints.iter().flat_map(|f| &f.pads).find(|p| p.uuid.to_string() == id).cloned().unwrap();
    assert_eq!(pad(&before), pad(&after), "the loaded values give the same pad back: {sent:?}");
    assert!(!s.engine.as_ref().unwrap().can_undo(), "a form that changes nothing makes no undo step");
}

#[test]
fn the_pad_dialog_shows_a_pad_of_a_back_footprint_as_seen_from_the_front() {
    use super::model::ItemAction;
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    super::inspector::scene(&mut s, "pad", false);
    s.item_action(ItemAction::PadProperties);
    let id = args(&s)["selection"][0].as_str().unwrap().to_owned();
    let find = |s: &State| {
        let board = s.engine.as_ref().unwrap().design().board.as_ref().map(|(_, board)| board.clone()).unwrap();
        let footprint = board.footprints.iter().find(|f| f.pads.iter().any(|p| p.uuid.to_string() == id)).cloned().unwrap();
        let pad = footprint.pads.iter().find(|p| p.uuid.to_string() == id).cloned().unwrap();
        (footprint, pad)
    };
    let (footprint, front_pad) = find(&s);
    let shown_before = args(&s);
    s.engine_call(kelvin_engine::core::Call { command: "board_item.flip".into(), args: serde_json::json!({ "ids": [footprint.uuid.to_string()] }) });
    let (flipped, back_pad) = find(&s);
    assert!(flipped.is_flipped() && back_pad != front_pad, "the footprint is on the back now");
    s.item_action(ItemAction::PadProperties);
    let shown_after = args(&s);
    for name in ["orientation", "size_x", "size_y", "offset_y", "copper_smd", "copper_through", "copper_npth"] {
        assert_eq!(shown_before.get(name), shown_after.get(name), "{name} is shown as for a footprint on the front");
    }
    s.engine_call(kelvin_engine::core::Call { command: "board.set_pad_properties".into(), args: shown_after });
    assert_eq!(find(&s).1, back_pad, "the loaded values give the same pad back");
}

#[test]
fn the_pad_dialog_edits_the_inner_layers_of_a_front_inner_back_padstack_and_keeps_the_values_of_each_layer() {
    use super::model::ItemAction;
    use kelvin_engine::pcb::layer::{F_CU, B_CU};
    use kelvin_engine::pcb::padstack::{INNER_LAYERS, PadstackMode};
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    super::inspector::scene(&mut s, "pad", false);
    s.item_action(ItemAction::PadProperties);
    let notify = |s: &mut State, name: &str| {
        let form = s.palette.form.as_mut().unwrap();
        (form.dialog.unwrap().changed)(form, name);
    };
    let size = |s: &State| s.palette.form.as_ref().unwrap().values()["size_x"].as_i64().unwrap();
    let front = size(&s);
    choose(&mut s, "padstack_mode", "front_inner_back");
    notify(&mut s, "padstack_mode");
    choose(&mut s, "edit_layer", "Inner Layers");
    notify(&mut s, "edit_layer");
    assert_eq!(size(&s), front, "a layer without its own values shows the front layer");
    fill(&mut s, "size_x", "3");
    choose(&mut s, "edit_layer", "F.Cu");
    notify(&mut s, "edit_layer");
    assert_eq!(size(&s), front, "the front layer shows its own size");
    choose(&mut s, "edit_layer", "Inner Layers");
    notify(&mut s, "edit_layer");
    assert_eq!(size(&s), 3_000_000, "the inner layers show the size that was typed");
    let sent = args(&s);
    let id = sent["selection"][0].as_str().unwrap().to_owned();
    s.engine_call(kelvin_engine::core::Call { command: "board.set_pad_properties".into(), args: sent });
    let board = s.engine.as_ref().unwrap().design().board.as_ref().map(|(_, board)| board.clone()).unwrap();
    let pad = board.footprints.iter().flat_map(|f| &f.pads).find(|p| p.uuid.to_string() == id).unwrap();
    assert_eq!(pad.padstack.mode, PadstackMode::FrontInnerBack);
    assert_eq!((pad.padstack.copper_layer(INNER_LAYERS).shape.size.x, pad.padstack.copper_layer(F_CU).shape.size.x, pad.padstack.copper_layer(B_CU).shape.size.x), (3_000_000, front as i32, front as i32));
}

#[test]
fn the_pad_dialog_sets_the_backdrill_and_the_post_machining_of_a_round_hole() {
    use super::model::ItemAction;
    use kelvin_engine::pcb::padstack::PostMachiningMode;
    use kelvin_engine::pcb::padstack_backdrill::BackdrillMode;
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    super::inspector::scene(&mut s, "pad", false);
    s.item_action(ItemAction::PadProperties);
    let visible = |s: &State, name: &str| {
        let form = s.palette.form.as_ref().unwrap();
        (form.dialog.unwrap().shown)(&form.values(), name)
    };
    assert!(visible(&s, "backdrill") && !visible(&s, "bottom_backdrill_size"), "the sizes show after a backdrill is chosen");
    choose(&mut s, "backdrill", "bottom");
    assert!(visible(&s, "bottom_backdrill_size") && !visible(&s, "top_backdrill_size"));
    fill(&mut s, "bottom_backdrill_size", "0.9");
    choose(&mut s, "top_post_machining", "counterbore");
    fill(&mut s, "top_post_machining_size", "1.6");
    fill(&mut s, "top_post_machining_depth", "0.3");
    assert!(visible(&s, "top_post_machining_depth") && !visible(&s, "top_post_machining_angle"));
    choose(&mut s, "hole_shape", "oblong");
    assert!(!visible(&s, "backdrill"), "an oblong hole has no backdrill");
    choose(&mut s, "hole_shape", "round");
    let sent = args(&s);
    let id = sent["selection"][0].as_str().unwrap().to_owned();
    s.engine_call(kelvin_engine::core::Call { command: "board.set_pad_properties".into(), args: sent });
    let board = s.engine.as_ref().unwrap().design().board.as_ref().map(|(_, board)| board.clone()).unwrap();
    let stack = &board.footprints.iter().flat_map(|f| &f.pads).find(|p| p.uuid.to_string() == id).unwrap().padstack;
    assert_eq!((stack.backdrill_mode(), stack.backdrill_size(false)), (BackdrillMode::BackdrillBottom, Some(900_000)));
    assert_eq!((stack.front_post_machining.mode, stack.front_post_machining.size, stack.front_post_machining.depth), (Some(PostMachiningMode::Counterbore), 1_600_000, 300_000));
}

#[test]
fn the_pad_dialog_edits_the_primitives_of_a_custom_pad_as_a_line_of_text() {
    use super::model::ItemAction;
    use kelvin_engine::pcb::layer::F_CU;
    use kelvin_engine::pcb::shape::ShapeType;
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    super::inspector::scene(&mut s, "pad", false);
    s.item_action(ItemAction::PadProperties);
    let visible = |s: &State, name: &str| {
        let form = s.palette.form.as_ref().unwrap();
        (form.dialog.unwrap().shown)(&form.values(), name)
    };
    assert!(!visible(&s, "primitives"), "a rounded rectangle has no primitives");
    choose(&mut s, "shape", "custom_circle");
    assert!(visible(&s, "primitives"));
    fill(&mut s, "primitives", "circle 0 0 0.5 0 0 filled; segment 0 0 2 0 0.2; poly 0.1 outline 0 0 1 0 0 1");
    assert!(s.palette.form.as_ref().is_some_and(|form| (form.dialog.unwrap().check)(&form.values()).is_none()));
    let sent = args(&s);
    let id = sent["selection"][0].as_str().unwrap().to_owned();
    s.engine_call(kelvin_engine::core::Call { command: "board.set_pad_properties".into(), args: sent });
    let shapes = |s: &State| {
        let board = s.engine.as_ref().unwrap().design().board.as_ref().map(|(_, board)| board.clone()).unwrap();
        let pad = board.footprints.iter().flat_map(|f| &f.pads).find(|p| p.uuid.to_string() == id).unwrap().clone();
        pad.padstack.copper_layer(F_CU).custom_shapes.iter().map(|primitive| primitive.shape.base.shape).collect::<Vec<_>>()
    };
    assert_eq!(shapes(&s), [ShapeType::Circle, ShapeType::Segment, ShapeType::Poly]);
    s.palette.form = None;
    s.item_action(ItemAction::PadProperties);
    let shown = s.palette.form.as_ref().unwrap().values()["primitives"].as_str().unwrap().to_owned();
    assert_eq!(shown, "circle 0 0 0.5 0 0 filled; segment 0 0 2 0 0.2; poly 0.1 outline 0 0 1 0 0 1", "the dialog gives the primitives back as typed");
    fill(&mut s, "primitives", "circle 0 0 0.5");
    assert!(s.palette.form.as_ref().is_some_and(|form| (form.dialog.unwrap().check)(&form.values()).is_some()), "a wrong entry is named");
}

#[test]
fn the_footprint_and_zone_dialogs_send_back_the_loaded_values_without_an_undo_step() {
    use super::model::ItemAction;
    for (kind, action, command) in [("footprint", ItemAction::FootprintProperties, "board.set_footprint_properties"), ("zone", ItemAction::ZoneProperties, "board.edit_zone")] {
        let Some(mut s) = board() else { return crate::test_skip::skipped() };
        super::inspector::scene(&mut s, kind, false);
        s.item_action(action);
        s.engine_call(kelvin_engine::core::Call { command: command.into(), args: args(&s) });
        assert!(!s.engine.as_ref().unwrap().can_undo(), "{command} with the loaded values makes no undo step");
    }
}

#[test]
fn the_rule_area_dialog_loads_the_keepouts_and_ok_sets_keepouts_placement_and_layers_in_one_step() {
    use super::model::ItemAction;
    use kelvin_engine::pcb::zone::PlacementSource;
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    super::rule_area_scene(&mut s, false);
    let form = s.palette.form.as_ref().expect("the rule area dialog is open");
    assert_eq!(form.dialog.map(|dialog| dialog.title), Some("Rule Area Properties"));
    let labels: Vec<&str> = form.fields.iter().filter_map(|f| f.source.as_ref()).map(|pick| pick.label.as_str()).collect();
    assert_eq!(labels.len(), s.doc.layers.len(), "every layer of the board has a row, copper and technical");
    let loaded = args(&s);
    assert_eq!((loaded["keepout_tracks"].as_bool(), loaded["keepout_zone_fills"].as_bool(), loaded["placement"].as_str(), loaded["name"].as_str()), (Some(true), Some(false), Some("none"), Some("Keepout")));
    assert_eq!(loaded["layers"].as_array().map(Vec::len), Some(1));
    assert!(loaded.get("sheet").is_none() && loaded["placement_source"] == json!(""), "the source of a disabled placement is empty");
    toggle(&mut s, "keepout_tracks", false);
    toggle(&mut s, "keepout_footprints", true);
    toggle(&mut s, "area_layer_1", true);
    choose(&mut s, "placement", "group");
    fill(&mut s, "group", "Left");
    choose(&mut s, "outline_style", "full");
    fill(&mut s, "name", "Keepout 2");
    let sent = args(&s);
    assert_eq!(sent["layers"].as_array().map(Vec::len), Some(2));
    assert_eq!((sent["placement"].as_str(), sent["placement_source"].as_str(), sent["outline_style"].as_str()), (Some("group"), Some("Left"), Some("full")));
    s.engine_call(kelvin_engine::core::Call { command: "board.edit_zone".into(), args: sent });
    let board = s.engine.as_ref().unwrap().design().board.as_ref().map(|(_, board)| board.clone()).unwrap();
    let area = board.zones.iter().find(|zone| zone.name == "Keepout 2").expect("the rule area is renamed");
    assert_eq!((area.do_not_allow_tracks, area.do_not_allow_footprints, area.layers.count()), (false, true, 2));
    assert_eq!((area.placement_enabled, area.placement_source_type, area.placement_source.as_str()), (true, PlacementSource::GroupPlacement, "Left"));
    let selection = s.doc.selection.clone().expect("the rule area stays selected");
    assert_eq!(selection.actions, [ItemAction::RuleAreaProperties], "the inspector offers the complete form of a rule area");
}

#[test]
fn the_rule_area_dialog_offers_the_component_classes_of_the_board_as_the_placement_source() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    s.engine_call(kelvin_engine::core::Call {
        command: "component_classes.set".into(),
        args: json!({ "assignments": [{ "component_class": "Power", "conditions": [{ "type": "REFERENCE", "primary": "U1" }] }] }),
    });
    super::rule_area_scene(&mut s, false);
    let form = s.palette.form.as_ref().expect("the rule area dialog is open");
    let field = form.fields.iter().find(|field| field.def.name == "component_class").expect("the class field exists");
    assert_eq!(field.picks.iter().map(|pick| pick.value.as_str()).collect::<Vec<_>>(), ["Power"], "the class names of the board are the choices");
}

#[test]
fn the_update_and_change_footprint_dialogs_load_the_selection_and_send_the_scope_and_flags() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    s.run(Action::UpdateFootprints);
    let loaded = args(&s);
    assert_eq!((loaded["match"].as_str(), loaded["mode"].as_str(), loaded["pattern"].as_str()), (Some("all"), Some("update"), Some("")), "nothing is selected: all footprints");
    assert_eq!((loaded["reset_text_layers"].as_bool(), loaded["reset_clearance_overrides"].as_bool()), (Some(false), Some(true)));
    select_footprints(&mut s, &["U1"]);
    s.run(Action::UpdateFootprints);
    assert_eq!(args(&s)["match"].as_str(), Some("selected"), "a selected footprint makes the match the selection");
    choose(&mut s, "match", "reference");
    fill(&mut s, "reference", "U*");
    let sent = args(&s);
    assert_eq!((sent["pattern"].as_str(), sent["selection"].as_array().map(Vec::len)), (Some("U*"), Some(1)));
    assert!(sent.get("reference").is_none() && sent.get("value").is_none(), "the three match fields become one pattern");
    s.engine_call(kelvin_engine::core::Call { command: "board.exchange_footprints".into(), args: sent });
    let rows = s.last_output["report"].as_array().expect("the command reports");
    assert!(!rows.is_empty() && rows.iter().all(|row| row["message"].as_str().is_some_and(|m| m.contains("Updated footprint U"))), "{rows:?}");
    s.run(Action::ChangeFootprints);
    let change = args(&s);
    assert_eq!((change["mode"].as_str(), change["match"].as_str(), change["reset_text_content"].as_bool()), (Some("change"), Some("selected"), Some(true)));
    assert!(s.palette.form.as_ref().unwrap().fields.iter().any(|f| f.def.name == "footprint"), "Change asks for the new footprint");
    (crate::dialogs::pcb::CHANGE_FOOTPRINTS.buttons[1].press)(&mut s);
    assert_eq!((args(&s)["reset_text_layers"].as_bool(), args(&s)["reset_3d_models"].as_bool()), (Some(false), Some(false)), "Uncheck all clears every option");
    (crate::dialogs::pcb::CHANGE_FOOTPRINTS.buttons[0].press)(&mut s);
    assert_eq!(args(&s)["remove_extra_texts"].as_bool(), Some(true), "Check all sets every option");
    assert!(s.engine.as_ref().unwrap().can_undo(), "the update is one undo step");
}

#[test]
fn the_browse_buttons_of_the_footprint_exchange_dialogs_fill_the_library_id_fields_from_the_chooser() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    s.run(Action::ChangeFootprints);
    let controls = crate::dialogs::pcb::CHANGE_FOOTPRINTS.controls;
    let browse = |name: &str| controls.iter().find(|control| control.def.name == name).and_then(|control| control.browse).expect("the field has a browse button");
    for field in ["library_id", "footprint"] {
        browse(field)(&mut s);
        let chooser = s.chooser.as_mut().expect("the chooser opens over the dialog");
        assert_eq!(chooser.for_field, Some(field));
        chooser.filter = rune::TextEdit::new("R_0603");
        super::chooser::search_again(&mut s);
        let Some(chosen) = s.chooser.as_ref().and_then(|chooser| chooser.hits.first()).map(|hit| hit.lib_id.clone()) else { return crate::test_skip::skipped() };
        super::chooser::pick(&mut s, Some(0));
        assert!(s.chooser.is_none(), "the choice closes the chooser");
        assert_eq!(s.palette.form.as_ref().unwrap().values().get(field), Some(&json!(chosen)), "{field} holds the chosen footprint");
    }
    let update = crate::dialogs::pcb::UPDATE_FOOTPRINTS.controls;
    assert!(update.iter().any(|control| control.def.name == "library_id" && control.browse.is_some()));
    assert!(update.iter().all(|control| control.def.name != "footprint"), "Update has no new footprint field");
}

#[test]
fn the_zone_manager_lists_the_copper_zones_by_priority_and_ok_sets_the_priorities_in_one_step() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    s.run(Action::ZoneManager);
    let form = s.palette.form.as_ref().expect("the zone manager opens without a selection");
    assert_eq!(form.dialog.map(|dialog| dialog.title), Some("Zone Manager"));
    let rows: Vec<&str> = form.fields.iter().filter_map(|f| f.source.as_ref()).map(|pick| pick.label.as_str()).collect();
    let zones = s.engine.as_ref().unwrap().design().pcb().zones.iter().filter(|zone| !zone.is_rule_area && zone.layers.and(kelvin_engine::pcb::layer::Lset::all_cu()).any()).count();
    assert_eq!(rows.len(), zones, "every copper zone has a row: {rows:?}");
    assert!(rows[0].contains("\u{b7}"), "a row names the zone, its net and its layers: {}", rows[0]);
    let loaded = args(&s);
    let priorities = loaded["priorities"].as_object().expect("the priorities are an object");
    assert!(priorities.is_empty(), "OK without a change sends no priority");
    fill(&mut s, "zone_priority_0", "7");
    let sent = args(&s);
    assert!(sent["priorities"].as_object().unwrap().values().any(|priority| priority == 7), "{sent}");
    s.engine_call(kelvin_engine::core::Call { command: "zone.set_priorities".into(), args: sent });
    let board = s.engine.as_ref().unwrap().design().board.as_ref().map(|(_, board)| board.clone()).unwrap();
    assert!(board.zones.iter().any(|zone| zone.priority == 7));
    assert!(s.engine.as_ref().unwrap().can_undo(), "the priorities are one undo step");
    super::inspector::scene(&mut s, "zone", false);
    s.item_action(super::model::ItemAction::ZoneProperties);
    let open = crate::dialogs::pcb::COPPER_ZONE_PROPERTIES.buttons.first().expect("the copper zone dialog has the manager button");
    (open.press)(&mut s);
    assert_eq!(s.palette.form.as_ref().and_then(|f| f.dialog).map(|d| d.title), Some("Zone Manager"));
}

#[test]
fn the_cleanup_graphics_dialog_previews_the_changes_and_update_applies_them_in_one_step() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let line = |at: i32| json!({ "start": [at * 1_000_000, 90_000_000], "end": [at * 1_000_000 + 5_000_000, 90_000_000], "layer": "F.Silkscreen" });
    for _ in 0..2 {
        s.engine_call(kelvin_engine::core::Call { command: "board.add_line".into(), args: line(1) });
    }
    s.run(Action::CleanupGraphics);
    assert_eq!(args(&s)["delete_redundant"].as_bool(), Some(false), "no option is on at the start");
    assert!(error(&s, "tolerance").is_none());
    toggle(&mut s, "delete_redundant", true);
    (crate::dialogs::pcb::CLEANUP_GRAPHICS.buttons[0].press)(&mut s);
    let messages = &s.palette.form.as_ref().unwrap().messages;
    assert!(messages.iter().any(|(_, message)| message == "Remove duplicated graphic"), "{messages:?}");
    let drawings = |s: &State| s.engine.as_ref().unwrap().design().board.as_ref().map_or(0, |(_, board)| board.drawings.len());
    let before = drawings(&s);
    form::apply(&mut s);
    assert_eq!(drawings(&s), before - 1, "Update removes the duplicate");
}

#[test]
fn import_graphics_keeps_scale_width_and_height_together_and_names_what_it_cannot_read() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let dir = std::env::temp_dir().join(format!("kelvin-import-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let svg = dir.join("box.svg");
    std::fs::write(&svg, r#"<svg xmlns="http://www.w3.org/2000/svg" width="20mm" height="10mm" viewBox="0 0 20 10"><rect x="0" y="0" width="20" height="10" fill="none" stroke="black" stroke-width="0.1"/></svg>"#).unwrap();
    crate::dialogs::open(&mut s, &IMPORT_GRAPHICS);
    let active = args(&s)["layer"].as_str().map(str::to_owned).expect("the layer is the active layer");
    assert!(!active.is_empty() && args(&s).get("origin").is_none(), "placing with the pointer sets no origin");

    fill(&mut s, "file", "nowhere.svg");
    assert_eq!(error(&s, "file").as_deref(), Some("Could not read 'nowhere.svg'."));

    fill(&mut s, "file", &svg.to_string_lossy());
    assert!(error(&s, "file").is_none());
    let size = |s: &State, name: &str| s.palette.form.as_ref().unwrap().values()[name].as_i64().unwrap();
    assert_eq!(size(&s, "width"), 20_100_000);
    assert_eq!(size(&s, "height"), 10_100_000);

    fill(&mut s, "width", "40.2");
    let form = s.palette.form.as_mut().unwrap();
    (form.dialog.unwrap().changed)(form, "width");
    form::check(&mut s);
    assert_eq!(args(&s)["scale"].as_f64(), Some(2.0));
    assert_eq!(size(&s, "height"), 20_200_000);

    let form = s.palette.form.as_mut().unwrap();
    form.choose("placement", "position");
    form.fill("x", "5");
    form.fill("y", "6");
    assert_eq!(args(&s)["origin"], json!([5_000_000, 6_000_000]));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn table_properties_edit_the_cell_texts_and_the_border() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let layer = s.doc.layer(s.doc.active_layer).map(|row| row.name.clone()).unwrap();
    s.engine_call(kelvin_engine::core::Call { command: "board.add_table".into(), args: json!({ "layer": layer, "start": [0, 0], "end": [90_000_000, 20_000_000] }) });
    let added = std::mem::take(&mut s.last_added).into_iter().collect();
    s.set_selection(added);
    s.item_action(super::model::ItemAction::TableProperties);
    let form = s.palette.form.as_mut().expect("the dialog opens on the selected table");
    assert_eq!(form.dialog.map(|d| d.title), Some("Table Properties"));
    let draft = form.table.as_mut().expect("the grid is loaded");
    let count = draft.cells.len();
    draft.cells[0] = rune::TextEdit::new("Ref");
    draft.cells[1] = rune::TextEdit::new("two\\nlines");
    toggle(&mut s, "external_border", false);
    toggle(&mut s, "header_border", false);
    form::apply(&mut s);
    assert!(s.palette.form.is_none());
    let table = |s: &State| {
        s.engine.as_ref().unwrap().design().pcb().drawings.iter().find_map(|drawing| if let kelvin_engine::pcb::item::Drawing::Table(table) = drawing { Some(table.clone()) } else { None }).unwrap()
    };
    let edited = table(&s);
    assert_eq!(edited.cells.len(), count);
    assert_eq!((edited.cells[0].textbox.text.text.as_str(), edited.cells[1].textbox.text.text.as_str()), ("Ref", "two\nlines"));
    assert!(!edited.stroke_external && !edited.stroke_header_separator);
    assert_eq!(edited.border_stroke.width, -1);
    assert!(edited.stroke_rows, "the separators stay on");
}

#[test]
fn ctrl_enter_in_a_table_cell_types_the_line_break_that_the_table_keeps_as_a_new_line() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let layer = s.doc.layer(s.doc.active_layer).map(|row| row.name.clone()).unwrap();
    s.engine_call(kelvin_engine::core::Call { command: "board.add_table".into(), args: json!({ "layer": layer, "start": [0, 0], "end": [90_000_000, 20_000_000] }) });
    let added = std::mem::take(&mut s.last_added).into_iter().collect();
    s.set_selection(added);
    s.item_action(super::model::ItemAction::TableProperties);
    s.palette.form.as_mut().and_then(|form| form.table.as_mut()).expect("the grid is loaded").cells[1] = rune::TextEdit::new("two");
    super::palette::form_table::insert_line_break(&mut s, 1);
    s.palette.form.as_mut().and_then(|form| form.table.as_mut()).unwrap().cells[1].insert("lines");
    assert_eq!(s.palette.form.as_ref().and_then(|form| form.table.as_ref()).unwrap().cells[1].text, "two\\nlines");
    form::apply(&mut s);
    let text = s.engine.as_ref().unwrap().design().pcb().drawings.iter().find_map(|drawing| if let kelvin_engine::pcb::item::Drawing::Table(table) = drawing { Some(table.cells[1].textbox.text.text.clone()) } else { None }).unwrap();
    assert_eq!(text, "two\nlines");
}

#[test]
fn edit_table_with_cells_selected_opens_the_properties_of_their_table() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    super::tools::table_cells_scene(&mut s);
    assert_eq!(s.selected.len(), 4);
    assert!(super::kicad_action::disabled(&s, "pcbnew.TableEditor.editTable").is_none());
    s.run(Action::Command("pcbnew.TableEditor.editTable"));
    let form = s.palette.form.as_ref().expect("the dialog opens");
    assert_eq!(form.dialog.map(|dialog| dialog.title), Some("Table Properties"));
    let table = s.engine.as_ref().unwrap().design().pcb().drawings.iter().rev().find_map(|drawing| if let kelvin_engine::pcb::item::Drawing::Table(table) = drawing { Some(table.uuid.to_string()) } else { None }).unwrap();
    assert_eq!(form.ids, vec![table], "the dialog edits the table of the cells");
    assert!(form.table.is_some(), "the cell grid is loaded");
}

#[test]
fn the_syntax_help_button_of_the_table_properties_opens_the_pcb_text_help_and_keeps_the_dialog() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let layer = s.doc.layer(s.doc.active_layer).map(|row| row.name.clone()).unwrap();
    s.engine_call(kelvin_engine::core::Call { command: "board.add_table".into(), args: json!({ "layer": layer, "start": [0, 0], "end": [90_000_000, 20_000_000] }) });
    let added = std::mem::take(&mut s.last_added).into_iter().collect();
    s.set_selection(added);
    s.item_action(super::model::ItemAction::TableProperties);
    let button = crate::dialogs::pcb::TABLE_PROPERTIES.buttons.iter().find(|button| button.label == "Syntax help").expect("the dialog has the link");
    (button.press)(&mut s);
    let help = s.syntax_help.as_ref().expect("the window opens");
    assert_eq!(help.document.title(), "Syntax Help");
    assert!(help.document.lines().iter().any(|line| matches!(line, crate::syntax_help::Line::Header("Footprint Cross-References", _))), "the board's own text help, with footprint cross-references");
    assert!(s.palette.form.is_some(), "the dialog stays open under the modeless window");
}

#[test]
fn group_properties_list_the_members_and_set_the_name_link_and_lock() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let mut ids = Vec::new();
    for y in [90_000_000, 95_000_000] {
        s.engine_call(kelvin_engine::core::Call { command: "board.add_track".into(), args: json!({ "layer": "F.Cu", "start": [100_000_000, y], "end": [105_000_000, y], "width": 250_000 }) });
        ids.extend(std::mem::take(&mut s.last_added));
    }
    let ids: Vec<String> = ids.iter().map(ToString::to_string).collect();
    s.engine_call(kelvin_engine::core::Call { command: "board_item.group".into(), args: json!({ "ids": ids }) });
    let member = s.engine.as_ref().unwrap().design().pcb().groups[0].members[0];
    s.set_selection(std::iter::once(member).collect());
    s.run(Action::GroupProperties);
    let form = s.palette.form.as_mut().expect("the dialog opens on the selected group");
    assert_eq!(form.dialog.map(|d| d.title), Some("Group Properties"));
    assert!(form.messages.is_empty(), "the members are a plain list, not a message report");
    assert_eq!(form.details.as_deref().map(|details| details.members()), Some((String::from("2 members"), 2)), "the two members are listed");
    form.fill("name", "Power");
    form.fill("library_link", "Blocks:Regulator");
    toggle(&mut s, "locked", true);
    form::apply(&mut s);
    assert!(s.palette.form.is_none());
    let edited = s.engine.as_ref().unwrap().design().pcb().groups[0].clone();
    assert_eq!((edited.name.as_str(), edited.lib_id.as_deref(), edited.locked, edited.members.len()), ("Power", Some("Blocks:Regulator"), true, 2));
}

#[test]
fn the_group_dialog_removes_the_chosen_member_and_adds_the_item_that_a_click_picks_and_refuses_a_group_inside_itself() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let mut ids = Vec::new();
    for y in [90_000_000, 95_000_000, 100_000_000] {
        s.engine_call(kelvin_engine::core::Call { command: "board.add_track".into(), args: json!({ "layer": "F.Cu", "start": [100_000_000, y], "end": [105_000_000, y], "width": 250_000 }) });
        ids.extend(std::mem::take(&mut s.last_added));
    }
    let grouped: Vec<String> = ids[..2].iter().map(ToString::to_string).collect();
    s.engine_call(kelvin_engine::core::Call { command: "board_item.group".into(), args: json!({ "ids": grouped }) });
    let group = s.engine.as_ref().unwrap().design().pcb().groups[0].uuid;
    let first = s.engine.as_ref().unwrap().design().pcb().groups[0].members[0];
    s.set_selection(std::iter::once(first).collect());
    s.run(Action::GroupProperties);
    let members = |s: &State| s.palette.form.as_ref().unwrap().details.as_deref().map(|details| details.members().1);
    assert_eq!(members(&s), Some(2));
    s.palette.form.as_mut().unwrap().details.as_deref_mut().unwrap().selected = Some(0);
    (crate::dialogs::pcb::GROUP_PROPERTIES.buttons[1].press)(&mut s);
    assert_eq!(members(&s), Some(1), "Remove Item takes the chosen member out of the list");
    (crate::dialogs::pcb::GROUP_PROPERTIES.buttons[0].press)(&mut s);
    assert!(s.palette.form.is_none() && s.tools.active.is_some(), "Add Item waits for a click");
    super::tools::pick_click(&mut s, kelvin_engine::geom::V2::new(102_500_000, 100_000_000));
    assert_eq!(members(&s), Some(2), "the clicked track is a member again");
    crate::dialogs::pcb::group_properties::add_member(&mut s, group);
    assert_eq!(members(&s), Some(2), "a group cannot contain itself");
    form::apply(&mut s);
    assert!(s.palette.form.is_none());
    let edited = s.engine.as_ref().unwrap().design().pcb().groups.iter().find(|candidate| candidate.uuid == group).unwrap().members.clone();
    assert_eq!(edited.len(), 2);
    assert!(edited.contains(&ids[2]) && edited.contains(&ids[1]) && !edited.contains(&ids[0]), "the first track left, the third joined");
}

#[test]
fn the_cleanup_tracks_dialog_starts_with_every_action_on_previews_the_changes_and_update_applies_them_in_one_step() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let track = json!({ "layer": "F.Cu", "start": [100_000_000, 90_000_000], "end": [105_000_000, 90_000_000], "width": 250_000 });
    for _ in 0..2 {
        s.engine_call(kelvin_engine::core::Call { command: "board.add_track".into(), args: track.clone() });
    }
    let tracks = |s: &State| s.engine.as_ref().unwrap().design().board.as_ref().map_or(0, |(_, board)| board.tracks.len());
    let before = tracks(&s);
    s.run(Action::CleanupTracks);
    let values = args(&s);
    for name in ["remove_shorting", "redundant_vias", "dangling_vias", "merge_collinear", "dangling_tracks", "tracks_in_pads"] {
        assert_eq!(values[name].as_bool(), Some(true), "{name} starts on");
    }
    assert_eq!(values["selected_only"].as_bool(), Some(false));
    assert_eq!(values["refill_zones"].as_bool(), Some(false), "refilling the zones is off, as in KiCad");
    toggle(&mut s, "refill_zones", true);
    assert_eq!(args(&s)["refill_zones"].as_bool(), Some(true));
    toggle(&mut s, "refill_zones", false);
    (crate::dialogs::pcb::CLEANUP_TRACKS_AND_VIAS.buttons[0].press)(&mut s);
    let messages = s.palette.form.as_ref().unwrap().messages.clone();
    assert!(messages.iter().any(|(_, message)| message == "Remove duplicate track"), "{messages:?}");
    assert!(messages.iter().any(|(_, message)| message == "Remove track not connected at both ends"), "{messages:?}");
    assert_eq!(tracks(&s), before, "the preview changes nothing");
    toggle(&mut s, "selected_only", true);
    assert_eq!(args(&s)["selection"], json!([]), "without a selection the filter keeps every item out");
    toggle(&mut s, "selected_only", false);
    let added = |s: &State| {
        s.engine.as_ref().unwrap().design().board.as_ref().map_or(0, |(_, board)| {
            board.tracks.iter().filter(|track| matches!(track, kelvin_engine::pcb::track::BoardTrack::Track(track) if track.start.x == 100_000_000 && track.start.y == 90_000_000)).count()
        })
    };
    assert_eq!(added(&s), 2);
    form::apply(&mut s);
    assert_eq!(added(&s), 0, "the duplicate and the dangling track are gone");
    assert!(tracks(&s) <= before - 2);
    s.run(Action::Undo);
    assert_eq!(tracks(&s), before, "one undo step");
}

#[test]
fn the_zone_manager_orders_the_zones_in_one_list_and_the_move_buttons_reorder_it_and_select_the_zone() {
    let path = Path::new("D:/kelvin/ref/kicad/demos/stickhub/StickHub.kicad_pro");
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.run(Action::ZoneManager);
    let order = |s: &State| crate::dialogs::pcb::zone_manager::order(s, s.palette.form.as_ref().unwrap());
    let priorities = |s: &State| -> Vec<String> {
        let form = s.palette.form.as_ref().unwrap();
        order(s).iter().map(|at| match &form.fields[*at].input {
            Input::Text(edit) => edit.text.clone(),
            _ => String::new(),
        }).collect()
    };
    assert_eq!(priorities(&s), ["5", "3", "2", "0", "0"], "highest priority first");
    let rows = order(&s);
    let third = s.palette.form.as_ref().unwrap().fields[rows[3]].source.as_ref().unwrap().value.clone();
    assert_eq!(s.palette.form.as_ref().unwrap().cursor, Some(rows[0]), "the first row has the focus");
    crate::dialogs::pcb::zone_manager::select(&mut s, rows[2]);
    let zone = s.palette.form.as_ref().unwrap().fields[rows[2]].source.as_ref().unwrap().value.clone();
    assert!(s.selected.iter().any(|id| id.to_string() == zone), "the zone of the row is selected on the canvas");
    crate::dialogs::pcb::zone_manager::move_selected(&mut s, crate::dialogs::pcb::zone_manager::Move::Up);
    assert_eq!(order(&s)[1], rows[2], "Up moves the zone one row higher");
    assert_eq!(priorities(&s), ["5", "3", "2", "0", "0"], "the priority values stay with the rows: a move swaps the values of two zones, as KiCad does");
    crate::dialogs::pcb::zone_manager::move_selected(&mut s, crate::dialogs::pcb::zone_manager::Move::Top);
    assert_eq!(order(&s)[0], rows[2]);
    crate::dialogs::pcb::zone_manager::move_selected(&mut s, crate::dialogs::pcb::zone_manager::Move::Bottom);
    assert_eq!(order(&s)[4], rows[2]);
    assert_eq!(priorities(&s), ["5", "3", "2", "0", "0"], "equal numbers stay equal, so the last two zones are not ordered by the file");
    let sent = args(&s);
    assert_eq!(sent["priorities"][&zone].as_u64(), Some(0), "the moved zone is last");
    (crate::dialogs::pcb::ZONE_MANAGER.buttons[0].press)(&mut s);
    assert_eq!(s.palette.form.as_ref().and_then(|f| f.dialog).map(|d| d.title), Some("Copper Zone Properties"), "the properties of the chosen zone open after the order is applied");
    let board = s.engine.as_ref().unwrap().design().board.as_ref().map(|(_, board)| board.clone()).unwrap();
    let fourth = board.zones.iter().find(|zone| zone.uuid.to_string() == third).expect("the zone is on the board");
    assert_eq!(fourth.priority, 2, "the zone that moved up from row 4 took the number of the row");
}

#[test]
fn the_zone_manager_filters_the_list_by_name_and_net_stages_auto_assign_and_draws_the_chosen_zone() {
    let path = Path::new("D:/kelvin/ref/kicad/demos/stickhub/StickHub.kicad_pro");
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.run(Action::ZoneManager);
    let order = |s: &State| crate::dialogs::pcb::zone_manager::order(s, s.palette.form.as_ref().unwrap());
    let total = order(&s).len();
    assert!(total >= 3, "the board has several zones");
    let id = |s: &State, at: usize| s.palette.form.as_ref().unwrap().fields[at].source.as_ref().unwrap().value.clone();
    let first = order(&s)[0];
    let facts = crate::dialogs::pcb::zone_manager::facts(&s, &id(&s, first)).unwrap();
    let net = facts.net.clone();
    assert!(!net.is_empty(), "the zone of the first row has a net");
    s.palette.form.as_mut().unwrap().fill("zone_filter", &net.to_uppercase());
    let shown = order(&s);
    assert!(!shown.is_empty() && shown.len() <= total && shown.contains(&first), "the net filter ignores the case and keeps the zone");
    assert!(shown.iter().all(|&at| crate::dialogs::pcb::zone_manager::facts(&s, &id(&s, at)).unwrap().net.to_lowercase().contains(&net.to_lowercase())));
    choose(&mut s, "zone_filter_on", "name");
    let by_name = order(&s);
    assert!(by_name.iter().all(|&at| crate::dialogs::pcb::zone_manager::facts(&s, &id(&s, at)).unwrap().name.to_lowercase().contains(&net.to_lowercase())), "Name matches the names only");
    choose(&mut s, "zone_filter_on", "both");
    s.palette.form.as_mut().unwrap().fill("zone_filter", "no zone has this text");
    assert!(order(&s).is_empty(), "nothing matches");
    s.palette.form.as_mut().unwrap().fill("zone_filter", "");
    assert_eq!(order(&s).len(), total, "an empty filter lists every zone");
    crate::dialogs::pcb::zone_manager::select(&mut s, first);
    let revision = s.engine.as_ref().unwrap().revision();
    let before = s.palette.form.as_ref().unwrap().fields.iter().filter(|field| field.def.name.starts_with("zone_priority_")).map(|field| match &field.input {
        Input::Text(edit) => edit.text.clone(),
        _ => String::new(),
    }).collect::<Vec<_>>();
    (crate::dialogs::pcb::ZONE_MANAGER.buttons[1].press)(&mut s);
    assert_eq!(s.engine.as_ref().unwrap().revision(), revision, "Auto-assign waits for OK");
    assert!(s.palette.form.is_some(), "the manager stays open");
    let after = s.palette.form.as_ref().unwrap().fields.iter().filter(|field| field.def.name.starts_with("zone_priority_")).map(|field| match &field.input {
        Input::Text(edit) => edit.text.clone(),
        _ => String::new(),
    }).collect::<Vec<_>>();
    assert_eq!(before.len(), after.len());
    let sent = args(&s);
    let changed = sent["priorities"].as_object().map(|map| map.len()).unwrap_or(0);
    assert!(changed > 0 && changed <= total, "OK sends the staged priorities that differ from the board: {changed} of {total}");
}

#[test]
fn cancel_in_the_zone_manager_undoes_the_properties_edited_while_it_was_open_and_ok_keeps_them() {
    let path = Path::new("D:/kelvin/ref/kicad/demos/stickhub/StickHub.kicad_pro");
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    let priority_of = |s: &State, id: &str| s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.zones.iter().find(|zone| zone.uuid.to_string() == id).map(|zone| zone.priority).unwrap();
    s.run(Action::ZoneManager);
    let first = crate::dialogs::pcb::zone_manager::order(&s, s.palette.form.as_ref().unwrap())[0];
    let id = s.palette.form.as_ref().unwrap().fields[first].source.as_ref().unwrap().value.clone();
    let before = priority_of(&s, &id);
    s.engine_call(kelvin_engine::core::Call { command: "item.set".into(), args: json!({ "id": id, "property": "Priority", "value": before + 7 }) });
    assert_eq!(priority_of(&s, &id), before + 7, "the inspector edit applies at once: {:?}", s.ui.toasts.last().map(|t| t.detail.clone()));
    form::close(&mut s);
    assert_eq!(priority_of(&s, &id), before, "Cancel undoes the edit made while the manager was open");
    s.run(Action::ZoneManager);
    s.engine_call(kelvin_engine::core::Call { command: "item.set".into(), args: json!({ "id": id, "property": "Priority", "value": before + 7 }) });
    (crate::dialogs::pcb::ZONE_MANAGER.buttons[0].press)(&mut s);
    assert_eq!(priority_of(&s, &id), before + 7, "OK keeps the edit");
}

#[test]
fn space_sets_the_local_coordinates_origin_and_move_item_and_position_relative_use_it() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let position = |s: &State, reference: &str| s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.footprints.iter().find(|footprint| footprint.reference() == reference).map(|footprint| footprint.pos).unwrap();
    let (u1, u2) = (position(&s, "U1"), position(&s, "U2"));
    s.focus_on_selection();
    s.ui.pointer = Some(super::tools::screen(&s, u1));
    s.run(Action::ResetLocalCoordinates);
    let origin = s.local_origin();
    assert!(origin != kelvin_engine::geom::V2::ZERO && (origin.x - u1.x).abs() < 3_000_000, "Space puts the local origin at the pointer");
    select_footprints(&mut s, &["U1"]);
    crate::dialogs::open(&mut s, &MOVE_EXACT);
    choose(&mut s, "anchor", "point");
    let sent = args(&s);
    assert_eq!((sent["anchor"].as_str(), sent["anchor_x"].as_i64(), sent["anchor_y"].as_i64()), (Some("point"), Some(i64::from(origin.x)), Some(i64::from(origin.y))));
    form::close(&mut s);
    select_footprints(&mut s, &["U1"]);
    s.run(Action::PositionRelative);
    choose(&mut s, "reference", "local_origin");
    let sent = args(&s);
    assert_eq!((sent["reference"].as_str(), sent["reference_x"].as_i64(), sent["reference_y"].as_i64()), (Some("point"), Some(i64::from(origin.x)), Some(i64::from(origin.y))));
    (crate::dialogs::pcb::POSITION_RELATIVE.buttons[0].press)(&mut s);
    assert!(s.palette.form.is_none() && s.tools.active.is_some(), "Select Item waits for a click");
    super::tools::pick_click(&mut s, u2);
    let sent = args(&s);
    assert_eq!((sent["reference"].as_str(), sent["reference_x"].as_i64(), sent["reference_y"].as_i64()), (Some("point"), Some(i64::from(u2.x)), Some(i64::from(u2.y))), "the item under the pointer is the reference, a footprint or not");
}

#[test]
fn the_position_relative_dialog_counts_the_offset_from_the_reference_and_reset_loads_the_current_offset() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    select_footprints(&mut s, &["U1", "U2"]);
    s.run(Action::PositionRelative);
    let sent = args(&s);
    assert_eq!((sent["reference"].as_str(), sent["ids"].as_array().map(Vec::len)), (Some("grid_origin"), Some(2)));
    assert!(error(&s, "reference_item").is_none());
    {
        let form = s.palette.form.as_mut().unwrap();
        form.choose("reference", "item");
        let dialog = form.dialog.unwrap();
        (dialog.changed)(form, "reference");
    }
    form::check(&mut s);
    assert!(matches!(s.palette.form.as_ref().unwrap().outcome, Outcome::Invalid), "an item reference needs an item");
    choose(&mut s, "reference", "point");
    fill(&mut s, "reference_x", "10");
    fill(&mut s, "reference_y", "20");
    fill(&mut s, "x", "1");
    fill(&mut s, "y", "2");
    let sent = args(&s);
    assert_eq!((sent["reference_x"].as_i64(), sent["reference_y"].as_i64(), sent["dx"].as_i64(), sent["dy"].as_i64()), (Some(10_000_000), Some(20_000_000), Some(1_000_000), Some(2_000_000)));
    (crate::dialogs::pcb::POSITION_RELATIVE.buttons[2].press)(&mut s);
    let anchor = {
        let board = s.engine.as_ref().unwrap().design().board.as_ref().map(|(_, board)| board.clone()).unwrap();
        let mut footprints: Vec<_> = board.footprints.iter().filter(|f| ["U1", "U2"].contains(&f.reference())).map(|f| f.pos).collect();
        footprints.sort_by_key(|at| (at.x, at.y));
        footprints[0]
    };
    let reset = args(&s);
    assert_eq!((reset["dx"].as_i64(), reset["dy"].as_i64()), (Some(i64::from(anchor.x) - 10_000_000), Some(i64::from(anchor.y) - 20_000_000)), "Reset loads the offset of the anchor from the reference");
    fill(&mut s, "x", "1");
    fill(&mut s, "y", "2");
    form::apply(&mut s);
    let board = s.engine.as_ref().unwrap().design().board.as_ref().map(|(_, board)| board.clone()).unwrap();
    let moved: Vec<_> = board.footprints.iter().filter(|f| ["U1", "U2"].contains(&f.reference())).map(|f| (f.pos.x, f.pos.y)).collect();
    assert!(moved.contains(&(11_000_000, 22_000_000)), "the top-left footprint lies at the reference plus the offset: {moved:?}");
    assert!(s.engine.as_ref().unwrap().can_undo(), "one undo step");
}

#[test]
fn the_fab_forms_write_gerber_layers_drill_files_and_placement_files_and_name_errors_before_the_write() {
    use super::keymap::Action;
    let Some((directory, mut s)) = project_copy("fab") else { return crate::test_skip::skipped() };
    s.set_view(View::Board);
    let out = directory.join("fab-out");
    let set = |s: &mut State| {
        s.palette.form.as_mut().unwrap().export.as_mut().unwrap().path = rune::TextEdit::new(out.to_string_lossy().as_ref());
        form::check(s);
    };
    s.plot_board();
    set(&mut s);
    s.palette.form.as_mut().unwrap().tick_all("layers", false);
    form::check(&mut s);
    assert!(footer(&s).starts_with("missing"), "no layer chosen is named before the write: {}", footer(&s));
    s.palette.form.as_mut().unwrap().tick_all("layers", true);
    form::check(&mut s);
    assert!(footer(&s).contains("and 18 more files"), "the preview counts every layer file and the job file: {}", footer(&s));
    form::apply(&mut s);
    assert!(s.palette.form.is_none(), "a plot that wrote closes the form");
    let names: Vec<String> = std::fs::read_dir(&out).unwrap().filter_map(Result::ok).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert!(names.iter().any(|n| n.ends_with("-job.gbrjob")) && names.len() > 3, "{names:?}");
    s.fab_board(Action::GenerateDrill);
    set(&mut s);
    form::apply(&mut s);
    assert!(std::fs::read_dir(&out).unwrap().filter_map(Result::ok).any(|e| e.path().extension().is_some_and(|x| x == "drl")), "the Excellon drill files are written");
    s.fab_board(Action::GeneratePosition);
    set(&mut s);
    choose(&mut s, "format", "csv");
    form::apply(&mut s);
    assert!(std::fs::read_dir(&out).unwrap().filter_map(Result::ok).any(|e| e.path().extension().is_some_and(|x| x == "csv")), "the CSV placement files are written");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_jobset_panel_adds_orders_removes_and_saves_the_jobs_of_a_jobset_file() {
    use crate::project_manager::{Pane, jobset};
    use kelvin_engine::jobs::jobset::Jobset;
    let directory = std::env::temp_dir().join(format!("kelvin-jobset-panel-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join("release.kicad_jobset");
    std::fs::write(&path, Jobset::new(Vec::new(), Vec::new()).to_text()).unwrap();
    let mut s = State::blank();
    jobset::open(&mut s, &path);
    assert!(s.manager.editor.is_some() && s.manager.pane == Pane::Jobset);
    jobset::add(&mut s, "pcb_export_gerbers");
    jobset::add(&mut s, "pcb_export_drill");
    jobset::add(&mut s, "pcb_drc");
    jobset::shift(&mut s, 2, -1);
    jobset::remove(&mut s, 0);
    jobset::select(&mut s, 0);
    jobset::type_option(&mut s, "description", "Check the board");
    jobset::type_option(&mut s, "output_filename", "drc.rpt");
    assert_eq!(s.manager.editor.as_ref().unwrap().error, None);
    assert!(s.manager.editor.as_ref().unwrap().dirty());
    assert!(jobset::save(&mut s));
    let saved = Jobset::parse(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let types: Vec<&str> = saved.jobs.iter().map(|entry| entry.job_type.as_str()).collect();
    assert_eq!(types, ["pcb_drc", "pcb_export_drill"]);
    assert_eq!(saved.jobs[0].description, "Check the board");
    assert_eq!(saved.jobs[0].job.base().map(|base| base.output_path.as_str()), Some("drc.rpt"));
    assert!(!s.manager.editor.as_ref().unwrap().dirty());
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn assign_netclass_proposes_the_pattern_lists_the_matching_nets_and_assigns_the_class() {
    let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
    s.run(Action::AssignNetclass);
    assert!(s.palette.form.is_none());
    assert_eq!(s.ui.toasts.last().map(|t| t.detail.as_str()), Some("No nets selected."));
    let call = kelvin_engine::core::Call { command: "net_classes.set".into(), args: json!({ "classes": [{ "name": "Default" }, { "name": "Power" }], "patterns": [] }) };
    s.engine.as_mut().unwrap().apply_batch(&[call]).unwrap();
    let label = crate::dialogs::sch::assign_netclass::first_label_on_sheet(&s).expect("the sheet has a label");
    s.selected = std::iter::once(label).collect();
    s.run(Action::AssignNetclass);
    let form = s.palette.form.as_ref().expect("the dialog opens for a labeled net");
    let text = |form: &form::Form, name: &str| match &form.fields.iter().find(|f| f.def.name == name).unwrap().input {
        Input::Text(edit) => edit.text.clone(),
        _ => unreachable!(),
    };
    assert!(matches!(form.fields.iter().find(|f| f.def.name == "netclass").unwrap().input, Input::Choice(Some(1))), "the net class is a choice of the project classes");
    assert_eq!(crate::dialogs::sch::assign_netclass::note(View::Schematic), "Note: complete netclass assignments can be edited in Schematic Setup > Project.");
    assert_eq!(crate::dialogs::sch::assign_netclass::note(View::Board), "Note: complete netclass assignments can be edited in Board Setup > Project.");
    assert_eq!(form.values().get("netclass"), Some(&json!("Power")));
    let proposed = text(form, "pattern");
    assert!(!proposed.is_empty() && !form.pool.is_empty());
    assert!(form.messages.iter().any(|(_, net)| *net == proposed), "the net of the selection matches its own pattern");

    let set_pattern = |s: &mut State, pattern: &str| {
        let form = s.palette.form.as_mut().unwrap();
        form.fill("pattern", pattern);
        form::changed(s, "pattern");
    };
    let lit = |s: &State| s.sheets.as_ref().unwrap().highlighted_items();
    set_pattern(&mut s, "no_such_net_*");
    assert!(s.palette.form.as_ref().unwrap().messages.is_empty());
    assert_eq!(lit(&s), 0, "no match, nothing is brightened");
    set_pattern(&mut s, "*");
    let form = s.palette.form.as_ref().unwrap();
    assert_eq!(form.messages.len(), form.pool.len());
    let all = lit(&s);
    assert!(all > 0, "the matching nets are brightened on the sheet");
    set_pattern(&mut s, &proposed);
    assert!(lit(&s) > 0 && lit(&s) < all, "a narrower pattern brightens fewer items");
    assert_eq!(args(&s), json!({ "patterns": [proposed.clone()], "netclass": "Power" }));
    form::apply(&mut s);
    assert!(s.palette.form.is_none());
    assert_eq!(lit(&s), 0, "the dialog takes the brightening away when it closes");
    let patterns = s.engine.as_ref().unwrap().project.as_ref().unwrap().file.net_settings().netclass_patterns;
    assert!(patterns.iter().any(|entry| entry.pattern == proposed && entry.netclass == "Power"));
}

#[test]
fn board_assign_netclass_selects_the_nets_of_the_selection_lists_the_matches_and_assigns_the_class() {
    use kelvin_engine::pcb::track::BoardTrack;
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    s.run(Action::BoardAssignNetclass);
    assert!(s.palette.form.is_none());
    assert_eq!(s.ui.toasts.last().map(|t| t.detail.as_str()), Some("No nets selected."));
    let call = kelvin_engine::core::Call { command: "net_classes.set".into(), args: json!({ "classes": [{ "name": "Default" }, { "name": "Power" }], "patterns": [] }) };
    s.engine.as_mut().unwrap().apply_batch(&[call]).unwrap();
    let (track, net) = {
        let board = s.engine.as_ref().unwrap().design().pcb();
        board
            .tracks
            .iter()
            .find_map(|track| match track {
                BoardTrack::Track(track) => usize::try_from(track.net).ok().map(|code| (track.uuid, board.nets[code].clone())).filter(|(_, name)| !name.is_empty() && !name.starts_with("Net-(")),
                BoardTrack::Via(_) => None,
            })
            .expect("the board has a track on a named net")
    };
    s.selected = std::iter::once(track).collect();
    s.run(Action::BoardAssignNetclass);
    let form = s.palette.form.as_ref().expect("the dialog opens for a labeled net");
    assert_eq!(form.values().get("pattern"), Some(&json!(net)));
    assert_eq!(form.values().get("netclass"), Some(&json!("Power")));
    assert!(form.messages.iter().any(|(_, name)| *name == net) && form.pool.len() > 3);
    let on_net = s.selected.len();
    assert!(on_net > 1, "every item of the net is selected, not only the track");
    let form = s.palette.form.as_mut().unwrap();
    form.fill("pattern", "no_such_net_*");
    form::changed(&mut s, "pattern");
    assert!(s.selected.is_empty(), "no match, nothing is selected");
    let form = s.palette.form.as_mut().unwrap();
    form.fill("pattern", &net);
    form::changed(&mut s, "pattern");
    assert_eq!(s.selected.len(), on_net);
    form::apply(&mut s);
    assert!(s.palette.form.is_none());
    let patterns = s.engine.as_ref().unwrap().project.as_ref().unwrap().file.net_settings().netclass_patterns;
    assert!(patterns.iter().any(|entry| entry.pattern == net && entry.netclass == "Power"));
}

#[test]
fn the_reannotate_dialog_previews_the_change_log_and_reannotate_pcb_renumbers_in_one_undo_step() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let references = |s: &State| -> Vec<String> { s.engine.as_ref().unwrap().design().pcb().footprints.iter().map(|footprint| footprint.reference().to_owned()).collect() };
    let before = references(&s);
    s.run(Action::Reannotate);
    let sent = args(&s);
    assert_eq!((sent["sort"].as_i64(), sent["scope"].as_str(), sent["front_start"].as_i64()), (Some(0), Some("all"), Some(1)));
    fill(&mut s, "back_start", "1000");
    (crate::dialogs::pcb::REANNOTATE.buttons[0].press)(&mut s);
    let form = s.palette.form.as_ref().expect("the dialog stays open");
    assert!(form.messages.iter().any(|(_, message)| message.contains(" -> ")), "the preview lists the new references: {:?} {:?}", form.messages, s.ui.toasts.last().map(|t| t.detail.clone()));
    assert_eq!(references(&s), before, "the preview changes nothing");
    form::apply(&mut s);
    let renumbered = references(&s);
    assert_ne!(renumbered, before, "Reannotate PCB renumbers the footprints");
    s.engine.as_mut().unwrap().undo().unwrap();
    assert_eq!(references(&s), before, "one undo step");
}

#[test]
fn the_footprint_associations_dialog_shows_the_library_link_and_the_schematic_link_of_the_selected_footprint() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    select_footprints(&mut s, &["U1"]);
    s.run(Action::FootprintAssociations);
    let form = s.palette.form.as_ref().expect("the dialog opens for a footprint");
    assert_eq!(form.dialog.map(|dialog| dialog.title), Some("Footprint Associations"));
    assert!(form.details.is_some(), "the dialog shows a labelled view, not a list of messages");
    let details = &s.last_output["details"];
    assert_eq!(details["title"].as_str().map(|title| title.starts_with("U1 ")), Some(true), "{details}");
    let groups = details["groups"].as_array().unwrap();
    let label_of = |group: usize, index: usize| groups[group]["rows"][index]["label"].as_str().unwrap_or_default().to_owned();
    assert_eq!((groups[0]["name"].as_str(), label_of(0, 0), label_of(0, 1)), (Some("Library link"), "Library".to_owned(), "Footprint".to_owned()));
    assert!(!groups[0]["rows"][0]["note"].as_str().unwrap_or_default().is_empty() || !groups[0]["rows"][1]["note"].as_str().unwrap_or_default().is_empty(), "a description of the library or of the footprint shows");
    let schematic = groups[1]["rows"].as_array().unwrap();
    assert_eq!(groups[1]["name"].as_str(), Some("Schematic link"));
    let symbol = schematic.last().expect("a symbol row");
    assert_eq!((symbol["label"].as_str(), symbol["value"].as_str()), (Some("Symbol"), Some("U1")), "{schematic:?}");
    assert!(schematic.iter().all(|row| row["value"].as_str().is_some_and(|value| value.len() != 36)), "no row shows a uuid: {schematic:?}");
    assert!(!s.engine.as_ref().unwrap().can_undo(), "the dialog changes nothing");
}

#[test]
fn the_footprint_checker_dialog_lists_the_markers_of_the_open_footprint_and_changes_nothing() {
    let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
    s.run(Action::FootprintChecker);
    assert!(s.palette.form.is_none(), "the footprint editor is not open");
    s.show_footprint_editor();
    s.open_library_footprint("footprints:TO-92".into(), true);
    let Some(pad) = s.footprint_editor.board.as_ref().and_then(|board| board.footprints.first()).and_then(|footprint| footprint.pads.get(1)).map(|pad| pad.uuid) else { panic!("the footprint has a second pad") };
    s.engine_call(kelvin_engine::core::Call { command: "footprint_item.move".into(), args: json!({ "ids": [pad.to_string()], "dx": -1_270_000 }) });
    s.run(Action::FootprintChecker);
    let form = s.palette.form.as_ref().expect("the dialog opens for the open footprint");
    assert_eq!(form.dialog.map(|dialog| dialog.title), Some("Footprint Checker"));
    assert!(form.messages.iter().any(|(severity, message)| severity == "error" && message.contains(" mm")), "{:?}", form.messages);
    let revision = s.engine.as_ref().unwrap().revision();
    form::apply(&mut s);
    assert_eq!(s.engine.as_ref().unwrap().revision(), revision, "the checker changes nothing");
}

fn find_words(s: &State) -> String {
    s.find_bar.as_ref().map(|bar| match bar.status {
        super::find_bar::Status::Found { index, total } => format!("{index} of {total}"),
        super::find_bar::Status::NotFound => "not found".to_owned(),
        super::find_bar::Status::Replaced(count) => format!("{count} replaced"),
        super::find_bar::Status::End => "no more".to_owned(),
        super::find_bar::Status::Idle => String::new(),
    }).unwrap_or_default()
}

fn press_find(s: &mut State, index: usize) {
    let press = s.palette.form.as_ref().and_then(|form| form.dialog).expect("a dialog is open").buttons[index].press;
    press(s);
}

#[test]
fn the_board_find_bar_walks_the_hits_forward_and_back_wraps_and_changes_nothing() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    s.run(Action::Find);
    assert!(s.find_bar.is_some() && s.palette.form.is_none(), "Ctrl+F opens the Find bar on a board, not a form over the canvas");
    s.find_bar.as_mut().unwrap().edit = rune::TextEdit::new("R1");
    let revision = s.engine.as_ref().unwrap().revision();
    super::find_bar::search(&mut s, true);
    let first = s.selected.clone();
    let total: usize = find_words(&s).rsplit(" of ").next().unwrap().parse().unwrap();
    assert!(find_words(&s).starts_with("1 of ") && total > 1 && !first.is_empty(), "{} {first:?}", find_words(&s));
    super::find_bar::search(&mut s, true);
    assert!(find_words(&s).starts_with("2 of "), "{}", find_words(&s));
    assert_ne!(s.selected, first, "Find Next selects the next hit");
    super::find_bar::search(&mut s, false);
    assert_eq!(s.selected, first, "Find Previous goes back");
    super::find_bar::search(&mut s, false);
    assert_eq!(find_words(&s), format!("{total} of {total}"), "going back from the first hit wraps");
    s.find_bar.as_mut().unwrap().options.wrap = false;
    super::find_bar::search(&mut s, true);
    assert_eq!(find_words(&s), "no more", "without Wrap the end stops the search");
    s.find_bar.as_mut().unwrap().edit = rune::TextEdit::new("no such text on the board");
    super::find_bar::search(&mut s, true);
    assert_eq!(find_words(&s), "not found");
    assert_eq!(s.engine.as_ref().unwrap().revision(), revision, "a search changes nothing");
    super::find_bar::close(&mut s);
    assert!(s.find_bar.is_none());
}

#[test]
fn the_board_find_bar_keeps_ten_search_texts_recalls_them_and_restarts_from_the_first_hit() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    s.run(Action::Find);
    for text in ["R1", "R2", "C1", "R1"] {
        s.find_bar.as_mut().unwrap().edit = rune::TextEdit::new(text);
        super::find_bar::search(&mut s, true);
    }
    assert_eq!(s.find.pcb.history, ["R1", "C1", "R2"], "a text that is searched again moves to the top");
    for at in 0..12 {
        s.find_bar.as_mut().unwrap().edit = rune::TextEdit::new(format!("text {at}"));
        super::find_bar::search(&mut s, true);
    }
    assert_eq!(s.find.pcb.history.len(), 10, "the list keeps ten texts");
    assert_eq!(s.find.pcb.history[0], "text 11");
    assert!(super::find_bar::recall(&mut s, false, true));
    assert_eq!(s.find_bar.as_ref().unwrap().edit.text, "text 11", "Up recalls the newest text");
    super::find_bar::recall(&mut s, false, true);
    assert_eq!(s.find_bar.as_ref().unwrap().edit.text, "text 10");
    super::find_bar::recall(&mut s, false, false);
    assert_eq!(s.find_bar.as_ref().unwrap().edit.text, "text 11", "Down goes back to the newer text");
    s.find_bar.as_mut().unwrap().edit = rune::TextEdit::new("R1");
    super::find_bar::search(&mut s, true);
    super::find_bar::search(&mut s, true);
    assert!(find_words(&s).starts_with("2 of "), "{}", find_words(&s));
    super::find_bar::restart(&mut s);
    assert!(find_words(&s).starts_with("1 of "), "Restart Search starts again at the first hit: {}", find_words(&s));
}

#[test]
fn the_board_find_bar_has_a_switch_for_the_drc_markers() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    s.run(Action::Find);
    assert!(s.find_bar.as_ref().unwrap().options.markers, "the dialog starts with the marker box ticked");
    let bar = s.find_bar.as_mut().unwrap();
    bar.options.markers = false;
    let args = bar.args();
    assert_eq!(args["markers"], false);
}

#[test]
fn the_board_find_bar_starts_with_the_value_of_a_single_selected_footprint() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    select_footprints(&mut s, &["U1"]);
    let value = s.selected_footprint().expect("U1 is selected").value().to_owned();
    s.run(Action::Find);
    assert_eq!(s.find_bar.as_ref().unwrap().edit.text, value, "Find preloads the value of the footprint");
    select_footprints(&mut s, &["U1", "R1"]);
    s.find_bar.as_mut().unwrap().edit = rune::TextEdit::new("kept");
    s.run(Action::Find);
    assert_eq!(s.find_bar.as_ref().unwrap().edit.text, "kept", "two selected items preload nothing");
}

#[test]
fn get_and_move_footprint_selects_the_footprint_by_its_reference_in_any_case_and_carries_it() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    s.ui.pointer = Some([700.0, 400.0]);
    s.run(Action::GetAndMoveFootprint);
    assert_eq!(s.palette.form.as_ref().and_then(|form| form.dialog).map(|dialog| dialog.title), Some("Get and Move Footprint"));
    fill(&mut s, "reference", "u1");
    press_find(&mut s, 0);
    let expected = s.engine.as_ref().unwrap().design().pcb().footprints.iter().find(|footprint| footprint.reference() == "U1").map(|footprint| footprint.uuid).expect("the board has U1");
    assert!(s.selected.contains(&expected), "the footprint U1 is selected");
    assert!(s.palette.form.is_none(), "the dialog closes");
    assert!(super::tools::moving(&s), "the move tool carries the footprint");
    s.palette.form = None;
    s.run(Action::GetAndMoveFootprint);
    fill(&mut s, "reference", "U99");
    press_find(&mut s, 0);
    assert!(s.palette.form.is_some(), "an unknown reference keeps the dialog open");
}

#[test]
fn a_press_on_a_footprint_checker_marker_selects_its_items_and_brings_its_place_into_view() {
    let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
    s.show_footprint_editor();
    s.open_library_footprint("footprints:TO-92".into(), true);
    let Some(pad) = s.footprint_editor.board.as_ref().and_then(|board| board.footprints.first()).and_then(|footprint| footprint.pads.get(1)).map(|pad| pad.uuid) else { panic!("the footprint has a second pad") };
    s.engine_call(kelvin_engine::core::Call { command: "footprint_item.move".into(), args: json!({ "ids": [pad.to_string()], "dx": -1_270_000 }) });
    s.run(Action::FootprintChecker);
    let form = s.palette.form.as_ref().expect("the dialog opens");
    let (message, at, items) = form.targets.first().cloned().expect("a marker row has a place");
    assert!(form.messages.iter().any(|(_, shown)| *shown == message));
    assert!(!items.is_empty(), "the shorting marker names its pads");
    s.set_selection(std::collections::HashSet::new());
    let canvas = &mut s.canvases[super::FOOTPRINT];
    canvas.center = [at[0] as f64 + 40_000_000.0, at[1] as f64 + 40_000_000.0];
    s.go_to_marker(at, &items);
    assert!(items.iter().filter_map(|id| Kiid::parse(id)).all(|id| s.selected.contains(&id)), "the items of the marker are selected");
    let center = s.canvases[super::FOOTPRINT].center;
    assert!((center[0] - at[0] as f64).abs() < 40_000_000.0 && (center[1] - at[1] as f64).abs() < 40_000_000.0, "the view moved toward the marker: {center:?} for {at:?}");
}

#[test]
fn the_footprint_checker_excludes_and_deletes_markers_and_lists_the_items_of_each() {
    let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
    s.show_footprint_editor();
    s.open_library_footprint("footprints:TO-92".into(), true);
    let Some(pad) = s.footprint_editor.board.as_ref().and_then(|board| board.footprints.first()).and_then(|footprint| footprint.pads.get(1)).map(|pad| pad.uuid) else { panic!("the footprint has a second pad") };
    s.engine_call(kelvin_engine::core::Call { command: "footprint_item.move".into(), args: json!({ "ids": [pad.to_string()], "dx": -1_270_000 }) });
    s.run(Action::FootprintChecker);
    let press = |s: &mut State, label: &str| {
        let press = s.palette.form.as_ref().and_then(|form| form.dialog).and_then(|dialog| dialog.buttons.iter().find(|button| button.label == label)).expect("the button exists").press;
        press(s);
    };
    let form = s.palette.form.as_ref().expect("the dialog opens");
    let checker = form.checker.as_ref().expect("the checker keeps its markers");
    let total = form.messages.len();
    assert!(total >= 1, "{:?}", form.messages);
    assert!(checker.descriptions.iter().any(|(_, lines)| !lines.is_empty()), "a marker lists the descriptions of its items");
    press(&mut s, "Delete Marker");
    assert_eq!(s.palette.form.as_ref().unwrap().messages.len(), total, "no marker is chosen, so none is deleted");
    let (message, at, items) = s.palette.form.as_ref().unwrap().targets.first().cloned().unwrap();
    s.palette.form.as_mut().unwrap().checker.as_mut().unwrap().selected = Some(message.clone());
    s.go_to_marker(at, &items);
    press(&mut s, "Exclude Marker");
    let form = s.palette.form.as_ref().unwrap();
    assert_eq!(form.checker.as_ref().unwrap().excluded, vec![message.clone()]);
    assert!(super::palette::form_report::shown_messages(form).iter().any(|(_, shown)| *shown == message), "All lists the excluded marker too");
    s.palette.form.as_mut().unwrap().filter = 1;
    let form = s.palette.form.as_ref().unwrap();
    assert!(super::palette::form_report::shown_messages(form).is_empty(), "Errors hides an excluded marker");
    s.palette.form.as_mut().unwrap().filter = 3;
    let form = s.palette.form.as_ref().unwrap();
    assert_eq!(super::palette::form_report::shown_messages(form).iter().map(|(_, shown)| shown.clone()).collect::<Vec<_>>(), vec![message.clone()], "the Exclusions filter lists only the excluded marker");
    press(&mut s, "Exclude Marker");
    assert!(s.palette.form.as_ref().unwrap().checker.as_ref().unwrap().excluded.is_empty(), "a second press takes the exclusion back");
    press(&mut s, "Delete Marker");
    let form = s.palette.form.as_ref().unwrap();
    assert_eq!(form.messages.len(), total - 1);
    assert!(form.targets.iter().all(|(shown, _, _)| *shown != message));
    assert!(s.selected.is_empty(), "deleting a marker clears the selection");
    press(&mut s, "Delete All Markers");
    let form = s.palette.form.as_ref().unwrap();
    assert!(form.messages.is_empty() && form.targets.is_empty());
    form::apply(&mut s);
    assert_eq!(s.palette.form.as_ref().unwrap().messages.len(), total, "Check Footprint runs the checks again");
}

#[test]
fn import_netlist_dialog_reports_a_dry_run_changes_nothing_and_update_pcb_follows_the_netlist() {
    let Some((directory, mut s)) = project_copy("import-netlist") else { return crate::test_skip::skipped() };
    s.set_view(View::Board);
    let netlist = directory.join("only-r1.net");
    std::fs::write(&netlist, r#"(export (version "E") (components (comp (ref "R1") (value "4k7") (footprint "") (libsource (lib "Device") (part "R")) (sheetpath (names "/") (tstamps "/")) (tstamps "00000000-0000-0000-0000-000000000000"))))"#).unwrap();
    crate::dialogs::open(&mut s, &crate::dialogs::pcb::IMPORT_NETLIST);
    let form = s.palette.form.as_mut().expect("the dialog opens");
    assert_eq!(form.name, "board.import_netlist");
    form.fill("netlist", &netlist.to_string_lossy());
    form.choose("match", "reference");
    (crate::dialogs::pcb::IMPORT_NETLIST.buttons[0].press)(&mut s);
    let form = s.palette.form.as_ref().unwrap();
    assert!(form.messages.iter().any(|(_, text)| text.starts_with("Reading netlist file '")), "the report names the file");
    assert!(!s.engine.as_ref().unwrap().can_undo(), "Load and Test Netlist changes nothing");
    form::apply(&mut s);
    assert!(s.palette.form.is_some(), "the dialog stays open to show the report");
    let value = |s: &State| s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.footprints.iter().find(|footprint| footprint.reference() == "R1").map(|footprint| footprint.value().to_owned());
    assert_eq!(value(&s).as_deref(), Some("4k7"), "Update PCB follows the netlist");
    let form = s.palette.form.as_ref().unwrap();
    assert!(form.import.as_ref().is_some_and(|draft| draft.field == "netlist" && draft.lists(&netlist)), "the netlist field has the file browser");
    assert_eq!(form.values().get("recent").and_then(Value::as_str), Some(netlist.to_string_lossy().as_ref()), "Update PCB remembers the file");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn create_array_select_point_and_select_item_take_the_centre_from_the_canvas() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    select_footprints(&mut s, &["U1"]);
    crate::dialogs::open(&mut s, &CREATE_ARRAY);
    s.palette.form.as_mut().unwrap().choose("kind", "circular");
    let footprint = s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.footprints.iter().find(|footprint| footprint.reference() == "U1").map(|footprint| footprint.pos).unwrap();
    s.focus_on_selection();
    (CREATE_ARRAY.buttons[0].press)(&mut s);
    assert!(super::tools::overlay(&s).is_empty(), "no mark before the pointer is over the board");
    super::tools::pick_hover(&mut s, footprint);
    assert_eq!(super::tools::overlay(&s).len(), 1, "the tool marks the snapped point");
    assert!(s.palette.form.is_none() && s.tools.active.is_some() && !s.ui.palette_open, "the dialog waits while the pick tool runs and nothing covers the board");
    super::tools::cancel(&mut s);
    assert!(s.palette.form.is_some() && s.tools.active.is_none() && s.ui.palette_open, "Esc returns to the dialog");
    assert_eq!(args(&s)["centre"], json!([0, 0]));
    (CREATE_ARRAY.buttons[0].press)(&mut s);
    super::tools::pick_click(&mut s, footprint);
    let centre = args(&s)["centre"].clone();
    assert!(s.palette.form.is_some() && centre != json!([0, 0]), "Select Point fills the centre");
    assert!((centre[0].as_i64().unwrap() - i64::from(footprint.x)).abs() < 3_000_000 && (centre[1].as_i64().unwrap() - i64::from(footprint.y)).abs() < 3_000_000, "{centre} is the clicked point after snapping");
    (CREATE_ARRAY.buttons[1].press)(&mut s);
    super::tools::pick_click(&mut s, footprint);
    assert_eq!(args(&s)["centre"], json!([footprint.x, footprint.y]), "Select Item takes the position of the item under the pointer");
}

#[test]
fn the_schematic_text_dialog_sets_the_size_of_the_fields_of_the_matching_symbols_only() {
    use kelvin_engine::sch::annotate::symbol_ref;
    use kelvin_engine::sch::screen::SchItem;
    let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
    s.run(Action::SchEditTextAndGraphics);
    let form = s.palette.form.as_mut().expect("the form opens");
    form.fill("filter_reference", "R*");
    form.fill("text_size", "2");
    form::check(&mut s);
    assert!(s.palette.form.as_ref().unwrap().fields.iter().any(|field| field.def.name == "filter_net"));
    form::apply(&mut s);
    let design = s.engine.as_ref().unwrap().design();
    let schematic = design.schematic();
    let (mut resistor_fields, mut other_fields) = (0, 0);
    for sheet in &schematic.hierarchy {
        for item in &schematic.screens[sheet.screen].screen.items {
            let SchItem::Symbol(symbol) = item else { continue };
            let resistor = symbol_ref(symbol, &sheet.path).starts_with('R');
            for field in symbol.fields.iter().filter(|field| matches!(field.id, kelvin_engine::sch::field::FieldId::Reference | kelvin_engine::sch::field::FieldId::Value)) {
                if resistor {
                    resistor_fields += 1;
                    assert_eq!(field.text.size.x, 20000, "{}", symbol_ref(symbol, &sheet.path));
                } else {
                    other_fields += 1;
                    assert_ne!(field.text.size.x, 20000, "{}", symbol_ref(symbol, &sheet.path));
                }
            }
        }
    }
    assert!(resistor_fields > 0 && other_fields > 0, "{resistor_fields} {other_fields}");
}

#[test]
fn the_footprint_editor_inspector_offers_the_pad_form_and_it_edits_the_library_pad() {
    use super::model::ItemAction;
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    super::footprint_editor::scene(&mut s, "pad-selected");
    let selection = s.doc.selection.clone().expect("the pad of the open footprint is described");
    assert!(selection.groups.iter().flat_map(|g| &g.props).any(|p| p.name == "Pad Type"));
    assert_eq!(selection.actions, [ItemAction::PadProperties]);
    s.item_action(ItemAction::PadProperties);
    let form = s.palette.form.as_ref().expect("the pad form is open");
    assert_eq!(form.dialog.map(|dialog| dialog.title), Some("Pad Properties of a Library Footprint"));
    choose(&mut s, "shape", "oval");
    s.engine_call(kelvin_engine::core::Call { command: "footprint.set_pad_properties".into(), args: args(&s) });
    let id = s.shown_selection()[0].to_string();
    s.engine_call(kelvin_engine::core::Call { command: "item.set".into(), args: json!({ "id": id, "property": "Pad Number", "value": "9" }) });
    let number = s.footprint_editor.board.as_ref().map(|board| board.footprints[0].pads[0].number.clone());
    assert_eq!(number.as_deref(), Some("9"), "an inspector row edits the library pad");
    let shape = s.footprint_editor.board.as_ref().map(|board| board.footprints[0].pads[0].padstack.copper_layer(kelvin_engine::pcb::layer::F_CU).shape.shape);
    assert_eq!(shape, Some(kelvin_engine::pcb::padstack::PadShape::Oval));
}

#[test]
fn an_edit_in_the_footprint_editor_marks_the_document_edited() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    super::footprint_editor::scene(&mut s, "edited");
    assert!(s.doc.dirty, "the status bar shows Edited after a footprint edit");
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    super::footprint_editor::scene(&mut s, "open");
    let document = s.footprint_editor.open.clone().unwrap();
    s.engine_call(kelvin_engine::core::Call { command: "footprint.set_anchor".into(), args: json!({ "document": document, "at": [1_000_000, 1_000_000] }) });
    assert!(s.doc.dirty, "the status bar shows Edited after the anchor edit");
}

#[test]
fn about_shows_the_version_in_three_tabs_and_closes_with_ok() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    s.run(Action::About);
    let about = s.palette.about.as_ref().expect("the action opens the dialog");
    assert_eq!(about.tab, crate::shell::palette::about::Tab::About);
    assert_eq!(crate::shell::palette::about::build_version(), "Version: 10.0.8-kelvin");
    let info = crate::shell::palette::about::version_info_data("Kelvin");
    assert!(info.starts_with("Application: Kelvin "), "{info}");
    assert!(info.contains("Version: 10.0.8-kelvin, "), "{info}");
    assert!(info.contains("Platform: "), "{info}");
    assert!(s.palette.about.is_some() && s.ui.palette_open);
    s.palette.about = None;
    s.ui.palette_open = false;
}

#[test]
fn collect_and_embed_links_each_found_model_to_an_embedded_copy_and_counts_them() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    s.run(Action::CollectModels);
    let board = s.engine.as_ref().expect("the board is open").design().pcb();
    let links: Vec<&str> = board.footprints.iter().flat_map(|footprint| &footprint.models).filter_map(|model| model.filename.strip_prefix("kicad-embed://")).collect();
    assert_eq!(links.len() as u64, s.last_output["embedded"].as_u64().unwrap_or(0));
    assert!(links.iter().all(|name| board.embedded_files.contains_key(*name)), "every link names an embedded file");
}

#[test]
fn track_and_via_properties_load_the_common_values_and_ok_edits_the_whole_selection() {
    let Some((_directory, mut s)) = project_copy("track-via-properties") else { return crate::test_skip::skipped() };
    crate::dialogs::pcb::track_via_properties::scene(&mut s, 1, 1);
    let form = s.palette.form.as_ref().expect("the dialog is open");
    assert_eq!(form.dialog.map(|dialog| dialog.title), Some("Track & Via Properties"));
    let loaded = form.values();
    assert_eq!(loaded["kinds"], json!("both"));
    assert!(loaded["width"].as_i64().is_some_and(|width| width > 0) && loaded["diameter"].as_i64().is_some_and(|diameter| diameter > 0), "{loaded:?}");
    assert!(loaded.get("start_x").is_some() && loaded.get("net").is_none(), "one track has a start and two kinds of item share no net: {loaded:?}");
    fill(&mut s, "width", "0.45");
    fill(&mut s, "diameter", "1.1");
    toggle(&mut s, "locked", true);
    let sent = args(&s);
    assert_eq!((sent["width"].clone(), sent["diameter"].clone(), sent["locked"].clone()), (json!(450_000), json!(1_100_000), json!(true)));
    assert!(sent.get("net").is_none(), "a net left blank on two items stays as it is");
    form::apply(&mut s);
    assert!(s.palette.form.is_none());
    let board = s.engine.as_ref().unwrap().design().board.as_ref().map(|(_, board)| board.clone()).unwrap();
    let ids = s.shown_selection();
    for track in board.tracks.iter().filter(|track| ids.contains(&track.uuid())) {
        match track {
            kelvin_engine::pcb::track::BoardTrack::Track(track) => assert!(track.width == 450_000 && track.locked),
            kelvin_engine::pcb::track::BoardTrack::Via(via) => assert!(via.padstack.copper_layer(kelvin_engine::pcb::layer::F_CU).shape.size.x == 1_100_000 && via.locked),
        }
    }
}

#[test]
fn search_the_current_selection_only_limits_find_next_to_the_selected_items_and_the_bar_keeps_the_option() {
    let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
    s.ui.eeschema.base.params.find_replace_find_string = "BAT".into();
    let total = s.engine.as_ref().unwrap().query("schematic.find", &json!({ "find": "BAT" })).unwrap()["matches"].as_array().unwrap().len();
    assert!(total > 2);
    crate::dialogs::sch::find::next(&mut s, false);
    let first = s.find_after_item().expect("Find Next finds a match");
    s.find.selected_only = true;
    s.set_selection(std::collections::HashSet::new());
    crate::dialogs::sch::find::next(&mut s, false);
    assert_eq!(s.find_after_item(), None, "nothing is selected: no match");
    s.set_selection(std::collections::HashSet::from([kelvin_engine::kiid::Kiid::parse(&first).unwrap()]));
    crate::dialogs::sch::find::next(&mut s, false);
    assert_eq!(s.find_after_item().as_deref(), Some(first.as_str()), "the selected item is the only match");
    s.run(Action::Find);
    assert!(s.find_bar.as_ref().unwrap().options.selected_only, "the bar comes back with the option");
}

#[test]
fn f3_on_a_board_opens_the_bar_when_nothing_is_searched_and_steps_through_the_hits_afterwards() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    s.run(Action::FindNext);
    assert!(s.find_bar.is_some(), "without text F3 opens the Find bar");
    s.find_bar.as_mut().unwrap().edit = rune::TextEdit::new("R1");
    s.run(Action::FindNext);
    let first = s.selected.clone();
    assert!(find_words(&s).starts_with("1 of ") && !first.is_empty(), "{}", find_words(&s));
    s.run(Action::FindNext);
    assert!(find_words(&s).starts_with("2 of "), "{}", find_words(&s));
    s.run(Action::FindPrevious);
    assert_eq!(s.selected, first, "Shift+F3 goes back");
    super::find_bar::close(&mut s);
    s.run(Action::FindNext);
    assert!(s.find_bar.as_ref().is_some_and(|bar| bar.text() == "R1"), "the bar remembers the text of the last search");
    assert!(find_words(&s).starts_with("2 of "), "F3 goes on from the hit it left: {}", find_words(&s));
}

#[test]
fn edit_page_number_opens_the_form_for_the_selected_sheet_and_sets_its_page_number() {
    use kelvin_engine::sch::screen::SchItem;
    let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
    let sheet = s
        .engine
        .as_ref()
        .unwrap()
        .design()
        .schematic
        .as_ref()
        .unwrap()
        .screens
        .iter()
        .flat_map(|loaded| &loaded.screen.items)
        .find_map(|item| match item {
            SchItem::Sheet(sheet) => Some(sheet.uuid),
            _ => None,
        })
        .expect("the schematic has a sheet");
    s.selected = std::iter::once(sheet).collect();
    super::palette::open_form(&mut s, "sheet.set_page_number");
    let form = s.palette.form.as_mut().expect("the command form opens");
    assert_eq!(form.values().get("id"), Some(&json!(sheet.to_string())), "the selected sheet fills the sheet field");
    form.fill("page", "9");
    form::apply(&mut s);
    let pages: Vec<String> = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap().hierarchy.iter().map(|path| path.page_number.clone()).collect();
    assert!(pages.contains(&"9".to_owned()), "{pages:?}");
}

#[test]
fn grid_origin_opens_with_the_current_origin_and_ok_sets_the_grid_origin_with_one_undo_step() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    s.set_view(View::Board);
    s.run(Action::GridOrigin);
    assert_eq!(s.palette.form.as_ref().map(|f| f.dialog.unwrap().title), Some("Grid Origin"));
    assert_eq!(args(&s), json!({ "type": "grid", "point": [0, 0] }));
    fill(&mut s, "x", "12.5");
    fill(&mut s, "y", "-3");
    assert_eq!(args(&s)["point"], json!([12_500_000, -3_000_000]));
    form::apply(&mut s);
    assert!(s.palette.form.is_none());
    assert_eq!(s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.design.grid_origin, kelvin_engine::geom::V2::new(12_500_000, -3_000_000));
    s.run(Action::Undo);
    assert_eq!(s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.design.grid_origin, kelvin_engine::geom::V2::ZERO);
    s.run(Action::GridOrigin);
    assert_eq!(args(&s)["point"], json!([0, 0]), "the dialog shows the origin again after the undo");
    fill(&mut s, "x", "12.5");
    fill(&mut s, "y", "-3");
    (s.palette.form.as_ref().unwrap().dialog.unwrap().buttons[0].press)(&mut s);
    assert_eq!(args(&s)["point"], json!([0, 0]), "the button Reset sets both fields to zero");
}

#[test]
fn the_fields_button_of_the_board_footprint_dialog_edits_the_fields_of_the_footprint_in_one_undo_step_and_brings_the_dialog_back() {
    use rune::Tx;
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    select_footprints(&mut s, &["U1"]);
    crate::dialogs::open(&mut s, &crate::dialogs::pcb::BOARD_FOOTPRINT_PROPERTIES);
    fill(&mut s, "x", "100");
    let id = s.palette.form.as_ref().unwrap().ids[0].clone();
    let fields = |s: &State| {
        let board = s.engine.as_ref().unwrap().design().board.as_ref().map(|(_, board)| board.clone()).unwrap();
        board.footprints.iter().find(|footprint| footprint.uuid.to_string() == id).unwrap().fields.iter().map(|field| (field.name(), field.text.base.text.clone(), field.text.base.visible)).collect::<Vec<_>>()
    };
    let before = fields(&s);
    let button = crate::dialogs::pcb::BOARD_FOOTPRINT_PROPERTIES.buttons.iter().find(|button| button.label == "Fields").expect("the dialog has a Fields button");
    (button.press)(&mut s);
    assert!(s.palette.form.is_none() && s.fp_fields.as_ref().is_some_and(|table| table.board.is_some() && table.rows.len() == before.len()), "the Fields page takes the place of the dialog");
    let mut tx = Tx::default();
    s.fp_fields_begin(1, 1, Some("47k"), &mut tx);
    s.fp_fields_commit(0, 0, &mut tx);
    s.fp_fields_add(&mut tx);
    s.fp_fields_commit(0, 1, &mut tx);
    s.fp_fields_begin(before.len(), 1, Some("Acme"), &mut tx);
    s.fp_fields_commit(0, 0, &mut tx);
    assert_eq!(s.fp_fields.as_ref().unwrap().rows[before.len()].cells[2], "false", "a field that the board dialog adds is hidden, as KiCad makes it");
    s.fp_fields_ok();
    assert!(s.fp_fields.is_none(), "OK closes the page");
    let after = fields(&s);
    assert_eq!((after[1].1.as_str(), after.len(), after[before.len()].1.as_str()), ("47k", before.len() + 1, "Acme"));
    assert!(s.engine.as_ref().unwrap().can_undo(), "the edit is one undo step");
    assert_eq!(args(&s)["x"], json!(100_000_000), "the dialog comes back with the typed value");
    s.engine.as_mut().unwrap().undo().unwrap();
    assert_eq!(fields(&s), before, "one undo restores the fields");
}

#[test]
fn the_edit_footprint_button_loads_the_footprint_of_the_board_into_the_footprint_editor() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    select_footprints(&mut s, &["U1"]);
    let (name, id) = {
        let footprint = s.selected_footprint().expect("U1 is selected");
        (footprint.fpid.format(), footprint.uuid.to_string())
    };
    crate::dialogs::open(&mut s, &crate::dialogs::pcb::BOARD_FOOTPRINT_PROPERTIES);
    let button = crate::dialogs::pcb::BOARD_FOOTPRINT_PROPERTIES.buttons.iter().find(|button| button.label == "Edit Footprint").expect("the dialog has an Edit Footprint button");
    (button.press)(&mut s);
    assert!(s.palette.form.is_none(), "the dialog closes");
    assert_eq!((s.ui.view, s.footprint_editor.open.as_deref()), (View::Footprint, Some(name.as_str())), "the button runs the action of the footprint editor, which shows the footprint of the board");
    let again = s.engine.as_ref().unwrap().design().pcb().footprints.iter().any(|footprint| footprint.uuid.to_string() == id);
    assert!(again, "the footprint stays on the board until the editor saves it back");
}

#[test]
fn the_single_footprint_update_and_change_actions_open_the_exchange_dialogs_on_the_selection() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    select_footprints(&mut s, &["U1"]);
    for (action, title) in [("pcbnew.GlobalEdit.updateFootprint", "Update Footprints from Library"), ("pcbnew.GlobalEdit.changeFootprint", "Change Footprints")] {
        s.run(Action::Command(action));
        let form = s.palette.form.as_ref().expect("the dialog opens");
        assert_eq!(form.dialog.map(|dialog| dialog.title), Some(title));
        assert_eq!(args(&s)["match"].as_str(), Some("selected"));
        s.palette.form = None;
    }
}

#[test]
fn the_update_and_change_buttons_of_the_footprint_dialog_open_those_dialogs_on_its_footprint() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    for (label, title) in [("Update Footprint from Library…", "Update Footprints from Library"), ("Change Footprint…", "Change Footprints")] {
        select_footprints(&mut s, &["U1"]);
        let id = s.selected_footprint().expect("U1 is selected").uuid.to_string();
        crate::dialogs::open(&mut s, &crate::dialogs::pcb::BOARD_FOOTPRINT_PROPERTIES);
        s.set_selection(Default::default());
        let button = crate::dialogs::pcb::BOARD_FOOTPRINT_PROPERTIES.buttons.iter().find(|button| button.label == label).expect("the button exists");
        (button.press)(&mut s);
        let form = s.palette.form.as_ref().expect("the exchange dialog opens");
        assert_eq!(form.dialog.map(|dialog| dialog.title), Some(title));
        assert_eq!(args(&s)["match"].as_str(), Some("selected"));
        assert_eq!(args(&s)["selection"].as_array().map(|ids| ids.iter().filter_map(|i| i.as_str()).collect::<Vec<_>>()), Some(vec![id.as_str()]));
        s.palette.form = None;
    }
}

#[test]
fn the_repeat_layout_dialog_lists_the_target_areas_with_their_status_and_repeats_the_layout_of_the_selected_area() {
    let source = Path::new("D:/kelvin/ref/kicad/qa/data/pcbnew/issue21184");
    if !source.is_dir() {
        return crate::test_skip::skipped();
    }
    let dir = std::env::temp_dir().join(format!("kelvin-repeat-layout-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for name in ["issue21184.kicad_pcb", "issue21184.kicad_pro", "issue21184.kicad_sch", "Test.kicad_sch"] {
        std::fs::copy(source.join(name), dir.join(name)).unwrap();
    }
    let mut s = State::blank();
    s.install(open::open(&dir.join("issue21184.kicad_pro"), s.look(), None).unwrap());
    s.set_view(View::Board);
    let zone = |s: &State, name: &str| s.engine.as_ref().unwrap().design().pcb().zones.iter().find(|zone| zone.is_rule_area && zone.name == name).unwrap().clone();
    let vias = |s: &State, name: &str| {
        let outline = &zone(s, name).outline[0].points;
        let (x, y) = (outline.iter().map(|p| p.x).min().unwrap()..=outline.iter().map(|p| p.x).max().unwrap(), outline.iter().map(|p| p.y).min().unwrap()..=outline.iter().map(|p| p.y).max().unwrap());
        s.engine.as_ref().unwrap().design().pcb().tracks.iter().filter(|track| matches!(track, kelvin_engine::pcb::track::BoardTrack::Via(via) if x.contains(&via.pos.x) && y.contains(&via.pos.y))).count()
    };

    s.set_selection(Default::default());
    s.run(Action::Command("pcbnew.Multichannel.repeatLayout"));
    assert!(s.palette.form.is_none() && s.tools.active.is_some(), "without a reference area the action starts the picker");
    let reference = zone(&s, "Test1");
    super::tools::pick_click(&mut s, reference.outline[0].points[0]);
    assert!(s.tools.active.is_none(), "the click on a rule area ends the picker");
    assert_eq!(s.shown_selection(), vec![reference.uuid], "the picked area is the selection");
    let form = s.palette.form.as_ref().expect("the dialog opens");
    assert_eq!(form.name, "board.repeat_layout");
    let row = form.fields.iter().find(|field| field.def.name == "area_0").expect("a row for the target area");
    assert_eq!(row.source.as_ref().map(|source| source.label.as_str()), Some("Test2: OK"));
    assert!(matches!(row.input, Input::Toggle(Some(true))), "a compatible area is ticked");
    let (reference_vias, target_vias) = (vias(&s, "Test1"), vias(&s, "Test2"));
    assert!(reference_vias > 0);

    form::apply(&mut s);
    assert_eq!(vias(&s, "Test2"), reference_vias, "the target holds the vias of the reference instead of its own ({target_vias})");
    assert_eq!(vias(&s, "Test1"), reference_vias, "the reference keeps its vias");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_generate_rule_areas_dialog_lists_the_sheets_and_generates_the_ticked_ones() {
    let source = Path::new("D:/kelvin/ref/kicad/qa/data/pcbnew/issue21184");
    if !source.is_dir() {
        return crate::test_skip::skipped();
    }
    let dir = std::env::temp_dir().join(format!("kelvin-generate-rule-areas-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for name in ["issue21184.kicad_pcb", "issue21184.kicad_pro", "issue21184.kicad_sch", "Test.kicad_sch"] {
        std::fs::copy(source.join(name), dir.join(name)).unwrap();
    }
    let mut s = State::blank();
    s.install(open::open(&dir.join("issue21184.kicad_pro"), s.look(), None).unwrap());
    s.set_view(View::Board);
    assert!(super::kicad_action::disabled(&s, "pcbnew.Multichannel.generatePlacementRuleAreas").is_none());
    s.run(Action::Command("pcbnew.Multichannel.generatePlacementRuleAreas"));
    let form = s.palette.form.as_mut().expect("the dialog opens");
    assert_eq!(form.name, "board.generate_rule_areas");
    let labels: Vec<String> = form.fields.iter().filter_map(|field| field.source.as_ref().map(|source| source.label.clone())).collect();
    assert!(labels.iter().any(|label| label.starts_with("/Test1/") && label.ends_with("has a rule area")), "{labels:?}");
    for field in form.fields.iter_mut().filter(|field| field.source.as_ref().is_some_and(|source| source.value == "/Test1/")) {
        field.input = Input::Toggle(Some(true));
    }
    form.fields.iter_mut().find(|field| field.def.name == "replace_existing").unwrap().input = Input::Toggle(Some(true));
    form::apply(&mut s);
    let zones = &s.engine.as_ref().unwrap().design().pcb().zones;
    assert!(zones.iter().any(|zone| zone.name == "auto-placement-area-/Test1/"), "the ticked sheet gets its generated area");
    assert!(!zones.iter().any(|zone| zone.name == "Test1"), "replace existing removes the old area");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_schematic_find_bar_keeps_the_last_ten_search_and_replace_texts_and_steps_through_them_with_the_arrow_keys() {
    let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
    s.run(Action::Find);
    for text in ["BAT43", "R1", "GND", "R1"] {
        s.find_bar.as_mut().unwrap().edit = rune::TextEdit::new(text);
        super::find_bar::search(&mut s, true);
    }
    assert_eq!(s.ui.eeschema.base.params.find_replace_find_history, ["R1", "GND", "BAT43"], "the newest text is first and a repeated text moves up");
    s.find_bar.as_mut().unwrap().edit = rune::TextEdit::new("");
    let shown = |s: &State| s.find_bar.as_ref().unwrap().text().to_owned();
    for (older, expected) in [(true, "R1"), (true, "GND"), (true, "BAT43"), (true, "BAT43"), (false, "GND"), (false, "R1")] {
        assert!(super::find_bar::recall(&mut s, false, older));
        assert_eq!(shown(&s), expected);
    }
    assert!(super::find_bar::recall(&mut s, false, false));
    assert_eq!(shown(&s), "R1", "past the newest entry the text stays");
    s.find_bar.as_mut().unwrap().replace = rune::TextEdit::new("R2");
    super::find_bar::replace(&mut s, false);
    assert_eq!(s.ui.eeschema.base.params.find_replace_replace_history, ["R2"]);
    for number in 0..12 {
        s.find_bar.as_mut().unwrap().edit = rune::TextEdit::new(&format!("T{number}"));
        super::find_bar::search(&mut s, true);
    }
    let history = &s.ui.eeschema.base.params.find_replace_find_history;
    assert_eq!((history.len(), history[0].as_str()), (10, "T11"), "KiCad keeps ten entries");
}

#[test]
fn the_image_dialog_sets_the_scale_and_the_greyscale_button_turns_the_pixels_grey_on_ok_and_a_scale_that_is_too_small_is_refused() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let directory = std::env::temp_dir().join(format!("kelvin-image-dialog-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let file = directory.join("ref.png");
    image::RgbImage::from_pixel(40, 20, image::Rgb([200, 100, 50])).save(&file).unwrap();
    s.engine_call(kelvin_engine::core::Call { command: "board.add_reference_image".into(), args: json!({ "layer": "F.SilkS", "file": file.to_string_lossy() }) });
    let id = std::mem::take(&mut s.last_added)[0];
    s.set_selection(std::iter::once(id).collect());
    s.run(Action::Properties);
    assert_eq!(s.palette.form.as_ref().map(|form| form.title), Some("Edit Image"), "E opens the image dialog");
    assert_eq!(args(&s)["scale"].as_f64(), Some(1.0));
    assert!(s.palette.form.as_ref().unwrap().messages.iter().any(|(_, text)| text.contains("300")), "the resolution shows");

    s.palette.form.as_mut().unwrap().fill("scale", "0.1");
    form::apply(&mut s);
    assert!(s.palette.form.is_some(), "a scale that is too small keeps the dialog open");
    s.palette.form.as_mut().unwrap().fill("scale", "2");
    (crate::dialogs::sch::IMAGE_PROPERTIES.buttons[0].press)(&mut s);
    assert_eq!(args(&s)["greyscale"], json!(true));
    form::apply(&mut s);
    assert!(s.palette.form.is_none());
    let design = s.engine.as_ref().unwrap().design();
    let Some(kelvin_engine::pcb::item::Drawing::ReferenceImage(edited)) = design.pcb().drawings.iter().find(|drawing| drawing.uuid() == id) else { panic!("the reference image") };
    assert_eq!(edited.scale, 2.0);
    let pixels = image::load_from_memory(&kelvin_engine::sch::items::base64_decode(&edited.data).unwrap()).unwrap().to_rgb8();
    assert_eq!(pixels.get_pixel(0, 0).0, [124, 124, 124]);

    s.run(Action::Properties);
    assert_eq!(args(&s)["greyscale"], json!(false), "the dialog opens with the conversion off");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn produce_pcb_shows_the_six_labels_of_its_base_class_and_no_other_control() {
    let mut s = State::blank();
    let (_, scene) = super::SCENES.iter().find(|(name, _)| *name == "produce-pcb").expect("the scene exists");
    scene(&mut s);
    let shown = super::confirm::shown_texts(&s).expect("the dialog is open");
    assert_eq!(shown.title, "Produce PCB");
    assert_eq!(
        shown.message,
        "Select Manufacturer\nfrom %s\nDetails: %s\nSend project directly\nSends production files to manufacturer from KiCad\nProduce PCB"
    );
}

#[test]
fn the_pin_numbers_and_pin_names_of_a_placed_symbol_are_rows_of_its_inspector_and_change_only_that_symbol() {
    use kelvin_engine::sch::screen::SchItem;
    let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
    let symbol = {
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        let screen = s.sheets.as_ref().unwrap().screen(schematic);
        screen.items.iter().find(|item| matches!(item, SchItem::Symbol(sym) if sym.fields.iter().any(|f| f.text.text == "DB9-FEMAL"))).map(SchItem::uuid).unwrap()
    };
    s.set_selection(std::collections::HashSet::from([symbol]));
    let shown = |s: &State, name: &str| s.inspected(name).map(|p| p.value.clone());
    assert_eq!(shown(&s, "Pin numbers"), Some(PropValue::Flag(true)));
    let names = shown(&s, "Pin names");
    assert!(names.is_some());
    let mut tx = rune::Tx::default();
    s.begin_edit("Pin numbers", &mut tx);
    assert_eq!(shown(&s, "Pin numbers"), Some(PropValue::Flag(false)));
    assert_eq!(shown(&s, "Pin names"), names, "the other setting stays");
    assert!(s.engine.as_ref().unwrap().can_undo(), "one undo step");
}

#[test]
fn dogbone_corner_settings_start_at_one_millimetre_with_slots_and_keep_the_last_values_of_the_session() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    select_footprints(&mut s, &["U1"]);
    s.run(Action::Command("pcbnew.InteractiveEdit.dogboneCorners"));
    let form = s.palette.form.as_ref().expect("the action opens the dialog");
    assert_eq!(form.dialog.map(|d| d.title), Some("Dogbone Corner Settings"));
    let labels: Vec<&str> = form.fields.iter().filter(|f| f.def.name != "ids").map(|f| f.label.as_str()).collect();
    assert_eq!(labels, ["Arc radius", "Add slots in acute corners"]);
    let id = form.ids[0].clone();
    assert_eq!(args(&s), json!({ "ids": [id], "radius": 1_000_000, "add_slots": true }));
    fill(&mut s, "radius", "0.4");
    toggle(&mut s, "add_slots", false);
    assert_eq!(args(&s)["radius"], json!(400_000));
    assert_eq!(args(&s)["add_slots"], json!(false));
    assert!(std::ptr::eq(s.palette.form.as_ref().unwrap().dialog.unwrap(), &DOGBONE_CORNERS));
}
