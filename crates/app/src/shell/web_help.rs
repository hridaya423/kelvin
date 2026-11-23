// Port of KiCad 10.0.8 common/tool/common_control.cpp (ShowHelp, GetInvolved, Donate, URL_DOCUMENTATION, URL_GET_INVOLVED, URL_DONATE): the online help, the getting-started guide, the contribution page and the donation page open their page of go.kicad.org in the browser.

use super::keymap::Action;
use super::{State, View};

const DOCUMENTATION: &str = "https://go.kicad.org/docs/";
const GET_INVOLVED: &str = "https://go.kicad.org/contribute/";
const DONATE: &str = "https://go.kicad.org/app-donate";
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

impl State {
    pub fn open_help(&self, action: Action) {
        if let Some(url) = address(action, self.ui.view)
            && !rune::is_headless()
            && !cfg!(test)
        {
            crate::project_manager::files::open_in_system(url.as_ref());
        }
    }
}
