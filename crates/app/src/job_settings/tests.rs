use kelvin_engine::jobs::Job;

use crate::shell::State;

fn form(s: &mut State) -> &mut super::JobSettings {
    s.job_settings.as_mut().expect("open")
}



#[test]
fn the_execute_dialog_changes_a_known_job_and_the_saved_jobset_file_holds_the_new_fields() {
    let mut s = State::blank();
    super::scenes::execute(&mut s);
    let file = crate::test_ref::scratch("job-settings").join("job-settings.kicad_jobset");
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
