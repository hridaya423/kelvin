use super::axial::{self, Axial};
use super::batteries;
use super::chips::{self, Chip};
use super::edge;
use super::hardware;
use super::headers;
use super::leaded;
use super::leadless;
use super::local::Local;
use super::mesh::Builder;
use super::names::Name;
use super::radial;
use super::sockets;
use super::transistors;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Package {
    Chip(Chip),
    Tantalum,
    Diode,
    SmallOutline,
    Dpak,
    LeadlessPackage,
    BallGrid,
    DualInline,
    DipSocket,
    ZifSocket,
    PinHeader,
    PinSocket,
    Axial(Axial),
    Electrolytic,
    SurfaceElectrolytic,
    DiscCapacitor,
    BoxCapacitor,
    ThroughLed,
    RectangularLed,
    SurfaceLed,
    To92,
    To220 { horizontal: bool },
    SurfaceCrystal,
    CanCrystal,
    PowerInductor,
    DrumInductor,
    Switch,
    Usb,
    Connector,
    Spacer,
    TerminalBlock,
    Module,
    Trimmer,
    DSub,
    Coax,
    ResistorNetwork,
    Cage,
    BatteryHolder,
    Block,
}

impl Package {
    pub fn label(self) -> &'static str {
        match self {
            Package::Chip(Chip::Resistor) => "chip resistor",
            Package::Chip(Chip::Capacitor) => "chip capacitor",
            Package::Chip(Chip::Inductor) => "chip inductor",
            Package::Chip(Chip::Bead) => "ferrite bead",
            Package::Chip(Chip::Led) => "chip LED",
            Package::Tantalum => "tantalum capacitor",
            Package::Diode => "SMD diode",
            Package::SmallOutline => "gull-wing package",
            Package::Dpak => "DPAK",
            Package::LeadlessPackage => "leadless package",
            Package::BallGrid => "ball grid array",
            Package::DualInline => "DIP",
            Package::DipSocket => "DIP socket",
            Package::ZifSocket => "ZIF socket",
            Package::PinHeader => "pin header",
            Package::PinSocket => "pin socket",
            Package::Axial(Axial::Resistor) => "axial resistor",
            Package::Axial(Axial::Capacitor) => "axial capacitor",
            Package::Axial(Axial::Electrolytic) => "axial electrolytic",
            Package::Axial(Axial::GlassDiode) => "glass diode",
            Package::Axial(Axial::PlasticDiode) => "axial diode",
            Package::Axial(Axial::Inductor) => "axial inductor",
            Package::Electrolytic => "radial electrolytic",
            Package::SurfaceElectrolytic => "SMD electrolytic",
            Package::DiscCapacitor => "disc capacitor",
            Package::BoxCapacitor => "box capacitor",
            Package::ThroughLed => "through-hole LED",
            Package::RectangularLed => "rectangular LED",
            Package::SurfaceLed => "SMD LED",
            Package::To92 => "TO-92",
            Package::To220 { .. } => "TO-220",
            Package::SurfaceCrystal => "SMD crystal",
            Package::CanCrystal => "crystal can",
            Package::PowerInductor => "power inductor",
            Package::DrumInductor => "radial inductor",
            Package::Switch => "switch",
            Package::Usb => "USB receptacle",
            Package::Connector => "connector",
            Package::Spacer => "spacer",
            Package::TerminalBlock => "terminal block",
            Package::Module => "module",
            Package::Trimmer => "trimmer potentiometer",
            Package::DSub => "D-sub connector",
            Package::Coax => "coaxial connector",
            Package::ResistorNetwork => "resistor network",
            Package::Cage => "module cage",
            Package::BatteryHolder => "battery holder",
            Package::Block => "generic body",
        }
    }
}

const NOT_PARTS: [&str; 22] = [
    "fiducial", "_logo", "nettie", "net_tie", "net-tie", "solderjumper", "solder_jumper", "solderwire", "solder_wire", "tag-connect", "tag_connect", "tc2050", "tc2030", "stencil", "card_edge",
    "cardedge", "edge_conn", "mousebite", "mouse-bite", "buspci", "bus_pci", "pcie_x",
];
const NOT_PART_STARTS: [&str; 16] = ["mountinghole", "mounting_hole", "mounting-hole", "testpoint", "test_point", "logo", "tooling", "qr_code", "barcode", "tp_", "tp-", "jp_", "pad_", "pad-", "hole_", "symbol"];

pub fn is_not_a_part(local: &Local) -> bool {
    let name = local.item.to_ascii_lowercase();
    let value = local.value.to_ascii_lowercase();
    let reference = local.reference.to_ascii_uppercase();
    let prefix: String = reference.chars().take_while(char::is_ascii_alphabetic).collect();
    NOT_PARTS.iter().any(|word| name.contains(word))
        || name.ends_with("mounting_holes")
        || name.ends_with("mountingholes")
        || NOT_PART_STARTS.iter().any(|start| name.starts_with(start) || value.starts_with(start))
        || name.starts_with("jumper") && local.electrical().all(|pad| !pad.through_hole)
        || matches!(prefix.as_str(), "TP" | "FID" | "MH" | "LOGO" | "REF" | "G" | "NT")
        || prefix == "H" && (name.contains("hole") || name.contains("mount"))
        || local.pads.iter().all(|pad| !pad.plated) && !name.starts_with("spacer")
}

fn by_name(local: &Local, name: &Name<'_>) -> Option<Package> {
    let has = |words: &[&str]| words.iter().any(|word| name.has(word));
    let starts = |words: &[&str]| words.iter().any(|word| name.starts(word));
    let chip_sized = name.metric_chip().or_else(|| name.imperial_chip()).is_some();
    let through = local.pads.iter().any(|pad| pad.plated && pad.through_hole);
    let surface = local.pads.iter().any(|pad| pad.plated && !pad.through_hole);
    let package = if starts(&["spacer", "standoff", "mech_"]) && name.labelled("H").is_some() {
        Package::Spacer
    } else if starts(&["hdr-", "hdr_"]) && (name.lower.ends_with("-f") || name.has("-f-") || name.has("-f_")) {
        Package::PinSocket
    } else if has(&["pinheader", "pin_header", "pinhdr"]) || starts(&["hdr-", "hdr_"]) {
        Package::PinHeader
    } else if has(&["pinsocket", "pin_socket"]) {
        Package::PinSocket
    } else if starts(&["r_array_sip", "r_network_sip", "rn_sip"]) && through {
        Package::ResistorNetwork
    } else if has(&["dsub", "d-sub"]) && has(&["horizontal"]) && through {
        Package::DSub
    } else if has(&["batteryholder", "battery_holder", "batteryclip", "bat-hld"]) || starts(&["bat-", "bat_"]) && has(&["18650", "2032", "1220"]) {
        Package::BatteryHolder
    } else if has(&["sfp", "qsfp"]) && has(&["cage"]) {
        Package::Cage
    } else if has(&["bnc", "subclic", "coaxial", "mcx", "mmcx"]) || starts(&["sma_", "smb_", "u.fl", "conn_coax"]) {
        Package::Coax
    } else if has(&["textool", "zif_", "_zif", "zif-"]) && through {
        Package::ZifSocket
    } else if starts(&["dip-", "dip_"]) && has(&["_socket"]) && through {
        Package::DipSocket
    } else if starts(&["dip-", "dip_", "pdip", "cerdip"]) && through {
        Package::DualInline
    } else if starts(&["r_axial"]) {
        Package::Axial(Axial::Resistor)
    } else if starts(&["cp_axial"]) {
        Package::Axial(Axial::Electrolytic)
    } else if starts(&["c_axial"]) {
        Package::Axial(Axial::Capacitor)
    } else if starts(&["l_axial"]) {
        Package::Axial(Axial::Inductor)
    } else if starts(&["d_do-35", "d_do-34", "d_a-405"]) {
        Package::Axial(Axial::GlassDiode)
    } else if starts(&["d_do-", "d_t-1", "d_p600", "d_5kp", "d_3a"]) && through {
        Package::Axial(Axial::PlasticDiode)
    } else if starts(&["cp_radial", "c_radial"]) && !name.has("tantal") {
        Package::Electrolytic
    } else if starts(&["cp_elec", "c_elec"]) {
        Package::SurfaceElectrolytic
    } else if starts(&["c_disc"]) {
        Package::DiscCapacitor
    } else if starts(&["c_rect", "cp_radial_tantal", "c_radial_tantal"]) && through {
        Package::BoxCapacitor
    } else if starts(&["led_d"]) && through {
        Package::ThroughLed
    } else if starts(&["led_rect", "led_side", "led_oval"]) && through {
        Package::RectangularLed
    } else if starts(&["led"]) && chip_sized && surface {
        Package::Chip(Chip::Led)
    } else if starts(&["led"]) && surface {
        Package::SurfaceLed
    } else if has(&["to-92", "to92"]) && through {
        Package::To92
    } else if has(&["to-220", "to220"]) && through {
        Package::To220 { horizontal: name.has("horizontal") }
    } else if has(&["to-252", "to-263", "to252", "to263", "dpak", "d2pak"]) {
        Package::Dpak
    } else if has(&["bga", "wlcsp", "wlp-", "csp-"]) && surface {
        Package::BallGrid
    } else if has(&["qfn", "dfn", "mlpq", "mlp", "mlf", "powerpak", "lfcsp", "lga"]) || (starts(&["son", "uson", "xson", "vson", "wson", "x2son", "hvson", "tson"]) && surface) {
        Package::LeadlessPackage
    } else if starts(&["sot", "tsot", "sc-", "sc70", "soic", "so-", "sop", "ssop", "tssop", "msop", "vssop", "soij", "tsop", "htssop", "hsop", "qsop", "tqfp", "lqfp", "qfp", "pqfp", "hso"]) || has(&["qfp-", "soic-", "tssop-"]) {
        Package::SmallOutline
    } else if starts(&["cp_eia", "c_tantalum", "cp_tantalum"]) || name.has("tantal") {
        Package::Tantalum
    } else if starts(&["d_sma", "d_smb", "d_smc", "d_sod", "sod-", "sod_", "d_powerdi", "d_msma", "d_sme"]) || starts(&["d_"]) && chip_sized && surface {
        Package::Diode
    } else if starts(&["r_"]) && chip_sized && surface {
        Package::Chip(Chip::Resistor)
    } else if starts(&["c_", "cp_"]) && chip_sized && surface {
        Package::Chip(Chip::Capacitor)
    } else if starts(&["fb_", "ferrite", "bead"]) && surface {
        Package::Chip(Chip::Bead)
    } else if let Some(kind) = name.chip_prefix().and_then(chip_of).filter(|_| surface) {
        Package::Chip(kind)
    } else if starts(&["led-th"]) && through {
        Package::ThroughLed
    } else if starts(&["l_"]) && chip_sized && surface {
        Package::Chip(Chip::Inductor)
    } else if starts(&["l_radial", "l_toroid"]) && through {
        Package::DrumInductor
    } else if starts(&["l_", "ind_", "inductor"]) && surface {
        Package::PowerInductor
    } else if has(&["hc49", "hc-49", "crystal_round", "crystal_c", "crystal_hc"]) && through {
        Package::CanCrystal
    } else if (has(&["crystal", "oscillator", "xtal", "resonator"]) || starts(&["osc-", "osc_"])) && surface {
        Package::SurfaceCrystal
    } else if has(&["crystal"]) && through {
        Package::CanCrystal
    } else if has(&["terminalblock", "terminal_block", "terminal block", "altech", "screwterm"]) && through {
        Package::TerminalBlock
    } else if has(&["usb"]) && !has(&["hole"]) {
        Package::Usb
    } else if starts(&["sw_", "sw-", "key-", "switch", "button"]) {
        Package::Switch
    } else if starts(&["potentiometer", "trimmer", "trimpot"]) || has(&["_pot_", "bourns_3296"]) {
        Package::Trimmer
    } else if starts(&["module"]) {
        Package::Module
    } else if starts(&["conn", "dc-in", "jst", "molex", "bus_", "dsub", "samtec", "amphenol", "hirose", "te_", "wurth", "ffc", "fpc"]) || has(&["_conn", "connector", "dsub", "jack", "rj45", "hdmi", "sfp", "_ffc", "_fpc", "socket", "receptacle", "header"]) {
        Package::Connector
    } else {
        return None;
    };
    Some(package)
}

fn chip_of(prefix: &str) -> Option<Chip> {
    match prefix {
        "r" | "ntc" => Some(Chip::Resistor),
        "c" => Some(Chip::Capacitor),
        "l" => Some(Chip::Inductor),
        "fb" => Some(Chip::Bead),
        "led" => Some(Chip::Led),
        _ => None,
    }
}

fn by_reference(local: &Local) -> Option<Package> {
    let prefix: String = local.reference.chars().take_while(char::is_ascii_alphabetic).collect::<String>().to_ascii_uppercase();
    let electrical: Vec<_> = local.electrical().collect();
    let through = electrical.iter().all(|pad| pad.through_hole);
    if matches!(prefix.as_str(), "RV" | "VR" | "POT") && through && electrical.len() >= 3 {
        return Some(Package::Trimmer);
    }
    if electrical.len() != 2 {
        return None;
    }
    match (prefix.as_str(), through) {
        ("R", false) => Some(Package::Chip(Chip::Resistor)),
        ("C", false) => Some(Package::Chip(Chip::Capacitor)),
        ("L", false) => Some(Package::PowerInductor),
        ("FB", false) => Some(Package::Chip(Chip::Bead)),
        ("D", false) => Some(Package::Diode),
        ("R", true) => Some(Package::Axial(Axial::Resistor)),
        ("C", true) => Some(Package::DiscCapacitor),
        ("D", true) => Some(Package::Axial(Axial::PlasticDiode)),
        _ => None,
    }
}

pub fn classify<'a>(local: &Local, names: &'a [String]) -> (Package, &'a str) {
    let first = names.first().map_or("", String::as_str);
    names
        .iter()
        .find_map(|text| by_name(local, &Name::new(text)).map(|package| (package, text.as_str())))
        .unwrap_or_else(|| (by_reference(local).unwrap_or(Package::Block), first))
}

pub fn build(builder: &mut Builder, local: &Local, name: &Name<'_>, package: Package) -> Option<()> {
    match package {
        Package::Chip(kind) => chips::chip(builder, local, name, kind),
        Package::Tantalum => chips::tantalum(builder, local, name),
        Package::Diode => chips::diode(builder, local, name),
        Package::SmallOutline => leaded::small_outline(builder, local, name),
        Package::Dpak => leaded::dpak(builder, local, name),
        Package::LeadlessPackage => leadless::quad_flat_no_lead(builder, local, name),
        Package::BallGrid => leadless::ball_grid(builder, local, name),
        Package::DualInline => leaded::dual_inline(builder, local),
        Package::DipSocket => sockets::dip_socket(builder, local),
        Package::ZifSocket => sockets::zif_socket(builder, local),
        Package::PinHeader => headers::pin_header(builder, local, name),
        Package::PinSocket => headers::pin_socket(builder, local, name),
        Package::Axial(kind) => axial::axial(builder, local, name, kind),
        Package::Electrolytic => radial::electrolytic_can(builder, local, name),
        Package::SurfaceElectrolytic => radial::surface_electrolytic(builder, local, name),
        Package::DiscCapacitor => radial::disc_capacitor(builder, local, name),
        Package::BoxCapacitor => radial::box_capacitor(builder, local, name),
        Package::ThroughLed => radial::through_led(builder, local, name),
        Package::RectangularLed => radial::rectangular_led(builder, local, name),
        Package::SurfaceLed => radial::chip_axis_led(builder, local, name),
        Package::To92 => transistors::to92(builder, local),
        Package::To220 { horizontal } => transistors::to220(builder, local, horizontal),
        Package::SurfaceCrystal => hardware::surface_crystal(builder, local, name),
        Package::CanCrystal => hardware::can_crystal(builder, local, name),
        Package::PowerInductor => chips::power_inductor(builder, local, name),
        Package::DrumInductor => radial::drum_inductor(builder, local, name),
        Package::Switch => hardware::tact_switch(builder, local, name),
        Package::Usb => hardware::usb_receptacle(builder, local, name),
        Package::Connector => hardware::connector(builder, local, name),
        Package::Spacer => hardware::spacer(builder, local, name),
        Package::TerminalBlock => hardware::terminal_block(builder, local, name),
        Package::Module => hardware::module(builder, local),
        Package::Trimmer => hardware::trimmer(builder, local, name),
        Package::DSub => edge::d_sub(builder, local, name),
        Package::Coax => edge::coax(builder, local, name),
        Package::ResistorNetwork => edge::resistor_network(builder, local, name),
        Package::Cage => edge::cage(builder, local, name),
        Package::BatteryHolder => batteries::holder(builder, local, name),
        Package::Block => hardware::block(builder, local, name),
    }
}
