

use super::{State, View};








pub(super) fn top(s: &mut State, footprints: bool, query: &str, count: usize) -> Vec<String> {
    if footprints {
        s.ui.view = View::Board;
        super::chooser::open_footprints(s);
    } else {
        s.ui.view = View::Schematic;
        super::chooser::open(s, false);
    }
    s.chooser.as_mut().unwrap().filter = rune::TextEdit::new(query);
    super::chooser::search_again(s);
    let names = s.chooser.as_ref().unwrap().hits.iter().filter(|hit| !hit.lib_id.is_empty() && hit.unit == 0).take(count).map(|hit| hit.lib_id.clone()).collect();
    s.chooser = None;
    names
}

pub(super) fn state() -> State {
    let path = std::path::Path::new(crate::test_ref::demo("pic_programmer/pic_programmer.kicad_pro"));
    let mut s = State::blank();
    s.install(super::open::open(path, s.look(), None).unwrap());
    s
}


fn name_of(lib_id: &str) -> &str {
    lib_id.split_once(':').map_or(lib_id, |(_, name)| name)
}

#[test]
#[ignore = "release: 86 s: release run"]
fn the_choosers_put_the_exact_and_the_whole_word_match_first_and_the_basic_part_for_a_plain_query() {
    let mut s = state();
    let metric = |size: &'static str| move |id: &str| ["R", "C", "L", "D", "LED"].iter().any(|kind| name_of(id) == format!("{kind}_{size}"));
    let checks: Vec<(bool, &str, Box<dyn Fn(&str) -> bool>)> = vec![
        (false, "r", Box::new(|id| id == "Device:R")),
        (false, "resistor", Box::new(|id| id == "Device:R")),
        (false, "res", Box::new(|id| id == "Device:R")),
        (false, "c", Box::new(|id| id == "Device:C")),
        (false, "cap", Box::new(|id| id == "Device:C")),
        (false, "capacitor", Box::new(|id| id == "Device:C")),
        (false, "led", Box::new(|id| id == "Device:LED")),
        (false, "l", Box::new(|id| id == "Device:L")),
        (false, "inductor", Box::new(|id| name_of(id).eq_ignore_ascii_case("inductor") || id == "Device:L")),
        (false, "d", Box::new(|id| id == "Device:D")),
        (false, "diode", Box::new(|id| id == "Device:D")),
        (false, "zener", Box::new(|id| id == "Device:D_Zener")),
        (false, "lm358", Box::new(|id| id == "Amplifier_Operational:LM358")),
        (false, "ne555", Box::new(|id| id.starts_with("Timer:NE555"))),
        (false, "opamp", Box::new(|id| name_of(id).eq_ignore_ascii_case("opamp"))),
        (false, "crystal", Box::new(|id| id == "Device:Crystal")),
        (false, "fuse", Box::new(|id| name_of(id) == "Fuse")),
        (false, "npn", Box::new(|id| name_of(id).eq_ignore_ascii_case("npn"))),
        (false, "mosfet", Box::new(|id| name_of(id).to_lowercase().contains("mos"))),
        (false, "gnd", Box::new(|id| id == "power:GND")),
        (false, "battery", Box::new(|id| name_of(id) == "Battery")),
        (false, "potentiometer", Box::new(|id| name_of(id).to_lowercase().contains("potentiometer"))),
        (false, "usb c", Box::new(|id| name_of(id).starts_with("USB_C"))),
        (false, "1.25", Box::new(|id| name_of(id).ends_with("1.25"))),
        (true, "0603", Box::new(metric("0603_1608Metric"))),
        (true, "0805", Box::new(metric("0805_2012Metric"))),
        (true, "1206", Box::new(metric("1206_3216Metric"))),
        (true, "r 0603", Box::new(|id| id == "Resistor_SMD:R_0603_1608Metric")),
        (true, "c 0805", Box::new(|id| id == "Capacitor_SMD:C_0805_2012Metric")),
        (true, "led 0603", Box::new(|id| id == "LED_SMD:LED_0603_1608Metric")),
        (true, "sot-23", Box::new(|id| id == "Package_TO_SOT_SMD:SOT-23")),
        (true, "soic-8", Box::new(|id| name_of(id).starts_with("SOIC-8_"))),
        (true, "qfn-32", Box::new(|id| name_of(id).starts_with("QFN-32"))),
        (true, "to-220", Box::new(|id| name_of(id).starts_with("TO-220"))),
        (true, "dip-8", Box::new(|id| id == "Package_DIP:DIP-8_W7.62mm")),
        (true, "tqfp-44", Box::new(|id| id == "Package_QFP:TQFP-44_10x10mm_P0.8mm")),
        (true, "1.25", Box::new(|id| id.contains("1.25"))),
        (true, "pinheader 2.54", Box::new(|id| id.starts_with("Connector_PinHeader_2.54mm:PinHeader_1x01_P2.54mm"))),
        (true, "usb c", Box::new(|id| name_of(id).starts_with("USB_C"))),
        (true, "crystal", Box::new(|id| id.starts_with("Crystal:"))),
    ];
    assert_eq!(checks.len(), 40);
    let mut wrong = Vec::new();
    for (footprints, query, first) in &checks {
        let top = top(&mut s, *footprints, query, 3);
        if !top.first().is_some_and(|id| first(id)) {
            wrong.push(format!("{} {query:?}: {top:?}", if *footprints { "footprint" } else { "symbol" }));
        }
    }
    assert!(wrong.is_empty(), "{} queries rank the wrong part first:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
#[ignore = "generator: cargo test -p kelvin-app --bin kelvin-app list_the_first_rows_of_the_chooser_for_each_ranking_query -- --ignored: a listing: run with --ignored --nocapture"]
fn list_the_first_rows_of_the_chooser_for_each_ranking_query() {
    let mut s = state();
    for (footprints, queries) in [(false, &SYMBOL_QUERIES[..]), (true, &FOOTPRINT_QUERIES[..])] {
        for query in queries {
            println!("RANK {} {query:?}: {:?}", if footprints { "footprint" } else { "symbol" }, top(&mut s, footprints, query, 6));
        }
    }
}

#[test]
#[ignore = "generator: cargo test -p kelvin-app --bin kelvin-app the_time_from_the_key_to_the_open_chooser_and_from_each_letter_to_the_list -- --ignored: a measurement: run with --ignored --nocapture"]
fn the_time_from_the_key_to_the_open_chooser_and_from_each_letter_to_the_list() {
    let (mut rt, at) = board();
    rt.pointer_move(at.0, at.1);
    rt.update(|s: &mut State, _| s.set_view(View::Schematic));
    for _ in 0..30 {
        rt.frame(1.0 / 60.0);
    }
    rt.pointer_move(at.0, at.1);
    rt.frame(1.0 / 60.0);
    let symbols = vec![open_and_type(&mut rt, "resistor"), open_and_type(&mut rt, "resistor"), open_and_type(&mut rt, "lm358")];
    report("symbols", symbols);
    rt.update(|s: &mut State, _| s.set_view(View::Board));
    for _ in 0..30 {
        rt.frame(1.0 / 60.0);
    }
    rt.pointer_move(at.0, at.1);
    rt.frame(1.0 / 60.0);
    let footprints = vec![open_and_type(&mut rt, "0603"), open_and_type(&mut rt, "0603"), open_and_type(&mut rt, "sot-23")];
    report("footprints", footprints);
}
