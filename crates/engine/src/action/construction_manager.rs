// Port of KiCad 10.0.8 common/tool/construction_manager.cpp (CONSTRUCTION_MANAGER, ACTIVATION_HELPER), without a view handler and without a wxTimer:
// the caller passes the time in milliseconds and calls tick, and a batch holds the ids of its items, not their drawables.

use std::collections::{HashSet, VecDeque};
use std::hash::{DefaultHasher, Hash, Hasher};

use crate::kiid::Kiid;

const MAX_TEMPORARY_BATCHES: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ConstructionItem {
    pub item: Kiid,
    pub extension_only: bool,
}

pub type ConstructionItemBatch = Vec<ConstructionItem>;

#[derive(Debug, Clone)]
struct PendingBatch {
    tag: u64,
    batch: ConstructionItemBatch,
    persistent: bool,
    due: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct ConstructionManager {
    timeout_ms: u64,
    persistent_batch: Option<ConstructionItemBatch>,
    temporary_batches: VecDeque<ConstructionItemBatch>,
    involved_items: HashSet<Kiid>,
    pending: Option<PendingBatch>,
    last_accepted_tag: Option<u64>,
}

impl Default for ConstructionManager {
    fn default() -> ConstructionManager {
        ConstructionManager::new(500)
    }
}

fn hash_construction_batch_sources(batch: &ConstructionItemBatch, persistent: bool) -> u64 {
    let mut hasher = DefaultHasher::new();
    persistent.hash(&mut hasher);
    for item in batch {
        item.item.hash(&mut hasher);
    }
    hasher.finish()
}

impl ConstructionManager {
    pub fn new(timeout_ms: u64) -> ConstructionManager {
        ConstructionManager {
            timeout_ms,
            persistent_batch: None,
            temporary_batches: VecDeque::new(),
            involved_items: HashSet::new(),
            pending: None,
            last_accepted_tag: None,
        }
    }

    pub fn set_timeout_ms(&mut self, timeout_ms: u64) {
        self.timeout_ms = timeout_ms;
    }

    pub fn propose_construction_items(&mut self, batch: ConstructionItemBatch, persistent: bool, now_ms: u64) {
        if batch.is_empty() {
            return;
        }
        let accept_immediately = persistent || self.temporary_batches.len() < MAX_TEMPORARY_BATCHES;
        let tag = hash_construction_batch_sources(&batch, persistent);
        if self.last_accepted_tag == Some(tag) || self.pending.as_ref().is_some_and(|pending| pending.tag == tag) {
            return;
        }
        self.pending = Some(PendingBatch { tag, batch, persistent, due: (!accept_immediately).then_some(now_ms + self.timeout_ms) });
        if accept_immediately {
            self.accept_pending_proposal();
        }
    }

    pub fn cancel_proposal(&mut self) {
        self.pending = None;
    }

    pub fn pending_due_ms(&self) -> Option<u64> {
        self.pending.as_ref().and_then(|pending| pending.due)
    }

    pub fn tick(&mut self, now_ms: u64) -> bool {
        if self.pending.as_ref().and_then(|pending| pending.due).is_some_and(|due| now_ms >= due) {
            return self.accept_pending_proposal();
        }
        false
    }

    fn accept_pending_proposal(&mut self) -> bool {
        let Some(pending) = self.pending.take() else { return false };
        self.last_accepted_tag = Some(pending.tag);
        self.accept_construction_items(pending)
    }

    fn accept_construction_items(&mut self, accepted: PendingBatch) -> bool {
        if accepted.persistent {
            self.persistent_batch = Some(accepted.batch);
        } else {
            if accepted.batch.iter().all(|item| self.involved_items.contains(&item.item)) {
                return false;
            }
            while self.temporary_batches.len() >= MAX_TEMPORARY_BATCHES {
                self.temporary_batches.pop_front();
            }
            self.temporary_batches.push_back(accepted.batch);
        }
        self.involved_items.clear();
        let batches = self.persistent_batch.iter().chain(self.temporary_batches.iter());
        self.involved_items.extend(batches.flatten().map(|item| item.item));
        true
    }

    pub fn involves_all_given_real_items(&self, items: &[Kiid]) -> bool {
        items.iter().all(|item| self.involved_items.contains(item))
    }

    pub fn get_construction_items(&self) -> Vec<ConstructionItem> {
        self.persistent_batch.iter().chain(self.temporary_batches.iter()).flatten().copied().collect()
    }

    pub fn has_active_construction(&self) -> bool {
        self.persistent_batch.is_some() || !self.temporary_batches.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u128) -> Kiid {
        Kiid::parse(&format!("00000000-0000-4000-8000-{n:012}")).unwrap()
    }

    fn batch(ids: &[u128]) -> ConstructionItemBatch {
        ids.iter().map(|&n| ConstructionItem { item: id(n), extension_only: true }).collect()
    }

    #[test]
    fn a_temporary_batch_is_accepted_at_once_while_there_is_room_and_a_third_waits_for_the_timeout() {
        let mut manager = ConstructionManager::new(500);
        manager.propose_construction_items(batch(&[1]), false, 0);
        manager.propose_construction_items(batch(&[2]), false, 10);
        assert_eq!(manager.get_construction_items().len(), 2, "two temporary batches fit");
        manager.propose_construction_items(batch(&[3]), false, 20);
        assert!(!manager.involves_all_given_real_items(&[id(3)]), "no room: the proposal is pending");
        assert!(!manager.tick(519), "the timeout has not expired");
        assert!(manager.tick(520), "500 ms after the proposal the batch is accepted");
        assert!(manager.involves_all_given_real_items(&[id(2), id(3)]) && !manager.involves_all_given_real_items(&[id(1)]), "the oldest temporary batch left");
    }

    #[test]
    fn a_cancelled_proposal_never_activates_and_the_same_proposal_is_not_made_twice() {
        let mut manager = ConstructionManager::new(500);
        manager.propose_construction_items(batch(&[1]), false, 0);
        manager.propose_construction_items(batch(&[2]), false, 0);
        manager.propose_construction_items(batch(&[3]), false, 0);
        manager.cancel_proposal();
        assert!(!manager.tick(10_000), "a cancelled proposal is gone");
        manager.propose_construction_items(batch(&[3]), false, 100);
        manager.propose_construction_items(batch(&[3]), false, 400);
        assert!(!manager.tick(599), "the second identical proposal did not restart the timer, the first one still counts from 100");
        assert!(manager.tick(600));
        manager.propose_construction_items(batch(&[3]), false, 700);
        assert!(!manager.tick(10_000), "a proposal that was accepted last is not accepted again");
    }

    #[test]
    fn a_persistent_batch_replaces_the_previous_one_and_a_temporary_batch_without_new_items_is_dropped() {
        let mut manager = ConstructionManager::new(500);
        manager.propose_construction_items(batch(&[1]), true, 0);
        manager.propose_construction_items(batch(&[2]), true, 0);
        assert_eq!(manager.get_construction_items(), batch(&[2]), "one persistent batch is kept");
        manager.propose_construction_items(batch(&[2]), false, 0);
        assert_eq!(manager.get_construction_items().len(), 1, "item 2 is involved already");
        manager.propose_construction_items(Vec::new(), false, 0);
        assert!(manager.has_active_construction(), "an empty batch changes nothing");
        assert!(manager.involves_all_given_real_items(&[]), "no real item is always involved");
    }
}
