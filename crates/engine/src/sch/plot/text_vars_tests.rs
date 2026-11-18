// Port of KiCad 10.0.8 qa/tests/eeschema/test_issue24044_expression_net_names.cpp (Issue24044ExpressionNetNames),
// test_issue25508_intersheet_refs_recursion.cpp and test_issue24360_root_sheetname.cpp.

use std::collections::BTreeSet;
use std::path::PathBuf;

use crate::jobs::other::{ExportSchPlot, SchPlotFormat};
use crate::sch::label::LabelKind;
use crate::sch::screen::SchItem;

use super::job::{open_session, SchPlotSession};
use super::label::{label_shown_text, sheet_pin_shown_text};

fn session(file: &str) -> SchPlotSession {
    let reference = std::env::var("KELVIN_REF").expect("KELVIN_REF names the reference directory");
    let mut job = ExportSchPlot::new(SchPlotFormat::Svg);
    job.plot.filename = PathBuf::from(reference).join("kicad/qa/data/eeschema").join(file).to_string_lossy().into_owned();
    open_session(&job).unwrap_or_else(|error| panic!("{file}: {error:?}"))
}

#[test]
fn issue24044_expression_net_names() {
    let session = session("issue24044/issue24044.kicad_sch");
    let hierarchy = &session.schematic.hierarchy;
    let children: Vec<usize> = (0..hierarchy.len()).filter(|&index| hierarchy[index].path.0.len() == 2).collect();
    assert_eq!(children.len(), 2);
    let mut all_pins = BTreeSet::new();
    for &child in &children {
        let child_ctx = session.context(child);
        let labels: BTreeSet<String> = child_ctx
            .screen()
            .items
            .iter()
            .filter_map(|item| match item {
                SchItem::Label(label) if label.kind == LabelKind::Hierarchical => Some(label_shown_text(label, &child_ctx)),
                _ => None,
            })
            .collect();
        let path = &hierarchy[child].path.0;
        let parent = hierarchy.iter().position(|entry| entry.path.0 == path[..1]).expect("the child has a parent path");
        let parent_ctx = session.context(parent);
        let sheet = parent_ctx
            .screen()
            .sheets()
            .find(|sheet| sheet.uuid == path[1])
            .expect("the parent screen holds the child sheet");
        let page: i64 = hierarchy[child].page_number.parse().expect("a numeric page number");
        let expected: BTreeSet<String> = [0, 1].iter().map(|n| format!("Ch{}", (page - 2) * 2 + n)).collect();
        let pins: BTreeSet<String> = sheet.pins.iter().map(|pin| sheet_pin_shown_text(pin, sheet.uuid, &parent_ctx)).collect();
        for pin in &pins {
            assert!(!pin.contains("@{") && !pin.contains("${"), "sheet pin '{pin}' did not resolve");
            assert!(labels.contains(pin), "sheet pin '{pin}' has no hierarchical label in {labels:?}");
        }
        assert_eq!(pins, expected);
        all_pins.extend(pins);
    }
    assert_eq!(all_pins.len(), 4);
}

#[test]
fn issue25508_intersheet_refs_recursion() {
    let mut session = session("issue25508/issue25508.kicad_sch");
    session.page_refs.clear();
    let first = (0..session.schematic.hierarchy.len())
        .min_by_key(|&index| session.schematic.hierarchy[index].virtual_page_number)
        .expect("the schematic has a sheet");
    let ctx = session.context(first);
    let label = ctx
        .screen()
        .items
        .iter()
        .filter_map(|item| match item {
            SchItem::Label(label) if label.kind == LabelKind::Global => Some(label),
            _ => None,
        })
        .last()
        .expect("the sheet has a global label");
    let expected = format!("foo ({}?{})", ctx.settings.intersheet_refs_prefix, ctx.settings.intersheet_refs_suffix);
    assert_eq!(label_shown_text(label, &ctx), expected);
}

fn root_sheet_name(file: &str) -> Option<String> {
    let session = session(file);
    assert_eq!(session.schematic.hierarchy.len(), 1);
    session.context(0).schematic_text_var("SHEETNAME")
}

#[test]
fn issue24360_root_sheet_name_fallback() {
    assert_eq!(root_sheet_name("issue24360/issue24360.kicad_sch").as_deref(), Some("Root"));
}

#[test]
fn issue24360_root_sheet_name_from_project() {
    assert_eq!(root_sheet_name("issue24360_project/issue24360_project.kicad_sch").as_deref(), Some("Custom Display Name"));
}
