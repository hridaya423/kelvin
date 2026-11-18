// Port of KiCad 10.0.8 eeschema/netlist_exporters/netlist_generator.cpp and the netlist job of
// eeschema/eeschema_jobs_handler.cpp (JobExportNetlist).

mod allegro;
pub mod base;
mod cadstar;
mod orcadpcb2;
mod pads;
pub mod spice;
pub mod xml;
pub mod xnode;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use crate::jobs::SchNetlistFormat;
use crate::project::library_table::{LibraryTable, LibraryTableType};
use crate::sch::connectivity::design::Design;
use crate::sch::connectivity::graph::ConnectionGraph;
use crate::sch::connectivity::items::build_items;
use crate::sch::connectivity::netclass::{NetClasses, label_assignments};
use crate::sch::connectivity::rule_area::{RuleArea, screen_rule_areas};
use crate::sch::eeschema_helpers::{LoadedSchematic, load_schematic};
use crate::sch::field::FieldParent;
use crate::sch::plot::job::screen_load_trees;
use crate::sch::symbol::Variant;
use crate::geom::rtree::RTree;

use xml::{GNL_ALL, GNL_OPT_BOM, GNL_OPT_KICAD, XmlExporter};

/// `wxT( "Eeschema " ) + GetBuildVersion()`.
pub const EESCHEMA_TOOL: &str = "Eeschema 10.0.8";

pub const DEFAULT_WIRE_WIDTH: i32 = 6 * 254;
pub const DEFAULT_BUS_WIDTH: i32 = 12 * 254;

/// A loaded schematic with its connection graph, as the netlist exporters read it.
pub struct Netlist<'a> {
    pub loaded: &'a LoadedSchematic,
    pub design: &'a Design<'a>,
    pub graph: ConnectionGraph<'a>,
    pub date: String,
    lib_table: Option<LibraryTable>,
    net_classes: NetClasses,
    /// The rule areas of each screen, as `SCH_RULE_AREA::UpdateRuleAreasInScreens` leaves them.
    pub rule_areas: Vec<Vec<RuleArea<'a>>>,
}

/// `kicad-cli sch export netlist`: the netlist text of a schematic file.
pub fn export_file(file: &Path, format: SchNetlistFormat) -> Result<String, String> {
    with_netlist(file, |netlist| netlist.write(format))
}

/// `kicad-cli sch export python-bom` (`JobExportPythonBom`): the XML netlist without the symbols excluded from the BOM.
pub fn export_python_bom(file: &Path) -> Result<String, String> {
    with_netlist(file, |netlist| Ok(XmlExporter::new(netlist).make_root(GNL_ALL | GNL_OPT_BOM).to_xml()))
}

/// The netlist text of a schematic that `LoadSchematic` left in memory.
pub fn export_loaded(loaded: &LoadedSchematic, format: SchNetlistFormat) -> Result<String, String> {
    with_loaded(loaded, |netlist| netlist.write(format))
}

/// Loads a schematic file as `kicad-cli` does and hands its netlist with the connection graph to `use_netlist`.
pub fn with_netlist<T>(file: &Path, use_netlist: impl FnOnce(&mut Netlist) -> Result<T, String>) -> Result<T, String> {
    let loaded = load_schematic(file).map_err(|error| error.to_string())?;
    with_loaded(&loaded, use_netlist)
}

/// Hands the netlist of a loaded schematic, with its connection graph, to `use_netlist`.
pub fn with_loaded<T>(loaded: &LoadedSchematic, use_netlist: impl FnOnce(&mut Netlist) -> Result<T, String>) -> Result<T, String> {
    let design = new_design(loaded);
    use_netlist(&mut Netlist::new(loaded, &design))
}

/// The design of a loaded schematic with the project's text variables and unit reference settings.
pub fn new_design(loaded: &LoadedSchematic) -> Design<'_> {
    let project = loaded.project.as_ref();
    let text_vars = project.map(|p| p.text_variables()).unwrap_or_default();
    let mut design = Design::new(&loaded.schematic, loaded.top_names.clone(), text_vars);
    if let Some(project) = project {
        let setting = |key: &str| project.get(key).and_then(|v| v.as_u64()).and_then(|v| u32::try_from(v).ok());
        if let Some(separator) = setting("schematic.subpart_id_separator") {
            design.subpart_id_separator = separator;
        }
        if let Some(first) = setting("schematic.subpart_first_id") {
            design.subpart_first_id = first;
        }
    }
    design
}

fn load_trees(loaded: &LoadedSchematic) -> Vec<RTree<usize, i32, 3>> {
    let schematic = &loaded.schematic;
    let root_file = &schematic.screens[schematic.top_levels[0].screen].file;
    screen_load_trees(root_file, schematic, loaded.top_names.clone())
}

/// The order in which `SCH_SCREEN::Items()` visits the items of each screen when `LoadSchematic` returns; file order
/// for a screen that no sheet shows.
pub fn load_item_orders(loaded: &LoadedSchematic) -> Vec<Vec<usize>> {
    load_trees(loaded)
        .iter()
        .zip(&loaded.schematic.screens)
        .map(|(tree, screen)| {
            let order = tree.items();
            if order.is_empty() { (0..screen.screen.items.len()).collect() } else { order }
        })
        .collect()
}

impl<'a> Netlist<'a> {
    pub fn new(loaded: &'a LoadedSchematic, design: &'a Design<'a>) -> Netlist<'a> {
        let table = build_items(design, DEFAULT_WIRE_WIDTH, DEFAULT_BUS_WIDTH);
        let graph = ConnectionGraph::recalculate(design, table, bus_aliases(loaded), load_item_orders(loaded));
        let lib_table = LibraryTable::read(&loaded.project_dir.join("sym-lib-table"), LibraryTableType::Symbol).ok();
        let net_settings = loaded.project.as_ref().map(|p| p.net_settings()).unwrap_or_default();
        let rule_areas: Vec<Vec<RuleArea<'a>>> = loaded.schematic.screens.iter().map(|s| screen_rule_areas(&s.screen.items)).collect();
        let net_classes = NetClasses::new(&net_settings, label_assignments(&graph, &rule_areas));
        Netlist { loaded, design, graph, date: iso8601_now(), lib_table, net_classes, rule_areas }
    }

    /// The R-tree of each screen as `LoadSchematic` leaves it; `SCH_SCREEN::Items()` iterates it.
    pub fn load_trees(&self) -> Vec<RTree<usize, i32, 3>> {
        load_trees(self.loaded)
    }

    pub fn write(&self, format: SchNetlistFormat) -> Result<String, String> {
        match format {
            SchNetlistFormat::KicadSexpr => Ok(XmlExporter::new(self).make_root(GNL_ALL | GNL_OPT_KICAD).to_sexpr()),
            SchNetlistFormat::KicadXml => Ok(XmlExporter::new(self).make_root(GNL_ALL).to_xml()),
            SchNetlistFormat::OrcadPcb2 => Ok(self.write_orcadpcb2()),
            SchNetlistFormat::Cadstar => Ok(self.write_cadstar()),
            SchNetlistFormat::Pads => Ok(self.write_pads()),
            SchNetlistFormat::Allegro => Ok(self.write_allegro()),
            SchNetlistFormat::Spice | SchNetlistFormat::SpiceModel => {
                let mut exporter = spice::SpiceExporter::new(self, format == SchNetlistFormat::SpiceModel);
                let options = if format == SchNetlistFormat::Spice { spice::OPTION_SIM_COMMAND } else { 0 };
                let text = exporter.write_netlist(options);
                if exporter.reporter.has_error() { Err(exporter.reporter.text()) } else { Ok(text) }
            }
        }
    }

    /// `SCHEMATIC::Hierarchy()`: the sheet indices in the order the exporters visit them.
    pub fn hierarchy(&self) -> impl Iterator<Item = usize> + '_ {
        self.loaded.hierarchy.iter().copied()
    }

    /// `SCHEMATIC::GetFileName`: the file of the first top-level sheet.
    pub fn source_file(&self) -> String {
        let top = self.loaded.schematic.top_levels[0].screen;
        self.loaded.schematic.screens[top].file.to_string_lossy().into_owned()
    }

    pub fn screen_file_name(&self, screen: usize) -> String {
        self.loaded.schematic.screens[screen].file.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned())
    }

    /// The canonical name and text of each field of the last sheet of a path. A top-level sheet has its name and its
    /// file name relative to the project, which stays absolute without a project because `kicad-cli` then relates it
    /// to a working directory on another drive. `SCH_SHEET::SetFileName` writes it with forward slashes.
    pub fn sheet_fields(&self, sheet: usize) -> Vec<(String, String)> {
        let d = self.design;
        match d.last_sheet(sheet) {
            Some(item) => item.fields.iter().map(|f| (f.canonical_name(FieldParent::Sheet), f.text.text.clone())).collect(),
            None => {
                let info = &d.sheets[sheet];
                let name = d.top_names.get(info.top).cloned().unwrap_or_default();
                let file = &self.loaded.schematic.screens[info.screen].file;
                let file = match self.loaded.project {
                    Some(_) => file.strip_prefix(&self.loaded.project_dir).unwrap_or(file),
                    None => file,
                };
                vec![("Sheetname".to_string(), name), ("Sheetfile".to_string(), file.to_string_lossy().replace('\\', "/"))]
            }
        }
    }

    /// `SCH_SHEET_PATH::GetDNP( aVariantName )` and its siblings: a sheet of the path sets the flag for the variant.
    pub fn sheet_flag(&self, sheet: usize, variant: &str, of_variant: impl Fn(&Variant) -> bool, of_sheet: impl Fn(&crate::sch::sheet::Sheet) -> bool) -> bool {
        let d = self.design;
        let path = &d.sheets[sheet].path.0;
        d.sheets[sheet].chain.iter().enumerate().any(|(level, &(screen, index))| {
            let item = d.sheet_item(screen, index);
            let parent = crate::sch::common::KiidPath(path[..level + 1].to_vec());
            match item.instances.iter().find(|i| i.path == parent).and_then(|i| i.variants.get(variant)) {
                Some(v) => of_variant(v),
                None => of_sheet(item),
            }
        })
    }

    /// `SCHEMATIC::GetVariantNames` after `LoadVariants`.
    pub fn variant_names(&self) -> BTreeSet<String> {
        let mut names: BTreeSet<String> = self.variant_descriptions().into_keys().collect();
        for loaded in &self.loaded.schematic.screens {
            for item in &loaded.screen.items {
                match item {
                    crate::sch::screen::SchItem::Symbol(symbol) => {
                        names.extend(symbol.instances.iter().flat_map(|i| i.variants.keys().cloned()));
                    }
                    crate::sch::screen::SchItem::Sheet(sheet) => {
                        names.extend(sheet.instances.iter().flat_map(|i| i.variants.keys().cloned()));
                    }
                    _ => {}
                }
            }
        }
        names
    }

    /// The `schematic.variants` descriptions of the project file.
    pub fn variant_descriptions(&self) -> BTreeMap<String, String> {
        let Some(serde_json::Value::Array(entries)) = self.loaded.project.as_ref().and_then(|p| p.get("schematic.variants")) else {
            return BTreeMap::new();
        };
        entries
            .iter()
            .filter_map(|entry| {
                let name = entry.get("name")?.as_str()?.to_string();
                Some((name, entry.get("description").and_then(|d| d.as_str()).unwrap_or_default().to_string()))
            })
            .collect()
    }

    /// `LIBRARY_MANAGER::GetFullURI` without substitution, from the project's symbol library table.
    pub fn library_uri(&self, nickname: &str) -> Option<String> {
        self.lib_table.as_ref()?.row(nickname).map(|row| row.uri.clone())
    }

    /// `NET_SETTINGS::GetEffectiveNetClass( aNetName )->GetName()`.
    pub fn net_class(&self, net_name: &str) -> String {
        self.net_classes.effective_name(net_name)
    }
}

/// `SCHEMATIC::GetAllBusAliases` by name: the project's aliases, then each screen's, a later one replacing an earlier.
pub fn bus_aliases(loaded: &LoadedSchematic) -> HashMap<String, Vec<String>> {
    let mut aliases: HashMap<String, Vec<String>> = loaded.project.as_ref().map(|p| p.bus_aliases().into_iter().collect()).unwrap_or_default();
    for screen in &loaded.schematic.screens {
        for alias in &screen.screen.bus_aliases {
            aliases.insert(alias.name.clone(), alias.members.clone());
        }
    }
    aliases
}

/// `GetISO8601CurrentDateTime`, in UTC.
fn iso8601_now() -> String {
    let seconds = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let (days, rest) = (seconds.div_euclid(86_400), seconds.rem_euclid(86_400));
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}", rest / 3600, rest / 60 % 60, rest % 60)
}
