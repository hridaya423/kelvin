use crate::project_manager::jobset;
use crate::shell::State;

fn opened(s: &mut State, job_type: &'static str) -> usize {
    crate::project_manager::scene(s, "jobset");
    jobset::add(s, job_type);
    let last = s.manager.editor.as_ref().map_or(0, |editor| editor.jobset.jobs.len() - 1);
    jobset::select(s, last);
    last
}

pub fn copy(s: &mut State) {
    let last = opened(s, "special_copyfiles");
    s.job_settings_open(last);
    let form = s.job_settings.as_mut().expect("open");
    form.source.replace_text("${KIPRJMOD}/out/*.gbr");
    form.dest.replace_text("${KIPRJMOD}/release");
}

pub fn execute(s: &mut State) {
    let last = opened(s, "special_execute");
    s.job_settings_open(last);
    let form = s.job_settings.as_mut().expect("open");
    form.command.replace_text("zip -r ${JOBSET_OUTPUT_WORK_PATH}/fab.zip ${FAB_DIR}");
    form.output.replace_text("${KIPRJMOD}/out/zip.log");
    s.job_settings_command_changed();
}

pub fn execute_completing(s: &mut State) {
    execute(s);
    s.job_settings.as_mut().expect("open").command.replace_text("zip -r ${");
}
