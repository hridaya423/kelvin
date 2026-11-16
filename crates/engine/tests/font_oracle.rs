use std::fs;
use std::path::PathBuf;
use std::process::Command;

use kelvin_engine::font::strings::unescape_string;
use kelvin_engine::font::{Angle, HAlign, Metrics, TextAttributes, TextItem, VAlign};
use kelvin_engine::geom::V2;

const CELL_NM: i64 = 100_000_000;

#[derive(Clone)]
struct Case {
    text: &'static str,
    size: (f64, f64),
    thickness: f64,
    halign: &'static str,
    valign: &'static str,
    angle: f64,
    mirror: bool,
    italic: bool,
    bold: bool,
    spacing: f64,
    face: &'static str,
}

impl Default for Case {
    fn default() -> Case {
        Case { text: "Hello", size: (1.0, 1.0), thickness: 0.15, halign: "center", valign: "center", angle: 0.0, mirror: false, italic: false, bold: false, spacing: 1.0, face: "" }
    }
}

const MULTILINE: &str = "Line one\nSecond line\n\nFourth";

fn cases() -> Vec<Case> {
    let base = Case::default();
    let mut cases = vec![
        Case { text: "AB", halign: "left", valign: "bottom", ..base.clone() },
        Case { text: "The quick brown fox jumps over the lazy dog 0123456789", ..base.clone() },
        Case { text: "!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~", ..base.clone() },
        Case { text: "gjpqy Typical descenders", valign: "top", halign: "left", ..base.clone() },
        Case { text: "R1", size: (1.5, 1.5), thickness: 0.3, ..base.clone() },
        Case { text: "Wide and short", size: (2.0, 0.8), thickness: 0.1, ..base.clone() },
        Case { text: "Tall", size: (0.7, 2.54), thickness: 0.0, ..base.clone() },
        Case { text: "Auto thickness", size: (1.27, 1.27), thickness: 0.0, ..base.clone() },
        Case { text: "Bold auto", size: (1.27, 1.27), thickness: 0.0, bold: true, ..base.clone() },
        Case { text: "Bold fixed", bold: true, ..base.clone() },
        Case { text: "Italic text", italic: true, ..base.clone() },
        Case { text: "Bold italic", italic: true, bold: true, thickness: 0.0, ..base.clone() },
        Case { text: "Mirrored", mirror: true, ..base.clone() },
        Case { text: "Mirrored left", mirror: true, halign: "left", ..base.clone() },
        Case { text: "Mirrored right", mirror: true, halign: "right", ..base.clone() },
        Case { text: "~{RESET} bar", ..base.clone() },
        Case { text: "a~{b}c~{de}f", halign: "left", ..base.clone() },
        Case { text: "x^{2} + y_{n} = z", ..base.clone() },
        Case { text: "H_{2}O and E=mc^{2}", halign: "right", ..base.clone() },
        Case { text: "~{A_{1}} ^{up~{bar}} _{dn^{x}}", ..base.clone() },
        Case { text: "Unclosed ~{bar and ^{sup", ..base.clone() },
        Case { text: "Empty ~{} markup _{} here", ..base.clone() },
        Case { text: "http://kicad.org link", ..base.clone() },
        Case { text: "Esc {dblquote}quoted{dblquote} {slash} {brace}x", ..base.clone() },
        Case { text: "Tab\tseparated\tcolumns", halign: "left", ..base.clone() },
        Case { text: "Mixed  double  spaces", ..base.clone() },
        Case { text: "\u{b5}\u{3a9}\u{b0}\u{b1}\u{c4}\u{d6}\u{dc}\u{df} \u{e9}\u{e0}\u{e7} \u{2211}\u{2192}\u{221e}", ..base.clone() },
        Case { text: "\u{41f}\u{440}\u{438}\u{432}\u{435}\u{442} \u{3b1}\u{3b2}\u{3b3} \u{65e5}\u{672c}\u{8a9e}", ..base.clone() },
        Case { text: "Beyond table \u{ffee} \u{fffd}", ..base.clone() },
        Case { text: MULTILINE, ..base.clone() },
        Case { text: MULTILINE, halign: "left", valign: "top", ..base.clone() },
        Case { text: MULTILINE, halign: "right", valign: "bottom", spacing: 1.5, ..base.clone() },
        Case { text: MULTILINE, halign: "center", valign: "top", spacing: 0.8, italic: true, ..base.clone() },
        Case { text: "Two\nlines ~{bar}", mirror: true, ..base.clone() },
        Case { text: "Line~{ a\nb }bar", ..base.clone() },
    ];
    for halign in ["left", "center", "right"] {
        for valign in ["top", "center", "bottom"] {
            cases.push(Case { text: "Just Gy", halign, valign, size: (1.2, 1.2), ..base.clone() });
        }
    }
    for angle in [90.0, 180.0, 270.0, 45.0, 17.5, 33.3, 359.5, 450.0, -90.0, -30.0] {
        cases.push(Case { text: "Rotated gy", angle, halign: "left", valign: "bottom", ..base.clone() });
        cases.push(Case { text: "Rot mirror\ntwo", angle, mirror: true, halign: "right", valign: "top", ..base.clone() });
    }
    cases.push(Case { text: "Rot italic ~{x}^{2}", angle: 30.0, italic: true, ..base.clone() });
    cases.push(Case { text: MULTILINE, angle: 60.0, halign: "right", valign: "center", spacing: 1.3, ..base.clone() });
    cases
}

fn sexpr_string(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

const BOARD_HEAD: &str = r#"(kicad_pcb
	(version 20260206)
	(generator "pcbnew")
	(generator_version "10.0")
	(general
		(thickness 1.6)
		(legacy_teardrops no)
	)
	(paper "A3")
	(layers
		(0 "F.Cu" signal)
		(2 "B.Cu" signal)
		(5 "F.SilkS" user "F.Silkscreen")
		(7 "B.SilkS" user "B.Silkscreen")
		(25 "Edge.Cuts" user)
	)
	(setup
		(pad_to_mask_clearance 0)
	)
	(net 0 "")
"#;

fn mm_to_nm(mm: f64) -> i32 {
    (mm * 1e6).round() as i32
}

fn cell_center_nm(index: usize) -> (i32, i32) {
    let (column, row) = ((index % 5) as i32, (index / 5) as i32);
    (50_000_000 + 100_000_000 * column, 50_000_000 + 100_000_000 * row)
}

fn board_for(cases: &[Case]) -> String {
    let mut board = String::from(BOARD_HEAD);
    for (index, case) in cases.iter().enumerate() {
        let (x, y) = cell_center_nm(index);
        let mut justify_items = Vec::new();
        if case.halign != "center" {
            justify_items.push(case.halign);
        }
        if case.valign != "center" {
            justify_items.push(case.valign);
        }
        if case.mirror {
            justify_items.push("mirror");
        }
        let justify = if justify_items.is_empty() { String::new() } else { format!("(justify {})", justify_items.join(" ")) };
        let face = if case.face.is_empty() { String::new() } else { format!("(face {})", sexpr_string(case.face)) };
        board.push_str(&format!(
            "\t(gr_text {} (at {} {} {}) (layer \"F.SilkS\") (uuid \"00000000-0000-0000-0000-{:012}\") (effects (font {face} (size {} {}) (thickness {}){}{}{}) {justify}))\n",
            sexpr_string(case.text),
            x as f64 / 1e6,
            y as f64 / 1e6,
            case.angle,
            index,
            case.size.1,
            case.size.0,
            case.thickness,
            if case.bold { " (bold yes)" } else { "" },
            if case.italic { " (italic yes)" } else { "" },
            if case.spacing != 1.0 { format!(" (line_spacing {})", case.spacing) } else { String::new() },
        ));
    }
    board.push_str(")\n");
    board
}

type Segment = ((i64, i64), (i64, i64));

fn parse_gerber(gerber: &str) -> Vec<Segment> {
    let mut segments = Vec::new();
    let (mut x, mut y) = (0_i64, 0_i64);
    let mut position = (0_i64, 0_i64);
    for line in gerber.lines() {
        let Some(body) = line.strip_suffix("D01*").map(|b| (b, true)).or_else(|| line.strip_suffix("D02*").map(|b| (b, false))) else {
            continue;
        };
        let (coordinates, draws) = body;
        if let Some(rest) = coordinates.strip_prefix('X') {
            let (x_text, y_text) = match rest.split_once('Y') {
                Some((x_text, y_text)) => (Some(x_text), Some(y_text)),
                None => (Some(rest), None),
            };
            if let Some(x_text) = x_text {
                x = x_text.parse().expect("gerber x");
            }
            if let Some(y_text) = y_text {
                y = y_text.parse().expect("gerber y");
            }
        } else if let Some(y_text) = coordinates.strip_prefix('Y') {
            y = y_text.parse().expect("gerber y");
        }
        if draws {
            segments.push((position, (x, y)));
        }
        position = (x, y);
    }
    segments
}

fn cell_of(point: (i64, i64)) -> usize {
    let column = point.0.div_euclid(CELL_NM);
    let row = (-point.1).div_euclid(CELL_NM);
    (row * 5 + column) as usize
}

fn item_for(case: &Case, index: usize) -> TextItem {
    let (x, y) = cell_center_nm(index);
    let halign = match case.halign {
        "left" => HAlign::Left,
        "right" => HAlign::Right,
        _ => HAlign::Center,
    };
    let valign = match case.valign {
        "top" => VAlign::Top,
        "bottom" => VAlign::Bottom,
        _ => VAlign::Center,
    };
    TextItem {
        shown_text: unescape_string(case.text),
        draw_pos: V2::new(x, y),
        attributes: TextAttributes {
            font_name: case.face.to_string(),
            halign,
            valign,
            angle: Angle::from_degrees(case.angle),
            line_spacing: case.spacing,
            stroke_width: mm_to_nm(case.thickness),
            italic: case.italic,
            bold: case.bold,
            mirrored: case.mirror,
            size: V2::new(mm_to_nm(case.size.0), mm_to_nm(case.size.1)),
            ..TextAttributes::default()
        },
    }
}

fn work_dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create work directory");
    dir
}

struct Outcome {
    compared: usize,
    max_difference: i64,
    failures: Vec<String>,
}

fn compare_cases(cases: &[Case], name: &str) -> Option<Outcome> {
    let cli = std::env::var("KICAD_CLI").ok()?;
    let dir = work_dir(name);
    let board_path = dir.join("test.kicad_pcb");
    fs::write(&board_path, board_for(cases)).expect("write board");
    let output = Command::new(cli)
        .args(["pcb", "export", "gerbers", "--layers", "F.SilkS", "--no-protel-ext", "--no-x2", "--output"])
        .arg(dir.join("gerber"))
        .arg(&board_path)
        .output()
        .expect("run kicad-cli");
    assert!(output.status.success(), "kicad-cli failed: {}", String::from_utf8_lossy(&output.stderr));
    let gerber = fs::read_to_string(dir.join("gerber").join("test-F_Silkscreen.gbr")).expect("read gerber");
    let mut by_cell: Vec<Vec<Segment>> = vec![Vec::new(); cases.len()];
    for segment in parse_gerber(&gerber) {
        let cell = cell_of(segment.0);
        by_cell[cell].push(segment);
    }
    let metrics = Metrics::DEFAULT;
    let mut outcome = Outcome { compared: 0, max_difference: 0, failures: Vec::new() };
    for (index, case) in cases.iter().enumerate() {
        let ours: Vec<Segment> = item_for(case, index)
            .plot_glyphs(&metrics)
            .iter()
            .flat_map(|glyph| glyph.stroke_segments())
            .map(|s| ((s.start.x as i64, -(s.start.y as i64)), (s.end.x as i64, -(s.end.y as i64))))
            .collect();
        let theirs = &by_cell[index];
        let label = format!("#{index} {:?}", case.text);
        if ours.len() != theirs.len() {
            outcome.failures.push(format!("{label}: {} segments, KiCad {}", ours.len(), theirs.len()));
            continue;
        }
        let mut case_max = 0;
        for (a, b) in ours.iter().zip(theirs) {
            for (p, q) in [(a.0, b.0), (a.1, b.1)] {
                case_max = case_max.max((p.0 - q.0).abs()).max((p.1 - q.1).abs());
            }
        }
        outcome.compared += ours.len();
        outcome.max_difference = outcome.max_difference.max(case_max);
        if case_max != 0 {
            outcome.failures.push(format!("{label}: max difference {case_max} nm over {} segments", ours.len()));
        }
    }
    Some(outcome)
}

#[test]
fn stroke_font_matches_kicad_gerber() {
    let Some(outcome) = compare_cases(&cases(), "stroke") else {
        eprintln!("KICAD_CLI is not set: skipping");
        return;
    };
    eprintln!("stroke font: {} segments compared, maximum coordinate difference {} nm", outcome.compared, outcome.max_difference);
    for failure in &outcome.failures {
        eprintln!("FAIL {failure}");
    }
    assert!(outcome.failures.is_empty(), "{} cases differ", outcome.failures.len());
}
