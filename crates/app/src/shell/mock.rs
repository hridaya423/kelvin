use kelvin_engine::geom::V2;

use super::board::Board;
use super::model::*;

const ORIGIN: V2 = V2 { x: 119_100_000, y: 93_550_000 };

fn at_um(x: i32, y: i32) -> V2 {
    V2 { x: ORIGIN.x + x * 1000, y: ORIGIN.y + y * 1000 }
}

fn layer(id: LayerId, name: &str, visible: bool) -> LayerRow {
    LayerRow { id, name: name.into(), visible, opacity: 100 }
}

fn layers() -> Vec<LayerRow> {
    let mut rows = vec![
        layer(LayerId::F_SILKS, "F.Silkscreen", true),
        layer(LayerId::F_MASK, "F.Mask", false),
        layer(LayerId::F_CU, "F.Cu", true),
    ];
    rows.extend((1..=6).map(|n| layer(LayerId::inner(n), &format!("In{n}.Cu"), true)));
    rows.extend([
        layer(LayerId::B_CU, "B.Cu", true),
        layer(LayerId::B_MASK, "B.Mask", false),
        layer(LayerId::B_SILKS, "B.Silkscreen", true),
        layer(LayerId::EDGE_CUTS, "Edge.Cuts", true),
        layer(LayerId::F_CRTYD, "F.Courtyard", false),
        layer(LayerId::B_CRTYD, "B.Courtyard", false),
        layer(LayerId::F_FAB, "F.Fab", false),
        layer(LayerId::B_FAB, "B.Fab", false),
        layer(LayerId::F_PASTE, "F.Paste", false),
        layer(LayerId::B_PASTE, "B.Paste", false),
        layer(LayerId::DWGS_USER, "User.Drawings", false),
        layer(LayerId::CMTS_USER, "User.Comments", false),
        layer(LayerId::MARGIN, "Margin", false),
    ]);
    rows
}

fn prop(name: &str, value: PropValue, editable: bool) -> Property {
    Property { name: name.into(), value, editable }
}

fn selection(board: &Board) -> Selection {
    let pads: Vec<_> = board.pads.iter().filter(|p| p.reference == "U5").collect();
    let mut nets: Vec<u16> = pads.iter().map(|p| p.net).collect();
    nets.sort_unstable();
    nets.dedup();
    Selection {
        kind: "Footprint".into(),
        reference: "U5".into(),
        value: "nRF52833-QDXX".into(),
        groups: vec![
            PropertyGroup {
                title: "Placement".into(),
                props: vec![
                    prop("X", PropValue::Length(136_880_000), true),
                    prop("Y", PropValue::Length(108_130_000), true),
                    prop("Rotation", PropValue::Angle(180), true),
                    prop("Side", PropValue::Layer(LayerId::F_CU), true),
                    prop("Locked", PropValue::Flag(false), true),
                ],
            },
            PropertyGroup {
                title: "Footprint".into(),
                props: vec![
                    prop("Library", PropValue::Text("Package_DFN_QFN".into()), false),
                    prop("Name", PropValue::Text("QFN-40-1EP_5x5mm_P0.4mm_EP3.6x3.6mm_ThermalVias".into()), false),
                    prop("Pads", PropValue::Count(pads.len() as u32), false),
                    prop("Nets", PropValue::Count(nets.len() as u32), false),
                    prop("Sheet", PropValue::Text("/Debugger/".into()), false),
                ],
            },
        ],
    }
}

fn violations() -> Vec<Violation> {
    vec![
        Violation {
            id: 1,
            severity: Severity::Error,
            rule: "Clearance".into(),
            message: "D+ track runs too close to C21 pad 2".into(),
            items: vec!["/Debugger/D+".into(), "C21 pad 2".into()],
            measured: Some(171_000),
            required: Some(203_200),
            at: at_um(13_200, 14_190),
            layer: LayerId::F_CU,
        },
        Violation {
            id: 2,
            severity: Severity::Error,
            rule: "Diff pair gap".into(),
            message: "/Debugger/D+ and D\u{2212} run apart near J3".into(),
            items: vec!["/Debugger/D+".into(), "/Debugger/D\u{2212}".into()],
            measured: Some(254_000),
            required: Some(203_200),
            at: at_um(8_900, 12_400),
            layer: LayerId::F_CU,
        },
        Violation {
            id: 3,
            severity: Severity::Error,
            rule: "Unconnected".into(),
            message: "VSYS is open between U2 and C12".into(),
            items: vec!["U2".into(), "C12 pad 1".into()],
            measured: None,
            required: None,
            at: at_um(41_110, 16_070),
            layer: LayerId::B_CU,
        },
        Violation {
            id: 4,
            severity: Severity::Warning,
            rule: "Silkscreen clipped".into(),
            message: "D3 reference is clipped by solder mask".into(),
            items: vec!["D3".into()],
            measured: None,
            required: None,
            at: at_um(23_780, 11_430),
            layer: LayerId::F_SILKS,
        },
        Violation {
            id: 5,
            severity: Severity::Warning,
            rule: "Courtyards overlap".into(),
            message: "Y1 and C9 courtyards overlap".into(),
            items: vec!["Y1".into(), "C9".into()],
            measured: None,
            required: None,
            at: at_um(41_160, 5_880),
            layer: LayerId::F_CRTYD,
        },
    ]
}

fn components() -> Vec<ComponentEntry> {
    [
        ("U1", "BM15x", "nordic-lib-kicad-nrf54-modules:BM15x-LGA-45_15.8x10mm"),
        ("U2", "nPM1300-QEXX", "Package_DFN_QFN:QFN-32-1EP_5x5mm_P0.5mm_EP3.6x3.6mm_ThermalVias"),
        ("U3", "TPD3E001DRLR", "Package_TO_SOT_SMD:SOT-553"),
        ("U4", "W25Q16JVUXIQ", "Package_SON:Winbond_USON-8-1EP_3x2mm_P0.5mm_EP0.2x1.6mm"),
        ("U5", "nRF52833-QDXX", "Package_DFN_QFN:QFN-40-1EP_5x5mm_P0.4mm_EP3.6x3.6mm_ThermalVias"),
        ("U6", "TXB0106RGY", "Package_DFN_QFN:Texas_RGY_R-PVQFN-N16_EP2.05x2.55mm"),
        ("J3", "USB-C", "marbastlib-various:USB_C_Receptacle_HRO_TYPE-C-31-M-12"),
        ("J8", "Tag-Connect", "Connector:Tag-Connect_TC2030-IDC-NL_2x03_P1.27mm_Vertical"),
        ("Y1", "32.768 kHz", "Crystal:Crystal_SMD_3215-2Pin_3.2x1.5mm"),
        ("Y2", "32 MHz", "Crystal:Crystal_SMD_2016-4Pin_2.0x1.6mm"),
        ("L1", "2.2 \u{b5}H", "Inductor_SMD:L_0603_1608Metric"),
        ("D3", "RGB LED", "LED_SMD:LED_Wurth_150044M155260"),
        ("SW1", "Reset", "Button_Switch_SMD:SW_Push_1P1T_NO_Vertical_Wuerth_434133025816"),
        ("C21", "100 nF", "Capacitor_SMD:C_0402_1005Metric"),
        ("C12", "10 \u{b5}F", "Capacitor_SMD:C_0603_1608Metric"),
    ]
    .into_iter()
    .map(|(r, v, f)| ComponentEntry { reference: r.into(), value: v.into(), footprint: f.into() })
    .collect()
}

fn agent() -> AgentStatus {
    AgentStatus {
        session: Some(AgentSession {
            name: "Claude".into(),
            activity: "Routing /Debugger/D+ and D\u{2212} as a differential pair".into(),
            elapsed_s: 42,
        }),
        proposal: None,
    }
}

pub fn proposal() -> Proposal {
    Proposal {
        title: "Reroute the USB pair from J3 to U5".into(),
        author: "Claude".into(),
        summary: "2 nets \u{b7} 19 segments \u{b7} 0 vias \u{b7} USB_DIFF 0.125 / 0.2032 mm".into(),
        errors_before: 3,
        errors_after: 1,
        commands: vec![
            "track.remove net=/Debugger/D+ net=/Debugger/D-".into(),
            "route.diff_pair /Debugger/D+ /Debugger/D- class=USB_DIFF".into(),
            "route.tune_skew /Debugger/D+ /Debugger/D- max=0.05mm".into(),
            "checks.run scope=nets".into(),
        ],
        nets: vec!["/Debugger/D+".into(), "/Debugger/D-".into()],
    }
}

pub fn document(board: &Board) -> Document {
    let nets = board
        .nets
        .iter()
        .enumerate()
        .filter(|(_, n)| !n.is_empty() && !n.starts_with("unconnected-"))
        .map(|(i, n)| NetEntry {
            name: n.clone(),
            pads: board.pads.iter().filter(|p| p.net as usize == i).count() as u32,
            class: if n.ends_with("/D+") || n.ends_with("/D-") { "USB_DIFF".into() } else { "Default".into() },
        })
        .collect();
    Document {
        project: "RoyalBlue54L-Feather".into(),
        layers: layers(),
        active_layer: LayerId::F_CU,
        selection: Some(selection(board)),
        violations: violations(),
        nets,
        components: components(),
        sheets: ["Debugger", "nPM1300", "nRF54L15", "Connectors"]
            .into_iter()
            .map(|s| SheetEntry { name: s.into(), file: format!("sch/{s}.kicad_sch") })
            .collect(),
        agent: agent(),
        cursor: CursorStatus { pos: V2 { x: 136_525_000, y: 104_980_000 }, grid: 100_000, units: Units::Mm },
        dirty: true,
    }
}
