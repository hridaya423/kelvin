use super::layout_tests::rect_of;
use super::palette::menu::{self, Row};
use super::palette::menubar;
use super::right_drag_tests::board;
use super::{State, View};

fn settle(rt: &mut rune::Runtime<State>, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        rt.frame(1.0 / 60.0);
    }
}

fn menu_open(rt: &mut rune::Runtime<State>) -> bool {
    let mut open = false;
    rt.update(|s: &mut State, _| open = s.palette.menu.is_some());
    open
}

fn centre(rect: [f32; 4]) -> (f32, f32) {
    (rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0)
}

#[test]
fn a_right_press_opens_the_menu_at_once_and_a_release_over_an_item_after_a_drag_chooses_it() {
    let Some((mut rt, at)) = board() else { return crate::test_skip::skipped() };
    rt.update(|s: &mut State, _| s.ui.common.input_mouse_right = 0);
    settle(&mut rt, 0.1);
    rt.secondary_down(at.0, at.1);
    settle(&mut rt, 0.1);
    assert!(menu_open(&mut rt), "the menu is open while the button is still down");
    let item = (0..40).find_map(|i| {
        let key = format!("context-menu-{i}");
        rt.elements().iter().find(|e| e.key.as_deref() == Some(key.as_str()) && e.role == "menuitem").map(|e| e.rect)
    });
    let Some(item) = item else { panic!("the menu shows an item") };
    let to = centre(item);
    rt.pointer_move(to.0, to.1);
    settle(&mut rt, 0.05);
    rt.secondary_up(to.0, to.1);
    settle(&mut rt, 0.1);
    assert!(!menu_open(&mut rt) || item_is_a_submenu(&mut rt), "the release over an item chose it");
}

fn item_is_a_submenu(rt: &mut rune::Runtime<State>) -> bool {
    let mut sub = false;
    rt.update(|s: &mut State, _| sub = s.palette.menu.as_ref().is_some_and(|m| m.open.is_some()));
    sub
}

#[test]
fn a_plain_right_click_with_the_setting_none_opens_the_menu_on_the_press_and_leaves_it_open() {
    let Some((mut rt, at)) = board() else { return crate::test_skip::skipped() };
    rt.update(|s: &mut State, _| s.ui.common.input_mouse_right = 0);
    settle(&mut rt, 0.1);
    rt.secondary_down(at.0, at.1);
    settle(&mut rt, 0.1);
    assert!(menu_open(&mut rt));
    rt.secondary_up(at.0, at.1);
    settle(&mut rt, 0.1);
    assert!(menu_open(&mut rt), "a release where the press went down leaves the menu open");
}

#[test]
fn with_the_pan_setting_the_menu_still_opens_on_the_release() {
    let Some((mut rt, at)) = board() else { return crate::test_skip::skipped() };
    rt.update(|s: &mut State, _| s.ui.common.input_mouse_right = 2);
    settle(&mut rt, 0.1);
    rt.secondary_down(at.0, at.1);
    settle(&mut rt, 0.1);
    assert!(!menu_open(&mut rt), "no menu while the button is down and right drag pans");
    rt.secondary_up(at.0, at.1);
    settle(&mut rt, 0.1);
    assert!(menu_open(&mut rt));
}

fn first_submenu_row(rt: &mut rune::Runtime<State>) -> usize {
    let mut found = 0;
    rt.update(|s: &mut State, _| {
        found = s.palette.menu.as_ref().and_then(|m| m.rows.iter().position(|r| matches!(r, Row::Submenu { .. }))).expect("the menu has a submenu row");
    });
    found
}

fn first_plain_row(rt: &mut rune::Runtime<State>) -> usize {
    let mut found = 0;
    rt.update(|s: &mut State, _| {
        found = s.palette.menu.as_ref().and_then(|m| m.rows.iter().position(|r| matches!(r, Row::Item { .. }))).expect("the menu has a plain row");
    });
    found
}

fn open_context_menu(rt: &mut rune::Runtime<State>) {
    rt.update(|s: &mut State, _| {
        s.palette.menu = None;
        menu::open(s, [300.0, 200.0]);
    });
    settle(rt, 0.1);
}

#[test]
fn a_submenu_opens_when_the_pointer_rests_on_its_row_and_closes_when_it_rests_on_another_row() {
    let Some((mut rt, _)) = board() else { return crate::test_skip::skipped() };
    open_context_menu(&mut rt);
    let sub = first_submenu_row(&mut rt);
    let plain = first_plain_row(&mut rt);
    let on_sub = centre(rect_of(&rt, &format!("context-menu-{sub}")));
    rt.pointer_move(on_sub.0, on_sub.1);
    settle(&mut rt, 0.03);
    let mut open = None;
    rt.update(|s: &mut State, _| open = s.palette.menu.as_ref().and_then(|m| m.open));
    assert_eq!(open, None, "a pass over the row does not open it");
    settle(&mut rt, 0.2);
    rt.update(|s: &mut State, _| open = s.palette.menu.as_ref().and_then(|m| m.open));
    assert_eq!(open, Some(sub), "a rest of 120 ms opens it");

    let on_plain = centre(rect_of(&rt, &format!("context-menu-{plain}")));
    rt.pointer_move(on_plain.0, on_plain.1);
    settle(&mut rt, 0.1);
    rt.update(|s: &mut State, _| open = s.palette.menu.as_ref().and_then(|m| m.open));
    assert_eq!(open, Some(sub), "a quick pass over another row keeps the submenu (the move toward it)");
    settle(&mut rt, 0.4);
    rt.update(|s: &mut State, _| open = s.palette.menu.as_ref().and_then(|m| m.open));
    assert_eq!(open, None, "a rest on another row closes it");
}

#[test]
fn a_click_opens_a_submenu_at_once_and_a_second_click_leaves_it_open() {
    let Some((mut rt, _)) = board() else { return crate::test_skip::skipped() };
    open_context_menu(&mut rt);
    let sub = first_submenu_row(&mut rt);
    let on_sub = centre(rect_of(&rt, &format!("context-menu-{sub}")));
    rt.pointer_move(on_sub.0, on_sub.1);
    rt.pointer_down(on_sub.0, on_sub.1);
    rt.pointer_up(on_sub.0, on_sub.1);
    settle(&mut rt, 0.02);
    let mut open = None;
    rt.update(|s: &mut State, _| open = s.palette.menu.as_ref().and_then(|m| m.open));
    assert_eq!(open, Some(sub));
    rt.pointer_down(on_sub.0, on_sub.1);
    rt.pointer_up(on_sub.0, on_sub.1);
    settle(&mut rt, 0.02);
    rt.update(|s: &mut State, _| open = s.palette.menu.as_ref().and_then(|m| m.open));
    assert_eq!(open, Some(sub));
}

fn first_word(title: &str) -> String {
    title.split(|c: char| !c.is_alphanumeric()).find(|w| !w.is_empty()).unwrap_or_default().to_lowercase()
}

fn same_stem(a: &str, b: &str) -> bool {
    let n = a.len().min(b.len()).min(6);
    n >= 4 && a[..n] == b[..n]
}

fn repeated_titles(rows: &[Row], path: &mut Vec<&'static str>, found: &mut Vec<String>) {
    for row in rows {
        if let Row::Submenu { title, rows } = row {
            let again = path.iter().any(|before| before.eq_ignore_ascii_case(title)) || path.len() == 2 && path.last().is_some_and(|parent| same_stem(&first_word(parent), &first_word(title)));
            if again {
                found.push(format!("{} > {title}", path.join(" > ")));
            }
            path.push(title);
            repeated_titles(rows, path, found);
            path.pop();
        }
    }
}

#[test]
fn no_path_of_the_selection_menu_repeats_a_title_or_the_first_word_of_its_parent() {
    let mut s = State::blank();
    let mut found = Vec::new();
    for view in [View::Board, View::Schematic, View::Symbol, View::Footprint] {
        s.set_view(view);
        for row in menubar::bar_rows(&s) {
            if let Row::Submenu { title: "Selection", rows } = row {
                repeated_titles(&rows, &mut vec!["Selection"], &mut found);
            }
        }
    }
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn the_third_level_of_a_menu_never_covers_the_rows_of_the_second_level_at_1280_by_720() {
    let Some((mut rt, _)) = board() else { return crate::test_skip::skipped() };
    for x in (20..1100).step_by(120) {
        rt.update(|s: &mut State, _| {
            s.palette.menu = None;
            menu::open(s, [x as f32, 120.0]);
        });
        settle(&mut rt, 0.05);
        let mut path = None;
        rt.update(|s: &mut State, _| {
            let Some(menu) = s.palette.menu.as_ref() else { return crate::test_skip::skipped() };
            path = menu.rows.iter().enumerate().find_map(|(i, r)| match r {
                Row::Submenu { rows, .. } => rows.iter().position(|r| matches!(r, Row::Submenu { .. })).map(|j| (i, j)),
                _ => None,
            });
        });
        let Some((i, j)) = path else { return crate::test_skip::skipped() };
        rt.update(|s: &mut State, _| {
            if let Some(menu) = s.palette.menu.as_mut() {
                menu.open = Some(i);
                menu.open_sub = Some(j);
            }
        });
        settle(&mut rt, 0.05);
        let second = rect_of(&rt, "context-submenu");
        let third = rect_of(&rt, "context-subsubmenu");
        let overlap = (second[0] + second[2]).min(third[0] + third[2]) - second[0].max(third[0]);
        assert!(overlap <= 6.0, "menu at x {x}: the third level overlaps the second by {overlap} px ({second:?}, {third:?})");
    }
}

fn run_scene(rt: &mut rune::Runtime<State>, name: &str) {
    let scene = super::SCENES.iter().find(|(scene, _)| *scene == name).expect("the scene exists").1;
    rt.update(|s: &mut State, _| {
        s.manager.shown = false;
        scene(s);
    });
    settle(rt, 0.5);
}

#[test]
fn the_text_field_of_the_kit_has_a_pointer_target_of_at_least_24_points() {
    let mut rt = super::layout_tests::runtime(1440.0, 900.0);
    run_scene(&mut rt, "control-states");
    let fields: Vec<[f32; 4]> = rt.elements().iter().filter(|e| e.key.as_deref() == Some("input")).map(|e| e.rect).collect();
    assert!(!fields.is_empty(), "the scene shows text fields");
    for rect in fields {
        assert!(rect[3] >= 24.0, "a text field measures {} points high", rect[3]);
    }
}

#[test]
fn two_toasts_never_overlap_while_one_leaves_and_the_next_moves_into_its_place() {
    let mut rt = super::layout_tests::runtime(1440.0, 900.0);
    run_scene(&mut rt, "toast-long-title");
    settle(&mut rt, 1.5);
    rt.update(|s: &mut State, _| s.toast("Second toast", "Another answer.", false));
    let mut worst = 0.0f32;
    for _ in 0..(4.5 * 60.0) as usize {
        rt.frame(1.0 / 60.0);
        let toasts: Vec<[f32; 4]> = rt.elements().iter().filter(|e| e.role == "status" && e.key.as_deref().is_some_and(|key| key.starts_with("toast"))).map(|e| e.rect).collect();
        for (i, a) in toasts.iter().enumerate() {
            for b in &toasts[i + 1..] {
                let overlap = (a[1] + a[3]).min(b[1] + b[3]) - a[1].max(b[1]);
                worst = worst.max(overlap);
            }
        }
    }
    assert!(worst <= 1.0, "two toasts overlapped by {worst} points");
}

#[test]
fn the_checks_list_keeps_its_selected_row_and_scroll_position_when_the_list_updates() {
    let Some((mut rt, _)) = board() else { return crate::test_skip::skipped() };
    rt.update(|s: &mut State, _| super::checks::scene(s, "drc"));
    settle(&mut rt, 0.5);
    let mut chosen = None;
    rt.update(|s: &mut State, _| {
        chosen = s.doc.violations.last().map(|v| v.id);
        s.ui.selected_violation = chosen;
    });
    let Some(chosen) = chosen else { return crate::test_skip::skipped() };
    let list = rt.elements().iter().find(|e| e.key.as_deref() == Some("violations")).map(|e| e.rect);
    if let Some(list) = list {
        let at = centre(list);
        rt.pointer_move(at.0, at.1);
        rt.wheel(at.0, at.1, 400.0);
        settle(&mut rt, 0.6);
    }
    let offset = |rt: &rune::Runtime<State>| rt.elements().iter().find(|e| e.key.as_deref() == Some("violations")).map_or(0.0, |e| e.scrolled[1]);
    let before = offset(&rt);
    rt.update(|s: &mut State, _| s.sync_checks());
    settle(&mut rt, 0.3);
    let mut after = None;
    rt.update(|s: &mut State, _| after = s.ui.selected_violation);
    assert_eq!(after, Some(chosen), "the selected row stays selected");
    assert_eq!(offset(&rt), before, "the list keeps its scroll position");
}
