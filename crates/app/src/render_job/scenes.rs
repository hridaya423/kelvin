use crate::project_manager::jobset;
use crate::shell::State;

pub fn open(s: &mut State) {
    crate::project_manager::scene(s, "jobset");
    jobset::add(s, "pcb_render");
    let last = s.manager.editor.as_ref().map_or(0, |editor| editor.jobset.jobs.len() - 1);
    jobset::select(s, last);
    s.render_job_open(last);
}

pub fn invalid(s: &mut State) {
    open(s);
    s.render_job.as_mut().expect("open").fields[super::ZOOM].replace_text("far");
    s.render_job_ok();
}
