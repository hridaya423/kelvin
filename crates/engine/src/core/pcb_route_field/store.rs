use std::collections::hash_map::DefaultHasher;
use std::collections::VecDeque;
use std::hash::{Hash, Hasher};

use rustc_hash::FxHashMap;

use crate::geom::V2;
use crate::pcb::track::BoardTrack;
use crate::router::pns_item::NetHandle;
use crate::router::pns_kicad_iface::BoardChange;
use crate::router::router_tool::FieldProbe;

use super::{CAP, CELLS};

const BUDGET: usize = 256 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(in crate::core) struct WorldStamp(u64);

impl WorldStamp {
    pub(in crate::core) fn of(laid: &[BoardChange]) -> WorldStamp {
        let mut hasher = DefaultHasher::new();
        for change in laid {
            std::mem::discriminant(change).hash(&mut hasher);
            match change {
                BoardChange::Add { item, .. } => shape_of(item, &mut hasher),
                BoardChange::Modify(item) => {
                    item.uuid().hash(&mut hasher);
                    shape_of(item, &mut hasher);
                }
                BoardChange::Remove(uuid) => uuid.hash(&mut hasher),
                BoardChange::MoveFootprint { .. } => format!("{change:?}").hash(&mut hasher),
            }
        }
        WorldStamp(hasher.finish())
    }
}

fn shape_of(item: &BoardTrack, hasher: &mut DefaultHasher) {
    match item {
        BoardTrack::Track(track) => (0u8, track.net, track.layer.0, track.width, track.start, track.mid, track.end, track.locked, track.has_solder_mask, track.local_solder_mask_margin).hash(hasher),
        BoardTrack::Via(via) => {
            (1u8, via.net, via.pos, via.locked, via.is_free).hash(hasher);
            format!("{:?} {:?} {:?}", via.via_type, via.padstack, via.zone_layer_overrides).hash(hasher);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct Key {
    pub(super) world: WorldStamp,
    pub(super) net: NetHandle,
    pub(super) partner: Option<NetHandle>,
    pub(super) probe: FieldProbe,
    pub(super) corner: V2,
}

pub(super) struct Kept {
    cells: Option<Box<[i32]>>,
    pub(super) obstacles: usize,
    pub(super) stamped: usize,
}

impl Kept {
    pub(super) fn cells(&self) -> Box<[i32]> {
        self.cells.clone().unwrap_or_else(|| vec![CAP; CELLS].into_boxed_slice())
    }
}

#[derive(Default)]
pub(in crate::core) struct TileStore {
    tiles: FxHashMap<Key, Kept>,
    oldest: VecDeque<Key>,
    bytes: usize,
}

fn size(cells: &Option<Box<[i32]>>) -> usize {
    std::mem::size_of::<(Key, Kept)>() + cells.as_ref().map_or(0, |cells| std::mem::size_of_val(&**cells))
}

impl TileStore {
    pub(super) fn get(&self, key: &Key) -> Option<&Kept> {
        self.tiles.get(key)
    }

    pub(super) fn keep(&mut self, key: Key, cells: &[i32], obstacles: usize, stamped: usize) {
        let cells = cells.iter().any(|&slack| slack != CAP).then(|| Box::from(cells));
        self.bytes += size(&cells);
        if self.tiles.insert(key, Kept { cells, obstacles, stamped }).is_none() {
            self.oldest.push_back(key);
        }
        while self.bytes > BUDGET {
            let Some(gone) = self.oldest.pop_front().and_then(|key| self.tiles.remove(&key)) else { break };
            self.bytes -= size(&gone.cells);
        }
    }
}
