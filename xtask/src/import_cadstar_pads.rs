//! `cargo xtask import-cadstar-pads [filter]`: imports every CADSTAR and PADS file of the QA corpus with
//! `kicad-cli pcb import` and with Kelvin, and compares the saved boards, the exit codes, and the messages that KiCad
//! logs. It also runs the checks of KiCad's QA test `test_cadstar_footprints.cpp`.
//!
//! KiCad gives every imported item a random uuid and orders footprints, zones, and graphics by uuid. The comparison
//! masks uuids and compares the children of the board, of each footprint, and of each group as multisets. Render
//! caches come from two font rasterisers, so they are compared apart: same text, angle and glyph count, and points
//! within `RENDER_CACHE_TOLERANCE`.
//! KiCad's output is cached under `$KELVIN_ORACLE/import-cadstar-pads/kicad`; delete a file's directory to refresh it.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::Duration;
use std::{env, fs};

use kelvin_engine::import::cadstar::archive::{Log, Severity};
use kelvin_engine::import::cadstar::pcb_io;
use kelvin_engine::pcb::track::BoardTrack;
use kelvin_engine::pcb::footprint::Footprint;
use kelvin_engine::pcb::item::Drawing;
use kelvin_engine::pcb::layer::{Lset, F_CU};
use kelvin_engine::pcb::shape::{EdaShape, ShapeType};
use kelvin_engine::pcb::{parse_footprint, write_board};
use kelvin_engine::sexpr::{self, List, Node};

const PLUGIN_DIRS: [&str; 1] = ["qa/data/pcbnew/plugins/cadstar"];
const RENDER_CACHE_TOLERANCE: f64 = 0.05;
const SHOWN_DIFFERENCES: usize = 6;

struct Outcome {
    code: i32,
    stdout: String,
    stderr: String,
    board: String,
}

pub fn compare(args: &[&str]) -> ExitCode {
    let filter = args.first();
    let ref_root = PathBuf::from(env::var("KELVIN_REF").expect("KELVIN_REF is set in .cargo/config.toml")).join("kicad");
    let root = PathBuf::from(env::var("KELVIN_ORACLE").expect("KELVIN_ORACLE is set in .cargo/config.toml")).join("import-cadstar-pads");
    let mut files = Vec::new();
    for dir in PLUGIN_DIRS {
        collect(&ref_root.join(dir), &mut files);
    }
    files.retain(|path| pcb_io::can_read_board(path));
    files.retain(|path| filter.is_none_or(|f| path.to_string_lossy().replace('\\', "/").contains(f)));
    files.sort();
    let (mut equal, mut failed, mut cache_notes) = (0, Vec::new(), Vec::new());
    for path in &files {
        let relative = path.strip_prefix(&ref_root).expect("corpus files are under the reference root");
        let shown = relative.to_string_lossy().replace('\\', "/");
        let oracle_dir = root.join("kicad").join(relative);
        let Some(oracle) = oracle_outcome(path, &oracle_dir, &root.join("work")) else {
            failed.push(format!("{shown}: kicad-cli did not finish"));
            continue;
        };
        let ours = kelvin_outcome(path);
        let _ = fs::create_dir_all(root.join("kelvin").join(relative));
        let _ = fs::write(root.join("kelvin").join(relative).join("board.kicad_pcb"), &ours.board);
        let (differences, cache) = differences(&oracle, &ours);
        cache_notes.push(format!("{shown}: {cache}"));
        if differences.is_empty() {
            equal += 1;
        } else {
            failed.push(format!("{shown}:\n    {}", differences.join("\n    ")));
        }
    }
    println!("import-cadstar-pads boards: equal {equal} of {}", files.len());
    for note in &cache_notes {
        println!("render caches {note}");
    }
    for failure in &failed {
        println!("FAIL {failure}");
    }
    let qa_failures = qa_checks(&ref_root);
    for failure in &qa_failures {
        println!("FAIL qa {failure}");
    }
    if failed.is_empty() && qa_failures.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

fn collect(dir: &Path, files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())).flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, files);
        } else {
            files.push(path);
        }
    }
}

fn oracle_outcome(input: &Path, dir: &Path, work: &Path) -> Option<Outcome> {
    let names = ["code.txt", "stdout.txt", "stderr.txt", "board.kicad_pcb"];
    if !names.iter().all(|name| dir.join(name).exists()) {
        let _ = fs::remove_dir_all(work);
        fs::create_dir_all(work).expect("create work directory");
        fs::create_dir_all(dir).expect("create oracle directory");
        let staged = work.join(input.file_name().expect("an input file has a name"));
        fs::copy(input, &staged).expect("copy input file");
        let out = work.join("out.kicad_pcb");
        let cli = env::var("KICAD_CLI").expect("KICAD_CLI is set");
        let mut command = Command::new(cli);
        command.args(["pcb", "import", "--format", "cadstar", "-o"]).arg(&out).arg(&staged);
        command.current_dir(work).stdin(Stdio::null());
        command.stdout(fs::File::create(work.join("stdout.log")).expect("stdout log"));
        command.stderr(fs::File::create(work.join("stderr.log")).expect("stderr log"));
        let code = run_with_timeout(&mut command, Duration::from_secs(300))?;
        let read = |p: PathBuf| fs::read_to_string(p).unwrap_or_default().replace("\r\n", "\n");
        let mask = |text: String| text.replace(&staged.to_string_lossy().into_owned(), "<input>").replace(&out.to_string_lossy().into_owned(), "<output>");
        fs::write(dir.join("code.txt"), code.to_string()).expect("write code");
        fs::write(dir.join("stdout.txt"), mask(read(work.join("stdout.log")))).expect("write stdout");
        fs::write(dir.join("stderr.txt"), strip_timestamps(&read(work.join("stderr.log")))).expect("write stderr");
        fs::write(dir.join("board.kicad_pcb"), read(out)).expect("write board");
        let _ = fs::remove_dir_all(work);
    }
    let read = |name: &str| fs::read_to_string(dir.join(name)).unwrap_or_default();
    Some(Outcome { code: read("code.txt").trim().parse().unwrap_or(-1), stdout: read("stdout.txt"), stderr: read("stderr.txt"), board: read("board.kicad_pcb") })
}

fn run_with_timeout(command: &mut Command, timeout: Duration) -> Option<i32> {
    let mut child = command.spawn().expect("start kicad-cli");
    let start = std::time::Instant::now();
    loop {
        if let Some(status) = child.try_wait().expect("wait for kicad-cli") {
            return Some(status.code().unwrap_or(-1));
        }
        if start.elapsed() > timeout {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Drops the `HH:MM:SS: ` prefix that wxLog puts before each message.
fn strip_timestamps(text: &str) -> String {
    text.lines()
        .map(|line| {
            let b = line.as_bytes();
            let stamped = b.len() >= 10 && b[2] == b':' && b[5] == b':' && &line[8..10] == ": " && line[..8].bytes().all(|c| c.is_ascii_digit() || c == b':');
            if stamped { &line[10..] } else { line }
        })
        .map(|line| format!("{line}\n"))
        .collect()
}

fn log_text(log: &Log) -> String {
    let mut text = String::new();
    for message in &log.messages {
        let prefix = match message.severity {
            Severity::Message => "",
            Severity::Warning => "Warning: ",
            Severity::Error => "Error: ",
        };
        text += &format!("{prefix}{}\n", message.text);
    }
    text
}

fn kelvin_outcome(input: &Path) -> Outcome {
    match pcb_io::load_board(input) {
        Ok((board, log)) => Outcome {
            code: 0,
            stdout: format!("Importing '<input>' using {} format...\nSuccessfully saved imported board to '<output>'\n", pcb_io::FORMAT_NAME),
            stderr: log_text(&log),
            board: write_board(&board),
        },
        Err((error, log)) => Outcome {
            code: 2,
            stdout: format!("Importing '<input>' using {} format...\n", pcb_io::FORMAT_NAME),
            stderr: format!("{}{}\n", log_text(&log), error.0),
            board: String::new(),
        },
    }
}

fn differences(oracle: &Outcome, ours: &Outcome) -> (Vec<String>, String) {
    let mut out = Vec::new();
    if oracle.code != ours.code {
        out.push(format!("exit code: kicad {}, kelvin {}", oracle.code, ours.code));
    }
    if oracle.stdout != ours.stdout && oracle.code == 0 {
        out.push(format!("stdout: kicad {:?}, kelvin {:?}", oracle.stdout, ours.stdout));
    }
    let (kicad_lines, our_lines): (Vec<&str>, Vec<&str>) = (oracle.stderr.lines().collect(), ours.stderr.lines().collect());
    if oracle.code != 0 {
        for line in &our_lines {
            if !oracle.stderr.contains(line) && !oracle.stdout.contains(line) {
                out.push(format!("message missing from kicad's output: {line}"));
            }
        }
    } else if kicad_lines != our_lines {
        for line in kicad_lines.iter().filter(|l| !our_lines.contains(l)).take(SHOWN_DIFFERENCES) {
            out.push(format!("message only from kicad: {line}"));
        }
        for line in our_lines.iter().filter(|l| !kicad_lines.contains(l)).take(SHOWN_DIFFERENCES) {
            out.push(format!("message only from kelvin: {line}"));
        }
        if out.is_empty() {
            out.push("messages differ in order".into());
        }
    }
    if oracle.board.is_empty() && ours.board.is_empty() {
        return (out, "no board".into());
    }
    let (kicad_board, our_board) = (canonical_file(&oracle.board), canonical_file(&ours.board));
    let (kicad_board, our_board) = match (kicad_board, our_board) {
        (Ok(k), Ok(o)) => (k, o),
        (k, o) => {
            out.push(format!("board does not parse: kicad {:?}, kelvin {:?}", k.err(), o.err()));
            return (out, "no board".into());
        }
    };
    out.extend(multiset_differences("board", &kicad_board.items, &our_board.items));
    let cache = cache_report(&kicad_board.caches, &our_board.caches);
    (out, cache)
}

fn multiset_differences(what: &str, kicad: &[String], ours: &[String]) -> Vec<String> {
    let mut only_kicad: Vec<&String> = Vec::new();
    let mut remaining: Vec<&String> = ours.iter().collect();
    for item in kicad {
        match remaining.iter().position(|o| *o == item) {
            Some(i) => {
                remaining.swap_remove(i);
            }
            None => only_kicad.push(item),
        }
    }
    let mut out = Vec::new();
    if !only_kicad.is_empty() || !remaining.is_empty() {
        out.push(format!("{what}: {} items only from kicad, {} only from kelvin", only_kicad.len(), remaining.len()));
    }
    let clip = |s: &str| if s.len() > 400 { format!("{}...", &s[..s.char_indices().nth(400).map_or(s.len(), |(i, _)| i)]) } else { s.to_string() };
    for item in only_kicad.iter().take(SHOWN_DIFFERENCES) {
        out.push(format!("  kicad:  {}", clip(item)));
    }
    for item in remaining.iter().take(SHOWN_DIFFERENCES) {
        out.push(format!("  kelvin: {}", clip(item)));
    }
    out
}

struct Canonical {
    items: Vec<String>,
    caches: Vec<(String, Vec<Vec<(f64, f64)>>)>,
}

fn canonical_file(text: &str) -> Result<Canonical, String> {
    let root = sexpr::parse(text).map_err(|e| format!("{e:?}"))?;
    let mut caches = Vec::new();
    let mut items = Vec::new();
    for child in &root.items {
        items.push(canonical(text, child, &mut caches));
    }
    Ok(Canonical { items, caches })
}

fn is_uuid(text: &str) -> bool {
    let t = text.trim_matches('"');
    t.len() == 36 && t.char_indices().all(|(i, c)| if [8, 13, 18, 23].contains(&i) { c == '-' } else { c.is_ascii_hexdigit() })
}

const UNORDERED: [&str; 4] = ["footprint", "group", "members", "kicad_pcb"];

fn canonical(src: &str, node: &Node, caches: &mut Vec<(String, Vec<Vec<(f64, f64)>>)>) -> String {
    match node {
        Node::Atom(_) => {
            let text = &src[node.span()];
            if is_uuid(text) { "<uuid>".into() } else { text.to_string() }
        }
        Node::List(list) => {
            if list.name() == "render_cache" {
                caches.push(render_cache(src, list));
                return "(render_cache)".into();
            }
            let mut parts: Vec<String> = list.items.iter().map(|item| canonical(src, item, caches)).collect();
            if UNORDERED.contains(&list.name()) {
                let head = parts.iter().take_while(|p| !p.starts_with('(')).count();
                parts[head..].sort();
            }
            format!("({})", parts.join(" "))
        }
    }
}

fn render_cache(src: &str, list: &List) -> (String, Vec<Vec<(f64, f64)>>) {
    let head: Vec<&str> = list.items.iter().take(3).map(|n| &src[n.span()]).collect();
    let mut polygons = Vec::new();
    for polygon in list.children().filter(|c| c.name() == "polygon") {
        let mut points = Vec::new();
        for pts in polygon.children().filter(|c| c.name() == "pts") {
            for xy in pts.children() {
                if let (Some(x), Some(y)) = (xy.atom(0).and_then(|a| a.f64()), xy.atom(1).and_then(|a| a.f64())) {
                    points.push((x, y));
                }
            }
        }
        polygons.push(points);
    }
    (head.join(" "), polygons)
}

fn cache_report(kicad: &[(String, Vec<Vec<(f64, f64)>>)], ours: &[(String, Vec<Vec<(f64, f64)>>)]) -> String {
    let mut kicad_sorted: Vec<_> = kicad.iter().collect();
    let mut our_sorted: Vec<_> = ours.iter().collect();
    kicad_sorted.sort_by(|a, b| a.0.cmp(&b.0));
    our_sorted.sort_by(|a, b| a.0.cmp(&b.0));
    if kicad_sorted.len() != our_sorted.len() {
        return format!("count kicad {}, kelvin {}", kicad.len(), ours.len());
    }
    let (mut within, mut shape_differs, mut max_delta) = (0, 0, 0.0f64);
    for (k, o) in kicad_sorted.iter().zip(&our_sorted) {
        let same_shape = k.0 == o.0 && k.1.len() == o.1.len() && k.1.iter().zip(&o.1).all(|(a, b)| a.len() == b.len());
        if !same_shape {
            shape_differs += 1;
            continue;
        }
        let delta = k.1.iter().flatten().zip(o.1.iter().flatten()).map(|(a, b)| (a.0 - b.0).abs().max((a.1 - b.1).abs())).fold(0.0, f64::max);
        max_delta = max_delta.max(delta);
        if delta <= RENDER_CACHE_TOLERANCE {
            within += 1;
        }
    }
    format!("{} caches, {within} within {RENDER_CACHE_TOLERANCE} mm, {shape_differs} with other text or polygon counts, largest point delta {max_delta:.4} mm", kicad.len())
}

fn shape_key(shape: &EdaShape, layers: Lset, locked: bool) -> String {
    let geometry = if shape.shape == ShapeType::Arc { format!("mid {:?}", shape.arc_mid()) } else { format!("centre {:?}", shape.arc_center) };
    format!(
        "{:?} locked {locked} start {:?} end {:?} {geometry} bezier {:?} {:?} poly {:?} layers {:?} width {} style {:?} fill {:?}",
        shape.shape, shape.start, shape.end, shape.bezier_c1, shape.bezier_c2, shape.poly, layers, shape.stroke.width, shape.stroke.style, shape.fill
    )
}

/// The properties that `KI_TEST::CheckFootprint`, `CheckFpPad`, `CheckFpShape` and `CheckFpZone` compare, one
/// string per item, so that two footprints pass when the strings are equal as multisets.
fn check_footprint_keys(fp: &Footprint) -> Vec<String> {
    let mut keys = vec![format!(
        "footprint pos {:?} orient {:?} ref {:?} value {:?} descr {:?} keywords {:?} attributes {} fields {} pads {} drawings {} zones {} groups {} models {}",
        fp.pos, fp.orient, fp.reference(), fp.value(), fp.lib_description, fp.keywords, fp.attributes, fp.fields.len(), fp.pads.len(),
        fp.drawings.len(), fp.zones.len(), fp.groups.len(), fp.models.len()
    )];
    for pad in &fp.pads {
        let ps = &pad.padstack;
        let cu = ps.copper_layer(F_CU);
        let primitives: Vec<String> = cu.custom_shapes.iter().map(|p| shape_key(&p.shape.base, Lset::EMPTY, false)).collect();
        keys.push(format!(
            "pad {:?} {:?} {:?} {:?} pos {:?} size {:?} orient {:?} delta {:?} offset {:?} drill {:?} {:?} layers {:?} net {} pinfn {:?} pintype {:?} die {} {} \
             margins {} {} {} clearance {} zone {:?} spoke {} {:?} gap {} rr {} chamfer {} {} unconnected {} {} anchor {:?} hull {} primitives {primitives:?}",
            pad.number, pad.attribute, pad.property, cu.shape.shape, pad.pos, cu.shape.size, ps.orientation, cu.shape.trapezoid_delta_size, cu.shape.offset,
            ps.drill.size, ps.drill.shape, ps.layer_set, pad.net.max(0), pad.pin_function, pad.pin_type, pad.pad_to_die_length, pad.pad_to_die_delay,
            ps.solder_mask_margin.unwrap_or(0), ps.solder_paste_margin.unwrap_or(0), ps.solder_paste_margin_ratio.unwrap_or(0.0),
            cu.clearance.unwrap_or(0), cu.zone_connection, cu.thermal_spoke_width.unwrap_or(0), ps.thermal_spoke_angle(F_CU), cu.thermal_gap.unwrap_or(0),
            cu.shape.round_rect_radius_ratio, cu.shape.chamfered_rect_ratio, cu.shape.chamfered_rect_positions, ps.remove_unconnected(), ps.keep_start_end(),
            cu.shape.anchor_shape, ps.custom_shape_in_zone_convexhull
        ));
    }
    for drawing in &fp.drawings {
        match drawing {
            Drawing::Shape(shape) => keys.push(format!("shape {}", shape_key(&shape.base, shape.layer_set(), shape.locked))),
            Drawing::Text(text) => {
                let t = &text.base;
                keys.push(format!(
                    "text locked {} {:?} pos {:?} angle {:?} upright {} layer {:?} visible {} size {:?} thickness {} bold {} italic {} {:?} {:?} mirrored {} font {:?}",
                    text.locked, t.text, t.pos, t.angle, t.keep_upright, text.layer, t.visible, t.size, t.stroke_width, t.bold, t.italic, t.h_align, t.v_align, t.mirrored, t.font_name
                ));
            }
            other => keys.push(format!("drawing type {}", other.kicad_type())),
        }
    }
    for zone in &fp.zones {
        keys.push(format!(
            "zone locked {} net {} priority {} {:?} clearance {} min {} layers {:?} filled {} {:?} hatch {} {} {} {} {} {} {} thermal {} {} corner {:?} {} \
             islands {:?} {} rule {} keepout {} {} {} {} {} name {:?} teardrop {:?} outline {:?}",
            zone.locked, zone.net, zone.priority, zone.pad_connection, zone.clearance, zone.min_thickness, zone.layers, zone.is_filled, zone.fill_mode,
            zone.hatch_thickness, zone.hatch_gap, zone.hatch_orientation, zone.hatch_smoothing_level, zone.hatch_smoothing_value, zone.hatch_border_algorithm,
            zone.hatch_hole_min_area, zone.thermal_gap, zone.thermal_spoke_width, zone.corner_smoothing, zone.corner_radius, zone.island_removal_mode,
            zone.min_island_area, zone.is_rule_area, zone.do_not_allow_zone_fills, zone.do_not_allow_vias, zone.do_not_allow_tracks, zone.do_not_allow_pads,
            zone.do_not_allow_footprints, zone.name, zone.teardrop_type, zone.outline.iter().map(|c| &c.points).collect::<Vec<_>>()
        ));
    }
    keys
}

/// The checks of `qa/tests/pcbnew/pcb_io/cadstar/test_cadstar_footprints.cpp`.
fn qa_checks(ref_root: &Path) -> Vec<String> {
    let mut failures = Vec::new();
    let dir = ref_root.join("qa/data/pcbnew/plugins/cadstar");
    let library = dir.join("lib/footprint-with-thermal-pad.cpa");
    match pcb_io::load_library(&library) {
        Err(e) => failures.push(format!("library load: {}", e.0)),
        Ok(footprints) => {
            let pretty = dir.join("lib/footprint-with-thermal-pad.pretty");
            for footprint in &footprints {
                let expected = pretty.join(format!("{}.kicad_mod", footprint.fpid.item));
                let Ok(expected) = fs::read_to_string(&expected) else {
                    failures.push(format!("library footprint {} has no reference file", footprint.fpid.item));
                    continue;
                };
                let expected = match parse_footprint(&expected) {
                    Ok(expected) => expected,
                    Err(e) => {
                        failures.push(format!("footprint {} reference does not parse: {e:?}", footprint.fpid.item));
                        continue;
                    }
                };
                if footprint.reference() != "REF**" || footprint.value() != footprint.fpid.item {
                    failures.push(format!("footprint {}: reference {:?}, value {:?}", footprint.fpid.item, footprint.reference(), footprint.value()));
                }
                let name = format!("footprint {}", footprint.fpid.item);
                failures.extend(multiset_differences(&name, &check_footprint_keys(&expected), &check_footprint_keys(footprint)));
            }
            if footprints.is_empty() {
                failures.push("library has no footprints".into());
            }
        }
    }
    match pcb_io::load_board(&dir.join("route_offset/revision7_format_no_routewidth.cpa")) {
        Err((e, _)) => failures.push(format!("revision 7 load: {}", e.0)),
        Ok((board, _)) => {
            let widths: Vec<i32> = board.tracks.iter().filter_map(|t| if let BoardTrack::Track(t) = t { Some(t.width) } else { None }).collect();
            if widths.is_empty() || widths.iter().any(|w| *w <= 0) {
                failures.push(format!("revision 7 track widths {widths:?}"));
            }
            if !widths.contains(&1_000_000) {
                failures.push("revision 7: no track of 1.0 mm".into());
            }
        }
    }
    failures
}
