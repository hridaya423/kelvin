use std::path::{Path, PathBuf};

use crate::sch::screen::{SchItem, Screen};

use super::schematic::load_screen;
use super::schematic_write::{save_schematic_file, write_schematic};

const SAMPLE: &str = "EESchema Schematic File Version 4\nEELAYER 30 0\nEELAYER END\n$Descr A4 11693 8268\nencoding utf-8\nSheet 1 1\nTitle \"A \\\"quoted\\\" title\"\nDate \"2020-01-02\"\nRev \"B\"\nComp \"Acme\"\nComment1 \"first\"\nComment2 \"\"\nComment3 \"\"\nComment4 \"\"\nComment5 \"\"\nComment6 \"\"\nComment7 \"\"\nComment8 \"\"\nComment9 \"last\"\n$EndDescr\n$Comp\nL Device:R R1\nU 1 1 5A1B2C3D\nP 4000 3000\nF 0 \"R1\" H 4070 3046 50  0000 L CNN\nF 1 \"10k\" H 4070 2955 50  0000 L CNN\nF 2 \"\" V 3930 3000 50  0001 C CNN\nF 3 \"~\" H 4000 3000 50  0001 C CNN\n\t1    4000 3000\n\t1    0    0    -1  \n$EndComp\n$Sheet\nS 5000 1000 1500 1000\nU 5A1B2C3E\nF0 \"Power\" 60\nF1 \"power.sch\" 60\nF2 \"VIN\" I L 5000 1200 60\nF3 \"OUT\" O R 6500 1500 60\n$EndSheet\nConnection ~ 4000 2500\nNoConn ~ 4500 2500\nWire Wire Line\n\t4000 2500 4000 2800\nWire Bus Line\n\t3000 2000 3500 2000\nWire Notes Line width 20 style dashed\n\t1000 1000 2000 1000\nEntry Wire Line\n\t3500 2000 3600 2100\nText Notes 1000 5000 0 60 Italic 0\nline one\\nline two\nText Label 2000 6000 0 60 ~ 0\nNET1\nText GLabel 2500 6500 2 60 BiDi ~ 0\nGNET\nText HLabel 3000 7000 1 60 Input ~ 0\nHNET\n$EndSCHEMATC\n";

fn scratch(name: &str) -> PathBuf {
    let directory = std::env::temp_dir().join(format!("kelvin-legacy-sch-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();
    directory
}

#[test]
fn a_legacy_schematic_is_written_in_the_order_and_the_layout_of_kicad() {
    let screen = load_screen(SAMPLE.as_bytes(), None).unwrap();
    let written = write_schematic(&screen, 1, 1);
    let expected = "EESchema Schematic File Version 5\nEELAYER 52 0\nEELAYER END\n$Descr A4 11693 8268\nencoding utf-8\nSheet 1 1\nTitle \"A \\\"quoted\\\" title\"\nDate \"2020-01-02\"\nRev \"B\"\nComp \"Acme\"\nComment1 \"first\"\nComment2 \"\"\nComment3 \"\"\nComment4 \"\"\nComment5 \"\"\nComment6 \"\"\nComment7 \"\"\nComment8 \"\"\nComment9 \"last\"\n$EndDescr\nText Notes 1000 5000 0    60   Italic 0\nline one\\nline two\nConnection ~ 4000 2500\nNoConn ~ 4500 2500\nEntry Wire Line\n\t3500 2000 3600 2100\nWire Notes Line width 20 style dash\n\t1000 1000 2000 1000\nWire Bus Line\n\t3000 2000 3500 2000\nWire Wire Line\n\t4000 2500 4000 2800\nText Label 2000 6000 0    60   ~ 0\nNET1\nText GLabel 2500 6500 2    60   BiDi ~ 0\nGNET\nText HLabel 3000 7000 1    60   Input ~ 0\nHNET\n";
    assert!(written.starts_with(expected), "{written}");
    assert!(written.contains("$Comp\nL Device:R R1\nU 1 1 5A1B2C3D\nP 4000 3000\nF 0 \"R1\" H 4070 2954 50  0000 L CNN\nF 1 \"10k\" H 4070 3045 50  0000 L CNN\n"), "{written}");
    assert!(written.contains("F 3 \"~\" H 4000 3000 50  0001 C CNN\nF 4 \"\" H 4000 3000 50  0000 C CNN\n"), "{written}");
    assert!(written.contains("\t1    4000 3000\n\t1    0    0    1   \n$EndComp\n"), "{written}");
    assert!(written.contains("$Sheet\nS 5000 1000 1500 1000\nU 5A1B2C3E\nF0 \"Power\" 60\nF1 \"power.sch\" 60\nF2 \"VIN\" I L 5000 1200 60 \nF3 \"OUT\" O R 6500 1500 60 \n$EndSheet\n"), "{written}");
    assert!(written.ends_with("$EndSCHEMATC\n"));
}

fn description(screen: &Screen) -> Vec<String> {
    let mut lines: Vec<String> = screen
        .items
        .iter()
        .map(|item| match item {
            SchItem::Symbol(symbol) => format!("symbol {} {:?} {} {}", symbol.lib_id.format(), symbol.position, symbol.unit, symbol.body_style),
            SchItem::Sheet(sheet) => {
                let pins: Vec<String> = sheet.pins.iter().map(|pin| format!("{} {:?} {:?} {:?}", pin.text.text, pin.shape, pin.side, pin.text.pos)).collect();
                format!("sheet {:?} {:?} {:?} {pins:?}", sheet.position, sheet.size, sheet.fields.iter().map(|f| f.text.text.clone()).collect::<Vec<_>>())
            }
            SchItem::Line(line) => format!("line {:?} {:?} {:?} {:?}", line.layer, line.start, line.end, line.stroke),
            SchItem::Junction(junction) => format!("junction {:?}", junction.position),
            SchItem::NoConnect(no_connect) => format!("noconnect {:?}", no_connect.position),
            SchItem::BusEntry(entry) => format!("entry {:?} {:?}", entry.position, entry.size),
            SchItem::Text(note) => format!("note {:?} {} {:?}", note.text.pos, note.text.text, note.text.size),
            SchItem::Label(label) => format!("label {:?} {:?} {} {:?} {:?} {}", label.kind, label.shape, label.text.text, label.text.pos, label.text.size, label.text.angle),
            SchItem::Bitmap(bitmap) => format!("bitmap {:?} {} {}", bitmap.position, bitmap.scale, bitmap.data.len()),
            _ => String::new(),
        })
        .collect();
    lines.sort();
    lines
}

fn schematics(root: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(root) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            schematics(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "sch") {
            found.push(path);
        }
    }
}

#[test]
fn every_legacy_schematic_of_the_corpus_reads_again_as_it_was_written() {
    let reference = PathBuf::from(std::env::var("KELVIN_REF").unwrap_or_else(|_| "D:/kelvin/ref".to_owned())).join("kicad");
    let mut found = Vec::new();
    schematics(&reference, &mut found);
    found.sort();
    let kept = std::env::var("KELVIN_LEGACY_SCH_OUT").ok().map(PathBuf::from);
    let directory = kept.clone().unwrap_or_else(|| scratch("corpus"));
    std::fs::create_dir_all(&directory).unwrap();
    let (mut equal, mut different) = (0, Vec::new());
    for (index, path) in found.iter().enumerate() {
        let Ok(bytes) = std::fs::read(path) else { continue };
        if !bytes.starts_with(b"EESchema Schematic File Version") {
            continue;
        }
        let Ok(screen) = load_screen(&bytes, None) else { continue };
        let copy = directory.join(format!("{index}-{}", path.file_name().unwrap().to_string_lossy()));
        save_schematic_file(&copy, &screen).unwrap();
        if kept.is_some() {
            use std::io::Write;
            writeln!(std::fs::OpenOptions::new().create(true).append(true).open(directory.join("index.txt")).unwrap(), "{}\t{}", copy.display(), path.display()).unwrap();
        }
        let again = load_screen(&std::fs::read(&copy).unwrap(), None).unwrap();
        if description(&screen) == description(&again) {
            equal += 1;
        } else {
            let (a, b) = (description(&screen), description(&again));
            let at = a.iter().zip(&b).position(|(x, y)| x != y).unwrap_or(0);
            different.push(format!("{}: {:?} against {:?}", path.display(), a.get(at), b.get(at)));
        }
    }
    if kept.is_none() {
        let _ = std::fs::remove_dir_all(&directory);
    }
    eprintln!("legacy schematic writer: {equal} equal, {} different", different.len());
    assert!(equal > 0);
    assert!(different.is_empty(), "{different:#?}");
}
