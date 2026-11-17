use std::path::{Path, PathBuf};

use kelvin_engine::geom::clipper::{Path64, Point64};
use kelvin_engine::sexpr::{self, List};

use crate::wire::*;

pub struct Zone {
    pub outline: Path64,
    pub filled: Vec<Path64>,
    pub min_thickness: i64,
    pub clearance: i64,
}

fn mm_to_nm(v: f64) -> i64 {
    (v * 1e6).round() as i64
}

fn read_pts(list: &List) -> Path64 {
    let Some(pts) = list.child("pts") else {
        return Path64::new();
    };
    pts.children()
        .filter(|c| c.name() == "xy")
        .filter_map(|c| Some(Point64::new(mm_to_nm(c.atom(0)?.f64()?), mm_to_nm(c.atom(1)?.f64()?))))
        .collect()
}

fn collect_zones(list: &List, zones: &mut Vec<Zone>) {
    for child in list.children() {
        if child.name() != "zone" {
            collect_zones(child, zones);
            continue;
        }
        let outline = child.child("polygon").map(read_pts).unwrap_or_default();
        let filled: Vec<Path64> = child.children().filter(|c| c.name() == "filled_polygon").map(read_pts).collect();
        let min_thickness = child
            .child("min_thickness")
            .and_then(|c| c.atom(0)?.f64())
            .map(mm_to_nm)
            .unwrap_or(250_000);
        let clearance = child
            .child("connect_pads")
            .and_then(|c| c.child("clearance"))
            .and_then(|c| c.atom(0)?.f64())
            .map(mm_to_nm)
            .unwrap_or(200_000);
        zones.push(Zone { outline, filled, min_thickness, clearance });
    }
}

fn find_boards(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            find_boards(&p, out);
        } else if p.extension().is_some_and(|x| x == "kicad_pcb") {
            out.push(p);
        }
    }
}

pub fn load_boards(root: &Path) -> Vec<(PathBuf, Vec<Zone>)> {
    let mut boards = Vec::new();
    find_boards(root, &mut boards);
    boards.sort();
    boards
        .into_iter()
        .filter_map(|b| {
            let src = std::fs::read_to_string(&b).ok()?;
            let tree = sexpr::parse(&src).ok()?;
            let mut zones = Vec::new();
            collect_zones(&tree, &mut zones);
            Some((b, zones))
        })
        .collect()
}

fn with_z(paths: &[Path64]) -> Vec<Path64> {
    let mut n = 0;
    paths
        .iter()
        .map(|p| {
            p.iter()
                .map(|pt| {
                    n += 1;
                    Point64::new_z(pt.x, pt.y, n)
                })
                .collect()
        })
        .collect()
}

fn arc_to_segment_count(radius: i64, error_max: i64) -> f64 {
    let rel_error = error_max.max(1) as f64 / radius.max(1) as f64;
    let arc_increment = (180.0 / std::f64::consts::PI * (1.0 - rel_error).acos() * 2.0).min(360.0 / 8.0);
    (360.0 / arc_increment).round().max(2.0).max(6.0)
}

fn boolean(ct: i64, fr: i64, flags: i64, subj: &[Path64], clip: &[Path64]) -> Vec<i64> {
    let mut w = Writer::default();
    w.put(OP_BOOLEAN);
    w.put(ct);
    w.put(fr);
    w.put(flags);
    w.put(64);
    w.put_paths(&with_z(subj));
    w.put_paths(&[]);
    w.put_paths(&with_z(clip));
    w.w
}

fn offset(paths: &[Path64], jt: i64, et: i64, amount: i64, miter: f64, tree: bool) -> Vec<i64> {
    let mut w = Writer::default();
    w.put(OP_OFFSET);
    w.put(1);
    w.put(jt);
    w.put(et);
    w.put_paths(&with_z(paths));
    let seg = arc_to_segment_count(amount.abs(), 5000);
    let coeff = 1.0 - (std::f64::consts::PI / seg).cos();
    w.put_f(amount as f64);
    w.put_f(miter);
    w.put_f(amount.abs() as f64 * coeff);
    w.put(if tree { F_TREE | F_ZCB } else { F_ZCB });
    w.w
}

/// Cases built from the zones of every corpus board, with the parameters that zone filling uses.
pub fn cases(boards: &[(PathBuf, Vec<Zone>)]) -> Vec<(&'static str, Vec<i64>)> {
    const UNION: i64 = 2;
    const DIFFERENCE: i64 = 3;
    const XOR: i64 = 4;
    const INTERSECTION: i64 = 1;
    const NONZERO: i64 = 1;
    const EVENODD: i64 = 0;
    const ROUND: i64 = 2;
    const MITER: i64 = 3;
    const SQUARE: i64 = 0;
    const POLYGON: i64 = 0;
    const BUTT: i64 = 2;

    let mut out = Vec::new();
    for (_, zones) in boards {
        let mut all_filled = Vec::new();
        let mut all_outlines = Vec::new();
        for z in zones {
            if z.outline.len() < 3 {
                continue;
            }
            let outline = std::slice::from_ref(&z.outline);
            out.push(("corpus_union", boolean(UNION, NONZERO, F_PRESERVE | F_TREE | F_ZCB, outline, &[])));
            out.push(("corpus_offset", offset(outline, ROUND, POLYGON, z.clearance, 2.0, true)));
            out.push(("corpus_offset", offset(outline, MITER, POLYGON, -z.min_thickness / 2, 2.0, true)));
            all_outlines.push(z.outline.clone());
            if z.filled.is_empty() {
                continue;
            }
            all_filled.extend(z.filled.iter().cloned());
            let half = z.min_thickness / 2;
            out.push(("corpus_union", boolean(UNION, NONZERO, F_PRESERVE | F_TREE | F_ZCB, &z.filled, &[])));
            out.push(("corpus_union", boolean(UNION, EVENODD, F_TREE, &z.filled, &[])));
            out.push(("corpus_offset", offset(&z.filled, ROUND, POLYGON, -half, 2.0, true)));
            out.push(("corpus_offset", offset(&z.filled, ROUND, POLYGON, half, 2.0, true)));
            out.push(("corpus_offset", offset(&z.filled, MITER, POLYGON, half, 10.0, false)));
            out.push(("corpus_offset", offset(&z.filled, SQUARE, POLYGON, -half, 2.0, false)));
            out.push(("corpus_offset", offset(&z.filled, ROUND, BUTT, half, 2.0, true)));
            out.push(("corpus_boolean", boolean(DIFFERENCE, NONZERO, F_PRESERVE | F_TREE | F_ZCB, outline, &z.filled)));
            out.push(("corpus_boolean", boolean(INTERSECTION, NONZERO, F_PRESERVE | F_TREE | F_ZCB, outline, &z.filled)));
            out.push(("corpus_boolean", boolean(XOR, NONZERO, F_ZCB | F_PRESERVE, outline, &z.filled)));
        }
        if !all_filled.is_empty() {
            out.push(("corpus_board", boolean(UNION, NONZERO, F_PRESERVE | F_TREE | F_ZCB, &all_filled, &[])));
            out.push(("corpus_board", boolean(DIFFERENCE, NONZERO, F_PRESERVE | F_TREE | F_ZCB, &all_outlines, &all_filled)));
            out.push(("corpus_board", offset(&all_filled, ROUND, POLYGON, 100_000, 2.0, true)));
        }
    }
    out
}
