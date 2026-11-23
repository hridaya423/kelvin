// Port of KiCad 10.0.8 common/tool/common_control.cpp (ShowHelp, GetInvolved, Donate, ReportBug, URL_DOCUMENTATION, URL_GET_INVOLVED, URL_DONATE, m_bugReportUrl, m_bugReportTemplate): the online help, the getting-started guide, the contribution page and the donation page open their page of go.kicad.org in the browser; Report Bug opens the new-issue page of the tracker of Kelvin with the version text of the About dialog in the body.

use super::keymap::Action;
use super::{State, View};

const DOCUMENTATION: &str = "https://go.kicad.org/docs/";
const GET_INVOLVED: &str = "https://go.kicad.org/contribute/";
const DONATE: &str = "https://go.kicad.org/app-donate";
pub const TRACKER: &str = "https://github.com/hridaya423/kelvin";
const BUG_TITLE: &str = "Bug report";
const MAJOR_MINOR: &str = "10.0";
const LANGUAGE: &str = "en";

fn help_name(view: View) -> &'static str {
    match view {
        View::Schematic | View::Symbol => "eeschema",
        View::Gerber => "gerbview",
        View::Board | View::Board3d | View::Footprint => "pcbnew",
    }
}

pub fn address(action: Action, view: View) -> Option<String> {
    let name = match action {
        Action::GetInvolved => return Some(GET_INVOLVED.to_owned()),
        Action::Donate => return Some(DONATE.to_owned()),
        Action::GettingStarted => "getting_started_in_kicad",
        Action::HelpOnline => help_name(view),
        _ => return None,
    };
    Some(format!("{DOCUMENTATION}{MAJOR_MINOR}/{LANGUAGE}/{name}/"))
}

fn escape(text: &str) -> String {
    text.bytes().map(|byte| if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) { char::from(byte).to_string() } else { format!("%{byte:02X}") }).collect()
}

pub fn bug_report_address(tracker: &str, version: &str) -> Option<String> {
    (!tracker.is_empty()).then(|| format!("{tracker}/issues/new?title={}&body={}", escape(BUG_TITLE), escape(&format!("```
{version}
```"))))
}

impl State {
    pub fn report_bug(&mut self) {
        let version = super::palette::about::version_info_data("Kelvin");
        match bug_report_address(TRACKER, &version) {
            Some(url) if !rune::is_headless() && !cfg!(test) => {
                crate::project_manager::files::open_in_system(url.as_ref());
            }
            Some(_) => {}
            None => self.toast("Report Bug", "No tracker address.", false),
        }
    }

    pub fn open_help(&self, action: Action) {
        if let Some(url) = address(action, self.ui.view)
            && !rune::is_headless()
            && !cfg!(test)
        {
            crate::project_manager::files::open_in_system(url.as_ref());
        }
    }
}
