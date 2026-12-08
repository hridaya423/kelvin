// Port of KiCad 10.0.8 common/background_jobs_monitor.cpp (BACKGROUND_JOB_LIST, BACKGROUND_JOB_PANEL) and common/widgets/kistatusbar.cpp (the background text and gauge of the status bar): the first job in the status bar, and the list of all jobs that opens from it.

use kelvin_engine::background_jobs::JobProgress;
use rune::{Align, Cursor, El, Side, col, el, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize};

use super::State;
use super::chrome::surface;
use crate::theme::{Colors, kit, radius, text as ty};

const ITEM_KEY: &str = "background-jobs";
const GAUGE_WIDTH: f32 = 96.0;
const LIST_WIDTH: f32 = 300.0;

fn gauge(c: &Colors, key: String, width: f32, fraction: f32) -> El {
    el().h(4.0).w(width).radius(radius::FULL).fill(c.ink.alpha(0.1)).child(el().key(key).pin(Some(0.0), Some(0.0), None, Some(0.0)).w(width * fraction).radius(radius::FULL).fill(c.ink_muted))
}

pub fn status_item(s: &State) -> Option<El> {
    let job = s.background_jobs.front()?;
    let c = &s.theme.c;
    Some(
        row().key(ITEM_KEY)
            .gap(8.0)
            .items_center()
            .cursor(Cursor::Pointer)
            .help("Show the background jobs")
            .on_press(|s: &mut State| s.background_list = !s.background_list)
            .opacity(if s.background_list { 0.0 } else { 1.0 })
            .child(text(job.status.clone()).font(ty::LABEL).color(c.ink_muted).truncate().max_w(240.0))
            .child(gauge(c, "background-fill".into(), GAUGE_WIDTH, job.fraction())),
    )
}

fn job_panel(c: &Colors, index: usize, job: &JobProgress) -> El {
    col().key(format!("background-job-{index}"))
        .gap(2.0)
        .px(8.0).py(8.0)
        .radius(radius::ROW)
        .fill(c.ink.alpha(0.04))
        .child(
            row().items_center()
                .child(text(job.name.clone()).font(ty::LABEL_STRONG).color(c.ink).grow(1.0))
                .children(job.cancellable.then(|| {
                    Button::new("Cancel")
                        .variant(ButtonVariant::Ghost)
                        .control_size(ControlSize::Regular)
                        .on_press(move |s: &mut State| s.background_jobs.cancel(index))
                        .build(&kit(c))
                        .key(format!("background-job-cancel-{index}"))
                }))
        )
        .child(text(job.status.clone()).font(ty::LABEL).color(c.ink_muted).truncate())
        .child(gauge(c, format!("background-job-fill-{index}"), LIST_WIDTH - 32.0, job.fraction()))
}

pub fn overlay(s: &State) -> Option<El> {
    if !s.background_list {
        return None;
    }
    let jobs = s.background_jobs.jobs();
    let c = &s.theme.c;
    Some(
        surface(c)
            .key("background-list")
            .w(LIST_WIDTH)
            .px(8.0).py(8.0)
            .gap(6.0)
            .children(jobs.iter().enumerate().map(|(index, job)| job_panel(c, index, job)))
            .children(jobs.is_empty().then(|| text("No background jobs are running.").font(ty::LABEL).color(c.ink_muted)))
            .anchored_fit(ITEM_KEY, Side::Top, Align::End, 6.0)
            .modal_tx(true, |s: &mut State, _tx| s.background_list = false),
    )
}

pub fn scene(s: &mut State) {
    let loading = s.background_jobs.create("Loading libraries");
    loading.set_num_phases(2);
    loading.advance_phase("Footprint libraries");
    let plot = s.background_jobs.create("Running jobs");
    plot.report("Plot PDF: Front copper");
    plot.set_current_progress(0.6);
    s.background_list = true;
}

pub fn fill_scene(s: &mut State) {
    let fill = s.background_jobs.create("Fill all zones");
    fill.set_num_phases(4);
    fill.advance_phase("Filling zones: GND on F.Cu");
    fill.advance_phase("Filling zones: +3V3 on In1.Cu");
    fill.set_cancel(std::sync::Arc::new(|| {}));
    s.background_list = true;
}

pub fn notices_scene(s: &mut State) {
    s.toast("Fill all zones", "The board changed during the 8.9 s of the fill, so the new fills were not kept. Fill again.", false);
    s.toast("Close the open dialog first, then quit", "Kelvin is still open.", false);
    s.toast("Fill all zones", "The project was left, so the running fill was stopped.", false);
    s.toast("Saving", "Kelvin saves again as soon as the running save ends.", false);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_status_bar_shows_the_first_job_and_the_list_every_job() {
        let mut s = State::blank();
        assert!(status_item(&s).is_none(), "the bar is empty while no job runs");
        let first = s.background_jobs.create("Loading libraries");
        first.report("Symbols");
        let second = s.background_jobs.create("Running jobs");
        second.report("Plot PDF");
        assert!(status_item(&s).is_some());
        assert!(overlay(&s).is_none(), "the list opens on a press");
        s.background_list = true;
        assert!(overlay(&s).is_some());
        assert_eq!(s.background_jobs.jobs().len(), 2);
        s.background_jobs.remove(&first);
        s.background_jobs.remove(&second);
        assert!(status_item(&s).is_none());
    }
}
