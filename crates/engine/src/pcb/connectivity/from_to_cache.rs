// Port of KiCad 10.0.8 pcbnew/connectivity/from_to_cache.cpp.

use std::collections::{BTreeSet, VecDeque};
use std::sync::{Arc, Mutex};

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
    endpoints: Arc<Vec<FtEndpoint>>,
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

fn paths_between(endpoints: &[FtEndpoint], nets_taken_as_routed: bool, board: &Board, connectivity: &ConnectivityData, from: &str, to: &str) -> Vec<FtPath> {
    let mut paths: Vec<FtPath> = endpoints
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
        let cluster = if nets_taken_as_routed { pads_of_net(board, path.net) } else { connectivity.connected_items_clean(board, path.from, false, true) };
        for pitem in cluster {
            if pitem == path.from || !matches!(pitem, ItemRef::Pad { .. }) {
                continue;
            }
            let to_name = pad_name(board, pitem);
            for endpoint in endpoints.iter().filter(|e| e.parent == pitem) {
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
    let mut found = Vec::new();
    for mut path in paths {
        let Some(to) = path.to else { continue };
        if nets_taken_as_routed {
            path.path_items.extend([path.from, to]);
            path.path_items.extend((0..board.tracks.len() as u32).filter(|&index| board.tracks[index as usize].net() == path.net).map(ItemRef::Track));
            found.push(path);
            continue;
        }
        let (cn_from, cn_to) = (algo.item_entry(path.from)[0], algo.item_entry(to)[0]);
        let (result, upath) = unique_path_between_nodes(&algo.list, cn_from, cn_to);
        path.is_unique = result == PathStatus::Ok;
        if result == PathStatus::NoPath {
            continue;
        }
        path.path_items.extend(upath.iter().map(|&item| algo.list.items[item].parent));
        found.push(path);
    }
    found
}

impl FromToCache {
    fn build_endpoint_list(&mut self, board: &Board) {
        let mut endpoints = Vec::new();
        for (f, footprint) in board.footprints.iter().enumerate() {
            for (p, pad) in footprint.pads.iter().enumerate() {
                let parent = ItemRef::Pad { footprint: f as u32, pad: p as u32 };
                endpoints.push(FtEndpoint { name: format!("{}-{}", footprint.reference(), pad.number), parent });
                endpoints.push(FtEndpoint { name: footprint.reference().to_string(), parent });
            }
        }
        self.endpoints = Arc::new(endpoints);
    }

    fn known(&self, item: ItemRef, from: &str, to: &str) -> Option<bool> {
        let mut paths = self.paths.iter().filter(|p| p.from_wildcard == from && p.to_wildcard == to).peekable();
        paths.peek()?;
        Some(paths.any(|path| path.path_items.contains(&item)))
    }

    fn keep(&mut self, from: &str, to: &str, found: Vec<FtPath>) {
        if !self.paths.iter().any(|p| p.from_wildcard == from && p.to_wildcard == to) {
            self.paths.extend(found);
        }
    }

    pub fn is_on_from_to_path(shared: &Mutex<Option<FromToCache>>, board: &Board, connectivity: &ConnectivityData, item: ItemRef, from: &str, to: &str) -> bool {
        let lock = || shared.lock().expect("the lock is not poisoned");
        let (endpoints, nets_taken_as_routed) = {
            let guard = lock();
            let Some(cache) = guard.as_ref() else { return false };
            if let Some(on) = cache.known(item, from, to) {
                return on;
            }
            (Arc::clone(&cache.endpoints), cache.nets_taken_as_routed)
        };
        // Forced by rayon: the cluster search runs on the pool, and a worker that waits there may take another job that asks for a path, so no lock is held here.
        let found = paths_between(&endpoints, nets_taken_as_routed, board, connectivity, from, to);
        let on = found.iter().any(|path| path.path_items.contains(&item));
        if let Some(cache) = lock().as_mut() {
            cache.keep(from, to, found);
        }
        on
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
        let shared = Mutex::new(Some(cache));
        let first = ItemRef::Track(0);
        let on = |from: &str, to: &str| FromToCache::is_on_from_to_path(&shared, &board, &connectivity, first, from, to);
        assert!(on("R1-1", "R3-1"));
        assert!(!on("R2-1", "R3-1"));
        let pads = |f| ItemRef::Pad { footprint: f, pad: 0 };
        let items = BTreeSet::from([pads(0), pads(2), ItemRef::Track(0), ItemRef::Track(1)]);
        {
            let guard = shared.lock().unwrap();
            let path = guard.as_ref().unwrap().query_from_to_path(&items).expect("the R1-1 to R3-1 path is cached");
            assert!(path.is_unique);
            assert_eq!((path.from_name.as_str(), path.to_name.as_str()), ("R1-1", "R3-1"));
        }
        assert!(!on("R1-1", "R3*"));
    }

    #[test]
    fn a_rebuild_beside_a_query_does_not_change_the_answer() {
        let mut board = crate::pcb::parse_board(BOARD).expect("the test board parses");
        let connectivity = build_connectivity(&mut board);
        let fresh = || {
            let mut cache = FromToCache::default();
            cache.rebuild(&board);
            cache
        };
        let shared = Mutex::new(Some(fresh()));
        let done = std::sync::atomic::AtomicBool::new(false);
        let wrong = std::thread::scope(|scope| {
            scope.spawn(|| {
                while !done.load(std::sync::atomic::Ordering::Relaxed) {
                    *shared.lock().unwrap() = Some(fresh());
                }
            });
            let wrong = (0..20_000).filter(|_| !FromToCache::is_on_from_to_path(&shared, &board, &connectivity, ItemRef::Track(0), "R1-1", "R3-1")).count();
            done.store(true, std::sync::atomic::Ordering::Relaxed);
            wrong
        });
        assert_eq!(wrong, 0, "of 20000 questions about an item on the path, {wrong} answered no");
    }
}
