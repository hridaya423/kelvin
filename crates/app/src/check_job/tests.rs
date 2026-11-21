use kelvin_engine::jobs::Job;
use kelvin_engine::jobs::other::{RPT_SEVERITY_ERROR, RPT_SEVERITY_WARNING, RcFormat};
use kelvin_engine::jobs::pcb::{StatsFormat, StatsUnits};

use crate::shell::State;

fn last_job(s: &State) -> &Job {
    &s.manager.editor.as_ref().expect("the jobset is open").jobset.jobs.last().expect("a job").job
}

fn form(s: &mut State) -> &mut super::CheckJob {
    s.check_job.as_mut().expect("open")
}

#[test]
fn the_drc_dialog_writes_the_format_severity_and_the_three_drc_switches() {
    let mut s = State::blank();
    super::scenes::drc(&mut s);
    assert!(form(&mut s).errors && form(&mut s).warnings && form(&mut s).fail_on_violations && form(&mut s).parity);
    s.check_job_format(1);
    assert_eq!(form(&mut s).output.text, "${KIPRJMOD}/out/drc.json");
    form(&mut s).warnings = false;
    form(&mut s).fail_on_violations = false;
    form(&mut s).all_track_errors = true;
    form(&mut s).parity = false;
    form(&mut s).refill_zones = true;
    s.check_job_ok();
    assert!(s.check_job.is_none());
    let Job::PcbDrc(job) = last_job(&s) else { panic!("a drc job") };
    assert_eq!((job.rc.format, job.rc.severity, job.rc.exit_code_violations), (RcFormat::Json, RPT_SEVERITY_ERROR, false));
    assert_eq!((job.report_all_track_errors, job.parity, job.refill_zones, job.base.output_path.as_str()), (true, false, true, "${KIPRJMOD}/out/drc.json"));
}

#[test]
fn the_erc_dialog_has_no_drc_switch_and_an_empty_severity_is_written_as_zero() {
    let mut s = State::blank();
    super::scenes::erc(&mut s);
    form(&mut s).errors = false;
    form(&mut s).warnings = false;
    s.check_job_ok();
    let Job::SchErc(job) = last_job(&s) else { panic!("an erc job") };
    assert_eq!((job.rc.severity, job.rc.format), (0, RcFormat::Report));
    super::scenes::erc(&mut s);
    form(&mut s).warnings = true;
    s.check_job_ok();
    let Job::SchErc(job) = last_job(&s) else { panic!("an erc job") };
    assert_eq!(job.rc.severity, RPT_SEVERITY_ERROR | RPT_SEVERITY_WARNING);
}

#[test]
fn the_statistics_dialog_writes_units_format_and_the_three_counts() {
    let mut s = State::blank();
    super::scenes::stats(&mut s);
    s.check_job_format(0);
    assert_eq!(form(&mut s).output.text, "${KIPRJMOD}/out/stats.rpt");
    form(&mut s).units = 1;
    form(&mut s).exclude_without_pads = true;
    form(&mut s).subtract_board = true;
    form(&mut s).subtract_copper = true;
    s.check_job_ok();
    let Job::ExportPcbStats(job) = last_job(&s) else { panic!("a statistics job") };
    assert_eq!((job.format, job.units), (StatsFormat::Report, StatsUnits::Inch));
    assert_eq!((job.exclude_footprints_without_pads, job.subtract_holes_from_board_area, job.subtract_holes_from_copper_areas), (true, true, true));
}

#[test]
fn an_empty_output_keeps_its_name_when_the_format_changes() {
    let mut s = State::blank();
    super::scenes::drc(&mut s);
    form(&mut s).output.replace_text("");
    s.check_job_format(1);
    assert_eq!(form(&mut s).output.text, "");
}
