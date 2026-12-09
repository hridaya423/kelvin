use std::path::{Path, PathBuf};

use super::rails::{ground_named, volts_of};
use super::signals::{Interface, interface_of};

#[test]
fn rails_are_named_by_their_voltage_and_ground_only_by_its_words() {
    assert_eq!(volts_of("+3V3"), Some(3.3));
    assert_eq!(volts_of("+3.3V"), Some(3.3));
    assert_eq!(volts_of("VCC_1V8"), Some(1.8));
    assert_eq!(volts_of("-12V"), Some(-12.0));
    assert_eq!(volts_of("LED2VIN"), None);
    assert_eq!(volts_of("/xilinx/+3,3V_OUT"), Some(3.3));
    for ground in ["GND", "GNDA", "/power/AGND", "VSS", "0V", "Earth"] {
        assert!(ground_named(ground), "{ground}");
    }
    for rail in ["+10V", "+20V", "-10V", "VCC_30V", "/VPP_ON", "/power-supply-3/5VPG"] {
        assert!(!ground_named(rail), "{rail}");
    }
}

#[test]
fn pair_limits_follow_the_interface() {
    assert_eq!(interface_of("/CM5/USB2P.D_P"), Interface::Usb2);
    assert_eq!(interface_of("/U2D+"), Interface::Usb2);
    assert_eq!(interface_of("/PCIE_TX0_P"), Interface::Serial);
    assert_eq!(interface_of("/DDR/DQS0_P"), Interface::Ddr);
    assert_eq!(interface_of("RS485_DATA0_P"), Interface::Unknown);
    assert_eq!(interface_of("/ETH_PI.TRD0_P"), Interface::Unknown);
    assert_eq!(interface_of("/USB DP Alt mode/USBC1_SBU_P"), Interface::Unknown);
    assert_eq!(interface_of("DP_LANE0_P"), Interface::Unknown);
    for lane in ["/USB DP Alt mode/USBC1_TX1_P", "/USB DP Alt mode/USBC1_RX1_P", "/USB DP Alt mode/USBC1_CONN_TX1_P", "/USB DP Alt mode/USBSS1_TX_C_P"] {
        assert_eq!(interface_of(lane), Interface::Serial, "{lane}");
    }
    assert_eq!(interface_of("/USB/D_P"), Interface::Usb2);
}

const PIC_FAR: [&str; 5] = ["U1.8, C6", "U2.14, C1", "U4.5, C1", "U5.14, C6", "U6.1, C6"];

fn copied(project: &str, test: &str) -> PathBuf {
    let source = crate::test_ref::reference(&format!("kicad/demos/{project}"));
    let dir = crate::test_ref::scratch(&format!("review-{test}"));
    for entry in std::fs::read_dir(&source).unwrap().flatten().filter(|entry| entry.path().is_file()) {
        std::fs::copy(entry.path(), dir.join(entry.file_name())).unwrap();
    }
    dir
}

fn reviewed_at(dir: &Path) -> super::Review {
    let project = std::fs::read_dir(dir).unwrap().flatten().map(|entry| entry.path()).find(|path| path.extension().is_some_and(|ext| ext == "kicad_pro")).expect("a project file");
    let engine = crate::core::Engine::open(&project).unwrap();
    engine.ax().review(&super::ReviewArgs { checks: None, per_rule: Some(usize::MAX), pin: None }).unwrap()
}

fn reviewed(project: &str, test: &str) -> super::Review {
    let dir = copied(project, test);
    let review = reviewed_at(&dir);
    std::fs::remove_dir_all(&dir).unwrap();
    review
}

fn items_of<'a>(review: &'a super::Review, check: &str) -> Vec<&'a str> {
    review.all.iter().filter(|finding| finding.check == check).map(|finding| finding.items.as_str()).collect()
}

#[test]
#[ignore = "release: Decoupling findings over two corpus boards with exact far-chip lists; board loads dominate"]
fn only_active_parts_with_power_pins_need_decoupling() {
    let pic = reviewed("pic_programmer", "pic");
    let mut far = items_of(&pic, "decoupling");
    far.sort_unstable();
    assert_eq!(far, PIC_FAR, "U1, U5 and U6 are chips in DIP socket footprints of Package_DIP");
    let video = reviewed("video", "video");
    let decoupling = items_of(&video, "decoupling");
    assert!(!decoupling.iter().any(|items| ["U12", "U13", "U14", "U15", "U16", "U17", "U18", "U19", "BUS1"].iter().any(|socket| items.starts_with(&format!("{socket}.")))), "SIMM sockets and the PCI edge are no chips: {decoupling:?}");
    assert!(!video.all.iter().any(|finding| finding.items.contains("CV1") && finding.detail.contains("driver")), "a trimmer capacitor is no crystal driver");
    let x3: Vec<&str> = video.all.iter().filter(|finding| finding.check == "crystal" && finding.items.starts_with("X3")).map(|finding| finding.items.as_str()).collect();
    assert!(x3.iter().all(|items| items.starts_with("X3, U20")), "{x3:?}");
}

#[test]
#[ignore = "release: Renaming VCC to +10V on a corpus board keeps the same decoupling findings"]
fn a_renamed_rail_keeps_its_findings() {
    let dir = copied("pic_programmer", "rail");
    let board = dir.join("pic_programmer.kicad_pcb");
    let text = std::fs::read_to_string(&board).unwrap();
    std::fs::write(&board, text.replace("(net \"VCC\")", "(net \"+10V\")")).unwrap();
    let renamed = reviewed_at(&dir);
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(renamed.rails.iter().any(|rail| rail.net == "+10V" && rail.volts == Some(10.0)), "{:?}", renamed.rails);
    let mut far = items_of(&renamed, "decoupling");
    far.sort_unstable();
    assert_eq!(far, PIC_FAR);
}

#[test]
#[ignore = "release: Crystal loop area, sense-pair and USB skew thresholds over three corpus boards"]
fn a_crystal_loop_is_advisory_and_a_usb2_skew_under_50_mil_passes() {
    let coldfire = reviewed("kit-dev-coldfire-xilinx_5213", "coldfire");
    let crystal = coldfire.all.iter().find(|finding| finding.check == "crystal").expect("the Y101 loop is reported");
    assert!(crystal.severity == super::Severity::Advisory && crystal.items.starts_with("Y101, U102") && crystal.detail.contains("679.6 mm2"), "{crystal:?}");
    let openair = reviewed("openair-max", "openair");
    assert!(!openair.all.iter().any(|finding| finding.items.contains("SRP")), "a current-sense P/N pair is not routed side by side");
    assert!(!openair.all.iter().any(|finding| finding.check == "decoupling" && finding.items.starts_with("U7.")), "U7's easyeda2kicad symbol declares no power_in pin, so it is not checked");
    let stickhub = reviewed("stickhub", "stickhub");
    assert!(!stickhub.all.iter().any(|finding| finding.check == "pairs" && finding.items.contains("U2D")), "USB 2.0 D+/D- at 1.13 mm skew is under TI's 50 mil");
}

#[test]
fn a_pin_at_a_quarter_inch_passes() {
    let sonde = reviewed("sonde xilinx", "sonde");
    let far = items_of(&sonde, "decoupling");
    assert!(!far.iter().any(|items| items.starts_with("U1.")), "U1.14 is 6.35 mm from C1, the cited quarter inch: {far:?}");
    assert!(far.iter().any(|items| items.starts_with("U2.14")), "{far:?}");
}

#[test]
#[ignore = "release: Mechanical pads excluded from thermal, feed and pair findings on a corpus board"]
fn mechanical_pads_and_test_points_are_neither_leads_nor_feeds() {
    let jetson = reviewed("jetson-agx-thor-baseboard", "jetson");
    let thermal = items_of(&jetson, "thermal");
    assert!(!thermal.iter().any(|items| items.contains("H5.1") || items.contains(".SH") || items.contains(".MP")), "{thermal:?}");
    assert!(!jetson.rails.iter().any(|rail| rail.fed_by.starts_with("TP")), "{:?}", jetson.rails);
    assert!(!jetson.all.iter().any(|finding| finding.check == "pairs" && finding.items.contains("SBU") && finding.severity == super::Severity::Warning), "a USB-C sideband pair is no USB 2.0 pair");
}

#[test]
#[ignore = "release: USB-C receptacle excluded from decoupling on a corpus board; classification regression"]
fn a_usb_c_receptacle_is_a_connector() {
    let cm5 = reviewed("cm5_minima", "cm5");
    assert!(!items_of(&cm5, "decoupling").iter().any(|items| items.starts_with("USB701.")), "{:?}", items_of(&cm5, "decoupling"));
}
