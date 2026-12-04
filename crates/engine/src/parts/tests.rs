use std::path::PathBuf;

use super::create::{create_part, parse_spec};
use super::import::ImportOptions;
use super::{Fetcher, LIBRARY_NICKNAME, PartError, PartLibrary, PartNumber, import_part, search};
use crate::pcb::item::Drawing;
use crate::pcb::layer::F_FAB;
use crate::pcb::shape::ShapeType as BoardShapeKind;
use crate::pcb::{parse_footprint, write_footprint};
use crate::sch::lib_symbol::{LibItem, PinType};
use crate::sch::shape::ShapeKind;
use crate::sch::{parse_symbol_lib, write_symbol_lib};

macro_rules! recorded {
    ($number:literal) => {
        (
            $number,
            include_bytes!(concat!("fixtures/component/", $number, ".json")).as_slice(),
            include_bytes!(concat!("fixtures/data/", $number, ".json")).as_slice(),
        )
    };
}

const RECORDED: [(&str, &[u8], &[u8]); 5] =
    [recorded!("C25804"), recorded!("C529356"), recorded!("C165948"), recorded!("C20917"), recorded!("C2286")];
const CUBE: &str = include_str!("../pcb/model3d/step/cube.step");
const RESISTOR_MODEL: &str = "6bd5cd867e9542ebae21caaf5d2d4c4d";

struct Bench {
    root: PathBuf,
    fetcher: Fetcher,
    library: PartLibrary,
}

impl Bench {
    fn new(name: &str) -> Bench {
        crate::offline::forbid_network();
        let root = std::env::temp_dir().join(format!("kelvin-parts-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for folder in ["cache/component", "cache/data", "cache/model", "project"] {
            std::fs::create_dir_all(root.join(folder)).unwrap();
        }
        for (number, component, data) in RECORDED {
            std::fs::write(root.join(format!("cache/component/{number}.json")), component).unwrap();
            std::fs::write(root.join(format!("cache/data/{number}.json")), data).unwrap();
        }
        std::fs::write(root.join(format!("cache/model/{RESISTOR_MODEL}.step")), CUBE).unwrap();
        std::fs::write(root.join("project/board.kicad_pro"), "{}\n").unwrap();
        let fetcher = Fetcher::new(root.join("cache"));
        let library = PartLibrary::open(&root.join("project")).unwrap();
        Bench { root, fetcher, library }
    }

    fn import(&self, number: &str) -> super::ImportReport {
        import_part(&self.fetcher, &self.library, &PartNumber::parse(number).unwrap(), ImportOptions::default()).unwrap()
    }

    fn pins(&self, symbol_id: &str) -> Vec<(String, String, PinType)> {
        let name = symbol_id.split_once(':').unwrap().1;
        let library = self.library.symbols().unwrap();
        let mut pins: Vec<(String, String, PinType)> = library
            .symbol(name)
            .unwrap()
            .items
            .iter()
            .filter_map(|item| match item {
                LibItem::Pin(pin) => Some((pin.number.clone(), pin.name.clone(), pin.kind)),
                _ => None,
            })
            .collect();
        pins.sort_by(|a, b| crate::sch::lib_symbol::str_num_cmp(&a.0, &b.0));
        pins
    }

    fn named(&self, symbol_id: &str) -> String {
        self.pins(symbol_id).iter().map(|(number, name, _)| format!("{number}={name}")).collect::<Vec<_>>().join(" ")
    }

    fn pad_centres(&self, footprint_id: &str) -> Vec<(String, f64, f64)> {
        let footprint = self.library.footprint(footprint_id.split_once(':').unwrap().1).unwrap();
        super::footprint::numbered_pads(&footprint)
            .map(|pad| (pad.number.clone(), (f64::from(pad.pos.x) / 1e4).round() / 100.0, (f64::from(pad.pos.y) / 1e4).round() / 100.0))
            .collect()
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

const STM32G431_UFQFPN48: &str = "VBAT PC13 PC14-OSC32_IN PC15-OSC32_OUT PF0-OSC_IN PF1-OSC_OUT PG10-NRST PA0 PA1 PA2 PA3 PA4 \
PA5 PA6 PA7 PC4 PB0 PB1 PB2 VREF+ VDDA PB10 VDD PB11 PB12 PB13 PB14 PB15 PC6 PA8 PA9 PA10 PA11 PA12 VDD PA13 \
PA14 PA15 PC10 PC11 PB3 PB4 PB5 PB6 PB7 PB8-BOOT0 PB9 VDD VSS";

#[test]
fn recorded_parts_import_with_the_datasheet_pinout_and_pass_both_checkers() {
    let bench = Bench::new("import");
    let mcu: String = STM32G431_UFQFPN48.split_whitespace().enumerate().map(|(index, name)| format!("{}={name}", index + 1)).collect::<Vec<_>>().join(" ");
    let expected = [
        ("C25804", "1=1 2=2"),
        ("C529356", mcu.as_str()),
        (
            "C165948",
            "1=EH 2=EH 3=EH 4=EH A1B12=GND A4B9=VBUS A5=CC1 A6=DP1 A7=DN1 A8=SBU1 B1A12=GND B4A9=VBUS B5=CC2 B6=DP2 B7=DN2 B8=SBU2",
        ),
        ("C20917", "1=G 2=S 3=D"),
        ("C2286", "1=A 2=K"),
    ];
    for (number, pins) in expected {
        let report = bench.import(number);
        assert!(report.verification.clean(), "{number}: {:?}", report.verification);
        assert_eq!(bench.named(&report.symbol_id), pins, "{number}");
        assert_eq!(report.data.as_ref().map(|data| data.number.as_str()), Some(number));
        let again = bench.import(number);
        assert!(again.already_present, "{number}");
        assert_eq!(again.symbol_id, report.symbol_id);
        assert_eq!(again.footprint_id, report.footprint_id);
        let footprint = bench.library.footprint(report.footprint_id.split_once(':').unwrap().1).unwrap();
        let speck = |drawing: &Drawing| matches!(drawing, Drawing::Shape(shape) if shape.layer == F_FAB && shape.base.shape == BoardShapeKind::Circle && (shape.base.end.x - shape.base.start.x).abs() < 100_000);
        assert!(!footprint.drawings.iter().any(speck), "{number}: the source's hidden pin 1 speck is not a drawing");
        assert!(again.written.iter().all(|path| !path.ends_with("kelvin-parts.kicad_sym")), "{number}: {:?}", again.written);
    }

    let mcu_name = "STM32G431CBU6";
    let drawing = bench.library.symbols().unwrap();
    let marks = drawing.symbol(mcu_name).unwrap().items.iter().filter(|item| matches!(item, LibItem::Shape(shape) if shape.kind == ShapeKind::Circle)).count();
    assert_eq!(marks, 0, "the source's pin 1 dot is not part of a KiCad symbol");
    for (name, numbered) in [("0603WAF1002T5E", false), ("AO3400A", true), ("TYPE-C-31-M-12", true), (mcu_name, true)] {
        assert_eq!(drawing.symbol(name).unwrap().show_pin_numbers, numbered, "{name}");
    }
    let written = std::fs::read_to_string(bench.library.symbol_file()).unwrap();
    assert!(!written.contains('\u{2103}'), "KiCad's stroke font has no degree Celsius sign");
    let supplies = bench.pins(&format!("{LIBRARY_NICKNAME}:{mcu_name}"));
    for number in ["1", "21", "23", "35", "48", "49"] {
        let pin = supplies.iter().find(|(found, ..)| found == number).unwrap();
        assert_eq!(pin.2, PinType::PowerIn, "{} {}", pin.0, pin.1);
    }

    let shared = bench.library.footprint_dir().join("R0603.kicad_mod");
    let unmarked = std::fs::read_to_string(&shared).unwrap().replace(" C25804", "");
    std::fs::write(&shared, unmarked).unwrap();
    bench.import("C25804");
    assert!(bench.library.footprint("R0603").unwrap().keywords.contains("C25804"), "a shared footprint learns each number that uses it");

    let symbols = std::fs::read_to_string(bench.library.symbol_file()).unwrap();
    assert_eq!(write_symbol_lib(&parse_symbol_lib(&symbols).unwrap()), symbols);
    let mut footprints = 0;
    for entry in std::fs::read_dir(bench.library.footprint_dir()).unwrap() {
        let text = std::fs::read_to_string(entry.unwrap().path()).unwrap();
        assert_eq!(write_footprint(&parse_footprint(&text).unwrap()), text);
        footprints += 1;
    }
    assert_eq!(footprints, 5);
    for table in ["sym-lib-table", "fp-lib-table"] {
        let text = std::fs::read_to_string(bench.library.project_dir.join(table)).unwrap();
        assert_eq!(text.matches(&format!("(name \"{LIBRARY_NICKNAME}\")")).count(), 1, "{text}");
    }
}

#[test]
fn imported_pads_sit_where_the_datasheets_put_them() {
    let bench = Bench::new("pads");
    let led = bench.import("C2286");
    assert_eq!(bench.pad_centres(&led.footprint_id), [("1".to_string(), 0.75, 0.0), ("2".to_string(), -0.75, 0.0)]);
    let usb = bench.import("C165948");
    let row: Vec<(String, f64)> = bench.pad_centres(&usb.footprint_id).into_iter().filter(|(number, ..)| number.starts_with(['A', 'B'])).map(|(number, x, _)| (number, x)).collect();
    let datasheet = [("A1B12", -3.2), ("A4B9", -2.4), ("B8", -1.75), ("A5", -1.25), ("B7", -0.75), ("A6", -0.25), ("A7", 0.25), ("B6", 0.75), ("A8", 1.25), ("B5", 1.75), ("B4A9", 2.4), ("B1A12", 3.2)];
    for (number, x) in datasheet {
        let found = row.iter().find(|(other, _)| other == number).unwrap_or_else(|| panic!("pad {number}"));
        assert!((found.1 - x).abs() < 0.015, "pad {number} at {} not {x}", found.1);
    }
    let mcu = bench.import("C529356");
    assert_eq!(mcu.verification.pads, 49);
}

#[test]
fn a_model_is_stored_beside_the_library_and_a_missing_one_is_a_note() {
    let bench = Bench::new("model");
    let with = bench.import("C25804");
    let uri = with.model.expect("the cached model is attached");
    assert!(uri.starts_with("${KIPRJMOD}/libs/kelvin-parts.3dshapes/"), "{uri}");
    assert!(bench.library.model_dir().join(uri.rsplit('/').next().unwrap()).is_file());
    let without = bench.import("C2286");
    assert_eq!(without.model, None);
    assert!(without.notes.iter().any(|note| note.contains("not in the part cache")), "{:?}", without.notes);
}

#[test]
fn failures_name_the_part_and_write_nothing() {
    let bench = Bench::new("failures");
    let import = |number: &str| import_part(&bench.fetcher, &bench.library, &PartNumber::parse(number).unwrap(), ImportOptions::default()).unwrap_err();
    assert!(matches!(import("C999999"), PartError::Offline { .. }));
    std::fs::write(bench.root.join("cache/component/C404.json"), br#"{"success":false,"code":404,"message":"Component not found"}"#).unwrap();
    assert_eq!(import("C404"), PartError::NotFound("C404".to_string()));
    std::fs::write(bench.root.join("cache/component/C500.json"), b"<html>busy</html>").unwrap();
    assert!(matches!(import("C500"), PartError::BadResponse { .. }));
    assert!(!bench.library.symbol_file().exists());
    assert!(matches!(search(&bench.fetcher, "never searched", 5), Err(PartError::Offline { .. })));
    for bad in ["", "25804", "C", "CX1", "C0603", "C25804; rm"] {
        assert!(matches!(PartNumber::parse(bad), Err(PartError::BadNumber(_))), "{bad:?}");
    }
    assert_eq!(PartNumber::parse(" https://www.lcsc.com/product-detail/C25804.html?s=1 ").unwrap().as_str(), "C25804");
}

fn spec(package: &str, pins: &[(&str, &str, &str)]) -> String {
    let pins: Vec<String> = pins.iter().map(|(number, name, kind)| format!(r#"{{"number":"{number}","name":"{name}","type":"{kind}"}}"#)).collect();
    format!(r#"{{"mpn":"TEST-1","package":{package},"pins":[{}]}}"#, pins.join(","))
}

const SOT: &str = r#"{"type":"sot","pins":3,"pitch":0.95,"span":[2.1,2.64],"body":[1.3,2.9],"lead_length":[0.3,0.6],"lead_width":[0.3,0.5]}"#;

#[test]
fn a_created_part_passes_both_checkers_and_round_trips() {
    let bench = Bench::new("create");
    let text = spec(SOT, &[("1", "GND", "power_in"), ("2", "VOUT", "power_out"), ("3", "VIN", "power_in")]);
    let report = create_part(&bench.library, &parse_spec(&text).unwrap(), false).unwrap();
    assert!(report.verification.clean(), "{:?}", report.verification);
    assert_eq!(report.footprint_id, "kelvin-parts:SOT-23");
    assert_eq!(bench.pad_centres(&report.footprint_id), [("1".to_string(), -0.94, -0.95), ("2".to_string(), -0.94, 0.95), ("3".to_string(), 0.94, 0.0)]);

    let symbols = std::fs::read_to_string(bench.library.symbol_file()).unwrap();
    assert_eq!(write_symbol_lib(&parse_symbol_lib(&symbols).unwrap()), symbols);

    let again = create_part(&bench.library, &parse_spec(&text).unwrap(), false).unwrap_err();
    assert!(again.to_string().contains("--replace"), "{again}");
    let wider = text.replace("[2.1,2.64]", "[2.7,3.0]");
    let replaced = create_part(&bench.library, &parse_spec(&wider).unwrap(), true).unwrap();
    assert_eq!(replaced.footprint_id, "kelvin-parts:SOT-23");
    assert_eq!(std::fs::read_dir(bench.library.footprint_dir()).unwrap().count(), 1);
}

#[test]
fn the_example_spec_of_the_help_makes_a_clean_part() {
    let bench = Bench::new("example");
    let report = create_part(&bench.library, &parse_spec(super::create::EXAMPLE_SPEC).unwrap(), false).unwrap();
    assert!(report.verification.clean(), "{:?}", report.verification);
    assert_eq!(report.footprint_id, "kelvin-parts:SOIC-8_3.91x4.9mm_P1.27mm");
}

#[test]
fn a_spec_that_disagrees_with_its_package_is_refused_by_name() {
    let bench = Bench::new("refuse");
    let refused = |text: String| parse_spec(&text).and_then(|spec| create_part(&bench.library, &spec, false)).unwrap_err().to_string();
    let missing = refused(spec(SOT, &[("1", "A", "passive"), ("2", "B", "passive")]));
    assert!(missing.contains("pads 3 have no pin"), "{missing}");
    let extra = refused(spec(SOT, &[("1", "A", "passive"), ("2", "B", "passive"), ("3", "C", "passive"), ("4", "D", "passive")]));
    assert!(extra.contains("pins 4 have no pad"), "{extra}");
    let twice = refused(spec(SOT, &[("1", "A", "passive"), ("1", "B", "passive"), ("3", "C", "passive")]));
    assert!(twice.contains("appear twice: 1"), "{twice}");
    let kind = refused(spec(SOT, &[("1", "A", "power"), ("2", "B", "passive"), ("3", "C", "passive")]));
    assert!(kind.contains("power_in"), "{kind}");
    let unknown = refused(spec(SOT, &[("1", "A", "passive")]).replace("\"mpn\"", "\"mnp\""));
    assert!(unknown.contains("mnp"), "{unknown}");
    assert!(!bench.library.symbol_file().exists());
}
