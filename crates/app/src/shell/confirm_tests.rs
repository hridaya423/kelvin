use std::cell::{Cell, RefCell};
use std::rc::Rc;

use rune::{Key, KeyEvent, Mods, Tx};

use super::*;

fn press(s: &mut State, key: Key) {
    on_key(s, &KeyEvent { key, mods: Mods::default() }, &mut Tx::default());
}

fn labels(s: &State) -> Vec<String> {
    s.confirm.open.as_ref().expect("a dialog is open").buttons.iter().map(|(_, label)| label.clone()).collect()
}

fn answered<T: Copy + 'static>() -> (Rc<Cell<Option<T>>>, impl Fn(T) + 'static) {
    let cell = Rc::new(Cell::new(None));
    (cell.clone(), move |value| cell.set(Some(value)))
}

#[test]
fn is_ok_asks_yes_or_no_with_yes_as_the_default_and_escape_as_no() {
    for (key, expected) in [(Key::Enter, true), (Key::Escape, false)] {
        let mut s = State::blank();
        let (got, set) = answered();
        is_ok(&mut s, "Delete it?", move |_, ok| set(ok));
        assert_eq!(labels(&s), ["Yes", "No"]);
        assert_eq!(s.confirm.open.as_ref().unwrap().default, Some(Reply::Ok));
        assert_eq!(got.get(), None, "the answer waits for the user");
        press(&mut s, key);
        assert_eq!((got.get(), s.confirm.is_open()), (Some(expected), false));
    }
    let mut s = State::blank();
    let (got, set) = answered();
    is_ok(&mut s, "Delete it?", move |_, ok| set(ok));
    answer(&mut s, Reply::Cancel);
    assert_eq!(got.get(), Some(false), "the button No answers false");
}

#[test]
fn the_message_kinds_have_one_ok_button_that_enter_and_escape_close() {
    for key in [Key::Enter, Key::Escape] {
        let mut s = State::blank();
        display_error(&mut s, "It failed.");
        assert_eq!(labels(&s), ["OK"]);
        assert_eq!(s.confirm.open.as_ref().unwrap().title, "Error");
        press(&mut s, key);
        assert!(!s.confirm.is_open());
    }
    let mut s = State::blank();
    display_error_message(&mut s, "It failed.", "Check the file.");
    assert_eq!(s.confirm.open.as_ref().unwrap().extra.as_deref(), Some("Check the file."));
    answer(&mut s, Reply::Ok);
    display_info_message(&mut s, "Done.", "");
    let dialog = s.confirm.open.as_ref().unwrap();
    assert_eq!((dialog.title.as_str(), dialog.icon, dialog.extra.is_none()), ("Information", Icon::Information, true));
}

#[test]
fn a_dialog_with_yes_and_no_and_no_cancel_ignores_escape() {
    let mut s = State::blank();
    let (got, set) = answered();
    ask_override_lock(&mut s, "The file is locked.", move |_, open| set(open));
    assert_eq!(labels(&s), ["Cancel", "Open Anyway"]);
    press(&mut s, Key::Escape);
    assert!(s.confirm.is_open() && got.get().is_none(), "Escape leaves the question open");
    press(&mut s, Key::Enter);
    assert_eq!(got.get(), Some(false), "the default is Cancel");
    let (got, set) = answered();
    ask_override_lock(&mut s, "The file is locked.", move |_, open| set(open));
    answer(&mut s, Reply::No);
    assert_eq!(got.get(), Some(true), "Open Anyway answers true");
}

#[test]
fn revert_and_ok_or_cancel_use_their_labels_and_return_ok_only_for_the_first_button() {
    let mut s = State::blank();
    let (got, set) = answered();
    confirm_revert(&mut s, "Revert the board?", move |_, ok| set(ok));
    assert_eq!(labels(&s), ["Revert", "Cancel"]);
    assert_eq!(s.confirm.open.as_ref().unwrap().extra.as_deref(), Some("Your current changes will be permanently lost."));
    press(&mut s, Key::Escape);
    assert_eq!(got.get(), Some(false));
    let (got, set) = answered();
    ok_or_cancel(&mut s, "Warning", "Go on?", "", "", "Stop", true, move |_, reply, all| set((reply, all)));
    assert_eq!(labels(&s), ["OK", "Stop"]);
    assert!(s.confirm.open.as_ref().unwrap().check.as_ref().unwrap().checked, "Apply to all starts on");
    press(&mut s, Key::Enter);
    assert_eq!(got.get(), Some((Reply::Ok, true)));
}

#[test]
fn unsaved_changes_offer_save_discard_and_cancel_and_remember_apply_to_all() {
    let mut s = State::blank();
    let (got, set) = answered();
    unsaved_changes(&mut s, "Save the board?", true, move |_, reply, all| set((reply, all)));
    assert_eq!(labels(&s), ["Save", "Discard Changes", "Cancel"]);
    assert_eq!(s.confirm.open.as_ref().unwrap().default, Some(Reply::Yes));
    s.confirm.open.as_mut().unwrap().check.as_mut().unwrap().checked = true;
    answer(&mut s, Reply::No);
    assert_eq!(got.get(), Some((Reply::No, true)));
    unsaved_changes(&mut s, "Save the next one?", true, |_, _, _| {});
    assert!(s.confirm.open.as_ref().unwrap().check.as_ref().unwrap().checked, "the second dialog starts with the last choice");
    press(&mut s, Key::Escape);
    unsaved_changes(&mut s, "Save the next one?", false, |_, _, _| {});
    assert!(s.confirm.open.as_ref().unwrap().check.is_none(), "no checkbox without the request");
}

#[test]
fn handle_unsaved_changes_saves_discards_or_stops_and_keeps_the_last_response() {
    for (reply, save_result, proceeds) in [(Reply::Yes, true, true), (Reply::Yes, false, false), (Reply::No, false, true), (Reply::Cancel, true, false)] {
        let mut s = State::blank();
        let saved = Rc::new(Cell::new(false));
        let went = Rc::new(Cell::new(false));
        let (saved_in, went_in) = (saved.clone(), went.clone());
        handle_unsaved_changes(
            &mut s,
            "Save?",
            move |_| {
                saved_in.set(true);
                save_result
            },
            move |_| went_in.set(true),
        );
        answer(&mut s, reply);
        assert_eq!((saved.get(), went.get()), (reply == Reply::Yes, proceeds), "{reply:?} {save_result}");
        assert_eq!(s.confirm.last_unsaved_changes_response(), Some(reply));
    }
}

#[test]
fn do_not_show_again_answers_with_the_remembered_reply_and_never_remembers_cancel() {
    let mut s = State::blank();
    let asked = |s: &mut State| {
        let got = Rc::new(RefCell::new(Vec::new()));
        let log = got.clone();
        show(
            s,
            Dialog::new("Warning", "Careful.", move |_, a| log.borrow_mut().push(a.reply))
                .buttons(&[(Reply::Ok, "OK"), (Reply::Cancel, "Cancel")], Some(Reply::Ok))
                .do_not_show_checkbox("move_footprint", 7),
        );
        got
    };
    asked(&mut s);
    s.confirm.open.as_mut().unwrap().check.as_mut().unwrap().checked = true;
    answer(&mut s, Reply::Cancel);
    let again = asked(&mut s);
    assert!(s.confirm.is_open() && again.borrow().is_empty(), "a Cancel is not stored");
    s.confirm.open.as_mut().unwrap().check.as_mut().unwrap().checked = true;
    answer(&mut s, Reply::Ok);
    let third = asked(&mut s);
    assert!(!s.confirm.is_open(), "the remembered answer skips the dialog");
    assert_eq!(*third.borrow(), [Reply::Ok]);
    let other_line = Rc::new(Cell::new(false));
    let flag = other_line.clone();
    show(&mut s, Dialog::new("Warning", "Careful.", move |_, _| flag.set(true)).do_not_show_checkbox("move_footprint", 8));
    assert!(s.confirm.is_open() && !other_line.get(), "another line is another dialog");
    answer(&mut s, Reply::Ok);
    s.confirm.clear_do_not_show_again_dialogs();
    asked(&mut s);
    assert!(s.confirm.is_open(), "clearing the memory shows the dialog again");
}

#[test]
fn select_single_option_returns_the_chosen_index_or_none() {
    let mut s = State::blank();
    let (got, set) = answered();
    select_single_option(&mut s, "Pick", "Which one?", &["a", "b", "c"], move |_, choice| set(choice));
    s.confirm.open.as_mut().unwrap().selected = 2;
    press(&mut s, Key::Enter);
    assert_eq!(got.get(), Some(Some(2)));
    let (got, set) = answered();
    select_single_option(&mut s, "Pick", "Which one?", &["a", "b", "c"], move |_, choice| set(choice));
    press(&mut s, Key::Escape);
    assert_eq!(got.get(), Some(None));
}

#[test]
fn kidialog_kinds_get_their_default_captions() {
    for (kind, caption) in [(Icon::None, "Message"), (Icon::Information, "Message"), (Icon::Question, "Question"), (Icon::Warning, "Warning"), (Icon::Error, "Error")] {
        assert_eq!(Dialog::of_kind(kind, "x", "", |_, _| {}).title, caption);
    }
    assert_eq!(Dialog::of_kind(Icon::Error, "x", "Own", |_, _| {}).title, "Own");
}

#[test]
fn close_leaves_the_editor_for_the_project_manager_and_asks_about_unsaved_changes_first() {
    use crate::shell::View;
    use crate::shell::keymap::Action;
    fn pic_path() -> &'static str {
        crate::test_ref::demo("pic_programmer/pic_programmer.kicad_pro")
    }
    let path = std::path::Path::new(pic_path());
    let open = || {
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        s.set_view(View::Board);
        s.manager.shown = false;
        s
    };
    let mut s = open();
    s.run(Action::QuitEditor);
    assert!(s.manager.shown && !s.confirm.is_open(), "nothing changed: the editor closes at once");
    let change = |s: &mut State| s.engine_call(kelvin_engine::core::Call { command: "board.set_origin".into(), args: serde_json::json!({ "type": "grid", "point": [1_000_000, 2_000_000] }) });
    for (reply, closes, kept) in [(Reply::Cancel, false, true), (Reply::No, true, false)] {
        let mut s = open();
        change(&mut s);
        assert!(s.engine.as_ref().is_some_and(crate::shell::plot::unsaved));
        s.run(Action::QuitEditor);
        assert!(s.confirm.is_open() && !s.manager.shown, "the dialog asks first");
        answer(&mut s, reply);
        assert_eq!(s.manager.shown, closes, "{reply:?}");
        assert_eq!(s.engine.as_ref().is_some_and(crate::shell::plot::unsaved), kept, "{reply:?}: the changes are kept only when the editor stays open");
    }
    let mut s = open();
    s.set_view(View::Board3d);
    s.run(Action::QuitEditor);
    assert_eq!(s.ui.view, View::Board, "the 3D viewer closes back to the board");
}

#[test]
fn the_text_entry_answers_the_typed_text_on_ok_and_nothing_on_cancel() {
    for (reply, expected) in [(Reply::Ok, Some("MS7")), (Reply::Cancel, None)] {
        let mut s = State::blank();
        let got = Rc::new(RefCell::new(None));
        let sink = got.clone();
        ask_text(&mut s, "Footprint name:", "Create Microwave Footprint", "MS", false, move |_, text| *sink.borrow_mut() = Some(text));
        assert_eq!(s.confirm.open.as_ref().unwrap().entry.as_ref().unwrap().edit.text, "MS", "the default value fills the field");
        s.confirm.open.as_mut().unwrap().entry.as_mut().unwrap().edit.text.push('7');
        answer(&mut s, reply);
        assert_eq!(got.borrow().clone(), Some(expected.map(str::to_owned)));
    }
}

fn rows() -> Vec<Vec<String>> {
    ["core 0.5", "prepreg 1080", "FR4 1.6", "Core 0.2"].iter().map(|name| vec![name.to_string(), "FR4".to_string()]).collect()
}

fn ask_rows(s: &mut State, preselect: &str, sort: bool) -> Rc<RefCell<Option<Option<usize>>>> {
    let got = Rc::new(RefCell::new(None));
    let sink = got.clone();
    ask_list(s, "Add Dielectric Layer", &["Layer", "Material"], rows(), preselect, sort, move |_, choice| *sink.borrow_mut() = Some(choice));
    got
}

fn visible(s: &State) -> Vec<usize> {
    s.confirm.open.as_ref().unwrap().list.as_ref().unwrap().visible()
}

#[test]
fn the_list_sorts_by_the_first_column_ignoring_case_and_filters_it_with_wildcards() {
    let mut s = State::blank();
    ask_rows(&mut s, "", true);
    assert_eq!(visible(&s), [3, 0, 2, 1], "Core 0.2 before core 0.5, then FR4 and prepreg");
    s.confirm.open.as_mut().unwrap().list.as_mut().unwrap().filter.text = "CORE".to_string();
    assert_eq!(visible(&s), [3, 0], "the filter ignores case and matches inside the name");
    s.confirm.open.as_mut().unwrap().list.as_mut().unwrap().filter.text = "p*8?".to_string();
    assert_eq!(visible(&s), [1], "the filter takes the wildcards * and ?");
    let mut s = State::blank();
    ask_rows(&mut s, "", false);
    assert_eq!(visible(&s), [0, 1, 2, 3], "an unsorted list keeps the order of the caller");
}

#[test]
fn the_list_answers_the_index_of_the_chosen_item_on_ok_and_none_on_cancel() {
    let mut s = State::blank();
    let got = ask_rows(&mut s, "FR4 1.6", true);
    assert_eq!(s.confirm.open.as_ref().unwrap().list.as_ref().unwrap().cursor, Some(2), "the preselect text marks its item");
    answer(&mut s, Reply::Ok);
    assert_eq!(*got.borrow(), Some(Some(2)));
    let mut s = State::blank();
    let got = ask_rows(&mut s, "", true);
    step_list(&mut s, 1);
    step_list(&mut s, 1);
    answer(&mut s, Reply::Ok);
    assert_eq!(*got.borrow(), Some(Some(0)), "two steps down from nothing reach the second row of the sort order");
    let mut s = State::blank();
    let got = ask_rows(&mut s, "FR4 1.6", true);
    answer(&mut s, Reply::Cancel);
    assert_eq!(*got.borrow(), Some(None));
    let mut s = State::blank();
    let got = ask_rows(&mut s, "", true);
    answer(&mut s, Reply::Ok);
    assert_eq!(*got.borrow(), Some(None), "OK with nothing chosen answers none");
}

#[test]
fn a_list_without_the_filter_steps_its_rows_with_the_arrow_keys_and_enter_answers_the_row() {
    let mut s = State::blank();
    let got = Rc::new(RefCell::new(None));
    let sink = got.clone();
    show(&mut s, list_dialog("Import Non-KiCad Schematic", &["Schematic id", "Name"], rows(), "", false, move |_, choice| *sink.borrow_mut() = Some(choice)).hide_filter());
    press(&mut s, Key::Down);
    press(&mut s, Key::Down);
    press(&mut s, Key::Down);
    press(&mut s, Key::Up);
    assert_eq!(s.confirm.open.as_ref().unwrap().list.as_ref().unwrap().cursor, Some(1));
    press(&mut s, Key::Enter);
    assert_eq!(*got.borrow(), Some(Some(1)), "Enter answers with the row that the arrows reached");
}

#[test]
fn the_reorderable_list_answers_the_enabled_items_in_their_order_on_ok_and_none_on_cancel() {
    for (reply, expected) in [(Reply::Ok, Some(vec!["Name".to_string(), "Description".to_string(), "Footprint".to_string()])), (Reply::Cancel, None)] {
        let mut s = State::blank();
        let got = Rc::new(RefCell::new(None));
        let sink = got.clone();
        let names = |names: &[&str]| names.iter().map(|name| name.to_string()).collect::<Vec<_>>();
        ask_reorderable(&mut s, "Select Columns", &names(&["Name", "Description", "Footprint"]), &names(&["Name", "Description"]), move |_, enabled| *sink.borrow_mut() = Some(enabled));
        reorder(&mut s, |lists| {
            lists.selected_available = 0;
            lists.on_add_item()
        });
        reorder(&mut s, |lists| {
            lists.selected_enabled = 1;
            lists.on_move_down()
        });
        answer(&mut s, reply);
        assert_eq!(*got.borrow(), Some(expected));
    }
}

#[test]
fn the_apply_layout_summary_opens_a_message_box_for_a_failure_a_skipped_item_or_several_groups_and_stays_quiet_for_one_clean_group() {
    let outcome = |output: serde_json::Value, applied: Result<Option<(String, usize)>, String>| {
        let mut s = State::blank();
        s.last_output = output;
        s.apply_layout_summary(applied);
        shown_texts(&s).map(|shown| (shown.title, shown.message))
    };
    let clean = serde_json::json!({ "applied": 1, "groups": 1, "skipped": 0, "failures": [], "message": "Applied design block layout to 1 of 1 group(s)." });
    assert_eq!(outcome(clean.clone(), Ok(Some(("Apply design block layout".into(), 3)))), None);
    let several = serde_json::json!({ "applied": 2, "groups": 2, "skipped": 0, "failures": [], "message": "Applied design block layout to 2 of 2 group(s)." });
    assert_eq!(
        outcome(several, Ok(Some(("Apply design block layout".into(), 6)))),
        Some(("Apply Design Block Layout".to_string(), "Applied design block layout to 2 of 2 group(s).".to_string()))
    );
    let failed = serde_json::json!({ "applied": 1, "groups": 2, "skipped": 0, "failures": [{ "group": "Left", "reason": "group is empty" }], "message": "Applied design block layout to 1 of 2 group(s).\nThe following groups could not be processed:\nLeft: group is empty" });
    assert_eq!(
        outcome(failed, Ok(None)).map(|(_, message)| message),
        Some(["Applied design block layout to 1 of 2 group(s).", "The following groups could not be processed:", "\u{2022} Left: group is empty"].join("\n")),
        "the failures are a bulleted list"
    );
    assert_eq!(
        outcome(serde_json::Value::Null, Err("No groups with a linked design block are selected.".to_string())),
        Some(("Apply Design Block Layout".to_string(), "No groups with a linked design block are selected.".to_string()))
    );
}

#[test]
fn the_reset_buttons_of_preferences_forget_the_answers_that_this_run_remembers() {
    use crate::preferences::pages::Maintenance;
    for action in [Maintenance::ClearDontShowAgain, Maintenance::ClearDialogState, Maintenance::ResetAll] {
        let mut s = State::blank();
        let ask = |s: &mut State| show(s, Dialog::new("Warning", "Careful.", |_, _| {}).do_not_show_checkbox("reset_check", 1));
        ask(&mut s);
        s.confirm.open.as_mut().unwrap().check.as_mut().unwrap().checked = true;
        answer(&mut s, Reply::Ok);
        ask(&mut s);
        assert!(!s.confirm.is_open(), "the answer is remembered");
        s.open_preferences();
        match action {
            Maintenance::ResetAll => s.preferences_reset_all(),
            action => s.preferences_maintain(action),
        }
        ask(&mut s);
        assert!(s.confirm.is_open(), "{action:?}");
    }
}

