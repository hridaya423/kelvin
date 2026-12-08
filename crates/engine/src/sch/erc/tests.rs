// Port of KiCad 10.0.8 qa/tests/eeschema/erc/test_erc_*.cpp.

use std::path::PathBuf;

use crate::geom::V2;
use crate::jobs::{RPT_SEVERITY_ERROR, RPT_SEVERITY_EXCLUSION, RPT_SEVERITY_WARNING};
use crate::sch::field::FieldId;
use crate::sch::lib_symbol::{LibItem, PinType};
use crate::sch::legacy_lib::LegacyLibCache;
use crate::sch::netlist::{Netlist, with_netlist};
use crate::sch::parse_symbol_lib;
use crate::sch::screen::SchItem;

use super::item::{ErcCode, Marker, Part, RPT_SEVERITY_IGNORE};
use super::settings::ErcSettings;
use super::{Erc, mismatch, report};

const SHOWN: i32 = RPT_SEVERITY_ERROR | RPT_SEVERITY_WARNING;

fn path(file: &str) -> PathBuf {
    let reference = std::env::var("KELVIN_REF").expect("KELVIN_REF names the reference directory");
    [reference.as_str(), "kicad/qa/data/eeschema", &format!("{file}.kicad_sch")].iter().collect()
}

fn erc<T>(
    file: &str,
    configure: impl FnOnce(&mut ErcSettings),
    tests: impl FnOnce(&mut Erc),
    inspect: impl FnOnce(&Netlist, &ErcSettings, &[Marker]) -> T,
) -> T {
    with_netlist(&path(file), |netlist| {
        let mut settings = ErcSettings::from_project(netlist.loaded.project.as_ref());
        settings.set_severity(ErcCode::LibSymbolIssues, RPT_SEVERITY_IGNORE);
        settings.set_severity(ErcCode::LibSymbolMismatch, RPT_SEVERITY_IGNORE);
        configure(&mut settings);
        let mut tester = Erc::new(netlist, &settings);
        tests(&mut tester);
        let markers = tester.screens.into_markers(|_| None);
        Ok(inspect(netlist, &settings, &markers))
    })
    .unwrap_or_else(|error| panic!("{file} loads: {error}"))
}

fn shown(netlist: &Netlist, settings: &ErcSettings, markers: &[Marker]) -> Vec<ErcCode> {
    report::provider(netlist, settings, markers, SHOWN).0.into_iter().map(|m| markers[m].item.code).collect()
}

fn codes(file: &str, configure: impl FnOnce(&mut ErcSettings), tests: impl FnOnce(&mut Erc)) -> Vec<ErcCode> {
    erc(file, configure, tests, shown)
}

fn count_of(codes: &[ErcCode], code: ErcCode) -> usize {
    codes.iter().filter(|&&c| c == code).count()
}

fn standard(tester: &mut Erc) {
    tester.run_graph_erc();
    tester.test_mult_unit_pin_conflicts();
    tester.test_multiunit_footprints();
    tester.test_no_connect_pins();
    tester.test_pin_to_pin();
    tester.test_similar_labels();
}

fn standard_with_text_vars(tester: &mut Erc) {
    standard(tester);
    tester.test_text_vars();
}

fn assert_counts(cases: &[(&str, usize)], configure: impl Fn(&mut ErcSettings), tests: impl Fn(&mut Erc)) {
    for &(file, expected) in cases {
        let found = codes(file, &configure, &tests);
        assert_eq!(found.len(), expected, "{file}: {found:?}");
    }
}

#[test]
fn erc_four_way_junctions() {
    assert_counts(&[("issue17870", 6)], |s| s.set_severity(ErcCode::FourWayJunction, RPT_SEVERITY_ERROR), |t| t.test_four_way_junction());
}

#[test]
fn erc_global_labels() {
    assert_counts(&[("issue9367", 13)], |s| s.set_severity(ErcCode::UnconnectedWireEndpoint, RPT_SEVERITY_IGNORE), standard);
}

#[test]
fn erc_single_global_labels() {
    let configure = |s: &mut ErcSettings| {
        s.set_severity(ErcCode::LabelSinglePin, RPT_SEVERITY_IGNORE);
        s.set_severity(ErcCode::SingleGlobalLabel, RPT_SEVERITY_ERROR);
        s.set_severity(ErcCode::UnconnectedWireEndpoint, RPT_SEVERITY_IGNORE);
    };
    assert_counts(&[("issue13212", 3), ("erc_label_test", 7)], configure, standard);
}

#[test]
fn erc_label_capitalization() {
    let configure = |s: &mut ErcSettings| {
        for code in [ErcCode::SimilarLabels, ErcCode::SimilarPower, ErcCode::SimilarLabelAndPower] {
            s.set_severity(code, RPT_SEVERITY_ERROR);
        }
    };
    assert_counts(&[("issue16897", 3)], configure, |t| {
        t.run_graph_erc();
        t.test_similar_labels();
    });
}

#[test]
fn erc_same_local_global_label() {
    assert_counts(&[("same_local_global_label", 1)], |s| s.set_severity(ErcCode::SameLocalGlobalLabel, RPT_SEVERITY_ERROR), |t| {
        t.run_graph_erc();
        t.test_same_local_global_label();
    });
}

#[test]
fn erc_same_local_global_power() {
    let found = codes(
        "same_local_global_power",
        |s| {
            s.set_severity(ErcCode::SameLocalGlobalLabel, RPT_SEVERITY_IGNORE);
            s.set_severity(ErcCode::SameLocalGlobalPower, RPT_SEVERITY_ERROR);
        },
        |t| {
            t.run_graph_erc();
            t.test_same_local_global_label();
        },
    );
    assert_eq!(count_of(&found, ErcCode::SameLocalGlobalPower), 2, "{found:?}");
    assert_eq!(count_of(&found, ErcCode::SameLocalGlobalLabel), 0, "{found:?}");
}

#[test]
fn erc_hierarchical_schematics() {
    let cases = [("issue10926_1", 3), ("issue12814", 0), ("ERC_dynamic_power_symbol_test", 2)];
    assert_counts(&cases, |_| {}, standard_with_text_vars);
}

#[test]
fn erc_bus_member_label_local_pins() {
    let found = codes("issue19646/issue19646", |_| {}, standard_with_text_vars);
    assert_eq!(count_of(&found, ErcCode::LabelNotConnected), 5, "{found:?}");
}

#[test]
fn erc_label_not_connected() {
    let cases = [
        ("erc_pin_not_connected_basic", 2),
        ("issue7203", 4),
        ("issue11926", 2),
        ("issue10430", 8),
        ("erc_directive_label_not_connected", 1),
        ("issue23346/issue23346", 1),
    ];
    assert_counts(&cases, |_| {}, standard_with_text_vars);
}

#[test]
fn erc_multiple_pin_to_pin() {
    assert_counts(&[("erc_multiple_pin_to_pin", 2)], |_| {}, standard);
}

#[test]
fn erc_no_connect() {
    let cases = [
        ("NoConnectOnPin", 0),
        ("NoConnectOnLine", 0),
        ("NoConnectOnLineWithLabel", 1),
        ("NoConnectOnLineWithGlobalLabel", 1),
        ("NoConnectOnLineWithHierarchicalLabel", 3),
        ("NoConnectPinsConnectedByLine", 1),
        ("NoConnectPinsConnectedByLabel", 1),
        ("issue24201/issue24201", 0),
        ("issue24201_label/issue24201", 1),
    ];
    assert_counts(&cases, |_| {}, standard);
}

#[test]
fn erc_label_multiple_wires() {
    assert_counts(&[("issue18346", 1)], |s| s.set_severity(ErcCode::LabelMultipleWires, RPT_SEVERITY_ERROR), |t| {
        t.test_label_multiple_wires()
    });
}

#[test]
fn erc_stacking_pins() {
    assert_counts(&[("issue6588", 3)], |_| {}, standard);
}

#[test]
fn erc_unconnected_wire_endpoints() {
    let configure = |s: &mut ErcSettings| {
        s.set_severity(ErcCode::UnconnectedWireEndpoint, RPT_SEVERITY_ERROR);
        s.set_severity(ErcCode::WireDangling, RPT_SEVERITY_IGNORE);
    };
    assert_counts(&[("erc_wire_endpoints", 4)], configure, |t| t.run_graph_erc());
}

#[test]
fn erc_wire_bus_entry() {
    let configure = |s: &mut ErcSettings| {
        for code in [ErcCode::UnconnectedWireEndpoint, ErcCode::WireDangling, ErcCode::EndpointOffGrid] {
            s.set_severity(code, RPT_SEVERITY_ERROR);
        }
    };
    assert_counts(&[("unconnected_bus_entry_qa", 8)], configure, |t| {
        t.run_graph_erc();
        t.test_off_grid_endpoints();
    });
}

#[test]
fn erc_marker_counts_exclusion() {
    erc("issue10430", |_| {}, standard_with_text_vars, |netlist, settings, markers| {
        let all = SHOWN | RPT_SEVERITY_EXCLUSION;
        let (listed, before) = report::provider(netlist, settings, markers, all);
        assert!(!listed.is_empty());
        let chosen = listed.into_iter().find(|&m| !markers[m].excluded).expect("a marker that is not excluded");
        let severity = settings.severity(markers[chosen].item.code);
        assert!(severity == RPT_SEVERITY_ERROR || severity == RPT_SEVERITY_WARNING);
        let mut changed = markers.to_vec();
        changed[chosen].excluded = true;
        let (_, after) = report::provider(netlist, settings, &changed, all);
        assert_eq!(after[2], before[2] + 1);
        if severity == RPT_SEVERITY_ERROR {
            assert_eq!((after[0], after[1]), (before[0] - 1, before[1]));
        } else {
            assert_eq!((after[0], after[1]), (before[0], before[1] - 1));
        }
        changed[chosen].excluded = false;
        assert_eq!(report::provider(netlist, settings, &changed, all).1, before);
    });
}

#[test]
fn erc_footprint_filters_uses_correct_error_code() {
    let configure = |s: &mut ErcSettings| {
        s.set_severity(ErcCode::FootprintFilters, RPT_SEVERITY_WARNING);
        s.set_severity(ErcCode::FootprintLinkIssues, RPT_SEVERITY_WARNING);
    };
    let found = codes("issue24037/issue24037", configure, |t| t.test_footprint_filters());
    assert_eq!(found, [ErcCode::FootprintFilters]);
    let configure = |s: &mut ErcSettings| {
        configure(s);
        s.set_severity(ErcCode::FootprintFilters, RPT_SEVERITY_IGNORE);
    };
    erc("issue24037/issue24037", configure, |t| t.test_footprint_filters(), |netlist, settings, markers| {
        assert_eq!(report::provider(netlist, settings, markers, SHOWN).0.len(), 0);
        assert_eq!(report::provider(netlist, settings, markers, RPT_SEVERITY_IGNORE).0.len(), 1);
    });
}

const GROUND_PIN_CASES: [(&str, usize); 5] = [
    ("ground_pin_test_error", 1),
    ("ground_pin_test_ok", 0),
    ("ground_pin_test_mixed", 1),
    ("ground_pin_test_no_ground_net", 0),
    ("ground_pin_test_earth", 0),
];

fn ground_pin_errors(file: &str, severity: i32, tests: impl FnOnce(&mut Erc)) -> usize {
    let found = codes(file, |s| s.set_severity(ErcCode::GroundPinNotGround, severity), tests);
    count_of(&found, ErcCode::GroundPinNotGround)
}

fn ground_pins_only(tester: &mut Erc) {
    tester.run_graph_erc();
    tester.test_ground_pins();
}

#[test]
fn erc_ground_pins() {
    for (file, expected) in GROUND_PIN_CASES {
        assert_eq!(ground_pin_errors(file, RPT_SEVERITY_ERROR, ground_pins_only), expected, "{file}");
    }
    let found = codes("ground_pin_test_error", |s| s.set_severity(ErcCode::GroundPinNotGround, RPT_SEVERITY_ERROR), ground_pins_only);
    assert_eq!(found, [ErcCode::GroundPinNotGround]);
}

#[test]
fn erc_ground_pin_toggle() {
    assert_eq!(ground_pin_errors("ground_pin_test_error", RPT_SEVERITY_IGNORE, ground_pins_only), 0);
    assert!(ground_pin_errors("ground_pin_test_error", RPT_SEVERITY_ERROR, ground_pins_only) >= 1);
}

#[test]
fn erc_ground_pin_error_message() {
    let configure = |s: &mut ErcSettings| s.set_severity(ErcCode::GroundPinNotGround, RPT_SEVERITY_ERROR);
    erc("ground_pin_test_error", configure, ground_pins_only, |_, _, markers| {
        let marker = markers.iter().find(|m| m.item.code == ErcCode::GroundPinNotGround).expect("a ground pin error");
        let message = marker.item.message.as_deref().unwrap_or_default();
        assert!(message.contains("Pin"), "{message}");
        assert!(message.contains("GND"), "{message}");
        assert!(message.contains("not connected to ground net"), "{message}");
        assert!(marker.item.main.is_some());
    });
}

#[test]
fn erc_ground_pin_comprehensive() {
    for (file, expected) in GROUND_PIN_CASES {
        let found = ground_pin_errors(file, RPT_SEVERITY_ERROR, |t| {
            t.run_graph_erc();
            t.test_mult_unit_pin_conflicts();
            t.test_multiunit_footprints();
            t.test_missing_units();
            t.test_no_connect_pins();
            t.test_pin_to_pin();
            t.test_ground_pins();
            t.test_similar_labels();
        });
        assert_eq!(found, expected, "{file}");
    }
}

#[test]
fn issue1768_shared_pin_different_nets() {
    let found = codes("issue1768/issue1768", |_| {}, |t| {
        t.run_graph_erc();
        t.test_mult_unit_pin_conflicts();
    });
    assert!(found.contains(&ErcCode::DifferentUnitNet), "{found:?}");
}

#[test]
fn erc_marker_deduplication_multinetclasses() {
    let mm = |value: f64| (value * 10_000.0).round() as i32;
    erc("netlists/multinetclasses/multinetclasses", |_| {}, standard, |netlist, settings, markers| {
        let listed: Vec<&Marker> = report::provider(netlist, settings, markers, SHOWN).0.into_iter().map(|m| &markers[m]).collect();
        let of = |code| listed.iter().filter(move |m| m.item.code == code);
        assert_eq!(of(ErcCode::PinNotConnected).count(), 12);
        assert!(of(ErcCode::LabelSinglePin).count() >= 1);
        assert!(of(ErcCode::PinNotConnected).any(|m| m.position == V2::new(mm(77.47), mm(121.92))));
        assert!(of(ErcCode::LabelSinglePin).any(|m| m.position == V2::new(mm(121.92), mm(77.47))));
    });
}

#[test]
fn erc_power_pin_not_driven_marker_on_power_input_pin() {
    let configure = |s: &mut ErcSettings| {
        s.set_severity(ErcCode::Unannotated, RPT_SEVERITY_IGNORE);
        s.set_severity(ErcCode::PowerpinNotDriven, RPT_SEVERITY_ERROR);
    };
    erc("issue24328/issue24328", configure, |t| {
        t.run_graph_erc();
        t.test_pin_to_pin();
    }, |netlist, settings, markers| {
        let design = netlist.design;
        let listed = report::provider(netlist, settings, markers, SHOWN).0;
        let power = listed.iter().map(|&m| &markers[m]).filter(|m| m.item.code == ErcCode::PowerpinNotDriven);
        let mut errors = 0;
        for marker in power {
            errors += 1;
            let main = marker.item.main.expect("the marker has a main item");
            let (SchItem::Symbol(symbol), Part::Pin(pin)) = (&design.screen(main.screen).items[main.index], main.part) else {
                panic!("the main item is not a pin");
            };
            let lib = design.lib_symbol(main.screen, symbol).expect("the symbol has a library symbol");
            let Some(LibItem::Pin(lib_pin)) = symbol.pins[pin].lib_pin.and_then(|i| lib.items.get(i)) else {
                panic!("the pin has a library pin");
            };
            assert_eq!(lib_pin.kind, PinType::PowerIn, "pin {}", symbol.pins[pin].number);
        }
        assert!(errors >= 1);
    });
}

#[test]
fn erc_rule_area_runs_twice() {
    with_netlist(&path("issue22854/test"), |netlist| {
        let settings = ErcSettings::from_project(netlist.loaded.project.as_ref());
        let first = super::run(netlist, &settings);
        let second = super::run(netlist, &settings);
        assert_eq!(first.len(), second.len());
        Ok(())
    })
    .expect("issue22854/test loads");
}

#[test]
fn erc_text_var_issue24442() {
    let configure = |s: &mut ErcSettings| {
        for &code in ErcCode::ALL {
            s.set_severity(code, RPT_SEVERITY_IGNORE);
        }
        s.set_severity(ErcCode::GenericError, RPT_SEVERITY_ERROR);
        s.set_severity(ErcCode::GenericWarning, RPT_SEVERITY_WARNING);
        s.set_severity(ErcCode::UnresolvedVariable, RPT_SEVERITY_ERROR);
    };
    let found = codes("issue24442", configure, |t| t.test_text_vars());
    assert_eq!(count_of(&found, ErcCode::GenericError), 2, "{found:?}");
    assert_eq!(count_of(&found, ErcCode::GenericWarning), 2, "{found:?}");
    assert_eq!(count_of(&found, ErcCode::UnresolvedVariable), 1, "{found:?}");
}

#[test]
fn issue24657_field_position_ignored_for_erc() {
    let source = r#"(kicad_symbol_lib (version 20241209) (generator "kelvin")
  (symbol "R" (property "Reference" "R" (at 0 0 0)) (property "Value" "R" (at 0 0 0))))"#;
    let lib = parse_symbol_lib(source).expect("the library parses");
    let original = lib.symbol("R").expect("the symbol exists").clone();
    let mut moved = original.clone();
    moved.field_mut(FieldId::Value).expect("the value field").text.pos = V2::new(0, 254000);
    assert!(mismatch::matches(&original, &moved));
}

#[test]
fn issue22371_legacy_library() {
    let library = path("issue22371/lib.sch/74xx").with_extension("lib");
    let cache = LegacyLibCache::load(&library).expect("the legacy library loads");
    let lib = cache.symbol_lib();
    let lib_symbol = lib.symbol("74LS00").expect("74LS00 is in the legacy library");
    let flattened = mismatch::flatten(&lib, lib_symbol);
    with_netlist(&path("issue22371/issue22371"), |netlist| {
        let design = netlist.design;
        let in_schematic = (0..design.schematic.screens.len())
            .flat_map(|screen| design.screen(screen).items.iter().map(move |item| (screen, item)))
            .find_map(|(screen, item)| match item {
                SchItem::Symbol(symbol) if symbol.lib_id.item_name == "74LS00" => design.lib_symbol(screen, symbol),
                _ => None,
            })
            .expect("a 74LS00 symbol is in the schematic");
        assert!(mismatch::matches(&flattened, in_schematic));
        Ok(())
    })
    .expect("issue22371 loads");
}

#[test]
fn the_dialog_run_marks_the_first_unannotated_symbol_and_each_pair_of_equal_references_and_the_cli_run_marks_neither() {
    let annotation = |run: fn(&mut Netlist, &ErcSettings) -> Vec<Marker>| {
        with_netlist(&path("issue25086_unannotated_pins"), |netlist| {
            let settings = ErcSettings::from_project(netlist.loaded.project.as_ref());
            let markers = run(netlist, &settings);
            let codes: Vec<ErcCode> = markers.iter().map(|m| m.item.code).collect();
            Ok((count_of(&codes, ErcCode::Unannotated), count_of(&codes, ErcCode::DuplicateReference), markers.len()))
        })
        .expect("issue25086_unannotated_pins loads")
    };
    let (cli_unannotated, cli_duplicates, cli_markers) = annotation(super::run);
    let (dialog_unannotated, dialog_duplicates, dialog_markers) = annotation(|netlist, settings| super::run_dialog(netlist, settings, None, false));
    assert_eq!((cli_unannotated, cli_duplicates), (0, 0));
    assert_eq!((dialog_unannotated, dialog_duplicates), (1, 3));
    assert_eq!(dialog_markers, cli_markers + 4);
}

fn simulation_issue_markers(rule_area: Option<(&str, bool)>) -> usize {
    let rule_area = rule_area.map_or(String::new(), |(points, excluded)| {
        let excluded = if excluded { "yes" } else { "no" };
        format!(
            "(rule_area (polyline (pts {points}) (stroke (width 0) (type dash)) (fill (type none)) \
             (uuid 22222222-2222-4222-8222-222222222222)) (exclude_from_sim {excluded}))"
        )
    });
    let text = format!(
        "(kicad_sch (version 20250114) (generator \"eeschema\") (generator_version \"9.0\") \
         (uuid 11111111-1111-4111-8111-111111111111) (paper \"A4\") \
         (lib_symbols (symbol \"Device:R\" (property \"Reference\" \"R\" (at 0 0 0)) (property \"Value\" \"R\" (at 0 0 0)) \
         (symbol \"R_1_1\" (pin passive line (at 0 3.81 270) (length 1.27) (name \"~\" (effects (font (size 1.27 1.27)))) \
         (number \"1\" (effects (font (size 1.27 1.27))))) \
         (pin passive line (at 0 -3.81 90) (length 1.27) (name \"~\" (effects (font (size 1.27 1.27)))) \
         (number \"2\" (effects (font (size 1.27 1.27)))))))) \
         (symbol (lib_id \"Device:R\") (at 50.8 50.8 0) (unit 1) (exclude_from_sim no) (in_bom yes) (on_board yes) (dnp no) \
         (uuid 33333333-3333-4333-8333-333333333333) \
         (property \"Reference\" \"R1\" (at 53.34 50.8 0)) (property \"Value\" \"10k\" (at 53.34 53.34 0)) \
         (property \"Sim.Library\" \"missing.lib\" (at 50.8 50.8 0)) (property \"Sim.Name\" \"model\" (at 50.8 50.8 0)) \
         (pin \"1\" (uuid 44444444-4444-4444-8444-444444444444)) (pin \"2\" (uuid 55555555-5555-4555-8555-555555555555)) \
         (instances (project \"sim\" (path \"/11111111-1111-4111-8111-111111111111\" (reference \"R1\") (unit 1))))) \
         {rule_area} (sheet_instances (path \"/\" (page \"1\"))))"
    );
    let folder = std::env::temp_dir().join(format!("kelvin-erc-sim-rule-area-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("the test folder is made");
    let file = folder.join("sim.kicad_sch");
    std::fs::write(&file, text).expect("the schematic is written");
    let count = with_netlist(&file, |netlist| {
        let mut settings = ErcSettings::from_project(netlist.loaded.project.as_ref());
        settings.set_severity(ErcCode::SimulationModel, RPT_SEVERITY_ERROR);
        let mut tester = Erc::new(netlist, &settings);
        tester.test_sim_model_issues();
        let markers = tester.screens.into_markers(|_| None);
        Ok(markers.iter().filter(|marker| marker.item.code == ErcCode::SimulationModel).count())
    })
    .expect("the schematic loads");
    let _ = std::fs::remove_dir_all(&folder);
    count
}

#[test]
fn a_symbol_inside_a_rule_area_that_is_excluded_from_simulation_has_no_model_check() {
    let around = "(xy 40 40) (xy 60 40) (xy 60 60) (xy 40 60)";
    let elsewhere = "(xy 100 100) (xy 120 100) (xy 120 120) (xy 100 120)";
    assert_eq!(simulation_issue_markers(None), 1);
    assert_eq!(simulation_issue_markers(Some((around, false))), 1);
    assert_eq!(simulation_issue_markers(Some((elsewhere, true))), 1);
    assert_eq!(simulation_issue_markers(Some((around, true))), 0);
}

fn unresolved_variable_markers(library_text: &str) -> usize {
    let text = format!(
        "(kicad_sch (version 20250114) (generator \"eeschema\") (generator_version \"9.0\") \
         (uuid 11111111-1111-4111-8111-111111111111) (paper \"A4\") \
         (lib_symbols (symbol \"Device:R\" (property \"Reference\" \"R\" (at 0 0 0)) (property \"Value\" \"R\" (at 0 0 0)) \
         (symbol \"R_1_1\" (text \"{library_text}\" (at 1 2 0) (effects (font (size 1.27 1.27)))) \
         (pin passive line (at 0 3.81 270) (length 1.27) (name \"~\" (effects (font (size 1.27 1.27)))) \
         (number \"1\" (effects (font (size 1.27 1.27))))) \
         (pin passive line (at 0 -3.81 90) (length 1.27) (name \"~\" (effects (font (size 1.27 1.27)))) \
         (number \"2\" (effects (font (size 1.27 1.27)))))))) \
         (symbol (lib_id \"Device:R\") (at 50.8 50.8 0) (unit 1) (exclude_from_sim no) (in_bom yes) (on_board yes) (dnp no) \
         (uuid 33333333-3333-4333-8333-333333333333) \
         (property \"Reference\" \"R1\" (at 53.34 50.8 0)) (property \"Value\" \"10k\" (at 53.34 53.34 0)) \
         (pin \"1\" (uuid 44444444-4444-4444-8444-444444444444)) (pin \"2\" (uuid 55555555-5555-4555-8555-555555555555)) \
         (instances (project \"sim\" (path \"/11111111-1111-4111-8111-111111111111\" (reference \"R1\") (unit 1))))) \
         (sheet_instances (path \"/\" (page \"1\"))))"
    );
    let folder = std::env::temp_dir().join(format!("kelvin-erc-library-text-vars-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("the test folder is made");
    let file = folder.join("vars.kicad_sch");
    std::fs::write(&file, text).expect("the schematic is written");
    let count = with_netlist(&file, |netlist| {
        let settings = ErcSettings::from_project(netlist.loaded.project.as_ref());
        let mut tester = Erc::new(netlist, &settings);
        tester.test_text_vars();
        let markers = tester.screens.into_markers(|_| None);
        Ok(markers.iter().filter(|marker| marker.item.code == ErcCode::UnresolvedVariable).count())
    })
    .expect("the schematic loads");
    let _ = std::fs::remove_dir_all(&folder);
    count
}

#[test]
fn a_text_inside_a_library_symbol_with_an_unknown_variable_is_unresolved() {
    assert_eq!(unresolved_variable_markers("plain text"), 0);
    assert_eq!(unresolved_variable_markers("${VALUE}"), 0);
    assert_eq!(unresolved_variable_markers("${NO_SUCH_FIELD}"), 1);
}

#[test]
fn erc_show_all_errors_marks_every_power_input_pin_of_an_undriven_power_net() {
    let configure = |s: &mut ErcSettings| {
        s.set_severity(ErcCode::Unannotated, RPT_SEVERITY_IGNORE);
        s.set_severity(ErcCode::PowerpinNotDriven, RPT_SEVERITY_ERROR);
    };
    let marked = |all: bool| {
        erc("issue24328/issue24328", configure, |t| {
            t.show_all_errors = all;
            t.run_graph_erc();
            t.test_pin_to_pin();
        }, |netlist, settings, markers| {
            report::provider(netlist, settings, markers, SHOWN).0.into_iter().map(|m| &markers[m]).filter(|m| m.item.code == ErcCode::PowerpinNotDriven).map(|m| m.position).collect::<Vec<_>>()
        })
    };
    let (first_only, every) = (marked(false), marked(true));
    assert_eq!((first_only.len(), every.len()), (1, 4));
    assert!(every.contains(&first_only[0]), "the marker of the default run is one of the markers of the run that shows all");
}

#[test]
fn erc_and_drc_take_libraries_from_a_chained_global_table() {
    use super::library::{Libraries, SymbolLookup};
    use crate::pcb::drc::library_parity::{FootprintLibraries, Lookup};

    let folder = std::env::temp_dir().join(format!("kelvin-chained-global-table-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let (settings, stock, project) = (folder.join("settings"), folder.join("stock"), folder.join("project"));
    for made in [&settings, &stock.join("S.pretty"), &project] {
        std::fs::create_dir_all(made).unwrap();
    }
    let table = |kind: &str, name: &str, row_type: &str, uri: &str| format!("({kind} (version 7) (lib (name \"{name}\") (type \"{row_type}\") (uri \"{uri}\") (options \"\") (descr \"\")))\n");
    for (kind, file, library) in [("sym_lib_table", "sym-lib-table", "S.kicad_sym"), ("fp_lib_table", "fp-lib-table", "S.pretty")] {
        std::fs::write(stock.join(file), table(kind, "S", "KiCad", &stock.join(library).to_string_lossy().replace('\\', "/"))).unwrap();
        std::fs::write(settings.join(file), table(kind, "KiCad", "Table", &stock.join(file).to_string_lossy().replace('\\', "/"))).unwrap();
    }
    std::fs::write(stock.join("S.kicad_sym"), "(kicad_symbol_lib (version 20251024) (generator \"kicad_symbol_editor\") (symbol \"X\"))\n").unwrap();

    let found = Libraries::with_settings(&project, true, Some(&settings)).find_symbol("S", "X");
    assert!(matches!(found, SymbolLookup::Found(_)), "ERC finds a symbol of the chained table");
    let found = FootprintLibraries::with_settings(&project, Some(&settings)).lookup("S");
    assert!(matches!(found, Lookup::Loaded(ref dir) if *dir == stock.join("S.pretty")), "DRC finds the footprint library of the chained table");
    let _ = std::fs::remove_dir_all(&folder);
}
