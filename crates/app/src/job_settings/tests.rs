use kelvin_engine::jobs::Job;

use super::{OUTPUT_TMP_PATH_VAR_NAME, RUNTIME_VALUE};
use crate::shell::State;

fn last_job(s: &State) -> &Job {
    &s.manager.editor.as_ref().expect("the jobset is open").jobset.jobs.last().expect("a job").job
}

fn form(s: &mut State) -> &mut super::JobSettings {
    s.job_settings.as_mut().expect("open")
}

#[test]
fn the_copy_files_dialog_writes_its_four_fields_and_refuses_an_empty_source() {
    let mut s = State::blank();
    super::scenes::copy(&mut s);
    form(&mut s).source.replace_text("");
    s.job_settings_ok();
    assert_eq!(form(&mut s).error.as_deref(), Some("Source: The value must not be empty."));
    form(&mut s).source.replace_text("a/*.gbr");
    form(&mut s).dest.replace_text("b");
    form(&mut s).generate_error = true;
    form(&mut s).overwrite = false;
    s.job_settings_ok();
    assert!(s.job_settings.is_none());
    let Job::SpecialCopyFiles(job) = last_job(&s) else { panic!("a copy job") };
    assert_eq!((job.source.as_str(), job.dest.as_str(), job.generate_error_on_no_copy, job.overwrite_dest), ("a/*.gbr", "b", true, false));
}

#[test]
fn the_execute_dialog_lists_the_variables_of_the_command_and_writes_the_job() {
    let mut s = State::blank();
    super::scenes::execute(&mut s);
    let names: Vec<&str> = form(&mut s).variables.iter().map(|(name, _)| name.as_str()).collect();
    assert!(names.contains(&"${FAB_DIR}") && names.contains(&"${KIPRJMOD}") && names.contains(&"${JOBSET_OUTPUT_WORK_PATH}"), "{names:?}");
    let mut sorted = names.clone();
    sorted.sort();
    assert_eq!(names, sorted);
    let runtime = form(&mut s).variables.iter().find(|(name, _)| name == &format!("${{{OUTPUT_TMP_PATH_VAR_NAME}}}")).unwrap();
    assert_eq!(runtime.1, RUNTIME_VALUE);
    assert_eq!(form(&mut s).variables.iter().find(|(name, _)| name == "${FAB_DIR}").unwrap().1, "");
    let row = form(&mut s).variables.iter().position(|(name, _)| name == "${KIPRJMOD}").unwrap();
    form(&mut s).command.replace_text("run ");
    s.job_settings_use_variable(row);
    assert_eq!(form(&mut s).command.text, "run ${KIPRJMOD}");
    form(&mut s).ignore_exit_code = true;
    form(&mut s).record_output = false;
    s.job_settings_ok();
    let Job::SpecialExecute(job) = last_job(&s) else { panic!("an execute job") };
    assert_eq!((job.command.as_str(), job.ignore_exit_code, job.record_output, job.base.output_path.as_str()), ("run ${KIPRJMOD}", true, false, "${KIPRJMOD}/out/zip.log"));
}

#[test]
fn a_variable_goes_into_the_output_path_after_that_field_was_edited_and_only_while_it_records() {
    let mut s = State::blank();
    super::scenes::execute(&mut s);
    let row = form(&mut s).variables.iter().position(|(name, _)| name == "${KIPRJMOD}").unwrap();
    s.job_settings_set(|form| {
        form.output.replace_text("");
        form.output_focused = true;
    });
    s.job_settings_use_variable(row);
    assert_eq!(form(&mut s).output.text, "${KIPRJMOD}");
    form(&mut s).record_output = false;
    let before = form(&mut s).command.text.clone();
    s.job_settings_use_variable(row);
    assert_eq!(form(&mut s).command.text, format!("{before}${{KIPRJMOD}}"));
}

#[test]
fn a_variable_replaces_the_selection_of_the_command_and_stays_at_the_caret() {
    let mut s = State::blank();
    super::scenes::execute(&mut s);
    let row = form(&mut s).variables.iter().position(|(name, _)| name == "${KIPRJMOD}").unwrap();
    form(&mut s).command.replace_text("cp SRC dest");
    form(&mut s).command.set_selection(3, 6);
    s.job_settings_use_variable(row);
    assert_eq!(form(&mut s).command.text, "cp ${KIPRJMOD} dest");
    form(&mut s).command.set_caret(2);
    s.job_settings_use_variable(row);
    assert_eq!(form(&mut s).command.text, "cp${KIPRJMOD} ${KIPRJMOD} dest");
}

#[test]
fn typing_dollar_brace_offers_the_variables_whose_names_hold_the_typed_letters_and_a_choice_closes_the_brace() {
    let mut s = State::blank();
    super::scenes::execute(&mut s);
    let offered = |s: &mut State| {
        let form = form(s);
        super::completions(&form.command, &form.names).into_iter().map(|(name, _)| name).collect::<Vec<_>>()
    };
    form(&mut s).command.replace_text("run ${");
    let all = offered(&mut s);
    assert!(all.contains(&"KIPRJMOD".to_owned()) && all.contains(&OUTPUT_TMP_PATH_VAR_NAME.to_owned()), "{all:?}");
    let mut sorted = all.clone();
    sorted.sort_by_key(|name| name.to_lowercase());
    assert_eq!(all, sorted);
    form(&mut s).command.replace_text("run ${kipr");
    assert_eq!(offered(&mut s), ["KIPRJMOD"]);
    let start = {
        let form = form(&mut s);
        super::completions(&form.command, &form.names).remove(0).1
    };
    s.job_settings_complete(start, "KIPRJMOD");
    assert_eq!(form(&mut s).command.text, "run ${KIPRJMOD}");
    assert!(offered(&mut s).is_empty());
    form(&mut s).command.replace_text("run ${kipr} x");
    form(&mut s).command.set_caret(10);
    s.job_settings_complete(6, "KIPRJMOD");
    assert_eq!(form(&mut s).command.text, "run ${KIPRJMOD} x");
    form(&mut s).command.replace_text("run $kipr");
    assert!(offered(&mut s).is_empty());
    form(&mut s).command.replace_text("run ${a} ");
    assert!(offered(&mut s).is_empty());
}

#[test]
fn the_execute_dialog_changes_a_known_job_and_the_saved_jobset_file_holds_the_new_fields() {
    let mut s = State::blank();
    super::scenes::execute(&mut s);
    let file = std::env::temp_dir().join(format!("kelvin-job-settings-{}.kicad_jobset", std::process::id()));
    s.manager.editor.as_mut().expect("the jobset is open").path = file.clone();
    let row = form(&mut s).variables.iter().position(|(name, _)| name == "${KIPRJMOD}").unwrap();
    form(&mut s).command.replace_text("tar -cf ");
    s.job_settings_use_variable(row);
    form(&mut s).output.replace_text("${KIPRJMOD}/out/tar.log");
    form(&mut s).ignore_exit_code = true;
    form(&mut s).record_output = true;
    s.job_settings_ok();
    assert!(s.job_settings.is_none());
    assert!(crate::project_manager::jobset::save(&mut s), "the jobset is written");
    let written = std::fs::read_to_string(&file).expect("the file exists");
    let _ = std::fs::remove_file(&file);
    let reread = kelvin_engine::jobs::jobset::Jobset::parse(&written).expect("the written file parses");
    let Job::SpecialExecute(job) = &reread.jobs.last().expect("a job").job else { panic!("an execute job") };
    assert_eq!((job.command.as_str(), job.ignore_exit_code, job.record_output, job.base.output_path.as_str()), ("tar -cf ${KIPRJMOD}", true, true, "${KIPRJMOD}/out/tar.log"));
}
