use crate::project_manager::jobset;
use crate::shell::State;

fn opened(s: &mut State, job_type: &'static str) -> usize {
    crate::project_manager::scene(s, "jobset");
    jobset::add(s, job_type);
    let last = s.manager.editor.as_ref().map_or(0, |editor| editor.jobset.jobs.len() - 1);
    jobset::select(s, last);
    s.check_job_open(last);
    last
}

pub fn drc(s: &mut State) {
    opened(s, "pcb_drc");
    s.check_job.as_mut().expect("open").output.replace_text("${KIPRJMOD}/out/drc.rpt");
}

pub fn erc(s: &mut State) {
    opened(s, "sch_erc");
    s.check_job.as_mut().expect("open").output.replace_text("${KIPRJMOD}/out/erc.rpt");
}

pub fn stats(s: &mut State) {
    opened(s, "pcb_export_stats");
    s.check_job.as_mut().expect("open").output.replace_text("${KIPRJMOD}/out/stats.json");
    s.check_job_format(1);
}

pub fn nothing(s: &mut State) {
    drc(s);
    let form = s.check_job.as_mut().expect("open");
    form.errors = false;
    form.warnings = false;
}
