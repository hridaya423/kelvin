use kelvin_engine::kiid::Kiid;

use super::*;
use crate::project_manager::Manager;
use crate::shell::palette::Session;
use crate::shell::{Class, List, Ui};

#[test]
fn the_classes_name_what_follows_the_window_and_what_stays_in_the_tab() {
    assert_eq!(State::field_names(Class::Window), ["theme", "keymap", "api", "updates", "navlib", "adapter", "presses_seen", "background_jobs", "translations", "follow_system", "system_dark", "support", "workspace"]);
    assert_eq!(State::field_names(Class::Carried), ["agents", "palette", "manager"]);
    assert_eq!(State::field_names(Class::Handed), ["ui", "waker", "leaving"]);
    assert_eq!(Ui::field_names(Class::Tab), ["view", "hierarchy_collapsed", "hover", "selected_violation", "marquee", "inspect"]);
    assert_eq!(Ui::field_names(Class::Carried), ["palette_open"]);
    assert_eq!(Manager::field_names(Class::Tab), ["files", "locks"]);
    assert_eq!(Session::field_names(Class::Tab), ["form", "form_from_list", "import_layers"]);
    for tab_field in ["doc", "engine", "sheets", "canvases", "selected", "tools", "viewer3d", "agent_bar", "vcs", "gerbview", "sync", "native"] {
        assert!(State::field_names(Class::Tab).contains(&tab_field), "{tab_field} is a field of the tab");
    }
}

fn tab_values(s: &mut State, tag: &str, view: View) {
    s.doc.project = tag.to_owned();
    s.selected = std::sync::Arc::new(std::iter::once(Kiid::from_name(tag)).collect());
    s.net = Some(tag.len() as i32);
    s.also_nets = vec![tag.len() as i32 + 1];
    s.ui.view = view;
    s.ui.hierarchy_collapsed = std::iter::once(tag.to_owned()).collect();
    s.ui.selected_violation = Some(tag.len() as u32);
    s.ui.hover = Some((List::Layers, tag.len()));
    s.ui.palette_open = tag == "second";
    s.palette.form_from_list = tag == "second";
}

fn assert_tab_values(s: &State, tag: &str, view: View) {
    assert_eq!(s.doc.project, tag);
    assert_eq!(*s.selected, std::iter::once(Kiid::from_name(tag)).collect());
    assert_eq!(s.net, Some(tag.len() as i32));
    assert_eq!(s.also_nets, vec![tag.len() as i32 + 1]);
    assert_eq!(s.ui.view, view);
    assert_eq!(s.ui.hierarchy_collapsed, std::iter::once(tag.to_owned()).collect());
    assert_eq!(s.ui.selected_violation, Some(tag.len() as u32));
    assert_eq!(s.ui.hover, Some((List::Layers, tag.len())));
    assert_eq!(s.ui.palette_open, tag == "second");
    assert_eq!(s.palette.form_from_list, tag == "second");
}

#[test]
fn a_field_of_the_tab_never_leaks_into_the_other_tab_and_a_field_of_the_window_follows_it() {
    let mut s = State::blank();
    s.ui.panels = true;
    s.ui.layers_open = true;
    s.ui.grid = [1, 1, 1];
    s.ui.user_theme_file = "first.json".into();
    tab_values(&mut s, "first", View::Schematic);
    park_and_add(&mut s);
    tab_values(&mut s, "second", View::Symbol);
    s.ui.panels = false;
    s.ui.layers_open = false;
    s.ui.grid = [2, 3, 4];
    s.ui.user_theme_file = "second.json".into();
    let job = s.background_jobs.create("a job of the window");
    assert_eq!(s.workspace.active(), 1);

    for _ in 0..3 {
        assert!(activate(&mut s, 0));
        assert_tab_values(&s, "first", View::Schematic);
        assert!(!s.ui.panels && !s.ui.layers_open, "the window's layout stays as the user left it");
        assert_eq!((s.ui.grid, s.ui.user_theme_file.as_str()), ([2, 3, 4], "second.json"));
        assert_eq!(s.background_jobs.jobs().len(), 1, "the window's jobs follow it");
        assert!(activate(&mut s, 1));
        assert_tab_values(&s, "second", View::Symbol);
        assert!(!s.ui.panels && !s.ui.layers_open);
        assert_eq!(s.background_jobs.jobs().len(), 1);
    }
    s.background_jobs.remove(&job);
}
