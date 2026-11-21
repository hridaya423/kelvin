// Port of KiCad 10.0.8 qa/tests/pcbnew/pcb_io/allegro/test_allegro_import.cpp (ALG_REFERENCE_DATA, getBoardsWithAlg,
// AlgReferenceNetNames, AlgReferenceComponentPlacement, ALG_OUTLINE_DATA, OutlineSegmentCount, OutlineBoundingBox,
// OutlineEndpoints, ZoneCountMatchesAlg, ZoneLayerDistribution, ZoneBoundingBoxes).

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use crate::geom::V2;
use crate::geom::box2::Box2I;
use crate::pcb::board::Board;
use crate::pcb::item::Drawing;
use crate::pcb::board_bbox::zone_bbox;
use crate::pcb::layer::{EDGE_CUTS, Lset};
use crate::pcb::shape::{ARC_HIGH_DEF, ShapeType};

use super::tests::{board_path, cached_boards};

pub(super) struct AlgZonePolygon {
    pub layer: String,
    pub net_name: String,
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

#[derive(Default)]
pub(super) struct AlgReference {
    pub zone_polygons: Vec<AlgZonePolygon>,
    pub net_names: BTreeSet<String>,
    pub ref_des: BTreeSet<String>,
    pub ref_des_to_sym_name: BTreeMap<String, String>,
}


#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Unknown,
    NetNodes,
    SymPlacement,
    Graphics,
}

fn split_alg_line(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    for c in line.chars() {
        if c == '!' {
            fields.push(std::mem::take(&mut current));
        } else {
            current.push(c);
        }
    }
    if !current.is_empty() {
        fields.push(current);
    }
    fields
}

pub(super) fn parse_alg_file(path: &PathBuf) -> AlgReference {
    let mut data = AlgReference::default();
    let Ok(bytes) = std::fs::read(path) else { return data };
    let text = String::from_utf8_lossy(&bytes);
    let mut section = Section::Unknown;
    let mut zone_map: BTreeMap<(String, i64), AlgZonePolygon> = BTreeMap::new();
    for line in text.lines() {
        if line.is_empty() || line.starts_with('J') {
            continue;
        }
        if line.starts_with('A') {
            section = if line.contains("NET_NAME_SORT!NODE_SORT!NET_NAME!REFDES!") {
                Section::NetNodes
            } else if line.contains("SYM_TYPE!SYM_NAME!REFDES!SYM_MIRROR!") {
                Section::SymPlacement
            } else if line.contains("CLASS!SUBCLASS!RECORD_TAG!GRAPHIC_DATA_NAME!") {
                Section::Graphics
            } else {
                Section::Unknown
            };
            continue;
        }
        if !line.starts_with('S') {
            continue;
        }
        let fields = split_alg_line(line);
        match section {
            Section::NetNodes if fields.len() >= 5 => {
                if !fields[3].is_empty() {
                    data.net_names.insert(fields[3].clone());
                }
            }
            Section::SymPlacement if fields.len() >= 4 => {
                if fields[1] == "PACKAGE" && !fields[3].is_empty() {
                    data.ref_des.insert(fields[3].clone());
                    data.ref_des_to_sym_name.insert(fields[3].clone(), fields[2].clone());
                }
            }
            Section::Graphics if fields.len() >= 16 && fields[1] == "BOUNDARY" && fields[15] == "SHAPE" => {
                let Some(record_id) = fields[3].split(' ').next().and_then(|id| id.parse::<i64>().ok()).filter(|id| *id >= 0) else { continue };
                let zone = zone_map.entry((fields[2].clone(), record_id)).or_insert_with(|| AlgZonePolygon {
                    layer: fields[2].clone(),
                    net_name: String::new(),
                    min_x: 1e18,
                    min_y: 1e18,
                    max_x: -1e18,
                    max_y: -1e18,
                });
                if fields.len() > 23 && !fields[23].is_empty() {
                    zone.net_name = fields[23].clone();
                }
                if fields.len() > 9 {
                    let number = |index: usize| fields[index].trim().parse::<f64>().unwrap_or(0.0);
                    for (x, y) in [(number(6), number(7)), (number(8), number(9))] {
                        zone.min_x = zone.min_x.min(x);
                        zone.min_y = zone.min_y.min(y);
                        zone.max_x = zone.max_x.max(x);
                        zone.max_y = zone.max_y.max(y);
                    }
                }
            }
            _ => {}
        }
    }
    data.zone_polygons = zone_map.into_values().collect();
    data
}

pub(super) fn boards_with_alg() -> Vec<(PathBuf, PathBuf)> {
    let mut pairs = Vec::new();
    let Ok(directories) = std::fs::read_dir(board_path("")) else { return pairs };
    let mut directories: Vec<PathBuf> = directories.filter_map(Result::ok).map(|entry| entry.path()).filter(|path| path.is_dir()).collect();
    directories.sort();
    for directory in directories {
        let mut files: Vec<PathBuf> = std::fs::read_dir(&directory).into_iter().flatten().filter_map(Result::ok).map(|entry| entry.path()).filter(|path| path.is_file()).collect();
        files.sort();
        let with_extension = |extension: &str| files.iter().find(|path| path.extension().is_some_and(|found| found == extension)).cloned();
        if let (Some(board), Some(alg)) = (with_extension("brd"), with_extension("alg")) {
            pairs.push((board, alg));
        }
    }
    pairs
}

pub(super) fn cached_board_of(path: &PathBuf) -> Option<&'static Board> {
    let name = path.file_name()?.to_string_lossy().into_owned();
    cached_boards().iter().find(|(cached, _)| *cached == name).map(|(_, board)| board)
}

#[test]
fn every_net_of_the_alg_export_is_a_net_of_the_board() {
    let pairs = boards_with_alg();
    assert!(!pairs.is_empty());
    for (brd, alg) in pairs {
        let reference = parse_alg_file(&alg);
        assert!(!reference.net_names.is_empty(), "{}", alg.display());
        let Some(board) = cached_board_of(&brd) else { panic!("{} loads", brd.display()) };
        let board_nets: BTreeSet<&str> = board.nets.iter().skip(1).map(String::as_str).collect();
        let missing: Vec<&String> = reference.net_names.iter().filter(|net| !board_nets.contains(net.as_str())).collect();
        assert!(missing.is_empty(), "{}: missing nets {:?}", brd.display(), &missing[..missing.len().min(10)]);
    }
}

#[test]
fn every_component_of_the_alg_export_is_a_footprint_of_the_board() {
    let pairs = boards_with_alg();
    assert!(!pairs.is_empty());
    for (brd, alg) in pairs {
        let reference = parse_alg_file(&alg);
        assert!(!reference.ref_des.is_empty(), "{}", alg.display());
        let Some(board) = cached_board_of(&brd) else { panic!("{} loads", brd.display()) };
        let board_ref_des: BTreeSet<&str> = board.footprints.iter().map(|footprint| footprint.reference()).collect();
        let missing: Vec<&String> = reference.ref_des.iter().filter(|name| !board_ref_des.contains(name.as_str())).collect();
        assert!(missing.is_empty(), "{}: missing reference designators {:?}", brd.display(), &missing[..missing.len().min(10)]);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SegmentType {
    Line,
    Arc,
    Rectangle,
}

struct OutlineSegment {
    kind: SegmentType,
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
}

struct AlgOutline {
    design_outline_count: usize,
    outline_count: usize,
    design_outline_segments: Vec<OutlineSegment>,
    min_x: f64,
    min_y: f64,
    max_x: f64,
    max_y: f64,
}

impl AlgOutline {
    fn update_bounds(&mut self, x: f64, y: f64) {
        self.min_x = self.min_x.min(x);
        self.min_y = self.min_y.min(y);
        self.max_x = self.max_x.max(x);
        self.max_y = self.max_y.max(y);
    }

    fn expected_edge_cuts_segments(&self) -> usize {
        self.design_outline_segments.iter().map(|segment| if segment.kind == SegmentType::Rectangle { 4 } else { 1 }).sum()
    }
}

fn parse_alg_outlines(path: &PathBuf) -> AlgOutline {
    let mut data = AlgOutline { design_outline_count: 0, outline_count: 0, design_outline_segments: Vec::new(), min_x: f64::MAX, min_y: f64::MAX, max_x: f64::MIN, max_y: f64::MIN };
    let Ok(bytes) = std::fs::read(path) else { return data };
    let text = String::from_utf8_lossy(&bytes);
    for line in text.lines() {
        if !line.starts_with('S') {
            continue;
        }
        let fields = split_alg_line(line);
        if fields.len() < 10 {
            continue;
        }
        let is_design_outline = fields[1] == "BOARD GEOMETRY" && fields[2] == "DESIGN_OUTLINE";
        let is_outline = fields[1] == "BOARD GEOMETRY" && fields[2] == "OUTLINE";
        if !is_design_outline && !is_outline {
            continue;
        }
        let number = |index: usize| fields[index].trim().parse::<f64>().unwrap_or(0.0);
        let kind = match fields[4].as_str() {
            "LINE" => SegmentType::Line,
            "ARC" if fields.len() >= 15 => SegmentType::Arc,
            "RECTANGLE" => SegmentType::Rectangle,
            _ => continue,
        };
        let segment = OutlineSegment { kind, x1: number(6), y1: number(7), x2: number(8), y2: number(9) };
        data.update_bounds(segment.x1, segment.y1);
        data.update_bounds(segment.x2, segment.y2);
        if is_design_outline {
            data.design_outline_count += 1;
            data.design_outline_segments.push(segment);
        } else {
            data.outline_count += 1;
        }
    }
    data
}

fn edge_cuts_shapes(board: &Board) -> Vec<&crate::pcb::shape::Shape> {
    board
        .drawings
        .iter()
        .filter_map(|drawing| match drawing {
            Drawing::Shape(shape) if shape.layer == EDGE_CUTS => Some(shape),
            _ => None,
        })
        .collect()
}

const MIL_TO_NM: f64 = 25400.0;

#[test]
fn the_edge_cuts_of_every_board_have_the_segment_count_of_the_alg_design_outline() {
    let pairs = boards_with_alg();
    assert!(!pairs.is_empty());
    for (brd, alg) in pairs {
        let outlines = parse_alg_outlines(&alg);
        if outlines.design_outline_count == 0 && outlines.outline_count == 0 {
            continue;
        }
        let board = cached_board_of(&brd).unwrap_or_else(|| panic!("{} loads", brd.display()));
        assert_eq!(edge_cuts_shapes(board).len(), outlines.expected_edge_cuts_segments(), "{}", brd.display());
    }
}

fn close(a: f64, b: f64, percent: f64) -> bool {
    let difference = (a - b).abs();
    difference <= a.abs() * percent / 100.0 && difference <= b.abs() * percent / 100.0
}

#[test]
fn the_extent_of_the_edge_cuts_matches_the_alg_design_outline_within_three_percent() {
    for (brd, alg) in boards_with_alg() {
        let outlines = parse_alg_outlines(&alg);
        if outlines.design_outline_count == 0 {
            continue;
        }
        let board = cached_board_of(&brd).unwrap_or_else(|| panic!("{} loads", brd.display()));
        let mut bbox: Option<Box2I> = None;
        for shape in edge_cuts_shapes(board) {
            let item = shape.base.bounding_box(ARC_HIGH_DEF);
            match bbox.as_mut() {
                Some(merged) => {
                    merged.merge(&item);
                }
                None => bbox = Some(item),
            }
        }
        let bbox = bbox.unwrap_or_else(|| panic!("{} has an Edge.Cuts outline", brd.display()));
        let to_nm = |value: f64| (value * MIL_TO_NM) as i32;
        let alg_width = to_nm(outlines.max_x) - to_nm(outlines.min_x);
        let alg_height = to_nm(outlines.max_y) - to_nm(outlines.min_y);
        assert!(close(bbox.width() as f64, alg_width as f64, 3.0), "{}: width {} against {alg_width}", brd.display(), bbox.width());
        assert!(close(bbox.height() as f64, alg_height as f64, 3.0), "{}: height {} against {alg_height}", brd.display(), bbox.height());
    }
}

#[test]
fn every_line_of_an_alg_design_outline_has_an_edge_cuts_segment_at_its_endpoints() {
    let tolerance = (2.0 * MIL_TO_NM) as i64;
    for (brd, alg) in boards_with_alg() {
        let outlines = parse_alg_outlines(&alg);
        if outlines.design_outline_count == 0 || outlines.design_outline_segments.iter().any(|segment| segment.kind == SegmentType::Arc) {
            continue;
        }
        let board = cached_board_of(&brd).unwrap_or_else(|| panic!("{} loads", brd.display()));
        let board_segments: Vec<(V2, V2)> =
            edge_cuts_shapes(board).into_iter().filter(|shape| shape.base.shape == ShapeType::Segment).map(|shape| (shape.base.start, shape.base.end)).collect();
        let to_nm = |value: f64| (value * MIL_TO_NM) as i32;
        let mut alg_segments: Vec<(V2, V2)> = Vec::new();
        for segment in &outlines.design_outline_segments {
            let (x1, y1, x2, y2) = (to_nm(segment.x1), to_nm(segment.y1), to_nm(segment.x2), to_nm(segment.y2));
            if segment.kind == SegmentType::Line {
                alg_segments.push((V2::new(x1, y1), V2::new(x2, y2)));
            } else {
                alg_segments.extend([(V2::new(x1, y1), V2::new(x2, y1)), (V2::new(x2, y1), V2::new(x2, y2)), (V2::new(x2, y2), V2::new(x1, y2)), (V2::new(x1, y2), V2::new(x1, y1))]);
            }
        }
        assert_eq!(board_segments.len(), alg_segments.len(), "{}", brd.display());
        let distance = |a: V2, b: V2| (a.x as i64 - b.x as i64).abs() + (a.y as i64 - b.y as i64).abs();
        let mut used = vec![false; board_segments.len()];
        let mut matched = 0;
        for (alg_start, alg_end) in &alg_segments {
            let mut best: Option<(usize, i64)> = None;
            for (index, (start, end)) in board_segments.iter().enumerate() {
                if used[index] {
                    continue;
                }
                let first = distance(*alg_start, *start) + distance(*alg_end, *end);
                let second = distance(*alg_start, *end) + distance(*alg_end, *start);
                let total = first.min(second);
                if best.is_none_or(|(_, found)| total < found) {
                    best = Some((index, total));
                }
            }
            if let Some((index, _)) = best.filter(|(_, total)| *total < 2 * tolerance) {
                used[index] = true;
                matched += 1;
            }
        }
        assert_eq!(matched, alg_segments.len(), "{}", brd.display());
    }
}

#[test]
fn the_copper_zone_layers_of_every_board_equal_the_alg_boundary_shapes() {
    for (brd, alg) in boards_with_alg() {
        let reference = parse_alg_file(&alg);
        let board = cached_board_of(&brd).unwrap_or_else(|| panic!("{} loads", brd.display()));
        let board_zone_layers: usize = board.zones.iter().filter(|zone| !zone.is_rule_area).map(|zone| zone.layers.and(Lset::all_cu()).count() as usize).sum();
        assert_eq!(board_zone_layers, reference.zone_polygons.len(), "{}", brd.display());
    }
}

fn board_zone_areas(board: &Board) -> BTreeMap<String, Vec<f64>> {
    let mut areas: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    for zone in board.zones.iter().filter(|zone| !zone.is_rule_area) {
        let bbox = zone_bbox(zone);
        let area = bbox.width() as f64 * bbox.height() as f64;
        for layer in zone.layers.seq() {
            if layer.is_copper() {
                areas.entry(board.layer_name(layer)).or_default().push(area);
            }
        }
    }
    areas
}

#[test]
fn the_zones_of_every_board_are_spread_over_the_copper_layers_as_in_the_alg_export() {
    for (brd, alg) in boards_with_alg() {
        let reference = parse_alg_file(&alg);
        let board = cached_board_of(&brd).unwrap_or_else(|| panic!("{} loads", brd.display()));
        let mut alg_counts: BTreeMap<&str, usize> = BTreeMap::new();
        for zone in &reference.zone_polygons {
            *alg_counts.entry(zone.layer.as_str()).or_default() += 1;
        }
        let board_areas = board_zone_areas(board);
        for (layer, count) in alg_counts {
            let board_count = board_areas.get(layer).map_or(0, Vec::len);
            assert_eq!(board_count, count, "{}: layer {layer}", brd.display());
        }
    }
}

#[test]
fn most_zone_areas_of_every_board_match_the_alg_export_within_ten_percent() {
    let mils_to_nm = 25400.0;
    for (brd, alg) in boards_with_alg() {
        let reference = parse_alg_file(&alg);
        let board = cached_board_of(&brd).unwrap_or_else(|| panic!("{} loads", brd.display()));
        let mut alg_areas: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
        for zone in &reference.zone_polygons {
            let width = (zone.max_x - zone.min_x) * mils_to_nm;
            let height = (zone.max_y - zone.min_y) * mils_to_nm;
            alg_areas.entry(zone.layer.as_str()).or_default().push(width * height);
        }
        let mut board_areas = board_zone_areas(board);
        let (mut matched, mut mismatched) = (0, 0);
        for (layer, alg_list) in alg_areas.iter_mut() {
            alg_list.sort_by(f64::total_cmp);
            let Some(board_list) = board_areas.get_mut(*layer) else { continue };
            if board_list.len() != alg_list.len() {
                continue;
            }
            board_list.sort_by(f64::total_cmp);
            for (alg_area, board_area) in alg_list.iter().zip(board_list.iter()) {
                let error = (board_area - alg_area).abs() / alg_area.max(1.0);
                if error < 0.10 {
                    matched += 1;
                } else {
                    mismatched += 1;
                }
            }
        }
        let total = matched + mismatched;
        if total > 0 {
            assert!(matched > total * 8 / 10, "{}: {matched} matched, {mismatched} mismatched", brd.display());
        }
    }
}
