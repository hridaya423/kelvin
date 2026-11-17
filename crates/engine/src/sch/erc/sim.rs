// Port of KiCad 10.0.8 eeschema/erc/erc.cpp (TestSimModelIssues) with SIM_LIB_MGR::CreateModel( aSheetPath, aSymbol )
// of eeschema/sim/sim_lib_mgr.cpp.

use crate::sch::common::unescape_string;
use crate::sch::field::FieldId;
use crate::sch::netlist::spice::model_pin_numbers;
use crate::sim::lib_mgr::{SimLibMgr, SymbolModelInput, sim_environment};
use crate::sim::model::SimField;
use crate::sim::{Reporter, Severity};

use super::Erc;
use super::describe::current_sheet;
use super::item::{ErcCode, ErcItem, ItemRef};

impl Erc<'_, '_> {
    /// `ERC_TESTER::TestSimModelIssues`.
    pub(super) fn test_sim_model_issues(&mut self) {
        let design = self.netlist.design;
        let loaded = self.netlist.loaded;
        let project_dir = loaded.project.as_ref().map(|_| loaded.project_dir.clone());
        let text_variables = loaded.project.as_ref().map(|p| p.text_variables()).unwrap_or_default();
        let environment = sim_environment(&text_variables, project_dir.as_deref());
        let mut lib_mgr = SimLibMgr::new(project_dir, environment);
        let current = current_sheet(design);
        for &sheet in &loaded.hierarchy {
            if design.excluded_from_sim(sheet) {
                continue;
            }
            let screen = design.sheets[sheet].screen;
            let mut markers = Vec::new();
            for index in self.screen_symbols(screen) {
                let symbol = design.symbol(screen, index);
                let reference = design.symbol_ref(screen, symbol, sheet, false);
                if reference.starts_with('#') || symbol.excluded_from_sim {
                    continue;
                }
                let fields = symbol
                    .ordered_fields()
                    .into_iter()
                    .filter_map(|field| {
                        let name = field.display_name();
                        if field.id == FieldId::Reference {
                            Some(SimField::new(&name, &reference))
                        } else if field.id == FieldId::Value || name.starts_with("Sim.") {
                            Some(SimField::new(&name, &design.symbol_field_text(screen, symbol, field, sheet)))
                        } else {
                            None
                        }
                    })
                    .collect();
                let (unit_pin_numbers, lib_pin_numbers) =
                    design.lib_symbol(screen, symbol).map_or((Vec::new(), Vec::new()), |lib| model_pin_numbers(design, symbol, lib, current));
                let input = SymbolModelInput { fields, prefix: &symbol.prefix, unit_pin_numbers, lib_pin_numbers };
                let resolve = |text: &str, depth: i32| design.symbol_text(screen, symbol, &unescape_string(text), current, depth);
                let mut reporter = Reporter::default();
                if let Err(error) = lib_mgr.create_symbol_model(input, Some(&resolve), 0, &mut reporter) {
                    reporter.report(&error.0, Severity::Error);
                }
                if reporter.has_message() {
                    let message = reporter.text().trim_end().to_string();
                    let item = ErcItem::new(ErcCode::SimulationModel).message(message).item(ItemRef::whole(screen, index));
                    markers.push((item, symbol.position));
                }
            }
            for (item, position) in markers {
                self.add_marker(item, position, screen);
            }
        }
    }
}
