// Port of KiCad 10.0.8 eeschema/dialogs/dialog_erc.cpp (UpdateData, updateDisplayedCounts, the ignored tests list)
// and ERC_TREE_MODEL::GetValue of eeschema/erc/erc_item.cpp.

use crate::rc_tree::{MarkerNode, Page, TREE_LIMIT, tab_title};
use crate::sch::netlist::Netlist;

use super::describe::{Describer, Units, current_sheet};
use super::item::{ErcCode, Marker, RPT_SEVERITY_IGNORE};
use super::label_text::LabelText;
use super::report::{item_map, mapped, marker_severity, provider, serialize};
use super::settings::ErcSettings;

/// The dialog after a run: the violations page, the badges, and the ignored tests.
#[derive(Debug, Clone, PartialEq)]
pub struct ErcLists {
    pub violations: Page,
    pub errors: usize,
    pub warnings: usize,
    pub exclusions: usize,
    pub ignored_title: String,
    pub ignored: Vec<(ErcCode, String)>,
}

/// The lists of the dialog after a run with the severities of its filter. Item descriptions are those of the
/// item's sheet, in `units`.
pub fn erc_lists(netlist: &Netlist, settings: &ErcSettings, markers: &[Marker], severities: i32, units: Units) -> ErcLists {
    let (filtered, [errors, warnings, exclusions]) = provider(netlist, settings, markers, severities);
    let hierarchy = netlist.loaded.hierarchy.clone();
    let labels = LabelText::new(&netlist.graph, &hierarchy, netlist.loaded.project.as_ref(), current_sheet(netlist.design));
    let mut describer = Describer::new(&netlist.graph, labels, units);
    let map = item_map(netlist);
    let nodes = filtered
        .iter()
        .take(TREE_LIMIT)
        .map(|&index| {
            let marker = &markers[index];
            let item = &marker.item;
            let mut node =
                MarkerNode::new(serialize(netlist, marker), marker_severity(settings, marker), settings.severity(item.code), &item.error_message());
            let parts = item.main.map(|main| (main, item.main_sheet)).into_iter().chain(item.main.and(item.aux).map(|aux| (aux, item.aux_sheet)));
            for (part, sheet) in parts {
                let part = mapped(netlist, &map, part);
                node.add_item(super::report::item_uuid(netlist, part), &describer.describe(part, sheet));
            }
            node.set_comment(marker.excluded, &marker.comment);
            node
        })
        .collect();
    let ignored: Vec<(ErcCode, String)> = ErcCode::WITH_SEVERITIES
        .iter()
        .copied()
        .filter(|&code| settings.severity(code) == RPT_SEVERITY_IGNORE)
        .map(|code| (code, format!(" \u{2022} {}", code.title())))
        .collect();
    ErcLists {
        violations: Page { title: tab_title("Violations (%s)", Some(filtered.len()), false), markers: nodes },
        errors,
        warnings,
        exclusions,
        ignored_title: tab_title("Ignored Tests (%s)", Some(ignored.len()), false),
        ignored,
    }
}
