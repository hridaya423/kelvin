// Port of KiCad 10.0.8 pcbnew/ratsnest/ratsnest_view_item.cpp (ViewDraw: which unconnected edges are drawn, the cross of a zero edge, the curve) and pcbnew/tools/pcb_control.cpp (RatsnestModeCycle, NetColorModeCycle).

use std::collections::{HashMap, HashSet};

use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::connectivity::UnconnectedEdge;
use kelvin_engine::pcb::layer::Lset;

pub const CROSS_SIZE: i32 = 200_000;
const CURVE_BOW: f64 = 0.1;
const CURVE_SEGMENTS: usize = 24;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    All,
    Visible,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NetColorMode {
    All,
    #[default]
    Ratsnest,
    Off,
}

impl NetColorMode {
    pub fn from_index(index: i64) -> NetColorMode {
        match index {
            0 => NetColorMode::All,
            2 => NetColorMode::Off,
            _ => NetColorMode::Ratsnest,
        }
    }

    pub fn index(self) -> i64 {
        match self {
            NetColorMode::All => 0,
            NetColorMode::Ratsnest => 1,
            NetColorMode::Off => 2,
        }
    }

    pub fn cycle(self) -> NetColorMode {
        match self {
            NetColorMode::All => NetColorMode::Ratsnest,
            NetColorMode::Ratsnest => NetColorMode::Off,
            NetColorMode::Off => NetColorMode::All,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            NetColorMode::All => "All nets",
            NetColorMode::Ratsnest => "Ratsnest only",
            NetColorMode::Off => "Off",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Edge {
    pub net: i32,
    pub source: V2,
    pub target: V2,
    pub source_item: Kiid,
    pub target_item: Kiid,
    pub source_layers: Lset,
    pub target_layers: Lset,
    pub visible: bool,
}

impl Edge {
    pub fn new(edge: &UnconnectedEdge, source_item: Kiid, target_item: Kiid, source_layers: Lset, target_layers: Lset) -> Edge {
        Edge { net: edge.net, source: edge.source_pos, target: edge.target_pos, source_item, target_item, source_layers, target_layers, visible: edge.visible }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rules {
    pub global: bool,
    pub mode: Mode,
    pub curved: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Local {
    base: bool,
    overrides: HashMap<Kiid, bool>,
}

impl Local {
    pub fn new(base: bool) -> Local {
        Local { base, overrides: HashMap::new() }
    }

    pub fn reset(&mut self, shown: bool) {
        self.base = shown;
        self.overrides.clear();
    }

    pub fn visible(&self, item: Kiid) -> bool {
        self.overrides.get(&item).copied().unwrap_or(self.base)
    }

    pub fn set(&mut self, item: Kiid, visible: bool) {
        self.overrides.insert(item, visible);
    }
}

pub fn cycle(rules: Rules) -> Rules {
    match (rules.global, rules.mode) {
        (false, _) => Rules { global: true, mode: Mode::All, ..rules },
        (true, Mode::All) => Rules { mode: Mode::Visible, ..rules },
        (true, Mode::Visible) => Rules { global: false, ..rules },
    }
}

pub fn curve_control_point(source: V2, target: V2) -> [f64; 2] {
    let span = [f64::from(target.x) - f64::from(source.x), f64::from(target.y) - f64::from(source.y)];
    [f64::from(source.x) + 0.5 * span[0] - CURVE_BOW * span[1], f64::from(source.y) + 0.5 * span[1] + CURVE_BOW * span[0]]
}

fn curve(source: V2, target: V2) -> Vec<[V2; 2]> {
    let control = curve_control_point(source, target);
    let (a, b) = ([f64::from(source.x), f64::from(source.y)], [f64::from(target.x), f64::from(target.y)]);
    let point = |t: f64| {
        let u = 1.0 - t;
        let at = |i: usize| u * u * u * a[i] + 3.0 * u * u * t * control[i] + 3.0 * u * t * t * control[i] + t * t * t * b[i];
        V2::new(at(0).round() as i32, at(1).round() as i32)
    };
    let points: Vec<V2> = (0..=CURVE_SEGMENTS).map(|step| if step == 0 { source } else if step == CURVE_SEGMENTS { target } else { point(step as f64 / CURVE_SEGMENTS as f64) }).collect();
    points.windows(2).map(|pair| [pair[0], pair[1]]).collect()
}

fn cross(at: V2) -> [[V2; 2]; 2] {
    let (d, e) = (V2::new(CROSS_SIZE, CROSS_SIZE), V2::new(CROSS_SIZE, -CROSS_SIZE));
    [[at - d, at + d], [at - e, at + e]]
}

pub fn segments(rules: Rules, edges: &[Edge], hidden_nets: &HashSet<i32>, local: &Local, visible_layers: Lset) -> Vec<(i32, [V2; 2])> {
    let mut lines = Vec::new();
    for edge in edges {
        if !edge.visible || hidden_nets.contains(&edge.net) {
            continue;
        }
        let (source, target) = (local.visible(edge.source_item), local.visible(edge.target_item));
        let mut show = if rules.global { source && target } else { source || target };
        if rules.mode == Mode::Visible && show {
            show = edge.source_layers.and(visible_layers).any() && edge.target_layers.and(visible_layers).any();
        }
        if !show {
            continue;
        }
        let drawn = if edge.source == edge.target {
            cross(edge.source).to_vec()
        } else if rules.curved {
            curve(edge.source, edge.target)
        } else {
            vec![[edge.source, edge.target]]
        };
        lines.extend(drawn.into_iter().map(|line| (edge.net, line)));
    }
    lines
}

#[cfg(test)]
mod tests {
    use kelvin_engine::pcb::layer::PcbLayerId;
    use kelvin_engine::settings::layer_ids::{B_CU, F_CU};

    use super::*;

    fn layers(layer: i32) -> Lset {
        let mut set = Lset::default();
        set.set(PcbLayerId(layer));
        set
    }

    fn edge(net: i32, source: (V2, Kiid, i32), target: (V2, Kiid, i32)) -> Edge {
        Edge { net, source: source.0, target: target.0, source_item: source.1, target_item: target.1, source_layers: layers(source.2), target_layers: layers(target.2), visible: true }
    }

    #[test]
    fn the_cycle_goes_from_all_layers_to_visible_layers_to_none_and_back_to_all_layers() {
        let off = Rules::default();
        let all = cycle(off);
        assert_eq!((all.global, all.mode), (true, Mode::All));
        let visible = cycle(all);
        assert_eq!((visible.global, visible.mode), (true, Mode::Visible));
        let none = cycle(visible);
        assert!(!none.global);
        assert_eq!(cycle(none).mode, Mode::All);
    }

    #[test]
    fn the_net_colour_mode_cycles_all_nets_ratsnest_only_and_off_and_keeps_its_index_of_the_project_file() {
        let all = NetColorMode::All;
        assert_eq!((all.cycle(), all.cycle().cycle(), all.cycle().cycle().cycle()), (NetColorMode::Ratsnest, NetColorMode::Off, NetColorMode::All));
        for mode in [NetColorMode::All, NetColorMode::Ratsnest, NetColorMode::Off] {
            assert_eq!(NetColorMode::from_index(mode.index()), mode);
        }
        assert_eq!(NetColorMode::default(), NetColorMode::Ratsnest, "KiCad starts with the ratsnest in the colours of its nets");
    }

    #[test]
    fn a_zero_edge_is_a_cross_and_a_curve_leaves_the_chord_by_a_tenth_of_the_span() {
        let (a, b, c) = (Kiid::random(), Kiid::random(), Kiid::random());
        let edges = [edge(1, (V2::new(0, 0), a, F_CU), (V2::new(0, 0), b, F_CU)), edge(1, (V2::new(0, 0), a, F_CU), (V2::new(1_000_000, 0), c, F_CU))];
        let rules = Rules { global: true, mode: Mode::All, curved: false };
        let local = Local::new(true);
        let straight = segments(rules, &edges, &HashSet::new(), &local, Lset::all_cu());
        assert_eq!(straight.len(), 3, "two lines of the cross and one line");
        let curved = segments(Rules { curved: true, ..rules }, &edges, &HashSet::new(), &local, Lset::all_cu());
        assert_eq!(curved.len(), 2 + CURVE_SEGMENTS);
        let control = curve_control_point(V2::new(0, 0), V2::new(1_000_000, 0));
        assert_eq!(control, [500_000.0, 100_000.0]);
        let middle = curved[2 + CURVE_SEGMENTS / 2].1[0];
        assert!(middle.y > 50_000 && middle.y < 100_000, "the curve bows to the side of the control point: {middle:?}");
    }

    #[test]
    fn the_local_flags_of_both_ends_decide_with_the_global_state_and_the_hidden_nets_and_layers_filter() {
        let (a, b) = (Kiid::random(), Kiid::random());
        let edges = [edge(1, (V2::new(0, 0), a, F_CU), (V2::new(10, 0), b, B_CU))];
        let on = Rules { global: true, mode: Mode::All, curved: false };
        let count = |rules: Rules, local: &Local, hidden: &HashSet<i32>, visible: Lset| segments(rules, &edges, hidden, local, visible).len();
        let mut local = Local::new(true);
        assert_eq!(count(on, &local, &HashSet::new(), Lset::all_cu()), 1);
        local.set(a, false);
        assert_eq!(count(on, &local, &HashSet::new(), Lset::all_cu()), 0, "with the global ratsnest on, one hidden end hides the line");
        let off = Rules { global: false, ..on };
        assert_eq!(count(off, &local, &HashSet::new(), Lset::all_cu()), 1, "with it off, one shown end shows the line");
        local.set(b, false);
        assert_eq!(count(off, &local, &HashSet::new(), Lset::all_cu()), 0);
        let mut shown = Local::new(true);
        assert_eq!(count(on, &shown, &HashSet::from([1]), Lset::all_cu()), 0, "a hidden net draws nothing");
        let visible = Rules { mode: Mode::Visible, ..on };
        assert_eq!(count(visible, &shown, &HashSet::new(), layers(F_CU)), 0, "both ends need a visible layer");
        assert_eq!(count(visible, &shown, &HashSet::new(), layers(F_CU).or(layers(B_CU))), 1);
        shown.reset(false);
        assert_eq!(count(on, &shown, &HashSet::new(), Lset::all_cu()), 0, "a reset to hidden clears the flags of every item");
    }
}
