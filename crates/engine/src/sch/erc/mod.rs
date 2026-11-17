// Port of KiCad 10.0.8 eeschema/erc/erc.cpp (ERC_TESTER::RunTests).

pub mod describe;
pub mod item;
mod library;
mod pins;
pub mod report;
pub mod settings;

use std::path::Path;

use crate::geom::V2;
use crate::sch::connectivity::dangling::Dangling;
use crate::sch::netlist::{Netlist, with_netlist};

use describe::Units;
use item::{ErcCode, ErcItem, Marker};
use library::Libraries;
use settings::ErcSettings;

/// The state of one ERC run: the schematic with its connection graph, the settings, and the markers placed so far.
pub struct Erc<'n, 'a> {
    pub netlist: &'n mut Netlist<'a>,
    pub settings: &'n ErcSettings,
    pub dangling: Dangling,
    pub markers: Vec<Marker>,
}

/// `kicad-cli sch erc --format json` without the output file: the report of a schematic file as `JobSchErc` writes it.
pub fn json_report_file(file: &Path, severities: i32, units: Units) -> Result<String, String> {
    with_netlist(file, |netlist| {
        let settings = ErcSettings::from_project(netlist.loaded.project.as_ref());
        let markers = run(netlist, &settings);
        Ok(report::json_report(netlist, &settings, &markers, severities, units))
    })
}

/// `ERC_TESTER::RunTests` followed by `SCHEMATIC::ResolveERCExclusionsPostUpdate`: every marker that the run leaves
/// on the screens of the schematic.
pub fn run(netlist: &mut Netlist, settings: &ErcSettings) -> Vec<Marker> {
    let dangling = netlist.graph.dangling();
    let mut erc = Erc { netlist, settings, dangling, markers: Vec::new() };
    erc.run_tests();
    let mut markers = erc.markers;
    report::resolve_exclusions(netlist, &mut markers, settings);
    markers
}

impl Erc<'_, '_> {
    fn enabled(&self, code: ErcCode) -> bool {
        self.settings.is_test_enabled(code)
    }

    /// `SCH_SCREEN::Append( new SCH_MARKER( aItem, aPosition ) )` on a screen.
    pub fn add_marker(&mut self, item: ErcItem, position: V2, screen: usize) {
        self.markers.push(Marker { item, position, screen, excluded: false, comment: String::new() });
    }

    /// The screen of a sheet path.
    pub fn sheet_screen(&self, sheet: usize) -> usize {
        self.netlist.design.sheets[sheet].screen
    }

    fn run_tests(&mut self) {
        let graph_markers = self.netlist.graph.run_erc(self.settings, &self.dangling);
        self.markers.extend(graph_markers);
        if self.enabled(ErcCode::PinToPinError) || self.enabled(ErcCode::PowerpinNotDriven) || self.enabled(ErcCode::PinNotDriven) {
            self.test_pin_to_pin();
        }
        let loaded = self.netlist.loaded;
        let mut libraries = Libraries::new(&loaded.project_dir, loaded.project.is_some());
        if self.enabled(ErcCode::LibSymbolIssues) || self.enabled(ErcCode::LibSymbolMismatch) {
            self.test_lib_symbol_issues(&mut libraries);
        }
        if self.enabled(ErcCode::FootprintLinkIssues) {
            self.test_footprint_link_issues(&mut libraries);
        }
    }
}
