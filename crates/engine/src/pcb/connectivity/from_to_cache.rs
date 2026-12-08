// Port of KiCad 10.0.8 pcbnew/connectivity/from_to_cache.cpp.

use std::collections::{BTreeSet, VecDeque};

use crate::libeval::units::wild_compare_string;
use crate::pcb::board::Board;
use crate::pcb::board_connected_item::ItemRef;

use super::items::{CnList, ItemId};
use super::ConnectivityData;

struct FtEndpoint {
    name: String,
    parent: ItemRef,
}

pub struct FtPath {
    pub net: i32,
    pub from: ItemRef,
    pub to: Option<ItemRef>,
    pub from_name: String,
    pub to_name: String,
    pub from_wildcard: String,
    pub to_wildcard: String,
    pub is_unique: bool,
    pub path_items: BTreeSet<ItemRef>,
}

#[derive(Default)]
pub struct FromToCache {
    endpoints: Vec<FtEndpoint>,
    paths: Vec<FtPath>,
    nets_taken_as_routed: bool,
}

#[derive(PartialEq)]
enum PathStatus {
    Ok,
    MultiplePaths,
    NoPath,
}

fn pad_name(board: &Board, pad: ItemRef) -> String {
    let ItemRef::Pad { footprint, pad } = pad else { panic!("a from-to endpoint is a pad") };
    let footprint = &board.footprints[footprint as usize];
    format!("{}-{}", footprint.reference(), footprint.pads[pad as usize].number)
}

fn pads_of_net(board: &Board, net: i32) -> Vec<ItemRef> {
    if net <= 0 {
        return Vec::new();
    }
    board
        .footprints
        .iter()
        .enumerate()
        .flat_map(|(f, footprint)| footprint.pads.iter().enumerate().filter(move |(_, pad)| pad.net == net).map(move |(p, _)| ItemRef::Pad { footprint: f as u32, pad: p as u32 }))
        .collect()
}

fn unique_path_between_nodes(list: &CnList, u: ItemId, v: ItemId) -> (PathStatus, Vec<ItemId>) {
    let mut queue: VecDeque<Vec<ItemId>> = VecDeque::from([vec![u]]);
    let mut out_path = Vec::new();
    let mut path_found = false;
    while let Some(path) = queue.pop_front() {
        let last = *path.last().expect("a path starts with one node");
        if last == v {
            out_path = path.clone();
            if path_found {
                return (PathStatus::MultiplePaths, out_path);
            }
            path_found = true;
        }
        for &ci in list.items[last].connected_items() {
            let vertex_visited = path.contains(&ci) || queue.iter().any(|p| p.contains(&ci));
            if !vertex_visited {
                let mut new_path = path.clone();
                new_path.push(ci);
                queue.push_back(new_path);
            }
        }
    }
    (if path_found { PathStatus::Ok } else { PathStatus::NoPath }, out_path)
}

impl FromToCache {
    fn build_endpoint_list(&mut self, board: &Board) {
        self.endpoints.clear();
        for (f, footprint) in board.footprints.iter().enumerate() {
            for (p, pad) in footprint.pads.iter().enumerate() {
                let parent = ItemRef::Pad { footprint: f as u32, pad: p as u32 };
                self.endpoints.push(FtEndpoint { name: format!("{}-{}", footprint.reference(), pad.number), parent });
                self.endpoints.push(FtEndpoint { name: footprint.reference().to_string(), parent });
            }
        }
    }

    fn cache_from_to_paths(&mut self, board: &Board, connectivity: &ConnectivityData, from: &str, to: &str) {
        let mut paths: Vec<FtPath> = self
            .endpoints
            .iter()
            .filter(|e| wild_compare_string(from, &e.name, false))
            .map(|e| FtPath {
                net: board.item_net(e.parent),
                from: e.parent,
                to: None,
                from_name: String::new(),
                to_name: String::new(),
                from_wildcard: String::new(),
                to_wildcard: String::new(),
                is_unique: false,
                path_items: BTreeSet::new(),
            })
            .collect();
        for path in &mut paths {
            let mut count = 0;
            let from_name = pad_name(board, path.from);
            let cluster = if self.nets_taken_as_routed { pads_of_net(board, path.net) } else { connectivity.connected_items_clean(board, path.from, false, true) };
            for pitem in cluster {
                if pitem == path.from || !matches!(pitem, ItemRef::Pad { .. }) {
                    continue;
                }
                let to_name = pad_name(board, pitem);
                for endpoint in self.endpoints.iter().filter(|e| e.parent == pitem) {
                    if wild_compare_string(to, &endpoint.name, false) {
                        count += 1;
                        path.to = Some(endpoint.parent);
                        path.from_name = from_name.clone();
                        path.to_name = to_name.clone();
                        path.from_wildcard = from.to_string();
                        path.to_wildcard = to.to_string();
                        if count >= 2 {
                            path.to = None;
                        }
                    }
                }
            }
        }
        let algo = &connectivity.algo;
        for mut path in paths {
            let Some(to) = path.to else { continue };
            if self.nets_taken_as_routed {
                path.path_items.extend([path.from, to]);
                path.path_items.extend((0..board.tracks.len() as u32).filter(|&index| board.tracks[index as usize].net() == path.net).map(ItemRef::Track));
                self.paths.push(path);
                continue;
            }
            let (cn_from, cn_to) = (algo.item_entry(path.from)[0], algo.item_entry(to)[0]);
            let (result, upath) = unique_path_between_nodes(&algo.list, cn_from, cn_to);
            path.is_unique = result == PathStatus::Ok;
            if result == PathStatus::NoPath {
                continue;
            }
            path.path_items.extend(upath.iter().map(|&item| algo.list.items[item].parent));
            self.paths.push(path);
        }
    }

    pub fn is_on_from_to_path(
        &mut self,
        board: &Board,
        connectivity: &ConnectivityData,
        item: ItemRef,
        from: &str,
        to: &str,
    ) -> bool {
        let mut n_from_tos_found = 0;
        for _attempt in 0..2 {
            for path in self.paths.iter().filter(|p| p.from_wildcard == from && p.to_wildcard == to) {
                n_from_tos_found += 1;
                if path.path_items.contains(&item) {
                    return true;
                }
            }
            if n_from_tos_found != 0 {
                return false;
            }
            self.cache_from_to_paths(board, connectivity, from, to);
        }
        false
    }

    pub fn rebuild(&mut self, board: &Board) {
        self.build_endpoint_list(board);
        self.paths.clear();
    }

    pub fn take_nets_as_routed(&mut self) {
        self.nets_taken_as_routed = true;
    }

    pub fn query_from_to_path(&self, items: &BTreeSet<ItemRef>) -> Option<&FtPath> {
        self.paths.iter().find(|p| &p.path_items == items)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pcb::connectivity::build_connectivity;

    const BOARD: &str = r#"(kicad_pcb (version 20260206) (generator "pcbnew") (generator_version "10.0")
	(paper "A4")
	(layers (0 "F.Cu" signal) (2 "B.Cu" signal))
	(setup)
	(net 0 "")
	(footprint "R" (layer "F.Cu") (at 110 110) (property "Reference" "R1" (at 0 0 0) (layer "F.SilkS") (effects (font (size 1 1))))
		(pad "1" smd rect (at 0 0) (size 1 1) (layers "F.Cu") (net "N1")))
	(footprint "R" (layer "F.Cu") (at 130 110) (property "Reference" "R2" (at 0 0 0) (layer "F.SilkS") (effects (font (size 1 1))))
		(pad "1" smd rect (at 0 0) (size 1 1) (layers "F.Cu") (net "N1")))
	(footprint "R" (layer "F.Cu") (at 120 120) (property "Reference" "R3" (at 0 0 0) (layer "F.SilkS") (effects (font (size 1 1))))
		(pad "1" smd rect (at 0 0) (size 1 1) (layers "F.Cu") (net "N1")))
	(segment (start 110 110) (end 130 110) (width 0.25) (layer "F.Cu") (net "N1") (uuid "00000000-0000-0000-0000-000000000001"))
	(segment (start 130 110) (end 120 120) (width 0.25) (layer "F.Cu") (net "N1") (uuid "00000000-0000-0000-0000-000000000002"))
)"#;

    #[test]
    fn from_to_paths_follow_kicad() {
        let mut board = crate::pcb::parse_board(BOARD).expect("the test board parses");
        let connectivity = build_connectivity(&mut board);
        let mut cache = FromToCache::default();
        cache.rebuild(&board);
        let first = ItemRef::Track(0);
        assert!(cache.is_on_from_to_path(&board, &connectivity, first, "R1-1", "R3-1"));
        assert!(!cache.is_on_from_to_path(&board, &connectivity, first, "R2-1", "R3-1"));
        let pads = |f| ItemRef::Pad { footprint: f, pad: 0 };
        let items = BTreeSet::from([pads(0), pads(2), ItemRef::Track(0), ItemRef::Track(1)]);
        let path = cache.query_from_to_path(&items).expect("the R1-1 to R3-1 path is cached");
        assert!(path.is_unique);
        assert_eq!((path.from_name.as_str(), path.to_name.as_str()), ("R1-1", "R3-1"));
        assert!(!cache.is_on_from_to_path(&board, &connectivity, first, "R1-1", "R3*"));
    }
}
