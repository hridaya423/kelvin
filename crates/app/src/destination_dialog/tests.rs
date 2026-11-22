use std::path::Path;

use kelvin_engine::jobs::jobset::DestinationType;

use crate::shell::State;

fn form(s: &mut State) -> &mut super::DestinationDialog {
    s.destination_dialog.as_mut().expect("open")
}

fn destinations(s: &State) -> &[kelvin_engine::jobs::jobset::JobsetDestination] {
    &s.manager.editor.as_ref().expect("the jobset is open").jobset.destinations
}

#[test]
fn the_dialog_of_an_existing_destination_shows_its_jobs_and_writes_the_choice_back() {
    let mut s = State::blank();
    super::scenes::folder(&mut s);
    assert_eq!(form(&mut s).title(), "Folder Destination");
    assert_eq!(form(&mut s).description.text, "Fab package");
    let checked: Vec<bool> = form(&mut s).jobs.iter().map(|(.., on)| *on).collect();
    assert_eq!(checked, [false, true, true, true, true]);
    s.destination_set(|form| form.jobs[0].2 = true);
    s.destination_set(|form| form.path.replace_text("  fab2  "));
    s.destination_ok();
    assert!(s.destination_dialog.is_none());
    let saved = &destinations(&s)[0];
    assert_eq!((saved.output_path.as_str(), saved.only.len(), saved.description.as_str()), ("fab2", 0, "Fab package"));
}

#[test]
fn a_new_destination_needs_a_path_and_takes_the_default_description_as_empty() {
    let mut s = State::blank();
    crate::project_manager::scene(&mut s, "jobset");
    let before = destinations(&s).len();
    s.destination_new(DestinationType::Archive);
    assert_eq!((form(&mut s).title(), form(&mut s).description.text.clone()), ("Archive Destination".to_owned(), "Archive".to_owned()));
    s.destination_ok();
    assert_eq!(form(&mut s).error.as_deref(), Some("Output path cannot be empty"));
    s.destination_set(|form| {
        form.path.replace_text("out/release.zip");
        form.jobs[1].2 = false;
    });
    s.destination_ok();
    let added = destinations(&s).last().unwrap();
    assert_eq!((destinations(&s).len(), added.destination_type, added.description.as_str(), added.only.len()), (before + 1, DestinationType::Archive, "", 4));
    s.destination_new(DestinationType::Folder);
    s.destination_close();
    assert_eq!(destinations(&s).len(), before + 1);
}

#[test]
fn a_path_inside_the_project_is_kept_relative_and_an_archive_gets_its_extension() {
    let mut s = State::blank();
    crate::project_manager::scene(&mut s, "jobset");
    s.destination_new(DestinationType::Archive);
    let root = s.manager.editor.as_ref().and_then(|editor| editor.path.parent()).map(Path::to_path_buf).expect("a jobset is open");
    s.destination_choose_path(&root.join("out").join("release"));
    assert_eq!(form(&mut s).path.text, "out/release.zip");
    assert!(form(&mut s).relative.is_none());
    let outside = root.parent().expect("the scene folder has a parent").join("elsewhere").join("pack.zip");
    s.destination_choose_path(&outside);
    let kept = outside.to_string_lossy().into_owned();
    assert_eq!(form(&mut s).path.text, kept, "a path outside the project and under no variable stays whole");
    assert_eq!(form(&mut s).relative.as_deref(), Some("../elsewhere/pack.zip"), "the dialog asks whether to use the path relative to the project");
    s.destination_use_relative(true);
    assert_eq!(form(&mut s).path.text, "../elsewhere/pack.zip");
    s.destination_choose_path(&outside);
    s.destination_use_relative(false);
    assert_eq!((form(&mut s).path.text.clone(), form(&mut s).relative.clone()), (kept, None));
}

#[test]
fn removing_a_destination_takes_it_out_of_the_jobset() {
    let mut s = State::blank();
    crate::project_manager::scene(&mut s, "jobset");
    let before = destinations(&s).len();
    crate::project_manager::jobset::remove_destination(&mut s, 0);
    assert_eq!(destinations(&s).len(), before - 1);
    assert!(s.manager.editor.as_ref().unwrap().dirty());
}
