use super::rails::{Rail, rail_of, volts_of};

#[test]
fn rails_are_named_by_their_voltage() {
    assert_eq!(volts_of("+3V3"), Some(3.3));
    assert_eq!(volts_of("+3.3V"), Some(3.3));
    assert_eq!(volts_of("VCC_1V8"), Some(1.8));
    assert_eq!(volts_of("-12V"), Some(-12.0));
    assert_eq!(volts_of("LED2VIN"), None);
    assert_eq!(volts_of("/xilinx/+3,3V_OUT"), Some(3.3));
    assert_eq!(rail_of("/power/+5V"), Rail::Power(Some(5.0)));
    assert_eq!(rail_of("VBUS"), Rail::Power(None));
    assert_eq!(rail_of("GNDA"), Rail::Ground);
    assert_eq!(rail_of("Net-(U1-VDD)"), Rail::Signal);
    assert_eq!(rail_of("/3V3_EN"), Rail::Signal);
    assert_eq!(rail_of("USB_D+"), Rail::Signal);
}

fn reviewed(project: &str) -> super::Review {
    let source = std::path::PathBuf::from(std::env::var("KELVIN_REF").expect("KELVIN_REF is set")).join("kicad/demos").join(project);
    let dir = std::env::temp_dir().join(format!("kelvin-review-{project}"));
    std::fs::create_dir_all(&dir).unwrap();
    let mut board = None;
    for entry in std::fs::read_dir(&source).unwrap().flatten().filter(|entry| entry.path().is_file()) {
        std::fs::copy(entry.path(), dir.join(entry.file_name())).unwrap();
        if entry.path().extension().is_some_and(|ext| ext == "kicad_pcb") {
            board = Some(dir.join(entry.file_name()));
        }
    }
    let engine = crate::core::Engine::open(&board.unwrap()).unwrap();
    let review = engine.ax().review(&super::ReviewArgs { checks: None, per_rule: Some(usize::MAX), pin: None }).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    review
}

#[test]
fn a_crystal_far_from_its_chip_and_chips_without_local_capacitors_are_found() {
    let coldfire = reviewed("kit-dev-coldfire-xilinx_5213");
    let crystal = coldfire.all.iter().find(|finding| finding.check == "crystal").expect("the Y101 loop is found");
    assert!(crystal.items.starts_with("Y101, U102") && crystal.detail.contains("679.6 mm2"), "{crystal:?}");
    let pic = reviewed("pic_programmer");
    let far: Vec<&str> = pic.all.iter().filter(|finding| finding.check == "decoupling").map(|finding| finding.items.as_str()).collect();
    assert!(far.contains(&"U2.14, C1") && far.len() == 6, "{far:?}");
}

#[test]
fn sense_nets_are_no_pair_and_unreadable_logo_references_are_no_silk() {
    let openair = reviewed("openair-max");
    assert!(!openair.all.iter().any(|finding| finding.items.contains("SRP")), "a current-sense P/N pair is not routed side by side");
    assert!(openair.checks.iter().any(|row| row.check == "pairs" && row.looked_at == 2));
    let mux = openair.all.iter().find(|finding| finding.items.contains("+5VUSB")).expect("the TPS2117 input has no capacitor");
    assert!(mux.detail.starts_with("no capacitor joins +5VUSB to ground"), "{mux:?}");
}
