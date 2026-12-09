use kelvin_engine::jobs::Job;
use kelvin_engine::jobs::other::PcbRender;

use super::HEIGHT;
use crate::shell::State;

fn opened() -> State {
    let mut s = State::blank();
    super::scenes::open(&mut s);
    s
}

fn render(s: &State) -> &PcbRender {
    let editor = s.manager.editor.as_ref().expect("the jobset is open");
    match &editor.jobset.jobs.last().expect("a job").job {
        Job::PcbRender(job) => job,
        _ => panic!("the last job renders"),
    }
}

fn form(s: &mut State) -> &mut super::RenderJob {
    s.render_job.as_mut().expect("open")
}

#[test]
fn ok_without_a_change_of_the_size_leaves_the_size_of_an_unset_job_unset_in_the_job() {
    let mut s = opened();
    assert_eq!((render(&s).width, render(&s).height), (0, 0));
    s.render_job_ok();
    assert_eq!((render(&s).width, render(&s).height), (0, 0), "the job file keeps the size of KiCad's unset job");
    let index = s.manager.editor.as_ref().map_or(0, |editor| editor.jobset.jobs.len() - 1);
    s.render_job_open(index);
    form(&mut s).fields[HEIGHT].replace_text("720");
    s.render_job_ok();
    assert_eq!((render(&s).width, render(&s).height), (0, 720), "a field that the person changed is written, the other stays unset");
}

