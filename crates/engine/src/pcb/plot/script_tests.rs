use serde_json::{json, Value};

use crate::pcb::board::Board;
use crate::pcb::export::Reporter;
use crate::pcb::layer::F_CU;
use crate::pcb::write_board;
use crate::plot::PlotFormat;

use super::controller::ControllerPlot;
use super::jobs::get_board;
use super::script::run_script;
use super::PlotParams;

fn run(format: PlotFormat, ops: &[Value]) -> (Result<Vec<Value>, String>, String) {
    let dir = std::env::temp_dir().join(format!("kelvin-plot-script-{}-{}", std::process::id(), ops.len()));
    std::fs::create_dir_all(&dir).unwrap();
    let board = dir.join("made.kicad_pcb");
    std::fs::write(&board, write_board(&Board::default())).unwrap();
    let out = dir.join("made.out");
    let loaded = get_board(board.to_str().unwrap(), &mut Reporter::default()).unwrap();
    let mut opts = PlotParams::default();
    opts.set_format(format);
    let layers = [F_CU];
    let request = ControllerPlot { layers: &layers, single_layer: true, sheet_name: "", sheet_path: "", color_mode: Some(true), kicad_version: false };
    let result = run_script(&loaded, "", &opts, &request, ops, &out);
    let written = std::fs::read_to_string(&out).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&dir);
    (result, written)
}

fn pt(x: i64, y: i64) -> Value {
    json!([x, y])
}

#[test]
fn the_plotter_calls_that_kicads_python_cannot_make_reach_the_plotter() {
    let ops = [
        json!({"op": "SetColor", "args": [[1.0, 0.0, 0.0, 1.0]]}),
        json!({"op": "Arc", "args": [pt(30_000_000, 30_000_000), 10.0, 120.0, 15_000_000.0, 1, 200_000]}),
        json!({"op": "Arc3", "args": [pt(10_000_000, 10_000_000), pt(20_000_000, 5_000_000), pt(30_000_000, 10_000_000), 1, 200_000]}),
        json!({"op": "ThickArc", "args": [pt(30_000_000, 30_000_000), 10.0, 120.0, 15_000_000.0, 500_000]}),
        json!({"op": "SetDash", "args": [200_000, 1]}),
        json!({"op": "Text", "args": [pt(20_000_000, 20_000_000), [1.0, 0.0, 0.0, 1.0], "Kelvin", 0.0, pt(2_000_000, 2_000_000), -1, 0, 300_000, false, false, false]}),
        json!({"op": "GetPlotterType"}),
        json!({"op": "GetIUsPerDecimil"}),
        json!({"op": "@close"}),
    ];
    let (result, written) = run(PlotFormat::Svg, &ops);
    let results = result.unwrap();
    assert_eq!(results[6], json!(5));
    assert_eq!(results[7], json!(2540.0));
    assert!(written.matches("<path").count() >= 3, "{written}");
    assert!(written.contains("stroke-dasharray"), "{written}");
}

#[test]
fn a_script_without_a_close_writes_no_file_and_an_unknown_call_is_an_error() {
    let (result, written) = run(PlotFormat::Svg, &[json!({"op": "GetColorMode"})]);
    assert_eq!(result.unwrap(), vec![json!(true)]);
    assert!(written.is_empty());
    let (result, _) = run(PlotFormat::Svg, &[json!({"op": "Nothing", "args": []}), json!({"op": "x"})]);
    assert!(result.unwrap_err().contains("no method Nothing"));
}
