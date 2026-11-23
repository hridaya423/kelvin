use kelvin_engine::jobs::Job;
use kelvin_engine::jobs::other::{PcbRender, RenderBackground, RenderFormat, RenderQuality, RenderSide};
use kelvin_engine::pcb::model3d::viewer::board_adapter::{FOLLOW_PCB, FOLLOW_PLOT_SETTINGS};

use super::{ELEVATION, HEIGHT, LIGHTS, PIVOT, WIDTH, ZOOM};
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
fn the_dialog_opens_on_the_defaults_of_the_job_and_the_size_of_an_unset_job_is_filled_in() {
    let s = opened();
    let form = s.render_job.as_ref().unwrap();
    assert_eq!((form.format, form.preset, form.background, form.side), (0, 0, 0, 0));
    assert_eq!((form.stackup, form.perspective, form.floor, form.anti_alias, form.post_process, form.procedural), (true, false, false, true, false, false));
    let shown = |at: usize| form.fields[at].text.as_str();
    assert_eq!((shown(WIDTH), shown(HEIGHT), shown(ZOOM), shown(LIGHTS), shown(LIGHTS + 2), shown(ELEVATION)), (super::display_size().0.to_string().as_str(), super::display_size().1.to_string().as_str(), "1", "0", "0.5", "60"));
    assert_eq!(&form.presets[..3], ["Default", "Follow PCB Editor", "Follow PCB Plot Settings"]);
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

#[test]
fn ok_writes_every_control_into_the_job_and_marks_the_quality_as_job_settings() {
    let mut s = opened();
    let form = form(&mut s);
    form.output.replace_text("renders/top.jpg");
    form.format = 1;
    form.preset = 2;
    form.background = 2;
    form.side = 5;
    form.stackup = false;
    form.perspective = true;
    form.procedural = true;
    form.floor = true;
    form.anti_alias = false;
    form.post_process = true;
    for (at, value) in [(WIDTH, "2048"), (HEIGHT, "1024"), (ZOOM, "2.5"), (PIVOT, "1"), (PIVOT + 1, "-2"), (LIGHTS, "0.3"), (LIGHTS + 3, "0.9"), (ELEVATION, "45")] {
        form.fields[at].replace_text(value);
    }
    s.render_job_ok();
    assert!(s.render_job.is_none());
    let job = render(&s);
    assert_eq!(job.base.output_path, "renders/top.jpg");
    assert_eq!((job.format, job.quality, job.bg_style, job.side), (RenderFormat::Jpeg, RenderQuality::JobSettings, RenderBackground::Opaque, RenderSide::Back));
    assert_eq!(job.appearance_preset, FOLLOW_PLOT_SETTINGS);
    assert_eq!((job.use_board_stackup_colors, job.perspective, job.procedural_textures, job.floor, job.anti_alias, job.post_process), (false, true, true, true, false, true));
    assert_eq!((job.width, job.height, job.zoom, job.pivot_x, job.pivot_y, job.light_side_elevation), (2048, 1024, 2.5, 1.0, -2.0, 45));
    assert_eq!((job.light_top_intensity, job.light_camera_intensity, job.light_side_intensity), ([0.3; 3], [0.9; 3], [0.5; 3]));
}

#[test]
fn a_number_out_of_range_is_clamped_and_text_that_is_no_number_keeps_the_dialog_open() {
    let mut s = opened();
    form(&mut s).fields[WIDTH].replace_text("50");
    form(&mut s).fields[ELEVATION].replace_text("120");
    form(&mut s).fields[LIGHTS].replace_text("3");
    s.render_job_ok();
    let job = render(&s);
    assert_eq!((job.width, job.light_side_elevation, job.light_top_intensity), (128, 90, [1.0; 3]));
    s.render_job_open(s.manager.editor.as_ref().unwrap().jobset.jobs.len() - 1);
    form(&mut s).fields[ZOOM].replace_text("far");
    s.render_job_ok();
    assert_eq!(s.render_job.as_ref().unwrap().error.as_ref().map(|(at, message)| (*at, message.as_str())), Some((ZOOM, "A number is needed.")));
    assert_eq!(render(&s).zoom, 1.0);
}

#[test]
fn the_preset_choice_reads_back_from_the_job_and_follow_pcb_is_the_second_entry() {
    let mut s = opened();
    form(&mut s).preset = 1;
    s.render_job_ok();
    assert_eq!(render(&s).appearance_preset, FOLLOW_PCB);
    let last = s.manager.editor.as_ref().unwrap().jobset.jobs.len() - 1;
    s.render_job_open(last);
    assert_eq!(form(&mut s).preset, 1);
    form(&mut s).preset = 0;
    s.render_job_ok();
    assert_eq!(render(&s).appearance_preset, "");
    s.render_job_open(last);
    assert_eq!(form(&mut s).preset, 0);
}

#[test]
fn the_jobset_text_holds_the_new_settings_and_the_option_list_shows_them() {
    let mut s = opened();
    form(&mut s).fields[ZOOM].replace_text("4");
    s.render_job_ok();
    let editor = s.manager.editor.as_ref().unwrap();
    assert!(editor.dirty());
    assert!(editor.jobset.to_text().contains("\"zoom\": 4.0") || editor.jobset.to_text().contains("\"zoom\": 4"), "{}", editor.jobset.to_text());
}
