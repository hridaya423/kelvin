use kelvin_engine::geom::V2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LayerId(pub u8);

impl LayerId {
    pub const F_CU: LayerId = LayerId(0);
    pub const F_MASK: LayerId = LayerId(1);
    pub const B_CU: LayerId = LayerId(2);
    pub const B_MASK: LayerId = LayerId(3);
    pub const F_SILKS: LayerId = LayerId(5);
    pub const B_SILKS: LayerId = LayerId(7);
    pub const F_ADHES: LayerId = LayerId(9);
    pub const B_ADHES: LayerId = LayerId(11);
    pub const F_PASTE: LayerId = LayerId(13);
    pub const B_PASTE: LayerId = LayerId(15);
    pub const DWGS_USER: LayerId = LayerId(17);
    pub const CMTS_USER: LayerId = LayerId(19);
    pub const ECO1_USER: LayerId = LayerId(21);
    pub const ECO2_USER: LayerId = LayerId(23);
    pub const EDGE_CUTS: LayerId = LayerId(25);
    pub const MARGIN: LayerId = LayerId(27);
    pub const B_CRTYD: LayerId = LayerId(29);
    pub const F_CRTYD: LayerId = LayerId(31);
    pub const B_FAB: LayerId = LayerId(33);
    pub const F_FAB: LayerId = LayerId(35);

    pub fn inner(n: u8) -> LayerId {
        LayerId(2 + 2 * n)
    }

    pub fn is_copper(self) -> bool {
        self.0 % 2 == 0
    }

    pub fn inner_index(self) -> u8 {
        if self.is_copper() && self.0 >= 4 { self.0 / 2 - 1 } else { 0 }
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
    Length(i32),
    Angle(i32),
    Layer(LayerId),
    Net(String),
    Flag(bool),
    Count(u32),
}

#[derive(Clone, Debug, PartialEq, Hash)]
pub struct Property {
    pub name: String,
    pub value: PropValue,
    pub editable: bool,
}

#[derive(Clone, Debug, PartialEq, Hash)]
pub struct PropertyGroup {
    pub title: String,
    pub props: Vec<Property>,
}

#[derive(Clone, Debug, PartialEq, Hash)]
pub struct Selection {
    pub kind: String,
    pub reference: String,
    pub value: String,
    pub groups: Vec<PropertyGroup>,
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
    pub rule: String,
    pub message: String,
    pub items: Vec<String>,
    pub measured: Option<i32>,
    pub required: Option<i32>,
    pub at: V2,
    pub layer: LayerId,
}

#[derive(Clone, Debug, PartialEq, Hash)]
pub struct NetEntry {
    pub name: String,
    pub pads: u32,
    pub class: String,
}

#[derive(Clone, Debug, PartialEq, Hash)]
pub struct ComponentEntry {
    pub reference: String,
    pub value: String,
    pub footprint: String,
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
    pub errors_before: u32,
    pub errors_after: u32,
    pub commands: Vec<String>,
    pub nets: Vec<String>,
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
    pub pos: V2,
    pub grid: i32,
    pub units: Units,
}

#[derive(Clone, Debug, PartialEq, Hash)]
pub struct SheetEntry {
    pub name: String,
    pub file: String,
}

#[derive(Clone, Debug, PartialEq, Hash)]
pub struct Document {
    pub project: String,
    pub layers: Vec<LayerRow>,
    pub active_layer: LayerId,
    pub selection: Option<Selection>,
    pub violations: Vec<Violation>,
    pub nets: Vec<NetEntry>,
    pub components: Vec<ComponentEntry>,
    pub sheets: Vec<SheetEntry>,
    pub agent: AgentStatus,
    pub cursor: CursorStatus,
    pub dirty: bool,
}

impl Document {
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

pub fn format_mm(nm: i32) -> String {
    format!("{:.3}", nm as f64 / 1e6)
}
