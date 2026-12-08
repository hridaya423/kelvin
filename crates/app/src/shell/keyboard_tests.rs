use std::path::{Path, PathBuf};

use rune::{Key, KeyEvent, Mods};

use super::keymap::Action;
use super::layout_tests::{rect_of, runtime};
use super::workspace::split;
use super::{State, open};
use crate::vcs::compare::Mode;

type Runtime = rune::Runtime<State>;

fn press(rt: &mut Runtime, key: Key) {
    rt.key(KeyEvent { key, mods: Mods::default() });
    rt.frame(1.0 / 60.0);
}

fn read<T>(rt: &mut Runtime, look: impl FnOnce(&mut State) -> T) -> T {
    let mut seen = None;
    rt.update(|s: &mut State, _| seen = Some(look(s)));
    seen.expect("the update runs at once")
}

fn tab_to(rt: &mut Runtime, prefix: &str) {
    let reached = (0..300).any(|_| {
        press(rt, Key::Tab);
        rt.elements().iter().any(|e| e.focused && e.key.as_deref().is_some_and(|key| key.starts_with(prefix)))
    });
    assert!(reached, "Tab reaches {prefix}");
}

fn demo_copy(tag: &str) -> PathBuf {
    let source = crate::test_ref::reference("kicad/demos").join("pic_programmer");
    let copy = std::env::temp_dir().join(format!("kelvin-keyboard-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&copy);
    std::fs::create_dir_all(&copy).unwrap();
    for entry in std::fs::read_dir(&source).unwrap() {
        let entry = entry.unwrap();
        if entry.path().is_file() {
            std::fs::copy(entry.path(), copy.join(entry.file_name())).unwrap();
        }
    }
    copy
}

fn with_project(directory: &Path) -> Runtime {
    let project = directory.join("pic_programmer.kicad_pro");
    let mut rt = runtime(1440.0, 900.0);
    rt.update(|s: &mut State, _| {
        s.install(open::open(&project, s.look(), None).unwrap());
        s.manager.shown = false;
    });
    rt.frame(1.0 / 60.0);
    rt
}

#[test]
fn the_split_divider_resizes_and_resets_from_the_keyboard() {
    let mut rt = with_project(&demo_copy("split"));
    rt.update(|s: &mut State, _| split::toggle(s));
    rt.frame(1.0 / 60.0);
    tab_to(&mut rt, "split-divider");
    let share = |rt: &mut Runtime| read(rt, |s| s.workspace.split.left_share);
    press(&mut rt, Key::Left);
    assert!((share(&mut rt) - 0.45).abs() < 1e-6);
    press(&mut rt, Key::Right);
    press(&mut rt, Key::Right);
    assert!((share(&mut rt) - 0.55).abs() < 1e-6);
    press(&mut rt, Key::Text(" ".into()));
    assert_eq!(share(&mut rt), 0.5);
    (0..20).for_each(|_| press(&mut rt, Key::Left));
    assert!((share(&mut rt) - 0.18).abs() < 1e-6, "the narrowest pane holds");
    press(&mut rt, Key::Enter);
    assert_eq!(share(&mut rt), 0.5);
}

#[test]
fn a_toast_action_runs_from_the_keyboard() {
    let mut rt = with_project(&demo_copy("toast"));
    rt.update(|s: &mut State, _| s.toast_with_action("Fabrication files written", "12 files in fab/.", ("Split the view", Action::SplitView)));
    rt.frame(1.0 / 60.0);
    tab_to(&mut rt, "toast-action");
    press(&mut rt, Key::Enter);
    assert!(read(&mut rt, |s| s.workspace.split.on && s.ui.toasts.iter().all(|toast| toast.action.is_none())));
}

fn git(directory: &Path, args: &[&str]) {
    let status = std::process::Command::new("git").current_dir(directory).args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"]).args(args).status().expect("git runs");
    assert!(status.success(), "git {args:?}");
}

#[test]
fn the_compare_divider_swipes_and_resets_from_the_keyboard() {
    let directory = demo_copy("swipe");
    git(&directory, &["init", "-q"]);
    git(&directory, &["add", "-A"]);
    git(&directory, &["commit", "-qm", "base"]);
    let mut rt = with_project(&directory);
    rt.update(|s: &mut State, _| {
        s.compare_open(None, None);
        s.compare_set_mode(Mode::Swipe);
    });
    let loaded = (0..3000).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(10));
        rt.frame(1.0 / 60.0);
        read(&mut rt, |s| s.compare().is_some_and(|compare| compare.diff().is_some()))
    });
    assert!(loaded, "the comparison loads");
    tab_to(&mut rt, "compare-divider");
    let split = |rt: &mut Runtime| read(rt, |s| s.compare().unwrap().split);
    press(&mut rt, Key::Left);
    let first = split(&mut rt).expect("Left moves the swipe line");
    press(&mut rt, Key::Left);
    assert!((first - split(&mut rt).unwrap() - 0.05).abs() < 1e-6);
    press(&mut rt, Key::Right);
    assert!((split(&mut rt).unwrap() - first).abs() < 1e-6);
    press(&mut rt, Key::Text(" ".into()));
    assert_eq!(split(&mut rt), None);
    assert_eq!(read(&mut rt, |s| s.compare().unwrap().mode), Mode::Swipe, "Space on the divider is not the compare view's flip");
}

#[test]
fn tab_goes_from_one_split_pane_through_the_divider_to_the_other() {
    let mut rt = with_project(&demo_copy("order"));
    rt.update(|s: &mut State, _| crate::shell::workspace::scenes::split_view(s));
    rt.frame(1.0 / 60.0);
    tab_to(&mut rt, "canvas1");
    for next in ["split-divider", "canvas0"] {
        press(&mut rt, Key::Tab);
        let focused: Vec<String> = rt.elements().iter().filter(|e| e.focused).filter_map(|e| e.key.clone()).collect();
        assert_eq!(focused, [next]);
    }
}

#[test]
fn the_filter_of_the_footprint_tree_steps_with_the_arrows_and_opens_with_enter() {
    use super::footprint_editor::TreeRow;

    let project = demo_copy("fp-tree").join("pic_programmer.kicad_pro");
    let mut made = State::blank();
    made.install(open::open(&project, made.look(), None).unwrap());
    made.show_footprint_editor();
    let mut rt = runtime(1440.0, 900.0);
    rt.update(move |s: &mut State, _| *s = made);
    for _ in 0..30 {
        rt.frame(1.0 / 60.0);
    }
    let press_filter = |rt: &mut Runtime| {
        let [x, y, width, height] = rect_of(rt, "fp-filter");
        rt.pointer_down(x + width / 2.0, y + height / 2.0);
        rt.pointer_up(x + width / 2.0, y + height / 2.0);
        rt.frame(1.0 / 60.0);
    };
    press_filter(&mut rt);
    for letter in "TO-".chars() {
        press(&mut rt, Key::Text(letter.to_string()));
    }
    let matches: Vec<String> = read(&mut rt, |s| {
        s.footprint_editor.rows.iter().filter_map(|row| match row {
            TreeRow::Footprint { nickname, name } => Some(format!("{nickname}:{name}")),
            TreeRow::Library { .. } => None,
        }).collect()
    });
    assert!(matches.len() > 1, "the filter finds footprints: {matches:?}");
    press(&mut rt, Key::Enter);
    assert_eq!(read(&mut rt, |s| s.footprint_editor.open.clone()).as_ref(), Some(&matches[0]), "Enter opens the first match");
    press_filter(&mut rt);
    press(&mut rt, Key::Down);
    press(&mut rt, Key::Enter);
    assert_ne!(read(&mut rt, |s| s.footprint_editor.open.clone()).as_ref(), Some(&matches[0]), "Down moves to the next row");
    press(&mut rt, Key::Escape);
    assert_eq!(read(&mut rt, |s| s.footprint_editor.filter.text.clone()), "", "Escape clears the filter");
}
