// Port of KiCad 10.0.8 common/dialogs/dialog_rc_job.cpp, pcbnew/dialogs/dialog_drc_job_config.cpp, eeschema/dialogs/dialog_erc_job_config.cpp and pcbnew/dialogs/dialog_board_stats_job.cpp (TransferDataToWindow, TransferDataFromWindow, OnFormatChoice) over the job of a jobset.

mod view;

pub mod scenes;
#[cfg(test)]
mod tests;

use kelvin_engine::jobs::Job;
use kelvin_engine::jobs::other::{RPT_SEVERITY_ERROR, RPT_SEVERITY_WARNING, RcFormat};
use kelvin_engine::jobs::pcb::{StatsFormat, StatsUnits};
use rune::TextEdit;
use rune_kit::Kit;

use crate::project_manager::jobset;
use crate::shell::State;
use crate::theme::kit;

pub use view::view;

pub const FORMATS: [&str; 2] = ["Report", "JSON"];
pub const UNITS: [&str; 2] = ["Millimeters", "Inches"];
const REPORT_EXTENSION: &str = "rpt";
const JSON_EXTENSION: &str = "json";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Drc,
    Erc,
    Stats,
}

impl Kind {
    pub fn title(self) -> &'static str {
        match self {
            Kind::Drc => "DRC Job Settings",
            Kind::Erc => "Schematic ERC Job Settings",
            Kind::Stats => "Export Board Statistics Job Settings",
        }
    }
}

pub struct CheckJob {
    pub index: usize,
    pub kind: Kind,
    pub output: TextEdit,
    pub format: usize,
    pub errors: bool,
    pub warnings: bool,
    pub fail_on_violations: bool,
    pub all_track_errors: bool,
    pub parity: bool,
    pub refill_zones: bool,
    pub units: usize,
    pub exclude_without_pads: bool,
    pub subtract_board: bool,
    pub subtract_copper: bool,
    pub kit: Kit,
}

fn panel(s: &mut State) -> &mut CheckJob {
    s.check_job.as_mut().expect("the check job settings are open")
}

fn with_extension(path: &str, extension: &str) -> String {
    std::path::Path::new(path).with_extension(extension).to_string_lossy().into_owned()
}

impl State {
    pub fn check_job_open(&mut self, index: usize) {
        let Some(entry) = self.manager.editor.as_ref().and_then(|editor| editor.jobset.jobs.get(index)) else { return };
        let mut form = CheckJob {
            index,
            kind: Kind::Drc,
            output: TextEdit::new(""),
            format: 0,
            errors: false,
            warnings: false,
            fail_on_violations: false,
            all_track_errors: false,
            parity: false,
            refill_zones: false,
            units: 0,
            exclude_without_pads: false,
            subtract_board: false,
            subtract_copper: false,
            kit: kit(&self.theme.c),
        };
        match &entry.job {
            Job::PcbDrc(job) => {
                form.output = TextEdit::new(&job.base.output_path);
                form.format = usize::from(job.rc.format == RcFormat::Json);
                form.errors = job.rc.severity & RPT_SEVERITY_ERROR != 0;
                form.warnings = job.rc.severity & RPT_SEVERITY_WARNING != 0;
                form.fail_on_violations = job.rc.exit_code_violations;
                form.all_track_errors = job.report_all_track_errors;
                form.parity = job.parity;
                form.refill_zones = job.refill_zones;
            }
            Job::SchErc(job) => {
                form.kind = Kind::Erc;
                form.output = TextEdit::new(&job.base.output_path);
                form.format = usize::from(job.rc.format == RcFormat::Json);
                form.errors = job.rc.severity & RPT_SEVERITY_ERROR != 0;
                form.warnings = job.rc.severity & RPT_SEVERITY_WARNING != 0;
                form.fail_on_violations = job.rc.exit_code_violations;
            }
            Job::ExportPcbStats(job) => {
                form.kind = Kind::Stats;
                form.output = TextEdit::new(&job.base.output_path);
                form.format = usize::from(job.format == StatsFormat::Json);
                form.units = usize::from(job.units == StatsUnits::Inch);
                form.exclude_without_pads = job.exclude_footprints_without_pads;
                form.subtract_board = job.subtract_holes_from_board_area;
                form.subtract_copper = job.subtract_holes_from_copper_areas;
            }
            _ => return,
        }
        self.check_job = Some(Box::new(form));
        self.ui.palette_open = false;
    }

    pub fn check_job_close(&mut self) {
        self.check_job = None;
    }

    pub fn check_job_set(&mut self, change: impl FnOnce(&mut CheckJob)) {
        change(panel(self));
    }

    pub fn check_job_format(&mut self, at: usize) {
        let form = panel(self);
        form.format = at;
        if !form.output.text.is_empty() {
            let named = with_extension(&form.output.text, if at == 0 { REPORT_EXTENSION } else { JSON_EXTENSION });
            form.output.replace_text(&named);
        }
    }

    pub fn check_job_ok(&mut self) {
        let form = self.check_job.take().expect("open");
        let index = form.index;
        let Some(entry) = self.manager.editor.as_mut().and_then(|editor| editor.jobset.jobs.get_mut(index)) else { return };
        let severity = if form.errors { RPT_SEVERITY_ERROR } else { 0 } | if form.warnings { RPT_SEVERITY_WARNING } else { 0 };
        let rc_format = if form.format == 0 { RcFormat::Report } else { RcFormat::Json };
        match &mut entry.job {
            Job::PcbDrc(job) => {
                job.base.set_configured_output_path(&form.output.text);
                job.rc.format = rc_format;
                job.rc.exit_code_violations = form.fail_on_violations;
                job.rc.severity = severity;
                job.report_all_track_errors = form.all_track_errors;
                job.parity = form.parity;
                job.refill_zones = form.refill_zones;
            }
            Job::SchErc(job) => {
                job.base.set_configured_output_path(&form.output.text);
                job.rc.format = rc_format;
                job.rc.exit_code_violations = form.fail_on_violations;
                job.rc.severity = severity;
            }
            Job::ExportPcbStats(job) => {
                job.base.set_configured_output_path(&form.output.text);
                job.format = if form.format == 0 { StatsFormat::Report } else { StatsFormat::Json };
                job.units = if form.units == 0 { StatsUnits::Mm } else { StatsUnits::Inch };
                job.exclude_footprints_without_pads = form.exclude_without_pads;
                job.subtract_holes_from_board_area = form.subtract_board;
                job.subtract_holes_from_copper_areas = form.subtract_copper;
            }
            _ => return,
        }
        jobset::refresh_options(self, index);
    }
}
