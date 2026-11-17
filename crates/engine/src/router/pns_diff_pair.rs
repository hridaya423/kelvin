// Port of KiCad 10.0.8 pcbnew/router/pns_diff_pair.h and pns_diff_pair.cpp.

use std::f64::consts::{FRAC_1_SQRT_2, SQRT_2};

use crate::geom::direction45::{AngleType, CornerMode, Direction45};
use crate::geom::seg::{Ecoord, Seg};
use crate::geom::shape::ShapeRef;
use crate::geom::shape_line_chain::ShapeLineChain;
use crate::geom::util::{ki_round, rescale_l};
use crate::geom::V2;

use super::pns_item::{Item, ItemBase, ItemId, ItemRef, NetHandle, ARC_T, SEGMENT_T, SOLID_T, VIA_T};
use super::pns_line::Line;
use super::pns_link_holder::LinkHolder;
use super::pns_node::World;
use super::pns_segment::Segment;
use super::pns_via::Via;

const ANG_OBTUSE: i32 = AngleType::Obtuse as i32;
const ANG_RIGHT: i32 = AngleType::Right as i32;
const ANG_STRAIGHT: i32 = AngleType::Straight as i32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RangedNum {
    pub value: i32,
    pub tolerance_plus: i32,
    pub tolerance_minus: i32,
}

impl RangedNum {
    pub fn new(value: i32, tolerance_plus: i32, tolerance_minus: i32) -> RangedNum {
        RangedNum { value, tolerance_plus, tolerance_minus }
    }

    pub fn matches(&self, other: i32) -> bool {
        other >= self.value - self.tolerance_minus && other <= self.value + self.tolerance_plus
    }
}

fn build_initial_trace(p0: V2, p1: V2, start_diagonal: bool) -> ShapeLineChain {
    Direction45::default().build_initial_trace(p0, p1, start_diagonal, CornerMode::Mitered45)
}

#[derive(Clone, Debug)]
pub struct DpGateway {
    pub entry_p: ShapeLineChain,
    pub entry_n: ShapeLineChain,
    pub has_entry_lines: bool,
    pub anchor_p: V2,
    pub anchor_n: V2,
    pub is_diagonal: bool,
    pub allowed_entry_angles: i32,
    pub priority: i32,
}

impl DpGateway {
    pub fn new(anchor_p: V2, anchor_n: V2, is_diagonal: bool) -> DpGateway {
        DpGateway::with_angles(anchor_p, anchor_n, is_diagonal, ANG_OBTUSE, 0)
    }

    pub fn with_angles(anchor_p: V2, anchor_n: V2, is_diagonal: bool, allowed_entry_angles: i32, priority: i32) -> DpGateway {
        DpGateway {
            entry_p: ShapeLineChain::new(),
            entry_n: ShapeLineChain::new(),
            has_entry_lines: false,
            anchor_p,
            anchor_n,
            is_diagonal,
            allowed_entry_angles,
            priority,
        }
    }

    pub fn is_diagonal(&self) -> bool {
        self.is_diagonal
    }

    pub fn anchor_p(&self) -> V2 {
        self.anchor_p
    }

    pub fn anchor_n(&self) -> V2 {
        self.anchor_n
    }

    pub fn allowed_angles(&self) -> i32 {
        self.allowed_entry_angles
    }

    pub fn priority(&self) -> i32 {
        self.priority
    }

    pub fn set_priority(&mut self, priority: i32) {
        self.priority = priority;
    }

    pub fn set_entry_lines(&mut self, entry_p: ShapeLineChain, entry_n: ShapeLineChain) {
        self.entry_p = entry_p;
        self.entry_n = entry_n;
        self.has_entry_lines = true;
    }

    pub fn entry_p(&self) -> &ShapeLineChain {
        &self.entry_p
    }

    pub fn entry_n(&self) -> &ShapeLineChain {
        &self.entry_n
    }

    pub fn entry(&self) -> DiffPair {
        DiffPair::from_chains(self.entry_p.clone(), self.entry_n.clone(), 0)
    }

    pub fn reverse(&mut self) {
        self.entry_n = self.entry_n.reverse();
        self.entry_p = self.entry_p.reverse();
    }

    pub fn has_entry_lines(&self) -> bool {
        self.has_entry_lines
    }
}

fn clone_prim(item: ItemRef<'_>) -> Item {
    item.to_item().expect("a primitive pair holds no holes").clone_item()
}

#[derive(Debug, Default)]
pub struct DpPrimitivePair {
    pub prim_p: Option<Item>,
    pub prim_n: Option<Item>,
    pub anchor_p: V2,
    pub anchor_n: V2,
}

impl Clone for DpPrimitivePair {
    fn clone(&self) -> DpPrimitivePair {
        DpPrimitivePair {
            prim_p: self.prim_p.as_ref().map(Item::clone_item),
            prim_n: self.prim_n.as_ref().map(Item::clone_item),
            anchor_p: self.anchor_p,
            anchor_n: self.anchor_n,
        }
    }
}

impl DpPrimitivePair {
    pub fn from_items(prim_p: ItemRef<'_>, prim_n: ItemRef<'_>) -> DpPrimitivePair {
        let prim_p = clone_prim(prim_p);
        let prim_n = clone_prim(prim_n);
        let anchor_p = prim_p.as_ref().anchor(0);
        let anchor_n = prim_n.as_ref().anchor(0);
        DpPrimitivePair { prim_p: Some(prim_p), prim_n: Some(prim_n), anchor_p, anchor_n }
    }

    pub fn from_anchors(anchor_p: V2, anchor_n: V2) -> DpPrimitivePair {
        DpPrimitivePair { prim_p: None, prim_n: None, anchor_p, anchor_n }
    }

    pub fn assign(&mut self, other: &DpPrimitivePair) {
        if let Some(p) = &other.prim_p {
            self.prim_p = Some(p.clone_item());
        }
        if let Some(n) = &other.prim_n {
            self.prim_n = Some(n.clone_item());
        }
        self.anchor_p = other.anchor_p;
        self.anchor_n = other.anchor_n;
    }

    pub fn set_anchors(&mut self, anchor_p: V2, anchor_n: V2) {
        self.anchor_p = anchor_p;
        self.anchor_n = anchor_n;
    }

    pub fn anchor_p(&self) -> V2 {
        self.anchor_p
    }

    pub fn anchor_n(&self) -> V2 {
        self.anchor_n
    }

    pub fn prim_p(&self) -> Option<ItemRef<'_>> {
        self.prim_p.as_ref().map(Item::as_ref)
    }

    pub fn prim_n(&self) -> Option<ItemRef<'_>> {
        self.prim_n.as_ref().map(Item::as_ref)
    }

    pub fn directional(&self) -> bool {
        match self.prim_p() {
            Some(p) => p.of_kind(SEGMENT_T | ARC_T),
            None => false,
        }
    }

    fn anchor_direction(item: ItemRef<'_>, p: V2) -> Direction45 {
        if !item.of_kind(SEGMENT_T | ARC_T) {
            return Direction45::default();
        }
        if item.anchor(0) == p {
            Direction45::from_vector(item.anchor(0) - item.anchor(1), false)
        } else {
            Direction45::from_vector(item.anchor(1) - item.anchor(0), false)
        }
    }

    pub fn dir_p(&self) -> Direction45 {
        DpPrimitivePair::anchor_direction(self.prim_p().expect("primitive pair has no P item"), self.anchor_p)
    }

    pub fn dir_n(&self) -> Direction45 {
        DpPrimitivePair::anchor_direction(self.prim_n().expect("primitive pair has no N item"), self.anchor_n)
    }

    pub fn cursor_orientation(&self, cursor_pos: V2) -> (V2, V2) {
        let prim_p = self.prim_p().expect("primitive pair has no P item");
        let prim_n = self.prim_n().expect("primitive pair has no N item");
        let a_p;
        let a_n;

        if let (Some(seg_p), Some(seg_n)) = (prim_p.as_segment(), prim_n.as_segment()) {
            a_p = prim_p.anchor(1);
            a_n = prim_n.anchor(1);
            let seg_p = *seg_p.seg();
            let seg_n = *seg_n.seg();
            if seg_p.b != seg_p.a && seg_n.b != seg_n.a && seg_p.approx_parallel(&seg_n, 1) {
                let midpoint = (a_p + a_n) / 2.0;
                let direction = (seg_p.b - seg_p.a).resize((a_p - a_n).euclidean_norm());
                return (midpoint, direction);
            }
        } else {
            a_p = prim_p.anchor(0);
            a_n = prim_n.anchor(0);
        }

        let midpoint = (a_p + a_n) / 2.0;
        let mut direction = (a_p - a_n).perpendicular();
        if direction.dot(cursor_pos - midpoint) < 0 {
            direction = -direction;
        }
        (midpoint, direction)
    }
}

fn angle(a: V2, b: V2) -> AngleType {
    Direction45::from_vector(a, false).angle(&Direction45::from_vector(b, false))
}

fn check_gap(p: &ShapeLineChain, n: &ShapeLineChain, gap: i32, entry_gap: i32, entry_mid: V2, transition_radius: i32) -> bool {
    let gap_sq = Seg::square(gap - 100);
    let relax_entry = entry_gap >= 0 && entry_gap < gap;
    let entry_gap_sq = if relax_entry { Seg::square(entry_gap - 100) } else { gap_sq };
    let radius_sq = Seg::square(transition_radius);

    for i in 0..p.segment_count() {
        let sp = p.csegment(i);
        let p_near_entry = relax_entry && ((sp.a + sp.b) / 2.0 - entry_mid).squared_euclidean_norm() <= radius_sq;

        for j in 0..n.segment_count() {
            let sn = n.csegment(j);
            let dist_sq = sp.squared_distance_seg(&sn);
            let mut limit_sq = gap_sq;
            if p_near_entry && ((sn.a + sn.b) / 2.0 - entry_mid).squared_euclidean_norm() <= radius_sq {
                limit_sq = entry_gap_sq;
            }
            if dist_sq < limit_sq {
                return false;
            }
        }
    }
    true
}

fn make_gap_vector(dir: V2, length: i32) -> V2 {
    let mut l = length / 2;
    if dir.euclidean_norm() == 0 {
        return dir;
    }
    loop {
        let rv = dir.resize(l);
        l += 1;
        if (rv * 2).euclidean_norm() >= length {
            return rv;
        }
    }
}

#[derive(Clone, Debug)]
pub struct DpGateways {
    pub gap: i32,
    pub via_gap: i32,
    pub via_diameter: i32,
    pub fit_vias: bool,
    pub gateways: Vec<DpGateway>,
}

impl DpGateways {
    pub fn new(gap: i32) -> DpGateways {
        DpGateways { gap, via_gap: gap, via_diameter: 0, fit_vias: true, gateways: Vec::new() }
    }

    pub fn clear(&mut self) {
        self.gateways.clear();
    }

    pub fn set_fit_vias(&mut self, enable: bool, diameter: i32, via_gap: i32) {
        self.fit_vias = enable;
        self.via_diameter = diameter;
        self.via_gap = if via_gap < 0 { self.gap } else { via_gap };
    }

    pub fn gateways(&mut self) -> &mut Vec<DpGateway> {
        &mut self.gateways
    }

    pub fn cgateways(&self) -> &[DpGateway] {
        &self.gateways
    }

    pub fn build_ortho_projections(&mut self, entries: &DpGateways, cursor_pos: V2, ortho_score: i32) {
        for g in &entries.gateways {
            let midpoint = (g.anchor_p() + g.anchor_n()) / 2.0;
            let guide_s = Seg::new(midpoint, midpoint + V2::new(1, 0));
            let guide_d = Seg::new(midpoint, midpoint + V2::new(1, 1));

            let proj_s = guide_s.line_project(cursor_pos);
            let proj_d = guide_d.line_project(cursor_pos);

            let dist_s = (proj_s - cursor_pos).euclidean_norm();
            let dist_d = (proj_d - cursor_pos).euclidean_norm();

            let proj = if dist_s < dist_d { proj_s } else { proj_d };

            let mut targets = DpGateways::new(self.gap);
            targets.via_gap = self.via_gap;
            targets.via_diameter = self.via_diameter;
            targets.fit_vias = self.fit_vias;
            targets.build_for_cursor(proj);

            for mut t in targets.gateways {
                t.set_priority(ortho_score);
                self.gateways.push(t);
            }
        }
    }

    pub fn fit_gateways(&self, entry: &DpGateways, target: &DpGateways, pref_diagonal: bool, dp: &mut DiffPair) -> bool {
        let mut best: Option<(ShapeLineChain, ShapeLineChain)> = None;
        let mut best_score = -1000;

        for g_entry in &entry.gateways {
            for g_target in &target.gateways {
                for preferred in [false, true] {
                    let mut score = if preferred { 0 } else { -3 };
                    score += g_entry.priority();
                    score += g_target.priority();

                    if score >= best_score {
                        let mut l = DiffPair::with_gap(self.gap);
                        let diagonal = if preferred { pref_diagonal } else { !pref_diagonal };
                        if l.build_initial(g_entry, g_target, diagonal) {
                            best = Some((l.p, l.n));
                            best_score = score;
                        }
                    }
                }
            }
        }

        match best {
            Some((p, n)) => {
                dp.set_gap(self.gap);
                dp.set_shape(p, n, false);
                true
            }
            None => false,
        }
    }

    fn check_diagonal_alignment(&self, a: V2, b: V2) -> bool {
        let dir = V2::new((a.x - b.x).abs(), (a.y - b.y).abs());
        (dir.x == 0 && dir.y != 0) || dir.x == dir.y || (dir.y == 0 && dir.x != 0)
    }

    pub fn filter_by_orientation(&mut self, angle_mask: i32, ref_orientation: Direction45) {
        self.gateways.retain(|dp| {
            let orient = Direction45::from_vector(dp.anchor_p() - dp.anchor_n(), false);
            orient.angle(&ref_orientation) as i32 & angle_mask == 0
        });
    }

    pub fn build_from_primitive_pair(&mut self, pair: &DpPrimitivePair, prefer_diagonal: bool) {
        let mut p0_p = V2::ZERO;
        let mut p0_n = V2::ZERO;
        let mut ortho_fan_distance = 0;
        let mut diag_fan_distance = 0;
        let mut sh_p: Option<ShapeRef<'_>> = None;

        let (Some(prim_p), Some(prim_n)) = (pair.prim_p(), pair.prim_n()) else {
            self.build_generic(pair.anchor_p(), pair.anchor_n(), true, false);
            return;
        };

        let pv_mask = SOLID_T | VIA_T;

        if prim_p.of_kind(pv_mask) && prim_n.of_kind(pv_mask) {
            p0_p = pair.anchor_p();
            p0_n = pair.anchor_n();
            sh_p = prim_p.shape(-1);
        } else if prim_p.of_kind(SEGMENT_T | ARC_T) && prim_n.of_kind(SEGMENT_T | ARC_T) {
            self.build_dp_continuation(pair, prefer_diagonal);
            return;
        }

        let major_direction = (p0_p - p0_n).perpendicular();

        let Some(sh_p) = sh_p else { return };

        match sh_p {
            ShapeRef::Circle(_) => {
                self.build_generic(p0_p, p0_n, true, false);
                return;
            }
            ShapeRef::Rect(r) => {
                let mut w = r.width();
                let mut h = r.height();
                if w < h {
                    std::mem::swap(&mut w, &mut h);
                }
                ortho_fan_distance = (w + 1) * 3 / 2;
                diag_fan_distance = w - h;
            }
            ShapeRef::Segment(s) => {
                let w = s.width();
                let seg = *s.get_seg();
                ortho_fan_distance = w + (seg.b - seg.a).euclidean_norm();
                diag_fan_distance = (seg.b - seg.a).euclidean_norm();
            }
            ShapeRef::Simple(_) | ShapeRef::Compound(_) => {
                let bbox = sh_p.bbox(0);
                let mut w = bbox.width() as i32;
                let mut h = bbox.height() as i32;
                if w < h {
                    std::mem::swap(&mut w, &mut h);
                }
                ortho_fan_distance = (w + 1) * 3 / 2;
                diag_fan_distance = w - h;
            }
            _ => {}
        }

        if self.check_diagonal_alignment(p0_p, p0_n) {
            let pad_dist = (p0_p - p0_n).euclidean_norm();

            for k in 0..2 {
                let dir = if k == 0 {
                    make_gap_vector(major_direction, ortho_fan_distance)
                } else {
                    make_gap_vector(major_direction, diag_fan_distance)
                };

                let d = 0.max(pad_dist - self.gap);
                let dp = make_gap_vector(dir, d);
                let dv = make_gap_vector(p0_n - p0_p, d);

                for i in 0..2 {
                    let sign = if i != 0 { -1 } else { 1 };

                    let gw_p = p0_p + (dir + dp) * sign + dv;
                    let gw_n = p0_n + (dir + dp) * sign - dv;

                    let entry_p = ShapeLineChain::from_points(&[p0_p, p0_p + dir * sign, gw_p], false);
                    let entry_n = ShapeLineChain::from_points(&[p0_n, p0_n + dir * sign, gw_n], false);

                    let mut gw = DpGateway::new(gw_p, gw_n, false);
                    gw.set_entry_lines(entry_p, entry_n);
                    gw.set_priority(100 - k);
                    self.gateways.push(gw);
                }
            }
        }

        self.build_generic(p0_p, p0_n, true, false);
    }

    pub fn build_for_cursor(&mut self, cursor_pos: V2) {
        let gap = if self.fit_vias { self.via_gap + self.via_diameter } else { self.gap };

        for diagonal in [false, true] {
            for i in 0..4 {
                let mut dir;
                if !diagonal {
                    dir = make_gap_vector(V2::new(gap, gap), gap);
                    if i % 2 == 0 {
                        dir.x = -dir.x;
                    }
                    if i / 2 == 0 {
                        dir.y = -dir.y;
                    }
                } else {
                    let s = if i % 2 != 0 { -1 } else { 1 };
                    if i / 2 == 0 {
                        dir = V2::new((gap + 1) / 2 * s, 0);
                    } else {
                        dir = V2::new(0, (gap + 1) / 2 * s);
                    }
                }

                if self.fit_vias {
                    self.build_generic(cursor_pos + dir, cursor_pos - dir, true, true);
                } else {
                    self.gateways.push(DpGateway::new(cursor_pos + dir, cursor_pos - dir, diagonal));
                }
            }
        }
    }

    fn build_entries(&mut self, p0_p: V2, p0_n: V2) {
        for g in &mut self.gateways {
            if !g.has_entry_lines() {
                let lead_p = build_initial_trace(g.anchor_p(), p0_p, g.is_diagonal()).reverse();
                let lead_n = build_initial_trace(g.anchor_n(), p0_n, g.is_diagonal()).reverse();
                g.set_entry_lines(lead_p, lead_n);
            }
        }
    }

    fn build_dp_continuation(&mut self, pair: &DpPrimitivePair, is_diagonal: bool) {
        let mut gw = DpGateway::new(pair.anchor_p(), pair.anchor_n(), is_diagonal);
        gw.set_priority(100);
        self.gateways.push(gw);

        if !pair.directional() {
            return;
        }

        const EPSILON: i32 = 5;
        const SIN_22_5: f64 = 0.38268;
        const SIN_23_5: f64 = 0.39875;

        let add_angled_gateways = |gateways: &mut Vec<DpGateway>, length: i32, priority: i32| {
            let mut entry_line_p = ShapeLineChain::new();
            entry_line_p.append(pair.anchor_p(), false);
            entry_line_p.append(pair.anchor_p() + pair.dir_p().to_vector().resize(length), false);
            let mut gw_extend_p = DpGateway::new(entry_line_p.clast_point(), pair.anchor_n(), is_diagonal);
            gw_extend_p.set_priority(priority);
            gw_extend_p.set_entry_lines(entry_line_p, ShapeLineChain::new());
            gateways.push(gw_extend_p);

            let mut entry_line_n = ShapeLineChain::new();
            entry_line_n.append(pair.anchor_n(), false);
            entry_line_n.append(pair.anchor_n() + pair.dir_n().to_vector().resize(length), false);
            let mut gw_extend_n = DpGateway::new(pair.anchor_p(), entry_line_n.clast_point(), is_diagonal);
            gw_extend_n.set_priority(priority);
            gw_extend_n.set_entry_lines(ShapeLineChain::new(), entry_line_n);
            gateways.push(gw_extend_n);
        };

        let delta = pair.anchor_p() - pair.anchor_n();

        if delta.x.abs() < EPSILON || delta.y.abs() < EPSILON || (delta.x - delta.y).abs() < EPSILON {
            add_angled_gateways(&mut self.gateways, ki_round(self.gap as f64 * SIN_22_5), 20);
            add_angled_gateways(&mut self.gateways, ki_round(self.gap as f64 * SIN_23_5), 5);
        }
    }

    pub fn build_generic(&mut self, p0_p: V2, p0_n: V2, build_entries: bool, via_mode: bool) {
        const PAD_TO_GAP_THRESHOLD: i32 = 3;
        let pad_dist = (p0_n - p0_p).euclidean_norm();
        let gap = self.gap;

        let st_p = [
            Seg::new(p0_p + V2::new(-100, 0), p0_p + V2::new(100, 0)),
            Seg::new(p0_p + V2::new(0, -100), p0_p + V2::new(0, 100)),
        ];
        let st_n = [
            Seg::new(p0_n + V2::new(-100, 0), p0_n + V2::new(100, 0)),
            Seg::new(p0_n + V2::new(0, -100), p0_n + V2::new(0, 100)),
        ];
        let d_p = [
            Seg::new(p0_p + V2::new(-100, -100), p0_p + V2::new(100, 100)),
            Seg::new(p0_p + V2::new(100, -100), p0_p + V2::new(-100, 100)),
        ];
        let d_n = [
            Seg::new(p0_n + V2::new(-100, -100), p0_n + V2::new(100, 100)),
            Seg::new(p0_n + V2::new(100, -100), p0_n + V2::new(-100, 100)),
        ];

        for i in 0..2 {
            let straight_coll = st_p[i].collinear(&st_n[i]);
            let diag_coll = d_p[i].collinear(&d_n[i]);

            if straight_coll || diag_coll {
                let dir = make_gap_vector(p0_n - p0_p, gap / 2);
                let m = (p0_p + p0_n) / 2.0;
                let prio = if pad_dist > PAD_TO_GAP_THRESHOLD * gap { 2 } else { 1 };

                if !via_mode {
                    self.gateways.push(DpGateway::with_angles(m - dir, m + dir, diag_coll, ANG_RIGHT, prio));

                    let dir = make_gap_vector(p0_n - p0_p, 2 * gap);
                    self.gateways.push(DpGateway::new(p0_p - dir, p0_p - dir + dir.perpendicular(), diag_coll));
                    self.gateways.push(DpGateway::new(p0_p - dir, p0_p - dir - dir.perpendicular(), diag_coll));
                    self.gateways.push(DpGateway::new(p0_n + dir + dir.perpendicular(), p0_n + dir, diag_coll));
                    self.gateways.push(DpGateway::new(p0_n + dir - dir.perpendicular(), p0_n + dir, diag_coll));
                }
            }
        }

        for i in 0..2 {
            for j in 0..2 {
                let mut ips = [d_n[i].intersect_lines(&d_p[j]), st_p[i].intersect_lines(&st_n[j])];

                if d_n[i].collinear(&d_p[j]) {
                    ips[0] = None;
                }
                if st_p[i].collinear(&st_p[j]) {
                    ips[1] = None;
                }

                for (k, ip) in ips.iter().enumerate() {
                    if let Some(m) = *ip {
                        if m != p0_p && m != p0_n {
                            let prio = if pad_dist > PAD_TO_GAP_THRESHOLD * gap { 10 } else { 20 };
                            let len = (gap as f64 * FRAC_1_SQRT_2).ceil() as i32;
                            let g_p = (p0_p - m).resize(len);
                            let g_n = (p0_n - m).resize(len);
                            self.gateways.push(DpGateway::with_angles(m + g_p, m + g_n, k == 0, ANG_OBTUSE, prio));
                        }
                    }
                }

                let ips = [st_n[i].intersect_lines(&d_p[j]), st_p[i].intersect_lines(&d_n[j])];

                for m in ips.iter().flatten() {
                    let m = *m;
                    if !via_mode && m != p0_p && m != p0_n {
                        let g_p = (p0_p - m).resize((gap as f64 * SQRT_2).ceil() as i32);
                        let g_n = (p0_n - m).resize((gap as f64).ceil() as i32);
                        if angle(g_p, g_n) != AngleType::Acute {
                            self.gateways.push(DpGateway::new(m + g_p, m + g_n, true));
                        }

                        let g_p = (p0_p - m).resize(gap);
                        let g_n = (p0_n - m).resize((gap as f64 * SQRT_2).ceil() as i32);
                        if angle(g_p, g_n) != AngleType::Acute {
                            self.gateways.push(DpGateway::new(m + g_p, m + g_n, true));
                        }
                    }
                }
            }
        }

        if build_entries {
            self.build_entries(p0_p, p0_n);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CoupledSegments {
    pub coupled_p: Seg,
    pub coupled_n: Seg,
    pub parent_p: Seg,
    pub parent_n: Seg,
    pub index_p: i32,
    pub index_n: i32,
}

pub type CoupledSegmentsVec = Vec<CoupledSegments>;

#[derive(Debug, Default)]
pub struct DiffPair {
    pub base: ItemBase,
    pub links: Vec<ItemId>,
    pub n: ShapeLineChain,
    pub p: ShapeLineChain,
    pub line_p: Line,
    pub line_n: Line,
    pub via_p: Via,
    pub via_n: Via,
    pub has_vias: bool,
    pub net_p: NetHandle,
    pub net_n: NetHandle,
    pub width: i32,
    pub gap: i32,
    pub via_gap: i32,
    pub max_uncoupled_length: i32,
    pub chamfer_limit: i32,
    pub gap_constraint: RangedNum,
}

impl Default for RangedNum {
    fn default() -> RangedNum {
        RangedNum::new(0, 0, 0)
    }
}

impl Clone for DiffPair {
    fn clone(&self) -> DiffPair {
        let mut dp = DiffPair::default();
        dp.assign(self);
        dp
    }
}

impl LinkHolder for DiffPair {
    fn links(&self) -> &Vec<ItemId> {
        &self.links
    }

    fn links_mut(&mut self) -> &mut Vec<ItemId> {
        &mut self.links
    }

    fn clear_links(&mut self) {
        self.links.clear();
        self.line_p.clear_links();
        self.line_n.clear_links();
    }
}

impl DiffPair {
    pub fn with_gap(gap: i32) -> DiffPair {
        DiffPair { gap_constraint: RangedNum::new(gap, 0, 0), ..DiffPair::default() }
    }

    pub fn from_chains(p: ShapeLineChain, n: ShapeLineChain, gap: i32) -> DiffPair {
        DiffPair { n, p, gap_constraint: RangedNum::new(gap, 0, 0), ..DiffPair::default() }
    }

    pub fn from_lines(line_p: &Line, line_n: &Line, gap: i32) -> DiffPair {
        DiffPair {
            net_p: line_p.base.net,
            net_n: line_n.base.net,
            p: line_p.line.clone(),
            n: line_n.line.clone(),
            line_p: line_p.clone(),
            line_n: line_n.clone(),
            gap_constraint: RangedNum::new(gap, 0, 0),
            ..DiffPair::default()
        }
    }

    pub fn assign(&mut self, other: &DiffPair) {
        self.n = other.n.clone();
        self.p = other.p.clone();
        self.line_n = other.line_n.clone();
        self.line_p = other.line_p.clone();
        self.via_n = other.via_n.clone();
        self.via_p = other.via_p.clone();
        self.base.layers = other.base.layers;
        self.has_vias = other.has_vias;
        self.net_n = other.net_n;
        self.net_p = other.net_p;
        self.width = other.width;
        self.gap = other.gap;
        self.via_gap = other.via_gap;
        self.max_uncoupled_length = other.max_uncoupled_length;
        self.chamfer_limit = other.chamfer_limit;
        self.gap_constraint = other.gap_constraint;
    }

    pub fn set_shape(&mut self, p: ShapeLineChain, n: ShapeLineChain, swap_lanes: bool) {
        if swap_lanes {
            self.p = n;
            self.n = p;
        } else {
            self.p = p;
            self.n = n;
        }
    }

    pub fn set_shape_from(&mut self, pair: &DiffPair) {
        self.p = pair.p.clone();
        self.n = pair.n.clone();
    }

    pub fn set_nets(&mut self, p: NetHandle, n: NetHandle) {
        self.net_p = p;
        self.net_n = n;
    }

    pub fn set_width(&mut self, width: i32) {
        self.width = width;
        self.n.set_width(width);
        self.p.set_width(width);
    }

    pub fn width(&self) -> i32 {
        self.width
    }

    pub fn set_gap(&mut self, gap: i32) {
        self.gap = gap;
        self.gap_constraint = RangedNum::new(gap, 10000, 10000);
    }

    pub fn gap(&self) -> i32 {
        self.gap
    }

    pub fn append_vias(&mut self, via_p: &Via, via_n: &Via) {
        self.has_vias = true;
        self.via_p = via_p.clone();
        self.via_p.set_hole(via_p.hole.clone_item());
        self.via_n = via_n.clone();
        self.via_n.set_hole(via_n.hole.clone_item());
    }

    pub fn remove_vias(&mut self) {
        self.has_vias = false;
        self.line_n.remove_via();
        self.line_p.remove_via();
    }

    pub fn ends_with_vias(&self) -> bool {
        self.has_vias
    }

    pub fn set_via_diameter(&mut self, diameter: i32) {
        self.via_p.set_diameter(super::pns_via::ALL_LAYERS, diameter);
        self.via_n.set_diameter(super::pns_via::ALL_LAYERS, diameter);
    }

    pub fn set_via_drill(&mut self, drill: i32) {
        self.via_p.set_drill(drill);
        self.via_n.set_drill(drill);
    }

    pub fn net_p(&self) -> NetHandle {
        self.net_p
    }

    pub fn net_n(&self) -> NetHandle {
        self.net_n
    }

    fn update_line(&self, line: &mut Line, shape: &ShapeLineChain, net: NetHandle, via: &Via) {
        line.set_shape(shape.clone());
        line.set_width(self.width);
        line.base.net = net;
        line.base.set_layer(self.base.layers.start());
        line.base.parent = self.base.parent;
        line.base.source_item = self.base.source_item;
        if self.has_vias {
            line.append_via(via);
        }
    }

    pub fn pline(&mut self) -> &mut Line {
        if !self.line_p.is_linked() {
            let mut line = std::mem::take(&mut self.line_p);
            self.update_line(&mut line, &self.p, self.net_p, &self.via_p);
            self.line_p = line;
        }
        &mut self.line_p
    }

    pub fn nline(&mut self) -> &mut Line {
        if !self.line_n.is_linked() {
            let mut line = std::mem::take(&mut self.line_n);
            self.update_line(&mut line, &self.n, self.net_n, &self.via_n);
            self.line_n = line;
        }
        &mut self.line_n
    }

    pub fn ending_primitives(&mut self, world: &World<'_>) -> DpPrimitivePair {
        if self.has_vias {
            return DpPrimitivePair::from_items(ItemRef::from(&self.via_p), ItemRef::from(&self.via_n));
        }
        let l_p = self.pline().clone();
        let l_n = self.nline().clone();

        let s_p = Segment::from_line(world, &l_p, l_p.csegment(-1));
        let s_n = Segment::from_line(world, &l_n, l_n.csegment(-1));

        let mut dpair = DpPrimitivePair::from_items(ItemRef::from(&s_p), ItemRef::from(&s_n));
        dpair.set_anchors(s_p.seg().b, s_n.seg().b);
        dpair
    }

    pub fn skew(&self) -> f64 {
        (self.p.length() - self.n.length()) as f64
    }

    pub fn coupled_segment_pairs(&self, pairs: &mut CoupledSegmentsVec) {
        let p = &self.p;
        let n = &self.n;

        for i in 0..p.segment_count() {
            if p.is_arc_segment(i as usize) {
                continue;
            }
            for j in 0..n.segment_count() {
                if n.is_arc_segment(j as usize) {
                    continue;
                }
                let sp = p.segment(i);
                let sn = n.segment(j);
                let dist = (sp.distance_seg(&sn) - self.width).abs();

                if sp.approx_parallel(&sn, 2) && self.gap_constraint.matches(dist) {
                    if let Some((p_clip, n_clip)) = common_parallel_projection(sp, sn) {
                        pairs.push(CoupledSegments {
                            coupled_p: p_clip,
                            coupled_n: n_clip,
                            parent_p: sp,
                            parent_n: sn,
                            index_p: i,
                            index_n: j,
                        });
                    }
                }
            }
        }
    }

    pub fn coupled_length_chains(&self, a_p: &ShapeLineChain, a_n: &ShapeLineChain) -> i64 {
        let mut total = 0i64;
        for i in 0..a_p.segment_count() {
            for j in 0..a_n.segment_count() {
                let sp = a_p.csegment(i);
                let sn = a_n.csegment(j);
                let dist = (sp.distance_seg(&sn) - self.width).abs();

                if sp.approx_parallel(&sn, 1) && self.gap_constraint.matches(dist) {
                    if let Some((p_clip, _)) = common_parallel_projection(sp, sn) {
                        total += p_clip.length() as i64;
                    }
                }
            }
        }
        total
    }

    pub fn coupled_length(&self) -> f64 {
        let mut pairs = Vec::new();
        self.coupled_segment_pairs(&mut pairs);
        let mut l = 0.0;
        for pair in &pairs {
            l += pair.coupled_p.length() as f64;
        }
        l
    }

    pub fn coupled_length_factor(&self) -> f64 {
        let t = self.total_length();
        if t == 0.0 {
            return 0.0;
        }
        self.coupled_length() / t
    }

    pub fn total_length(&self) -> f64 {
        let len_p = self.p.length() as f64;
        let len_n = self.n.length() as f64;
        (len_n + len_p) / 2.0
    }

    pub fn coupled_length_segs(&self, a_p: &Seg, a_n: &Seg) -> i32 {
        let dist = (a_p.distance_seg(a_n) - self.width).abs();
        if a_p.approx_parallel(a_n, 1) && self.gap_constraint.matches(dist) {
            if let Some((p_clip, _)) = common_parallel_projection(*a_p, *a_n) {
                return p_clip.length();
            }
        }
        0
    }

    pub fn clear(&mut self) {
        self.n.clear();
        self.p.clear();
    }

    pub fn append(&mut self, other: &DiffPair) {
        self.n.append_chain(&other.n);
        self.p.append_chain(&other.p);
    }

    pub fn empty(&self) -> bool {
        self.n.segment_count() == 0 || self.p.segment_count() == 0
    }

    pub fn cp(&self) -> &ShapeLineChain {
        &self.p
    }

    pub fn cn(&self) -> &ShapeLineChain {
        &self.n
    }

    pub fn gap_constraint(&self) -> RangedNum {
        self.gap_constraint
    }

    pub fn build_initial(&mut self, entry: &DpGateway, target: &DpGateway, pref_diagonal: bool) -> bool {
        let p = build_initial_trace(entry.anchor_p(), target.anchor_p(), pref_diagonal);
        let n = build_initial_trace(entry.anchor_n(), target.anchor_n(), pref_diagonal);

        let mut mask = entry.allowed_angles() | ANG_STRAIGHT | ANG_OBTUSE;

        self.p = p.clone();
        self.n = n.clone();

        if entry.has_entry_lines() {
            let entry_dp = entry.entry();
            if !entry_dp.check_connection_angle(self, mask) {
                return false;
            }
            self.p = entry_dp.p;
            self.n = entry_dp.n;
            self.p.append_chain(&p);
            self.n.append_chain(&n);
        } else {
            self.p = p.clone();
            self.n = n.clone();
        }

        mask = target.allowed_angles() | ANG_STRAIGHT | ANG_OBTUSE;

        if target.has_entry_lines() {
            let mut t = target.clone();
            t.reverse();
            let t_entry = t.entry();
            if !self.check_connection_angle(&t_entry, mask) {
                return false;
            }
            self.p.append_chain(&t_entry.p);
            self.n.append_chain(&t_entry.n);
        }

        let configured_gap = self.gap_constraint.value;
        let entry_gap = (entry.anchor_p() - entry.anchor_n()).euclidean_norm();
        let entry_mid = (entry.anchor_p() + entry.anchor_n()) / 2.0;
        let transition_radius = 4 * configured_gap;

        if !check_gap(&p, &n, configured_gap, entry_gap, entry_mid, transition_radius) {
            return false;
        }

        if p.self_intersecting().is_some() || n.self_intersecting().is_some() {
            return false;
        }

        if p.intersects_chain(&n) {
            return false;
        }

        true
    }

    pub fn check_connection_angle(&self, other: &DiffPair, allowed_angles: i32) -> bool {
        let check_p = if self.p.segment_count() == 0 || other.p.segment_count() == 0 {
            true
        } else {
            let p0 = Direction45::from_seg(&self.p.csegment(-1), false);
            let p1 = Direction45::from_seg(&other.p.csegment(0), false);
            p0.angle(&p1) as i32 & allowed_angles != 0
        };

        let check_n = if self.n.segment_count() == 0 || other.n.segment_count() == 0 {
            true
        } else {
            let n0 = Direction45::from_seg(&self.n.csegment(-1), false);
            let n1 = Direction45::from_seg(&other.n.csegment(0), false);
            n0.angle(&n1) as i32 & allowed_angles != 0
        };

        check_p && check_n
    }
}

pub fn common_parallel_projection(p: Seg, n: Seg) -> Option<(Seg, Seg)> {
    let n_proj_p = Seg::new(p.line_project(n.a), p.line_project(n.b));

    let mut t_a: Ecoord = 0;
    let mut t_b: Ecoord = p.tcoef(p.b);

    let mut tproj_a = p.tcoef(n_proj_p.a);
    let mut tproj_b = p.tcoef(n_proj_p.b);

    if t_b < t_a {
        std::mem::swap(&mut t_b, &mut t_a);
    }
    if tproj_b < tproj_a {
        std::mem::swap(&mut tproj_b, &mut tproj_a);
    }
    if t_b <= tproj_a {
        return None;
    }
    if t_a >= tproj_b {
        return None;
    }

    let mut tv = [0, p.tcoef(p.b), p.tcoef(n_proj_p.a), p.tcoef(n_proj_p.b)];
    tv.sort();

    let p_len_sq = p.squared_length();
    let dp = p.b - p.a;

    let mut p_clip = Seg::default();
    p_clip.a.x = (p.a.x as i64 + rescale_l(dp.x as i64, tv[1], p_len_sq)) as i32;
    p_clip.a.y = (p.a.y as i64 + rescale_l(dp.y as i64, tv[1], p_len_sq)) as i32;
    p_clip.b.x = (p.a.x as i64 + rescale_l(dp.x as i64, tv[2], p_len_sq)) as i32;
    p_clip.b.y = (p.a.y as i64 + rescale_l(dp.y as i64, tv[2], p_len_sq)) as i32;

    let mut n_clip = Seg::default();
    n_clip.a = n.line_project(p_clip.a);
    n_clip.b = n.line_project(p_clip.b);

    Some((p_clip, n_clip))
}
