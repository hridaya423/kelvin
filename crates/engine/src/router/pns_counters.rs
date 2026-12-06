use std::cell::Cell;
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Counter {
    WorldBuilds,
    BoardClones,
    NodeBranches,
    BranchItemsCopied,
    CollisionPairs,
    ShoveIterations,
    JointScans,
    RulesBuilds,
    TuningItemsBuilt,
    NsBoardClone,
    NsRulesBuild,
    NsIfaceNew,
    NsWorldSync,
}

const NAMES: [(&str, Counter); 13] = [
    ("world_builds", Counter::WorldBuilds),
    ("board_clones", Counter::BoardClones),
    ("node_branches", Counter::NodeBranches),
    ("branch_items_copied", Counter::BranchItemsCopied),
    ("collision_pairs", Counter::CollisionPairs),
    ("shove_iterations", Counter::ShoveIterations),
    ("joint_scans", Counter::JointScans),
    ("rules_builds", Counter::RulesBuilds),
    ("tuning_items_built", Counter::TuningItemsBuilt),
    ("ns_board_clone", Counter::NsBoardClone),
    ("ns_rules_build", Counter::NsRulesBuild),
    ("ns_iface_new", Counter::NsIfaceNew),
    ("ns_world_sync", Counter::NsWorldSync),
];

thread_local! {
    static COUNTS: [Cell<u64>; 13] = const { [const { Cell::new(0) }; 9] };
}

pub fn bump(counter: Counter) {
    add(counter, 1);
}

pub fn add(counter: Counter, n: u64) {
    COUNTS.with(|counts| {
        let cell = &counts[counter as usize];
        cell.set(cell.get() + n);
    });
}

pub fn get(counter: Counter) -> u64 {
    COUNTS.with(|counts| counts[counter as usize].get())
}

pub fn reset() {
    COUNTS.with(|counts| counts.iter().for_each(|cell| cell.set(0)));
}

pub fn snapshot() -> Vec<(&'static str, u64)> {
    NAMES.iter().map(|(name, counter)| (*name, get(*counter))).collect()
}

pub struct Span(Counter, Instant);

pub fn span(counter: Counter) -> Span {
    Span(counter, Instant::now())
}

impl Drop for Span {
    fn drop(&mut self) {
        add(self.0, self.1.elapsed().as_nanos() as u64);
    }
}
