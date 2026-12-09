// Port of KiCad 10.0.8 pcbnew/tools/pcb_selection_tool.cpp (pruneObscuredSelectionCandidates) and common/lset.cpp (LSET::SeqStackupTop2Bottom).

use std::collections::HashSet;
use std::hash::Hash;

use kelvin_engine::pcb::layer::{
    B_ADHES, B_CRTYD, B_FAB, B_MASK, B_PASTE, B_SILKS, CMTS_USER, DWGS_USER, ECO1_USER, ECO2_USER, EDGE_CUTS, F_ADHES, F_CRTYD, F_FAB, F_MASK, F_PASTE, F_SILKS,
    Lset, MARGIN, PcbLayerId, UNDEFINED_LAYER, USER_1,
};

pub struct Entry<K> {
    pub key: K,
    pub layers: Lset,
    pub parent: Option<K>,
    pub keepout: bool,
}

pub fn stackup_top_to_bottom(set: Lset, selected: PcbLayerId) -> Vec<PcbLayerId> {
    let mut seq = set.seq_of(&[EDGE_CUTS, MARGIN, DWGS_USER, CMTS_USER, ECO1_USER, ECO2_USER]);
    seq.extend(set.seq().into_iter().filter(|layer| !layer.is_copper() && layer.0 >= USER_1.0));
    seq.extend(set.seq_of(&[F_FAB, F_SILKS, F_PASTE, F_ADHES, F_MASK, F_CRTYD]));
    seq.extend(set.cu_stack());
    seq.extend(set.seq_of(&[B_CRTYD, B_MASK, B_ADHES, B_PASTE, B_SILKS, B_FAB]));
    if selected != UNDEFINED_LAYER
        && let Some(at) = seq.iter().position(|layer| *layer == selected)
    {
        seq.remove(at);
        seq.insert(0, selected);
    }
    seq
}

struct Slice {
    position: usize,
    opacity: f64,
    entry: usize,
    layer: PcbLayerId,
}

pub fn obscured<K: Copy + Eq + Hash>(
    entries: &[Entry<K>],
    enabled: Lset,
    visible: Lset,
    active: PcbLayerId,
    limit: f64,
    alpha: impl Fn(&Entry<K>, PcbLayerId) -> f64,
) -> Vec<K> {
    if entries.len() < 2 {
        return Vec::new();
    }
    let stack = stackup_top_to_bottom(enabled, active);
    let Some(&top) = stack.first() else { return Vec::new() };
    let mut slices: Vec<Slice> = Vec::new();
    for (entry, item) in entries.iter().enumerate() {
        let shown = item.layers.and(enabled).and(visible);
        for (position, &layer) in stack.iter().enumerate().filter(|(_, layer)| shown.contains(**layer)) {
            let opacity = alpha(item, layer);
            if opacity == 0.0 {
                continue;
            }
            slices.push(Slice { position, opacity: if item.keepout { 0.0 } else { opacity }, entry, layer });
        }
    }
    slices.sort_by(|a, b| a.position.cmp(&b.position).then(b.opacity.total_cmp(&a.opacity)));
    let mut seen: HashSet<K> = HashSet::new();
    let mut removed: Vec<K> = Vec::new();
    let mut stackup_opacity = 0.0_f64;
    let mut last_visible = UNDEFINED_LAYER;
    for slice in &slices {
        let item = &entries[slice.entry];
        if last_visible == UNDEFINED_LAYER {
            stackup_opacity = slice.opacity;
            last_visible = slice.layer;
            seen.insert(item.key);
            continue;
        }
        if slice.layer == top {
            seen.insert(item.key);
        } else {
            let ignored = seen.contains(&item.key) || item.parent.is_some_and(|parent| seen.contains(&parent)) || item.keepout;
            if slice.opacity * (1.0 - stackup_opacity) <= limit && !ignored {
                if !removed.contains(&item.key) {
                    removed.push(item.key);
                }
            } else {
                seen.insert(item.key);
            }
        }
        if slice.layer != last_visible {
            stackup_opacity = (stackup_opacity + slice.opacity * (1.0 - stackup_opacity)).min(1.0);
            last_visible = slice.layer;
        }
    }
    let mut left = entries.len();
    removed.retain(|_| {
        left -= 1;
        left >= 1
    });
    removed
}

#[cfg(test)]
mod tests {
    use kelvin_engine::pcb::layer::{B_CU, F_CU, F_SILKS};

    use super::*;

    fn entry(key: u32, layer: PcbLayerId) -> Entry<u32> {
        Entry { key, layers: Lset::of(&[layer]), parent: None, keepout: false }
    }

    fn board_layers() -> Lset {
        Lset::of(&[F_CU, B_CU, F_SILKS, EDGE_CUTS])
    }

#[test]
    fn stackup_and_obscured_cases() {
        let label = "the_stackup_runs_from_the_top_with_the_active_layer_first";
        assert_eq!(stackup_top_to_bottom(board_layers(), UNDEFINED_LAYER), vec![EDGE_CUTS, F_SILKS, F_CU, B_CU], "{label}");
        assert_eq!(stackup_top_to_bottom(board_layers(), B_CU), vec![B_CU, EDGE_CUTS, F_SILKS, F_CU], "{label}");
        let label = "an_opaque_item_above_hides_the_one_below_and_the_active_layer_shows_everything";
        let entries = [entry(1, F_CU), entry(2, B_CU)];
        let all = Lset::all_cu().or(board_layers());
        let opaque = |_: &Entry<u32>, _: PcbLayerId| 1.0;
        assert_eq!(obscured(&entries, board_layers(), all, F_CU, 0.5, opaque), vec![2], "{label}: the click keeps the upper item");
        assert_eq!(obscured(&entries, board_layers(), all, B_CU, 0.5, opaque), vec![1], "{label}: with the bottom layer active the bottom item is the upper one");
        let faint = |_: &Entry<u32>, layer: PcbLayerId| if layer == F_CU { 0.2 } else { 1.0 };
        assert!(obscured(&entries, board_layers(), all, F_CU, 0.5, faint).is_empty(), "{label}: a faint item above leaves the item below visible: 1.0 * 0.8 > 0.5");
        let hidden = Lset::of(&[F_CU]);
        assert!(obscured(&entries, board_layers(), hidden, F_CU, 0.5, opaque).is_empty(), "{label}: a layer that is not visible hides nothing");
        let label = "a_child_of_a_visible_parent_and_a_keepout_are_not_pruned";
        let child = Entry { key: 2, layers: Lset::of(&[B_CU]), parent: Some(1), keepout: false };
        let parent = Entry { key: 1, layers: Lset::of(&[F_CU]), parent: None, keepout: false };
        let all = board_layers();
        let opaque = |_: &Entry<u32>, _: PcbLayerId| 1.0;
        assert!(obscured(&[parent, child], all, all, F_CU, 0.5, opaque).is_empty(), "{label}");
        let keepout = Entry { key: 3, layers: Lset::of(&[B_CU]), parent: None, keepout: true };
        assert!(obscured(&[entry(1, F_CU), keepout], all, all, F_CU, 0.5, opaque).is_empty(), "{label}");
        let label = "the_last_candidate_is_never_removed";
        let all = board_layers();
        let entries = [entry(1, F_CU), entry(2, B_CU), entry(3, B_CU)];
        let removed = obscured(&entries, all, all, F_CU, 0.5, |_, _| 1.0);
        assert_eq!(removed, vec![2, 3], "{label}");
        let two = [entry(1, F_CU), entry(2, F_CU)];
        assert!(obscured(&two, all, all, F_CU, 0.5, |_, _| 1.0).is_empty(), "{label}: everything on the active layer stays");
        let below = [entry(1, B_CU), entry(2, B_CU)];
        assert_eq!(obscured(&below, all, all, F_CU, 0.5, |_, _| 1.0), vec![2], "{label}: KiCad takes the first item as the whole stackup opacity, so its twin below the active layer goes");
    }

}
