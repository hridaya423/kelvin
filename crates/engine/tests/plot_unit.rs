// Port of KiCad 10.0.8 qa/tests/common/test_pdf_circle_plot.cpp, qa/tests/common/test_dxf_plotter.cpp, the dash cases
// of qa/tests/common/test_pdf_unicode_plot.cpp, qa/tests/eeschema/test_issue24760_plot_page_numbers.cpp and the file
// cases of qa/tests/eeschema/test_issue25198_multi_top_level_plot.cpp.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use kelvin_engine::geom::V2;
use kelvin_engine::jobs::{ExportSchPlot, SchPlotFormat};
use kelvin_engine::sch::eeschema_helpers::load_schematic;
use kelvin_engine::sch::plot::job::run_export;
use kelvin_engine::plot::dxf::DxfPlotter;
use kelvin_engine::plot::pdf::PdfPlotter;
use kelvin_engine::plot::{FillT, Plotter, RenderSettings, USE_DEFAULT_LINE_WIDTH};
use kelvin_engine::sch::common::LineStyle;
use kelvin_engine::settings::color4d::Color4d;

fn with_decompressed_streams(pdf: &[u8]) -> String {
    let mut out = String::from_utf8_lossy(pdf).into_owned();
    let mut at = 0;
    while let Some(start) = find(pdf, b">>\nstream\n", at) {
        let data = start + b">>\nstream\n".len();
        let Some(end) = find(pdf, b"\nendstream", data) else { break };
        if let Ok(inflated) = miniz_oxide::inflate::decompress_to_vec_zlib(&pdf[data..end]) {
            out.push('\n');
            out.push_str(&String::from_utf8_lossy(&inflated));
        }
        at = end;
    }
    out
}

fn find(haystack: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    haystack.get(from..)?.windows(needle.len()).position(|window| window == needle).map(|at| at + from)
}

fn parse_circle_path(buffer: &str) -> Option<(char, f64)> {
    let is_paint = |token: &str| matches!(token, "s" | "b" | "f");
    for line in buffer.lines() {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.len() < 27 || !is_paint(tokens[tokens.len() - 1]) {
            continue;
        }
        let coordinates: Option<Vec<f64>> =
            tokens.iter().filter(|token| !matches!(**token, "m" | "c") && !is_paint(token)).map(|token| token.parse().ok()).collect();
        let Some(coordinates) = coordinates.filter(|coordinates| coordinates.len() == 26) else { continue };
        let xs = coordinates.iter().step_by(2);
        let (min_x, max_x) = xs.fold((coordinates[0], coordinates[0]), |(lo, hi), &x| (lo.min(x), hi.max(x)));
        return Some((tokens[tokens.len() - 1].chars().next().unwrap(), (max_x - min_x) / 2.0));
    }
    None
}

fn plot_one_circle(diameter: i32, fill: FillT, width: i32, default_pen_width: i32, ius_per_decimil: f64) -> (char, f64) {
    let mut plotter = PdfPlotter::new();
    plotter.set_render_settings(RenderSettings { default_pen_width, ..RenderSettings::default() });
    plotter.set_viewport(V2::ZERO, ius_per_decimil, 1.0, false);
    assert!(plotter.start_plot_named("1", "TestPage"));
    plotter.circle(V2::ZERO, diameter, fill, width);
    plotter.end_plot();
    parse_circle_path(&with_decompressed_streams(&plotter.output)).expect("No circle path found in the PDF content")
}

fn assert_close(value: f64, expected: f64, percent: f64) {
    assert!((value - expected).abs() <= expected.abs() * percent / 100.0, "{value} is not within {percent}% of {expected}");
}

#[test]
fn plot_circle_stroke_fill_cases() {
    let cases: [(&str, fn()); 6] = [
        ("stroke_narrower_than_diameter_is_stroked", || {
            let (op, radius) = plot_one_circle(20000, FillT::NoFill, 2000, 5000, 1.0);
            assert_eq!(op, 's');
            assert_close(radius, 10000.0, 0.01);
        }),
        ("filled_circle_with_outline_is_filled_and_stroked", || {
            let (op, radius) = plot_one_circle(20000, FillT::FilledShape, 2000, 5000, 1.0);
            assert_eq!(op, 'b');
            assert_close(radius, 10000.0, 0.01);
        }),
        ("stroke_wider_than_diameter_is_filled_only", || {
            let (op, radius) = plot_one_circle(2000, FillT::NoFill, 20000, 5000, 1.0);
            assert_eq!(op, 'f');
            assert_close(radius, 11000.0, 0.01);
        }),
        ("stroke_wider_than_diameter_uses_device_units", || {
            let (op, radius) = plot_one_circle(2000, FillT::NoFill, 20000, 5000, 25.4);
            assert_eq!(op, 'f');
            assert_close(radius, 11000.0 / 25.4, 0.01);
        }),
        ("default_pen_width_is_resolved_before_sizing_the_disk", || {
            let (op, radius) = plot_one_circle(2000, FillT::NoFill, USE_DEFAULT_LINE_WIDTH, 20000, 1.0);
            assert_eq!(op, 'f');
            assert_close(radius, 11000.0, 0.01);
        }),
        ("filled_circle_without_outline_is_filled_only", || {
            let (op, radius) = plot_one_circle(20000, FillT::FilledShape, 0, 5000, 1.0);
            assert_eq!(op, 'f');
            assert_close(radius, 10000.0, 0.01);
        }),
    ];
    for (label, case) in cases {
        if let Err(payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(case)) {
            let message = payload.downcast_ref::<&str>().map(|text| (*text).to_owned()).or_else(|| payload.downcast_ref::<String>().cloned()).unwrap_or_default();
            panic!("{label}: {message}");
        }
    }
}

fn dash_test_plotter() -> PdfPlotter {
    let mut plotter = PdfPlotter::new();
    plotter.set_render_settings(RenderSettings::default());
    plotter.set_viewport(V2::ZERO, 1.0, 1.0, false);
    assert!(plotter.start_plot_named("1", "DashTest"));
    plotter.set_color(&Color4d::new(1.0, 0.0, 0.0, 1.0));
    plotter
}

#[test]
fn set_dash_zero_width_no_illegal_dash_array() {
    let mut plotter = dash_test_plotter();
    for style in [LineStyle::Dash, LineStyle::Dot, LineStyle::DashDot, LineStyle::DashDotDot] {
        plotter.set_dash(0, style);
    }
    plotter.set_dash(0, LineStyle::Dot);
    plotter.rect(V2::new(50000, 50000), V2::new(70000, 60000), FillT::FilledShape, 0, 0);
    plotter.end_plot();
    let buffer = with_decompressed_streams(&plotter.output);
    assert!(buffer.starts_with("%PDF"));
    for illegal in ["[0 0] 0 d", "[0 0 0 0] 0 d", "[0 0 0 0 0 0] 0 d"] {
        assert!(!buffer.contains(illegal), "PDF contains an illegal all-zero dash array ({illegal})");
    }
    assert!(buffer.contains("[] 0 d"), "Zero-width dashed style should fall back to a solid dash array");
    assert!(buffer.contains(" re f") || buffer.contains("re\nf"), "Filled rectangle should still be plotted");
}

#[test]
fn set_dash_non_zero_width_keeps_dash_array() {
    let mut plotter = dash_test_plotter();
    plotter.set_dash(10000, LineStyle::Dash);
    plotter.move_to(V2::new(50000, 50000));
    plotter.finish_to(V2::new(70000, 50000));
    plotter.end_plot();
    let buffer = with_decompressed_streams(&plotter.output);
    let dash = buffer.find("] 0 d").expect("No dash array was emitted");
    let open = buffer[..dash].rfind('[').expect("a dash array opens with [");
    let dash_array = &buffer[open..=dash];
    assert!(dash_array.contains(|c: char| ('1'..='9').contains(&c)), "Non-zero dashed style should emit a real dash array, got {dash_array}");
    assert_ne!(dash_array, "[]");
}

fn eeschema_test_data() -> Option<PathBuf> {
    let Ok(reference) = std::env::var("KELVIN_REF") else {
        eprintln!("KELVIN_REF is not set: skipping");
        return None;
    };
    Some(Path::new(&reference).join("kicad/qa/data/eeschema"))
}

fn empty_output_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kelvin-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the temporary directory is writable");
    dir
}

#[test]
fn issue24760_plot_page_numbers() {
    let Some(data) = eeschema_test_data() else { return };
    let loaded = load_schematic(&data.join("issue24760/issue24760.kicad_sch")).expect("the schematic loads");
    assert_eq!(loaded.hierarchy.len(), 11);
    let mut page_counts: BTreeMap<String, usize> = BTreeMap::new();
    for &index in &loaded.hierarchy {
        let page_number = loaded.schematic.hierarchy[index].page_number.clone();
        assert!(!page_number.is_empty(), "sheet {index} has no page number");
        *page_counts.entry(page_number).or_default() += 1;
    }
    for (page_number, count) in &page_counts {
        assert_eq!(*count, 1, "Page number {page_number} is shared by {count} sheets");
    }
    assert_eq!(page_counts.len(), loaded.hierarchy.len());
}

fn plot_all(format: SchPlotFormat, output_dir: &Path, file: &Path) -> Vec<PathBuf> {
    let mut job = ExportSchPlot::new(format);
    job.plot.filename = file.to_string_lossy().into_owned();
    job.plot.plot_all = true;
    job.plot.plot_drawing_sheet = true;
    job.base.output_path =
        if format == SchPlotFormat::Pdf { output_dir.join("out.pdf") } else { output_dir.to_path_buf() }.to_string_lossy().into_owned();
    run_export(&job).expect("the plot runs");
    let extension = if format == SchPlotFormat::Pdf { "pdf" } else { "svg" };
    let mut paths: Vec<PathBuf> = std::fs::read_dir(output_dir)
        .expect("the output directory exists")
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|ext| ext == extension))
        .collect();
    paths.sort();
    paths
}

#[test]
fn issue25198_loads_every_top_level_sheet() {
    let Some(data) = eeschema_test_data() else { return };
    let loaded = load_schematic(&data.join("issue25198/SVG-Test.kicad_sch")).expect("the schematic loads");
    assert_eq!(loaded.schematic.top_levels.len(), 3);
    assert_eq!(loaded.hierarchy.len(), 3);
    let names: BTreeSet<&str> = loaded.top_names.iter().map(String::as_str).collect();
    assert_eq!(names, BTreeSet::from(["Toplevel1", "Toplevel2", "Toplevel3"]));
}

#[test]
fn issue25198_plots_every_top_level_sheet_to_pdf() {
    let Some(data) = eeschema_test_data() else { return };
    let dir = empty_output_dir("issue25198-pdf");
    let outputs = plot_all(SchPlotFormat::Pdf, &dir, &data.join("issue25198/SVG-Test.kicad_sch"));
    assert_eq!(outputs.len(), 1);
    let contents = with_decompressed_streams(&std::fs::read(&outputs[0]).expect("the PDF is readable"));
    assert_eq!(contents.matches("/Type /Page\n").count(), 3);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn issue25198_plots_every_top_level_sheet_to_its_own_svg() {
    let Some(data) = eeschema_test_data() else { return };
    let dir = empty_output_dir("issue25198-svg");
    let outputs = plot_all(SchPlotFormat::Svg, &dir, &data.join("issue25198/SVG-Test.kicad_sch"));
    assert_eq!(outputs.len(), 3);
    let mut base_names = BTreeSet::new();
    for path in &outputs {
        let contents = std::fs::read_to_string(path).expect("the SVG is readable");
        assert!(contents.contains("<svg"), "{} is not an SVG", path.display());
        assert!(contents.contains("</svg>"), "{} is truncated", path.display());
        base_names.insert(path.file_stem().unwrap().to_string_lossy().into_owned());
    }
    assert_eq!(base_names, BTreeSet::from(["SVG-Test".to_string(), "toplevel2".to_string(), "toplevel3".to_string()]));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn dxf_r2000_handles_and_table_skeleton() {
    let mut plotter = DxfPlotter::new();
    plotter.set_render_settings(RenderSettings::default());
    plotter.set_viewport(V2::ZERO, 2540.0, 1.0, false);
    assert!(plotter.start_plot("1"));
    plotter.move_to(V2::ZERO);
    plotter.finish_to(V2::new(1_000_000, 1_000_000));
    plotter.circle(V2::new(2_000_000, 0), 500_000, FillT::NoFill, 0);
    assert!(plotter.end_plot());
    let buffer = String::from_utf8_lossy(&plotter.base.out).into_owned();
    for expected in [
        "$ACADVER\n  1\nAC1018\n",
        "$HANDSEED\n",
        "TABLE\n  2\nAPPID\n",
        "\n  2\nACAD\n",
        "TABLE\n  2\nBLOCK_RECORD\n",
        "*Model_Space",
        "SECTION\n  2\nBLOCKS\n",
        "0\nLINE\n",
        "100\nAcDbEntity\n",
        "100\nAcDbLine\n",
        "100\nAcDbCircle\n",
        " 49\n1.25\n 74\n0\n",
        "\n*Paper_Space0\n",
        "100\nAcDbBlockTableRecord\n  2\n*Paper_Space0\n340\n",
        "SECTION\n  2\nOBJECTS\n",
        "ACAD_LAYOUT\n350\n",
        "ACAD_GROUP\n350\n",
        "0\nLAYOUT\n",
        "100\nAcDbLayout\n  1\nModel\n",
        "100\nAcDbLayout\n  1\nLayout1\n",
        "100\nAcDbLayout\n  1\nLayout2\n",
        "ACAD_PLOTSTYLENAME\n350\n",
        "ACDBDICTIONARYWDFLT\n",
        "ACDBPLACEHOLDER\n",
        "  6\nCONTINUOUS\n390\n",
        "TABLE\n  2\nVPORT\n",
        "TABLE\n  2\nVIEW\n",
        "TABLE\n  2\nUCS\n",
        "TABLE\n  2\nDIMSTYLE\n",
        "  0\nDIMSTYLE\n105\n",
        "AcDbDimStyleTableRecord\n  2\nStandard\n",
        "AcDbLayerTableRecord\n  2\n0\n",
        "AcDbLinetypeTableRecord\n  2\nByBlock\n",
        "AcDbLinetypeTableRecord\n  2\nByLayer\n",
        "AcDbPlotSettings\n  1\n\n  2\nnone_device\n",
        " 70\n1024\n",
    ] {
        assert!(buffer.contains(expected), "expected {expected:?} in the DXF output");
    }
}
