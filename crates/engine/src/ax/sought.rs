use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};

use crate::core::{BoardItems, board_item_map};
use crate::kiid::Kiid;
use crate::pcb::board::Board;
use crate::pcb::expr::item::{ItemId, each_item};

const SCANS_BEFORE_MAP: usize = 24;

pub struct Sought {
    board: Arc<Board>,
    map: OnceLock<Arc<BoardItems>>,
    scans: AtomicUsize,
}

impl Sought {
    pub fn new(board: Arc<Board>) -> Sought {
        Sought { board, map: OnceLock::new(), scans: AtomicUsize::new(0) }
    }

    pub fn with_map(board: Arc<Board>, items: Arc<BoardItems>) -> Sought {
        let sought = Sought::new(board);
        let _ = sought.map.set(items);
        sought
    }

    pub fn sharing_or_first(&self, uuid: &Kiid) -> (Vec<ItemId>, Option<ItemId>) {
        let map = match self.map.get() {
            Some(map) => Some(map),
            None if self.scans.fetch_add(1, Ordering::Relaxed) < SCANS_BEFORE_MAP => None,
            None => Some(self.map.get_or_init(|| Arc::new(board_item_map(&self.board)))),
        };
        if let Some(map) = map {
            return (map.sharing(uuid).to_vec(), map.get(uuid).copied());
        }
        let mut matches = Vec::new();
        each_item(&self.board, &mut |item| {
            if item.uuid(&self.board) == *uuid {
                matches.push(item);
            }
        });
        let first = matches.first().copied();
        if matches.len() > 1 { (matches, first) } else { (Vec::new(), first) }
    }
}
