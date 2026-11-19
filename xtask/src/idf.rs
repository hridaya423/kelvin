use std::fs;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::process::ExitCode;

use kelvin_engine::pcb::board::Board;
use kelvin_engine::pcb::export::export_idf::{board_reference_point, export_idf3, IdfOptions};
use kelvin_engine::pcb::export::idf_common::IdfUnit;
use kelvin_engine::pcb::export::DateTime;
use kelvin_engine::pcb::pad::PadAttrib;
use kelvin_engine::pcb::padstack::DrillShape;

const DATE: DateTime = DateTime { year: 2026, month: 11, day: 19, hour: 4, minute: 30, second: 0 };

struct Expected {
    thickness_mm: f64,
    drills: Vec<(&'static str, &'static str)>,
    slots: usize,
}

/// What the board's pads give: one drilled hole (plating, type) per round drill, one cutout per oval drill whose
/// width and length reach 0.001 mm.
fn expected(board: &Board) -> Expected {
    let mut drills = Vec::new();
    let mut slots = 0;
    for pad in board.footprints.iter().flat_map(|footprint| &footprint.pads) {
        let size = pad.padstack.drill.size;
        if size.x <= 0 {
            continue;
        }
        let oblong = pad.padstack.drill.shape == DrillShape::Oblong;
        if oblong && size.x != size.y {
            let (width, length) = (size.x.min(size.y), size.x.max(size.y) - size.x.min(size.y));
            slots += usize::from(width >= 1000 && length >= 1000);
            continue;
        }
        let npth = pad.attribute == PadAttrib::Npth;
        let number = pad.number.as_str();
        let mounting = number.is_empty() || number == "0" || number == "~" || npth || oblong;
        drills.push((if npth { "NPTH" } else { "PTH" }, if mounting { "MTG" } else { "PIN" }));
    }
    Expected { thickness_mm: if board.design.board_thickness > 0 { f64::from(board.design.board_thickness) / 1e6 } else { 1.6 }, drills, slots }
}

fn decimals(text: &str, places: usize) -> Result<f64, String> {
    let value: f64 = text.parse().map_err(|_| format!("{text} is not a number"))?;
    let written = text.split_once('.').map_or(0, |(_, fraction)| fraction.len());
    if written != places || !value.is_finite() {
        return Err(format!("{text} does not have {places} decimals"));
    }
    Ok(value)
}

struct Record<'a> {
    x: &'a str,
    y: &'a str,
    angle: f64,
}

/// The signed area of a loop, arcs included: positive when it runs counterclockwise (y up).
fn signed_area(points: &[(f64, f64, f64)]) -> f64 {
    let mut area = 0.0;
    for pair in points.windows(2) {
        let ((x1, y1, _), (x2, y2, angle)) = (pair[0], pair[1]);
        area += (x1 * y2 - x2 * y1) / 2.0;
        if angle != 0.0 {
            let theta = angle.abs().to_radians();
            let chord = ((x2 - x1).powi(2) + (y2 - y1).powi(2)).sqrt();
            let radius = chord / (2.0 * (theta / 2.0).sin());
            area += angle.signum() * radius * radius / 2.0 * (theta - theta.sin());
        }
    }
    area
}

fn check_loop(index: usize, records: &[Record], unit: IdfUnit) -> Result<(), String> {
    let places = if unit == IdfUnit::Mm { 5 } else { 1 };
    let mut points = Vec::new();
    for record in records {
        points.push((decimals(record.x, places)?, decimals(record.y, places)?, record.angle));
    }
    if records.len() == 2 && records[1].angle == 360.0 {
        return Ok(());
    }
    if records.len() < 3 {
        return Err(format!("loop {index} has {} points", records.len()));
    }
    let (first, last) = (&records[0], &records[records.len() - 1]);
    if (first.x, first.y) != (last.x, last.y) {
        return Err(format!("loop {index} ends at {} {}, not at its first point", last.x, last.y));
    }
    let area = signed_area(&points);
    if (index == 0) != (area > 0.0) {
        return Err(format!("loop {index} runs {}", if area > 0.0 { "counterclockwise" } else { "clockwise" }));
    }
    Ok(())
}

fn check_board_file(text: &str, name: &str, unit: IdfUnit, expected: &Expected) -> Result<(usize, usize), String> {
    let unit_name = if unit == IdfUnit::Mm { "MM" } else { "THOU" };
    let header = format!(".HEADER\nBOARD_FILE 3.0 \"Created by KiCad 10.0.8-kelvin\" 2026/10/19.4:30:0 1\n\"{name}\" {unit_name}\n.END_HEADER\n\n.BOARD_OUTLINE UNOWNED\n");
    let body = text.strip_prefix(&header).ok_or("the header differs")?;
    let (outline, rest) = body.split_once(".END_BOARD_OUTLINE\n\n.DRILLED_HOLES\n").ok_or("no drilled holes section after the outline")?;
    let drills = rest.strip_suffix(".END_DRILLED_HOLES\n\n").ok_or("the drilled holes section does not end the file")?;
    let mut lines = outline.lines();
    let thickness = decimals(lines.next().ok_or("no thickness")?, if unit == IdfUnit::Mm { 5 } else { 1 })?;
    let scale = if unit == IdfUnit::Mm { 1.0 } else { 1.0 / 0.0254 };
    if (thickness - expected.thickness_mm * scale).abs() > 0.06 {
        return Err(format!("thickness {thickness}, the board has {} mm", expected.thickness_mm));
    }
    let mut loops: Vec<Vec<Record>> = Vec::new();
    for line in lines {
        let fields: Vec<&str> = line.split(' ').collect();
        let &[index, x, y, angle] = fields.as_slice() else { return Err(format!("outline record {line}")) };
        let index: usize = index.parse().map_err(|_| format!("outline record {line}"))?;
        let angle = match angle {
            "0" => 0.0,
            "360" => 360.0,
            other => decimals(other, 3)?,
        };
        if index == loops.len() {
            loops.push(Vec::new());
        } else if index + 1 != loops.len() {
            return Err(format!("loop {index} follows loop {}", loops.len() as i64 - 1));
        }
        loops.last_mut().expect("a loop").push(Record { x, y, angle });
    }
    for (index, records) in loops.iter().enumerate() {
        check_loop(index, records, unit)?;
    }
    if loops.len() <= expected.slots {
        return Err(format!("{} loops for {} slots and the board", loops.len(), expected.slots));
    }
    for (index, records) in loops.iter().enumerate().skip(loops.len() - expected.slots) {
        let arcs = records.iter().filter(|record| record.angle.abs() == 180.0).count();
        if records.len() != 5 || arcs != 2 {
            return Err(format!("loop {index} is not a slot: {} points, {arcs} half circles", records.len()));
        }
    }
    let mut written = Vec::new();
    for line in drills.lines() {
        let head: Vec<&str> = line.splitn(5, ' ').collect();
        let &[dia, x, y, plating, rest] = head.as_slice() else { return Err(format!("drill record {line}")) };
        let tail: Vec<&str> = rest.rsplitn(3, ' ').collect();
        let &["ECAD", hole, _reference] = tail.as_slice() else { return Err(format!("drill record {line}")) };
        let places = if unit == IdfUnit::Mm { [3, 5] } else { [1, 1] };
        if decimals(dia, places[0])? < 0.3 * scale - 0.05 {
            return Err(format!("drill {dia} under the 0.3 mm minimum"));
        }
        decimals(x, places[1])?;
        decimals(y, places[1])?;
        written.push((plating, hole));
    }
    let mut want: Vec<(&str, &str)> = expected.drills.clone();
    want.sort();
    written.sort();
    if written != want {
        return Err(format!("{} drilled holes, the board has {}", written.len(), want.len()));
    }
    Ok((loops.len(), written.len()))
}

/// Exports every corpus board to IDFv3 in mm and in thou and checks each file against the format and the board.
/// KiCad writes IDF only from the board editor (no kicad-cli command, no Python function), so no KiCad output exists
/// to compare with.
pub fn check(filter: Option<&str>) -> ExitCode {
    let (mut boards, mut skipped, mut loops, mut holes) = (0, 0, 0, 0);
    let mut failures = Vec::new();
    for path in crate::corpus(&["kicad_pcb"]) {
        let name = path.to_string_lossy().replace('\\', "/");
        if filter.is_some_and(|f| !name.contains(f)) {
            continue;
        }
        let Some(board) = fs::read_to_string(&path).ok().and_then(|text| kelvin_engine::pcb::parse_board(&text).ok()) else {
            skipped += 1;
            continue;
        };
        boards += 1;
        let expected = expected(&board);
        let file_name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let (x_ref, y_ref) = board_reference_point(&board);
        for unit in [IdfUnit::Mm, IdfUnit::Thou] {
            let options = IdfOptions { unit, x_ref, y_ref, include_unspecified: true, include_dnp: true };
            let exported = catch_unwind(AssertUnwindSafe(|| export_idf3(&board, Path::new(&name), &options, &DATE)));
            let files = match exported {
                Ok(Ok(files)) => files,
                Ok(Err(error)) => {
                    failures.push(format!("{name} ({unit:?}): {error}"));
                    continue;
                }
                Err(_) => {
                    failures.push(format!("{name} ({unit:?}): the exporter panicked"));
                    continue;
                }
            };
            if files.library != ".HEADER\nLIBRARY_FILE 3.0 \"Created by KiCad 10.0.8-kelvin\" 2026/10/19.4:30:0 1\n.END_HEADER\n\n" {
                failures.push(format!("{name} ({unit:?}): the library file differs"));
            }
            match check_board_file(&files.board, &file_name, unit, &expected) {
                Ok((board_loops, board_holes)) if unit == IdfUnit::Mm => {
                    loops += board_loops;
                    holes += board_holes;
                }
                Ok(_) => {}
                Err(error) => failures.push(format!("{name} ({unit:?}): {error}")),
            }
        }
    }
    println!("boards: {boards} exported in mm and in thou, {skipped} not parsed");
    println!("records (mm): {loops} outline loops, {holes} drilled holes");
    for failure in &failures {
        println!("FAIL {failure}");
    }
    println!("failed: {}", failures.len());
    if failures.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}
