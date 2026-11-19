use kelvin_engine::core::Engine;
use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LayerId(pub u8);

impl LayerId {
    pub const F_CU: LayerId = LayerId(0);
    pub const F_MASK: LayerId = LayerId(1);
    pub const B_CU: LayerId = LayerId(2);
    pub const B_MASK: LayerId = LayerId(3);
    pub const F_SILKS: LayerId = LayerId(5);
    pub const B_SILKS: LayerId = LayerId(7);
    pub const EDGE_CUTS: LayerId = LayerId(25);

    pub fn is_copper(self) -> bool {
        self.0 % 2 == 0
    }
}

#[derive(Clone, Debug, PartialEq, Hash)]
pub struct LayerRow {
    pub id: LayerId,
    pub name: String,
    pub visible: bool,
    pub opacity: u8,
}

#[derive(Clone, Debug, PartialEq, Hash)]
pub enum PropValue {
    Text(String),
    /// Internal units of the document; the inspector formats them in the user's units.
    Distance { iu: i64, schematic: bool, area: bool },
    Time { iu: i64 },
    Flag(bool),
    Color { css: String, hex: String },
    Mixed,
    /// The engine has no getter for the property yet.
    Unavailable,
    /// A board layer under the board's name for it, with the layer's colour beside it.
    Layer { id: i32, name: String },
}

#[derive(Clone, Debug, PartialEq, Hash)]
pub struct Property {
    pub name: String,
    pub value: PropValue,
    pub edit: super::props::Edit,
}

#[derive(Clone, Debug, PartialEq, Hash)]
pub struct PropertyGroup {
    pub title: String,
    pub props: Vec<Property>,
}

/// A button below the property list: the buttons of `DIALOG_SYMBOL_PROPERTIES` that run a command on the symbol.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SymbolAction {
    UpdateFromLibrary,
    Change,
}

impl SymbolAction {
    pub fn label(self) -> &'static str {
        match self {
            SymbolAction::UpdateFromLibrary => "Update from library",
            SymbolAction::Change => "Change symbol\u{2026}",
        }
    }

    pub fn help(self, reference: &str) -> String {
        match self {
            SymbolAction::UpdateFromLibrary => format!("Update {reference} from its library symbol, as Update Symbol from Library does."),
            SymbolAction::Change => format!("Change {reference} to another library symbol, as Change Symbol does."),
        }
    }
}

/// What the inspector shows for the selection.
#[derive(Clone, Debug, PartialEq, Hash)]
pub struct Selection {
    pub kind: String,
    pub reference: String,
    pub value: String,
    pub groups: Vec<PropertyGroup>,
    pub actions: Vec<SymbolAction>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Clone, Debug, PartialEq, Hash)]
pub struct Violation {
    pub id: u32,
    pub severity: Severity,
    /// The title of the rule, as the ERC or DRC settings list it.
    pub rule: String,
    pub message: String,
    pub items: Vec<String>,
    pub ids: Vec<Kiid>,
    pub place: Place,
    /// The marker's position, or the first item's when the violation has no marker.
    pub at: V2,
    /// The hierarchy paths of the sheets that draw the ERC marker: every sheet of the marker's screen, or only its own
    /// sheet when the marker is sheet-specific. Empty on the board.
    pub sheets: Vec<String>,
}

/// The document that shows a violation.
#[derive(Clone, Debug, PartialEq, Hash)]
pub enum Place {
    /// The hierarchy path of the sheet that a travel to the violation shows.
    Sheet(String),
    /// The board; `marker` when a marker shows it there, as for every DRC violation except an unconnected item.
    Board { marker: bool },
}

#[derive(Clone, Debug, PartialEq, Hash)]
pub struct NetEntry {
    pub code: i32,
    pub name: String,
    pub pads: u32,
    pub class: String,
}

/// A symbol instance on one sheet of the hierarchy.
#[derive(Clone, Debug, PartialEq, Hash)]
pub struct SymbolRef {
    pub id: Kiid,
    pub sheet: usize,
}

/// A footprint and the symbols with its path: one component in both views.
#[derive(Clone, Debug, PartialEq, Hash)]
pub struct ComponentEntry {
    pub reference: String,
    pub value: String,
    pub footprint: String,
    pub footprint_id: Option<Kiid>,
    pub symbols: Vec<SymbolRef>,
}

#[derive(Clone, Debug, PartialEq, Hash)]
pub struct AgentSession {
    pub name: String,
    pub activity: String,
    pub elapsed_s: u32,
}

#[derive(Clone, Debug, PartialEq, Hash)]
pub struct Proposal {
    pub title: String,
    pub author: String,
    pub summary: String,
    pub commands: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Hash, Default)]
pub struct AgentStatus {
    pub session: Option<AgentSession>,
    pub proposal: Option<Proposal>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Units {
    Mm,
    Mil,
}

#[derive(Clone, Copy, Debug, PartialEq, Hash)]
pub struct CursorStatus {
    pub grid: i64,
    pub units: Units,
}

#[derive(Clone, Debug, PartialEq, Hash)]
pub struct Document {
    pub project: String,
    /// The stackup rows, then the technical ones.
    pub layers: Vec<LayerRow>,
    pub stackup: usize,
    pub active_layer: LayerId,
    pub selection: Option<Selection>,
    pub violations: Vec<Violation>,
    pub nets: Vec<NetEntry>,
    pub components: Vec<ComponentEntry>,
    pub agent: AgentStatus,
    pub cursor: CursorStatus,
    pub dirty: bool,
}

impl Default for Document {
    fn default() -> Document {
        Document {
            project: String::new(),
            layers: Vec::new(),
            stackup: 0,
            active_layer: LayerId::F_CU,
            selection: None,
            violations: Vec::new(),
            nets: Vec::new(),
            components: Vec::new(),
            agent: AgentStatus::default(),
            cursor: CursorStatus { grid: 100_000, units: Units::Mm },
            dirty: false,
        }
    }
}

fn query(engine: &Engine, name: &str) -> Value {
    engine.query(name, &json!({})).expect("a query without arguments answers")
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_owned()
}

impl Document {
    /// The panels' data for an open project, read through the engine's queries as an agent reads it.
    pub fn from_engine(engine: &Engine, hierarchy: &[String]) -> Document {
        let summary = query(engine, "summary");
        let directory = text(&summary["directory"]);
        let project = summary["project"].as_str().map(str::to_owned).unwrap_or_else(|| {
            std::path::Path::new(&directory).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
        });
        let layer_info = query(engine, "layers");
        let mut layers: Vec<LayerRow> = layer_info["layers"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|l| {
                let user_name = text(&l["user_name"]);
                LayerRow {
                    id: LayerId(l["id"].as_u64().unwrap_or(0) as u8),
                    name: if user_name.is_empty() { text(&l["name"]) } else { user_name },
                    visible: l["visible"].as_bool().unwrap_or(true),
                    opacity: 100,
                }
            })
            .collect();
        layers.sort_by_key(|l| stackup_rank(l.id));
        let stackup = layers.iter().filter(|l| stackup_rank(l.id).0 == 0).count();
        let nets = query(engine, "nets")["nets"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|n| NetEntry {
                code: n["code"].as_i64().unwrap_or(0) as i32,
                name: text(&n["name"]),
                pads: n["pads"].as_u64().unwrap_or(0) as u32,
                class: text(&n["class"]),
            })
            .collect();
        let listed = query(engine, "components");
        let mut components: Vec<ComponentEntry> = Vec::new();
        let mut by_path: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
        for f in listed["footprints"].as_array().into_iter().flatten() {
            by_path.insert(text(&f["path"]), components.len());
            components.push(ComponentEntry {
                reference: text(&f["reference"]),
                value: text(&f["value"]),
                footprint: text(&f["footprint"]),
                footprint_id: f["id"].as_str().and_then(Kiid::parse),
                symbols: Vec::new(),
            });
        }
        for s in listed["symbols"].as_array().into_iter().flatten() {
            let Some(id) = s["id"].as_str().and_then(Kiid::parse) else { continue };
            let sheet = hierarchy.iter().position(|path| *path == text(&s["sheet"])).unwrap_or(0);
            let reference = text(&s["reference"]);
            if reference.starts_with('#') {
                continue;
            }
            let symbol = SymbolRef { id, sheet };
            match by_path.get(&text(&s["path"])) {
                Some(&k) => components[k].symbols.push(symbol),
                None => {
                    by_path.insert(text(&s["path"]), components.len());
                    components.push(ComponentEntry { reference, value: text(&s["value"]), footprint: String::new(), footprint_id: None, symbols: vec![symbol] });
                }
            }
        }
        Document {
            project,
            layers,
            stackup,
            active_layer: LayerId(layer_info["active"].as_u64().unwrap_or(0) as u8),
            nets,
            components,
            dirty: summary["documents"].as_array().into_iter().flatten().any(|d| d["modified"].as_bool() == Some(true)) || engine.drc_rules_modified(),
            ..Document::default()
        }
    }

    pub fn layer(&self, id: LayerId) -> Option<&LayerRow> {
        self.layers.iter().find(|l| l.id == id)
    }

    pub fn errors(&self) -> usize {
        self.violations.iter().filter(|v| v.severity == Severity::Error).count()
    }

    pub fn warnings(&self) -> usize {
        self.violations.iter().filter(|v| v.severity == Severity::Warning).count()
    }
}

/// The physical stackup from the top (silkscreen, mask, copper down to the bottom mirror, then the outline) first, the
/// technical layers after it in layer order.
fn stackup_rank(id: LayerId) -> (u8, u8) {
    const TOP: [LayerId; 2] = [LayerId::F_SILKS, LayerId::F_MASK];
    const BOTTOM: [LayerId; 3] = [LayerId::B_MASK, LayerId::B_SILKS, LayerId::EDGE_CUTS];
    match id {
        id if TOP.contains(&id) => (0, TOP.iter().position(|&l| l == id).unwrap_or(0) as u8),
        LayerId::F_CU => (0, 2),
        LayerId::B_CU => (0, 200),
        id if id.is_copper() => (0, 2 + id.0),
        id if BOTTOM.contains(&id) => (0, 201 + BOTTOM.iter().position(|&l| l == id).unwrap_or(0) as u8),
        id => (1, id.0),
    }
}

pub fn length(nm: i64, units: Units) -> (String, &'static str) {
    match units {
        Units::Mm => (format!("{:.3}", nm as f64 / 1e6), "mm"),
        Units::Mil => (format!("{:.1}", nm as f64 / 25_400.0), "mil"),
    }
}
