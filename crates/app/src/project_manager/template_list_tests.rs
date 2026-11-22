use std::path::PathBuf;

use kelvin_engine::project::template::TemplateFolders;

use super::template_list::{Filter, browse_to, clear_browsed, recent, reload, remember, set_filter, visible};
use crate::shell::State;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kelvin-template-list-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the scratch folder is writable");
    dir
}

fn template(root: &std::path::Path, name: &str, description: &str) -> PathBuf {
    let dir = root.join(name);
    std::fs::create_dir_all(dir.join("meta")).expect("the template folder is writable");
    std::fs::write(dir.join("meta").join("info.html"), format!("<html><body><p>{description}</p></body></html>")).expect("the info file is writable");
    dir
}

fn titles(s: &State) -> Vec<String> {
    visible(s).into_iter().map(|i| s.manager.templates[i].title.clone()).collect()
}

fn opened(name: &str) -> (State, PathBuf) {
    let root = scratch(name);
    template(&root.join("user"), "alpha_board", "A two layer board");
    template(&root.join("user"), "beta_amp", "A small audio amplifier");
    template(&root.join("system"), "Gamma_rf", "A radio frequency board");
    template(&root.join("other"), "delta_power", "A power supply");
    let mut s = State::blank();
    s.manager.template_folders = TemplateFolders { user: Some(root.join("user")), system: Some(root.join("system")), default: None };
    reload(&mut s, None);
    (s, root)
}

#[test]
fn the_filter_and_the_search_choose_the_rows_and_a_hidden_selection_moves_to_the_first_row() {
    let (mut s, _) = opened("filter");
    assert_eq!(titles(&s), ["alpha_board", "beta_amp", "Gamma_rf"]);
    set_filter(&mut s, Filter::System);
    assert_eq!(titles(&s), ["Gamma_rf"]);
    assert_eq!(s.manager.templates[s.manager.template.unwrap()].title, "Gamma_rf");
    set_filter(&mut s, Filter::User);
    assert_eq!(titles(&s), ["alpha_board", "beta_amp"]);
    assert_eq!(s.manager.templates[s.manager.template.unwrap()].title, "alpha_board");
    set_filter(&mut s, Filter::All);
    s.manager.template_search = rune::TextEdit::new("AMPLIFIER");
    super::template_list::refilter(&mut s);
    assert_eq!(titles(&s), ["beta_amp"], "the search reads the description and ignores the case");
    s.manager.template_search = rune::TextEdit::new("nothing like it");
    super::template_list::refilter(&mut s);
    assert!(titles(&s).is_empty());
    assert_eq!(s.manager.template, None);
}

#[test]
fn another_folder_adds_its_templates_and_clear_takes_them_away() {
    let (mut s, root) = opened("browse");
    browse_to(&mut s, &root.join("other"));
    assert_eq!(titles(&s), ["alpha_board", "beta_amp", "delta_power", "Gamma_rf"]);
    assert_eq!(s.manager.template_filter, Filter::All);
    set_filter(&mut s, Filter::Browsed);
    assert_eq!(titles(&s), ["delta_power"]);
    clear_browsed(&mut s);
    assert_eq!(s.manager.template_filter, Filter::All);
    assert_eq!(titles(&s), ["alpha_board", "beta_amp", "Gamma_rf"]);
    assert_eq!(s.manager.template_browsed, None);
    set_filter(&mut s, Filter::User);
    browse_to(&mut s, &root.join("other"));
    assert_eq!(s.manager.template_filter, Filter::Browsed, "a folder that is chosen under another filter shows at once");
}

#[test]
fn a_reload_keeps_the_selected_template() {
    let (mut s, root) = opened("keep");
    let beta = s.manager.templates.iter().position(|t| t.title == "beta_amp");
    s.manager.template = beta;
    browse_to(&mut s, &root.join("other"));
    assert_eq!(s.manager.templates[s.manager.template.unwrap()].title, "beta_amp");
}

#[test]
fn the_recent_list_puts_the_last_template_first_drops_a_repeat_and_keeps_five() {
    let (mut s, root) = opened("recent");
    let user = root.join("user");
    remember(&mut s, &user.join("alpha_board"));
    remember(&mut s, &user.join("beta_amp"));
    remember(&mut s, &root.join("system").join("Gamma_rf"));
    remember(&mut s, &user.join("alpha_board"));
    let names: Vec<String> = recent(&s).into_iter().map(|i| s.manager.templates[i].title.clone()).collect();
    assert_eq!(names, ["alpha_board", "Gamma_rf", "beta_amp"]);
    for at in 0..6 {
        remember(&mut s, &root.join(format!("gone-{at}")));
    }
    assert_eq!(s.manager.template_recent.len(), 5);
    assert!(recent(&s).is_empty(), "a template that is no longer listed has no row");
}
