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
