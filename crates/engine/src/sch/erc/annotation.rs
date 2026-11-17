// Port of KiCad 10.0.8 eeschema/annotate.cpp (SCH_EDIT_FRAME::CheckAnnotate with ANNOTATE_ALL), the annotation
// error handler of DIALOG_ERC::OnRunERCClick in eeschema/dialogs/dialog_erc.cpp, and the warnings of JobExportNetlist
// and JobExportPythonBom in eeschema/eeschema_jobs_handler.cpp.

use crate::sch::annotate::{AnnotationErrorKind, AnnotationSettings, Reference, SymbolFilter, check_annotation, sheet_symbols};
use crate::sch::netlist::Netlist;

use super::Erc;
use super::item::{ErcCode, ErcItem, ItemRef, Marker};
use super::settings::ErcSettings;

/// The settings of the project's `schematic.annotation` keys.
pub fn project_annotation_settings(netlist: &Netlist) -> AnnotationSettings {
    AnnotationSettings::from_project(|key| netlist.loaded.project.as_ref().and_then(|project| project.get(key)).and_then(|value| value.as_i64()))
}

/// `SCH_EDIT_FRAME::CheckAnnotate( handler, ANNOTATE_ALL, true, SYMBOL_FILTER_NON_POWER )` with the handler of the ERC
/// dialog: a marker on the screen of the first symbol, at its position. `ANNOTATE_ALL` collects every symbol, power
/// symbols too.
pub fn annotation_markers(netlist: &Netlist, settings: &AnnotationSettings) -> Vec<Marker> {
    let mut references = hierarchy_symbols(netlist);
    if references.is_empty() {
        return Vec::new();
    }
    let symbol_ref = |reference: &Reference| {
        let items = &netlist.design.screen(reference.screen).items;
        let index = items.iter().position(|item| item.uuid() == reference.symbol).expect("a reference names a symbol of its screen");
        ItemRef::whole(reference.screen, index)
    };
    check_annotation(&mut references, settings)
        .into_iter()
        .map(|error| {
            let code = match error.kind {
                AnnotationErrorKind::Unannotated => ErcCode::Unannotated,
                AnnotationErrorKind::ExtraUnits => ErcCode::ExtraUnits,
                AnnotationErrorKind::DuplicateReference => ErcCode::DuplicateReference,
                AnnotationErrorKind::DifferentUnitValue => ErcCode::DifferentUnitValue,
            };
            let item = ErcItem::new(code).message(error.message).items(Some(symbol_ref(&error.first)), error.second.as_ref().map(symbol_ref));
            Marker { item, position: error.first.position, screen: error.first.screen, excluded: false, comment: String::new() }
        })
        .collect()
}

/// `Hierarchy().GetSymbols( list, SYMBOL_FILTER_ALL )`.
fn hierarchy_symbols(netlist: &Netlist) -> Vec<Reference> {
    let schematic = &netlist.loaded.schematic;
    let mut references = Vec::new();
    for &sheet in &netlist.loaded.hierarchy {
        sheet_symbols(&mut references, schematic, &schematic.hierarchy[sheet], SymbolFilter::All, false);
    }
    references
}

/// The warnings that `JobExportNetlist` and `JobExportPythonBom` report before they write: annotation errors of
/// `CheckAnnotation`, and `TestDuplicateSheetNames( false )`.
pub fn export_job_warnings(netlist: &mut Netlist) -> Vec<&'static str> {
    let mut warnings = Vec::new();
    let mut references = hierarchy_symbols(netlist);
    if !references.is_empty() && !check_annotation(&mut references, &project_annotation_settings(netlist)).is_empty() {
        warnings.push("Warning: schematic has annotation errors, please use the schematic editor to fix them");
    }
    let settings = ErcSettings::from_project(netlist.loaded.project.as_ref());
    let mut erc = Erc::new(netlist, &settings);
    erc.test_duplicate_sheet_names();
    if !erc.screens.markers.is_empty() {
        warnings.push("Warning: duplicate sheet names.");
    }
    warnings
}
