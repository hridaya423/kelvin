// Port of KiCad 10.0.8 thirdparty/clipper2/Clipper2Lib/src/clipper.engine.cpp (the scanline sweep).
// Clipper2 is copyright Angus Johnson 2010-2026 and is under the Boost Software License 1.0 (https://www.boost.org/LICENSE_1_0.txt).

use std::collections::BinaryHeap;

use super::core::{
    FillRule, Path64, Point64, PointD, Rect64, cross_product_sign, get_closest_point_on_segment,
    get_line_intersect_pt, is_collinear, nearbyint_i64, perpendic_dist_from_line_sqrd,
};
use super::msvc_sort;
use super::stripe::StripeIndex;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipType {
    NoClip,
    Intersection,
    Union,
    Difference,
    Xor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathType {
    Subject,
    Clip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum JoinWith {
    NoJoin,
    Left,
    Right,
}

pub(super) const OPEN_START: u32 = 1;
pub(super) const OPEN_END: u32 = 2;
pub(super) const LOCAL_MAX: u32 = 4;
pub(super) const LOCAL_MIN: u32 = 8;

pub(super) const NIL: u32 = u32::MAX;

pub type ZCallback64<'a> = Box<dyn FnMut(&Point64, &Point64, &Point64, &Point64, &mut Point64) + 'a>;
pub type ZCallbackD<'a> = Box<dyn FnMut(&PointD, &PointD, &PointD, &PointD, &mut PointD) + 'a>;

pub(super) enum ZCallback<'a> {
    None,
    Int(ZCallback64<'a>),
    Scaled(ZCallbackD<'a>, f64),
}

#[derive(Clone, Copy)]
pub(super) struct Vertex {
    pub pt: Point64,
    pub next: u32,
    pub prev: u32,
    pub flags: u32,
}

pub(super) struct LocalMinima {
    pub vertex: u32,
    pub polytype: PathType,
    pub is_open: bool,
}

#[derive(Clone, Copy)]
pub(crate) struct OutPt {
    pub pt: Point64,
    pub next: u32,
    pub prev: u32,
    pub outrec: u32,
    pub horz: bool,
}

pub(super) struct OutRec {
    pub idx: u32,
    pub owner: Option<u32>,
    pub front_edge: Option<u32>,
    pub back_edge: Option<u32>,
    pub pts: Option<u32>,
    pub polypath: Option<usize>,
    pub splits: Option<Vec<u32>>,
    pub recursive_split: Option<u32>,
    pub bounds: Rect64,
    pub path: Path64,
    pub is_open: bool,
    pub pip_index: Option<StripeIndex>,
}

pub(super) struct Active {
    pub bot: Point64,
    pub top: Point64,
    pub curr_x: i64,
    pub dx: f64,
    pub wind_dx: i32,
    pub wind_cnt: i32,
    pub wind_cnt2: i32,
    pub outrec: Option<u32>,
    pub prev_in_ael: Option<u32>,
    pub next_in_ael: Option<u32>,
    pub prev_in_sel: Option<u32>,
    pub next_in_sel: Option<u32>,
    pub jump: Option<u32>,
    pub vertex_top: u32,
    pub local_min: u32,
    pub is_left_bound: bool,
    pub join_with: JoinWith,
}

#[derive(Clone, Copy)]
struct IntersectNode {
    pt: Point64,
    edge1: u32,
    edge2: u32,
}

#[derive(Clone, Copy)]
pub(super) struct HorzSegment {
    pub left_op: Option<u32>,
    pub right_op: Option<u32>,
    pub left_to_right: bool,
}

#[derive(Clone, Copy)]
pub(super) struct HorzJoin {
    pub op1: u32,
    pub op2: u32,
}

pub struct Clipper64<'a> {
    cliptype: ClipType,
    pub(super) fillrule: FillRule,
    fillpos: FillRule,
    bot_y: i64,
    minima_list_sorted: bool,
    pub(super) using_polytree: bool,
    actives: Option<u32>,
    sel: Option<u32>,
    pub(super) verts: Vec<Vertex>,
    locmins: Vec<LocalMinima>,
    minima_list: Vec<u32>,
    current_locmin_iter: usize,
    scanline_list: BinaryHeap<i64>,
    intersect_nodes: Vec<IntersectNode>,
    pub(super) horz_seg_list: Vec<HorzSegment>,
    pub(super) horz_join_list: Vec<HorzJoin>,
    pub(super) ae: Vec<Active>,
    pub(super) op: Vec<OutPt>,
    pub(super) outrec_list: Vec<OutRec>,
    pub(super) preserve_collinear: bool,
    pub(super) reverse_solution: bool,
    pub(super) error_code: i32,
    pub(super) has_open_paths: bool,
    pub(super) succeeded: bool,
    pub(super) pip_index_threshold: usize,
    pub(super) z_callback: ZCallback<'a>,
    pub default_z: i64,
}

#[inline]
fn is_odd(val: i32) -> bool {
    val & 1 != 0
}

#[inline]
fn get_dx(pt1: Point64, pt2: Point64) -> f64 {
    let dy = (pt2.y - pt1.y) as f64;
    if dy != 0.0 {
        (pt2.x - pt1.x) as f64 / dy
    } else if pt2.x > pt1.x {
        -f64::MAX
    } else {
        f64::MAX
    }
}

#[inline]
pub(super) fn top_x(ae: &Active, current_y: i64) -> i64 {
    if current_y == ae.top.y || ae.top.x == ae.bot.x {
        ae.top.x
    } else if current_y == ae.bot.y {
        ae.bot.x
    } else {
        ae.bot.x + nearbyint_i64(ae.dx * (current_y - ae.bot.y) as f64)
    }
}

#[inline]
fn is_horizontal(e: &Active) -> bool {
    e.top.y == e.bot.y
}

#[inline]
fn is_heading_right_horz(e: &Active) -> bool {
    e.dx == -f64::MAX
}

#[inline]
fn is_heading_left_horz(e: &Active) -> bool {
    e.dx == f64::MAX
}

#[inline]
fn is_joined(e: &Active) -> bool {
    e.join_with != JoinWith::NoJoin
}

impl Default for Clipper64<'_> {
    fn default() -> Self {
        Clipper64::new()
    }
}

impl<'a> Clipper64<'a> {
    pub fn new() -> Clipper64<'a> {
        Clipper64 {
            cliptype: ClipType::NoClip,
            fillrule: FillRule::EvenOdd,
            fillpos: FillRule::Positive,
            bot_y: 0,
            minima_list_sorted: false,
            using_polytree: false,
            actives: None,
            sel: None,
            verts: Vec::new(),
            locmins: Vec::new(),
            minima_list: Vec::new(),
            current_locmin_iter: 0,
            scanline_list: BinaryHeap::new(),
            intersect_nodes: Vec::new(),
            horz_seg_list: Vec::new(),
            horz_join_list: Vec::new(),
            ae: Vec::new(),
            op: Vec::new(),
            outrec_list: Vec::new(),
            preserve_collinear: true,
            reverse_solution: false,
            error_code: 0,
            has_open_paths: false,
            succeeded: true,
            pip_index_threshold: 64,
            z_callback: ZCallback::None,
            default_z: 0,
        }
    }

    pub fn error_code(&self) -> i32 {
        self.error_code
    }

    pub fn set_preserve_collinear(&mut self, val: bool) {
        self.preserve_collinear = val;
    }

    pub fn preserve_collinear(&self) -> bool {
        self.preserve_collinear
    }

    pub fn set_reverse_solution(&mut self, val: bool) {
        self.reverse_solution = val;
    }

    pub fn reverse_solution(&self) -> bool {
        self.reverse_solution
    }

    pub fn set_pip_index_threshold(&mut self, val: usize) {
        self.pip_index_threshold = val;
    }

    pub fn pip_index_threshold(&self) -> usize {
        self.pip_index_threshold
    }

    pub fn set_z_callback(&mut self, cb: Option<ZCallback64<'a>>) {
        self.z_callback = match cb {
            Some(cb) => ZCallback::Int(cb),
            None => ZCallback::None,
        };
    }

    pub fn add_subject(&mut self, subjects: &[Path64]) {
        self.add_paths(subjects, PathType::Subject, false);
    }

    pub fn add_open_subject(&mut self, open_subjects: &[Path64]) {
        self.add_paths(open_subjects, PathType::Subject, true);
    }

    pub fn add_clip(&mut self, clips: &[Path64]) {
        self.add_paths(clips, PathType::Clip, false);
    }

    pub fn add_path(&mut self, path: &Path64, polytype: PathType, is_open: bool) {
        self.add_paths(std::slice::from_ref(path), polytype, is_open);
    }

    pub fn add_paths(&mut self, paths: &[Path64], polytype: PathType, is_open: bool) {
        if is_open {
            self.has_open_paths = true;
        }
        self.minima_list_sorted = false;
        self.add_paths_internal(paths, polytype, is_open);
    }

    pub(super) fn clean_up(&mut self) {
        self.actives = None;
        self.ae.clear();
        self.scanline_list.clear();
        self.intersect_nodes.clear();
        self.outrec_list.clear();
        self.op.clear();
        self.horz_seg_list.clear();
        self.horz_join_list.clear();
    }

    pub fn clear(&mut self) {
        self.clean_up();
        self.minima_list.clear();
        self.locmins.clear();
        self.verts.clear();
        self.current_locmin_iter = 0;
        self.minima_list_sorted = false;
        self.has_open_paths = false;
    }

    fn reset(&mut self) {
        if !self.minima_list_sorted {
            let locmins = &self.locmins;
            let verts = &self.verts;
            self.minima_list.sort_by(|&a, &b| {
                let pa = verts[locmins[a as usize].vertex as usize].pt;
                let pb = verts[locmins[b as usize].vertex as usize].pt;
                pb.y.cmp(&pa.y).then(pa.x.cmp(&pb.x))
            });
            self.minima_list_sorted = true;
        }
        for i in (0..self.minima_list.len()).rev() {
            let y = self.verts[self.locmins[self.minima_list[i] as usize].vertex as usize].pt.y;
            self.scanline_list.push(y);
        }
        self.current_locmin_iter = 0;
        self.actives = None;
        self.sel = None;
        self.succeeded = true;
    }

    pub(super) fn call_z(&mut self, e1bot: Point64, e1top: Point64, e2bot: Point64, e2top: Point64, pt: &mut Point64) {
        match &mut self.z_callback {
            ZCallback::None => {}
            ZCallback::Int(cb) => cb(&e1bot, &e1top, &e2bot, &e2top, pt),
            ZCallback::Scaled(cb, inv_scale) => {
                let s = *inv_scale;
                let mut tmp = PointD::from_point64(*pt).scaled(s);
                let e1b = PointD::from_point64(e1bot).scaled(s);
                let e1t = PointD::from_point64(e1top).scaled(s);
                let e2b = PointD::from_point64(e2bot).scaled(s);
                let e2t = PointD::from_point64(e2top).scaled(s);
                cb(&e1b, &e1t, &e2b, &e2t, &mut tmp);
                pt.z = tmp.z;
            }
        }
    }

    #[inline]
    pub(super) fn has_z_callback(&self) -> bool {
        !matches!(self.z_callback, ZCallback::None)
    }

    fn set_z(&mut self, e1: u32, e2: u32, op: u32) {
        if !self.has_z_callback() {
            return;
        }
        let (a, b) = (&self.ae[e1 as usize], &self.ae[e2 as usize]);
        let (e1bot, e1top, e2bot, e2top) = (a.bot, a.top, b.bot, b.top);
        let mut ip = self.op[op as usize].pt;
        if self.polytype(e1) == PathType::Subject {
            if ip == e1bot {
                ip.z = e1bot.z;
            } else if ip == e1top {
                ip.z = e1top.z;
            } else if ip == e2bot {
                ip.z = e2bot.z;
            } else if ip == e2top {
                ip.z = e2top.z;
            } else {
                ip.z = self.default_z;
            }
            self.call_z(e1bot, e1top, e2bot, e2top, &mut ip);
        } else {
            if ip == e2bot {
                ip.z = e2bot.z;
            } else if ip == e2top {
                ip.z = e2top.z;
            } else if ip == e1bot {
                ip.z = e1bot.z;
            } else if ip == e1top {
                ip.z = e1top.z;
            } else {
                ip.z = self.default_z;
            }
            self.call_z(e2bot, e2top, e1bot, e1top, &mut ip);
        }
        self.op[op as usize].pt = ip;
    }

    fn add_loc_min(&mut self, vert: u32, polytype: PathType, is_open: bool) {
        if self.verts[vert as usize].flags & LOCAL_MIN != 0 {
            return;
        }
        self.verts[vert as usize].flags |= LOCAL_MIN;
        self.minima_list.push(self.locmins.len() as u32);
        self.locmins.push(LocalMinima { vertex: vert, polytype, is_open });
    }

    fn add_paths_internal(&mut self, paths: &[Path64], polytype: PathType, is_open: bool) {
        let total_vertex_count: usize = paths.iter().map(|p| p.len()).sum();
        if total_vertex_count == 0 {
            return;
        }
        let base = self.verts.len() as u32;
        self.verts.resize(
            self.verts.len() + total_vertex_count,
            Vertex { pt: Point64::default(), next: NIL, prev: NIL, flags: 0 },
        );
        let mut v = base;
        for path in paths {
            let v0 = v;
            let mut curr_v = v;
            let mut prev_v = NIL;

            if path.is_empty() {
                continue;
            }

            self.verts[v as usize].prev = NIL;
            let mut cnt = 0;
            for &pt in path {
                if prev_v != NIL {
                    if self.verts[prev_v as usize].pt == pt {
                        continue;
                    }
                    self.verts[prev_v as usize].next = curr_v;
                }
                let cv = &mut self.verts[curr_v as usize];
                cv.prev = prev_v;
                cv.pt = pt;
                cv.flags = 0;
                prev_v = curr_v;
                curr_v += 1;
                cnt += 1;
            }
            if prev_v == NIL || self.verts[prev_v as usize].prev == NIL {
                continue;
            }
            if !is_open && self.verts[prev_v as usize].pt == self.verts[v0 as usize].pt {
                prev_v = self.verts[prev_v as usize].prev;
            }
            self.verts[prev_v as usize].next = v0;
            self.verts[v0 as usize].prev = prev_v;
            v = curr_v;
            if cnt < 2 || (cnt == 2 && !is_open) {
                continue;
            }

            let mut going_up;
            if is_open {
                curr_v = self.verts[v0 as usize].next;
                while curr_v != v0 && self.verts[curr_v as usize].pt.y == self.verts[v0 as usize].pt.y {
                    curr_v = self.verts[curr_v as usize].next;
                }
                going_up = self.verts[curr_v as usize].pt.y <= self.verts[v0 as usize].pt.y;
                if going_up {
                    self.verts[v0 as usize].flags = OPEN_START;
                    self.add_loc_min(v0, polytype, true);
                } else {
                    self.verts[v0 as usize].flags = OPEN_START | LOCAL_MAX;
                }
            } else {
                prev_v = self.verts[v0 as usize].prev;
                while prev_v != v0 && self.verts[prev_v as usize].pt.y == self.verts[v0 as usize].pt.y {
                    prev_v = self.verts[prev_v as usize].prev;
                }
                if prev_v == v0 {
                    continue;
                }
                going_up = self.verts[prev_v as usize].pt.y > self.verts[v0 as usize].pt.y;
            }

            let going_up0 = going_up;
            prev_v = v0;
            curr_v = self.verts[v0 as usize].next;
            while curr_v != v0 {
                let (cy, py) = (self.verts[curr_v as usize].pt.y, self.verts[prev_v as usize].pt.y);
                if cy > py && going_up {
                    self.verts[prev_v as usize].flags |= LOCAL_MAX;
                    going_up = false;
                } else if cy < py && !going_up {
                    going_up = true;
                    self.add_loc_min(prev_v, polytype, is_open);
                }
                prev_v = curr_v;
                curr_v = self.verts[curr_v as usize].next;
            }

            if is_open {
                self.verts[prev_v as usize].flags |= OPEN_END;
                if going_up {
                    self.verts[prev_v as usize].flags |= LOCAL_MAX;
                } else {
                    self.add_loc_min(prev_v, polytype, is_open);
                }
            } else if going_up != going_up0 {
                if going_up0 {
                    self.add_loc_min(prev_v, polytype, false);
                } else {
                    self.verts[prev_v as usize].flags |= LOCAL_MAX;
                }
            }
        }
    }

    #[inline]
    pub(super) fn is_open(&self, e: u32) -> bool {
        self.locmins[self.ae[e as usize].local_min as usize].is_open
    }

    #[inline]
    fn polytype(&self, e: u32) -> PathType {
        self.locmins[self.ae[e as usize].local_min as usize].polytype
    }

    #[inline]
    fn is_same_poly_type(&self, e1: u32, e2: u32) -> bool {
        self.polytype(e1) == self.polytype(e2)
    }

    #[inline]
    pub(super) fn is_hot_edge(&self, e: u32) -> bool {
        self.ae[e as usize].outrec.is_some()
    }

    #[inline]
    fn is_open_end_vertex(&self, v: u32) -> bool {
        self.verts[v as usize].flags & (OPEN_START | OPEN_END) != 0
    }

    #[inline]
    fn is_open_end(&self, e: u32) -> bool {
        self.is_open_end_vertex(self.ae[e as usize].vertex_top)
    }

    fn get_prev_hot_edge(&self, e: u32) -> Option<u32> {
        let mut prev = self.ae[e as usize].prev_in_ael;
        while let Some(p) = prev {
            if self.is_open(p) || !self.is_hot_edge(p) {
                prev = self.ae[p as usize].prev_in_ael;
            } else {
                break;
            }
        }
        prev
    }

    #[inline]
    pub(super) fn is_front(&self, e: u32) -> bool {
        Some(e) == self.outrec_list[self.ae[e as usize].outrec.unwrap() as usize].front_edge
    }

    #[inline]
    fn next_vertex(&self, e: u32) -> u32 {
        let a = &self.ae[e as usize];
        if a.wind_dx > 0 { self.verts[a.vertex_top as usize].next } else { self.verts[a.vertex_top as usize].prev }
    }

    #[inline]
    fn prev_prev_vertex(&self, e: u32) -> u32 {
        let a = &self.ae[e as usize];
        let vt = &self.verts[a.vertex_top as usize];
        if a.wind_dx > 0 { self.verts[vt.prev as usize].prev } else { self.verts[vt.next as usize].next }
    }

    fn extract_from_sel(&mut self, ae: u32) -> Option<u32> {
        let res = self.ae[ae as usize].next_in_sel;
        let prev = self.ae[ae as usize].prev_in_sel;
        if let Some(r) = res {
            self.ae[r as usize].prev_in_sel = prev;
        }
        self.ae[prev.unwrap() as usize].next_in_sel = res;
        res
    }

    fn insert1_before2_in_sel(&mut self, ae1: u32, ae2: u32) {
        let p = self.ae[ae2 as usize].prev_in_sel;
        self.ae[ae1 as usize].prev_in_sel = p;
        if let Some(p) = p {
            self.ae[p as usize].next_in_sel = Some(ae1);
        }
        self.ae[ae1 as usize].next_in_sel = Some(ae2);
        self.ae[ae2 as usize].prev_in_sel = Some(ae1);
    }

    #[inline]
    fn is_maxima_vertex(&self, v: u32) -> bool {
        self.verts[v as usize].flags & LOCAL_MAX != 0
    }

    #[inline]
    fn is_maxima(&self, e: u32) -> bool {
        self.is_maxima_vertex(self.ae[e as usize].vertex_top)
    }

    fn get_curr_y_maxima_vertex_open(&self, e: u32) -> Option<u32> {
        let a = &self.ae[e as usize];
        let mut result = a.vertex_top;
        if a.wind_dx > 0 {
            loop {
                let r = &self.verts[result as usize];
                if self.verts[r.next as usize].pt.y == r.pt.y && r.flags & (OPEN_END | LOCAL_MAX) == 0 {
                    result = r.next;
                } else {
                    break;
                }
            }
        } else {
            loop {
                let r = &self.verts[result as usize];
                if self.verts[r.prev as usize].pt.y == r.pt.y && r.flags & (OPEN_END | LOCAL_MAX) == 0 {
                    result = r.prev;
                } else {
                    break;
                }
            }
        }
        if self.is_maxima_vertex(result) { Some(result) } else { None }
    }

    fn get_curr_y_maxima_vertex(&self, e: u32) -> Option<u32> {
        let a = &self.ae[e as usize];
        let mut result = a.vertex_top;
        if a.wind_dx > 0 {
            while self.verts[self.verts[result as usize].next as usize].pt.y == self.verts[result as usize].pt.y {
                result = self.verts[result as usize].next;
            }
        } else {
            while self.verts[self.verts[result as usize].prev as usize].pt.y == self.verts[result as usize].pt.y {
                result = self.verts[result as usize].prev;
            }
        }
        if self.is_maxima_vertex(result) { Some(result) } else { None }
    }

    fn get_maxima_pair(&self, e: u32) -> Option<u32> {
        let mut e2 = self.ae[e as usize].next_in_ael;
        while let Some(x) = e2 {
            if self.ae[x as usize].vertex_top == self.ae[e as usize].vertex_top {
                return Some(x);
            }
            e2 = self.ae[x as usize].next_in_ael;
        }
        None
    }

    pub(super) fn new_out_pt(&mut self, pt: Point64, outrec: u32) -> u32 {
        let idx = self.op.len() as u32;
        self.op.push(OutPt { pt, next: idx, prev: idx, outrec, horz: false });
        idx
    }

    pub(super) fn duplicate_op(&mut self, op: u32, insert_after: bool) -> u32 {
        let o = self.op[op as usize];
        let result = self.new_out_pt(o.pt, o.outrec);
        if insert_after {
            self.op[result as usize].next = o.next;
            self.op[o.next as usize].prev = result;
            self.op[result as usize].prev = op;
            self.op[op as usize].next = result;
        } else {
            self.op[result as usize].prev = o.prev;
            self.op[o.prev as usize].next = result;
            self.op[result as usize].next = op;
            self.op[op as usize].prev = result;
        }
        result
    }

    fn set_sides(&mut self, outrec: u32, start_edge: u32, end_edge: u32) {
        let o = &mut self.outrec_list[outrec as usize];
        o.front_edge = Some(start_edge);
        o.back_edge = Some(end_edge);
    }

    fn swap_outrecs(&mut self, e1: u32, e2: u32) {
        let or1 = self.ae[e1 as usize].outrec;
        let or2 = self.ae[e2 as usize].outrec;
        if or1 == or2 {
            let o = &mut self.outrec_list[or1.unwrap() as usize];
            std::mem::swap(&mut o.front_edge, &mut o.back_edge);
            return;
        }
        if let Some(or1) = or1 {
            let o = &mut self.outrec_list[or1 as usize];
            if Some(e1) == o.front_edge {
                o.front_edge = Some(e2);
            } else {
                o.back_edge = Some(e2);
            }
        }
        if let Some(or2) = or2 {
            let o = &mut self.outrec_list[or2 as usize];
            if Some(e2) == o.front_edge {
                o.front_edge = Some(e1);
            } else {
                o.back_edge = Some(e1);
            }
        }
        self.ae[e1 as usize].outrec = or2;
        self.ae[e2 as usize].outrec = or1;
    }

    pub(super) fn get_real_outrec(&self, mut outrec: Option<u32>) -> Option<u32> {
        while let Some(o) = outrec {
            if self.outrec_list[o as usize].pts.is_some() {
                break;
            }
            outrec = self.outrec_list[o as usize].owner;
        }
        outrec
    }

    pub(super) fn is_valid_owner(&self, outrec: u32, test_owner: Option<u32>) -> bool {
        let mut t = test_owner;
        while let Some(o) = t {
            if o == outrec {
                break;
            }
            t = self.outrec_list[o as usize].owner;
        }
        t.is_none()
    }

    fn uncouple_outrec(&mut self, ae: u32) {
        let Some(outrec) = self.ae[ae as usize].outrec else {
            return;
        };
        let (fe, be) = {
            let o = &self.outrec_list[outrec as usize];
            (o.front_edge.unwrap(), o.back_edge.unwrap())
        };
        self.ae[fe as usize].outrec = None;
        self.ae[be as usize].outrec = None;
        let o = &mut self.outrec_list[outrec as usize];
        o.front_edge = None;
        o.back_edge = None;
    }

    pub(super) fn set_owner(&mut self, outrec: u32, new_owner: u32) {
        let real = self.get_real_outrec(self.outrec_list[new_owner as usize].owner);
        self.outrec_list[new_owner as usize].owner = real;
        let mut tmp = Some(new_owner);
        while let Some(t) = tmp {
            if t == outrec {
                break;
            }
            tmp = self.outrec_list[t as usize].owner;
        }
        if tmp.is_some() {
            self.outrec_list[new_owner as usize].owner = self.outrec_list[outrec as usize].owner;
        }
        self.outrec_list[outrec as usize].owner = Some(new_owner);
    }

    fn is_contributing_closed(&self, e: u32) -> bool {
        let a = &self.ae[e as usize];
        match self.fillrule {
            FillRule::EvenOdd => {}
            FillRule::NonZero => {
                if a.wind_cnt.abs() != 1 {
                    return false;
                }
            }
            FillRule::Positive => {
                if a.wind_cnt != 1 {
                    return false;
                }
            }
            FillRule::Negative => {
                if a.wind_cnt != -1 {
                    return false;
                }
            }
        }

        match self.cliptype {
            ClipType::NoClip => false,
            ClipType::Intersection => match self.fillrule {
                FillRule::Positive => a.wind_cnt2 > 0,
                FillRule::Negative => a.wind_cnt2 < 0,
                _ => a.wind_cnt2 != 0,
            },
            ClipType::Union => match self.fillrule {
                FillRule::Positive => a.wind_cnt2 <= 0,
                FillRule::Negative => a.wind_cnt2 >= 0,
                _ => a.wind_cnt2 == 0,
            },
            ClipType::Difference => {
                let result = match self.fillrule {
                    FillRule::Positive => a.wind_cnt2 <= 0,
                    FillRule::Negative => a.wind_cnt2 >= 0,
                    _ => a.wind_cnt2 == 0,
                };
                if self.polytype(e) == PathType::Subject { result } else { !result }
            }
            ClipType::Xor => true,
        }
    }

    fn is_contributing_open(&self, e: u32) -> bool {
        let a = &self.ae[e as usize];
        let (is_in_clip, is_in_subj) = match self.fillrule {
            FillRule::Positive => (a.wind_cnt2 > 0, a.wind_cnt > 0),
            FillRule::Negative => (a.wind_cnt2 < 0, a.wind_cnt < 0),
            _ => (a.wind_cnt2 != 0, a.wind_cnt != 0),
        };
        match self.cliptype {
            ClipType::Intersection => is_in_clip,
            ClipType::Union => !is_in_subj && !is_in_clip,
            _ => !is_in_clip,
        }
    }

    fn set_wind_count_for_closed_path_edge(&mut self, e: u32) {
        let mut e2 = self.ae[e as usize].prev_in_ael;
        let pt = self.polytype(e);
        while let Some(x) = e2 {
            if self.polytype(x) != pt || self.is_open(x) {
                e2 = self.ae[x as usize].prev_in_ael;
            } else {
                break;
            }
        }

        match e2 {
            None => {
                self.ae[e as usize].wind_cnt = self.ae[e as usize].wind_dx;
                e2 = self.actives;
            }
            Some(x) if self.fillrule == FillRule::EvenOdd => {
                self.ae[e as usize].wind_cnt = self.ae[e as usize].wind_dx;
                self.ae[e as usize].wind_cnt2 = self.ae[x as usize].wind_cnt2;
                e2 = self.ae[x as usize].next_in_ael;
            }
            Some(x) => {
                let (x_wc, x_wdx, x_wc2) =
                    (self.ae[x as usize].wind_cnt, self.ae[x as usize].wind_dx, self.ae[x as usize].wind_cnt2);
                let e_wdx = self.ae[e as usize].wind_dx;
                let new_wc = if x_wc * x_wdx < 0 {
                    if x_wc.abs() > 1 {
                        if x_wdx * e_wdx < 0 { x_wc } else { x_wc + e_wdx }
                    } else if self.is_open(e) {
                        1
                    } else {
                        e_wdx
                    }
                } else if x_wdx * e_wdx < 0 {
                    x_wc
                } else {
                    x_wc + e_wdx
                };
                self.ae[e as usize].wind_cnt = new_wc;
                self.ae[e as usize].wind_cnt2 = x_wc2;
                e2 = self.ae[x as usize].next_in_ael;
            }
        }

        if self.fillrule == FillRule::EvenOdd {
            while e2 != Some(e) {
                let x = e2.unwrap();
                if self.polytype(x) != pt && !self.is_open(x) {
                    let w = &mut self.ae[e as usize].wind_cnt2;
                    *w = if *w == 0 { 1 } else { 0 };
                }
                e2 = self.ae[x as usize].next_in_ael;
            }
        } else {
            while e2 != Some(e) {
                let x = e2.unwrap();
                if self.polytype(x) != pt && !self.is_open(x) {
                    self.ae[e as usize].wind_cnt2 += self.ae[x as usize].wind_dx;
                }
                e2 = self.ae[x as usize].next_in_ael;
            }
        }
    }

    fn set_wind_count_for_open_path_edge(&mut self, e: u32) {
        let mut e2 = self.actives;
        if self.fillrule == FillRule::EvenOdd {
            let (mut cnt1, mut cnt2) = (0, 0);
            while e2 != Some(e) {
                let x = e2.unwrap();
                if self.polytype(x) == PathType::Clip {
                    cnt2 += 1;
                } else if !self.is_open(x) {
                    cnt1 += 1;
                }
                e2 = self.ae[x as usize].next_in_ael;
            }
            self.ae[e as usize].wind_cnt = if is_odd(cnt1) { 1 } else { 0 };
            self.ae[e as usize].wind_cnt2 = if is_odd(cnt2) { 1 } else { 0 };
        } else {
            while e2 != Some(e) {
                let x = e2.unwrap();
                if self.polytype(x) == PathType::Clip {
                    self.ae[e as usize].wind_cnt2 += self.ae[x as usize].wind_dx;
                } else if !self.is_open(x) {
                    self.ae[e as usize].wind_cnt += self.ae[x as usize].wind_dx;
                }
                e2 = self.ae[x as usize].next_in_ael;
            }
        }
    }

    fn is_valid_ael_order(&self, resident: u32, newcomer: u32) -> bool {
        let r = &self.ae[resident as usize];
        let n = &self.ae[newcomer as usize];
        if n.curr_x != r.curr_x {
            return n.curr_x > r.curr_x;
        }

        let i = cross_product_sign(r.top, n.bot, n.top);
        if i != 0 {
            return i < 0;
        }

        if !self.is_maxima(resident) && r.top.y > n.top.y {
            return cross_product_sign(n.bot, r.top, self.verts[self.next_vertex(resident) as usize].pt) <= 0;
        } else if !self.is_maxima(newcomer) && n.top.y > r.top.y {
            return cross_product_sign(n.bot, n.top, self.verts[self.next_vertex(newcomer) as usize].pt) >= 0;
        }

        let y = n.bot.y;
        let newcomer_is_left = n.is_left_bound;

        if r.bot.y != y || self.verts[self.locmins[r.local_min as usize].vertex as usize].pt.y != y {
            n.is_left_bound
        } else if r.is_left_bound != newcomer_is_left {
            newcomer_is_left
        } else if is_collinear(self.verts[self.prev_prev_vertex(resident) as usize].pt, r.bot, r.top) {
            true
        } else {
            (cross_product_sign(
                self.verts[self.prev_prev_vertex(resident) as usize].pt,
                n.bot,
                self.verts[self.prev_prev_vertex(newcomer) as usize].pt,
            ) > 0)
                == newcomer_is_left
        }
    }

    fn insert_left_edge(&mut self, e: u32) {
        match self.actives {
            None => {
                self.ae[e as usize].prev_in_ael = None;
                self.ae[e as usize].next_in_ael = None;
                self.actives = Some(e);
            }
            Some(a) if !self.is_valid_ael_order(a, e) => {
                self.ae[e as usize].prev_in_ael = None;
                self.ae[e as usize].next_in_ael = Some(a);
                self.ae[a as usize].prev_in_ael = Some(e);
                self.actives = Some(e);
            }
            Some(a) => {
                let mut e2 = a;
                while let Some(n) = self.ae[e2 as usize].next_in_ael {
                    if self.is_valid_ael_order(n, e) {
                        e2 = n;
                    } else {
                        break;
                    }
                }
                if self.ae[e2 as usize].join_with == JoinWith::Right {
                    match self.ae[e2 as usize].next_in_ael {
                        Some(n) => e2 = n,
                        None => return,
                    }
                }
                let n = self.ae[e2 as usize].next_in_ael;
                self.ae[e as usize].next_in_ael = n;
                if let Some(n) = n {
                    self.ae[n as usize].prev_in_ael = Some(e);
                }
                self.ae[e as usize].prev_in_ael = Some(e2);
                self.ae[e2 as usize].next_in_ael = Some(e);
            }
        }
    }

    fn insert_right_edge(&mut self, e: u32, e2: u32) {
        let n = self.ae[e as usize].next_in_ael;
        self.ae[e2 as usize].next_in_ael = n;
        if let Some(n) = n {
            self.ae[n as usize].prev_in_ael = Some(e2);
        }
        self.ae[e2 as usize].prev_in_ael = Some(e);
        self.ae[e as usize].next_in_ael = Some(e2);
    }

    fn new_active(&mut self, local_minima: u32, vertex_top: u32, wind_dx: i32) -> u32 {
        let bot = self.verts[self.locmins[local_minima as usize].vertex as usize].pt;
        let top = self.verts[vertex_top as usize].pt;
        let idx = self.ae.len() as u32;
        self.ae.push(Active {
            bot,
            top,
            curr_x: bot.x,
            dx: get_dx(bot, top),
            wind_dx,
            wind_cnt: 0,
            wind_cnt2: 0,
            outrec: None,
            prev_in_ael: None,
            next_in_ael: None,
            prev_in_sel: None,
            next_in_sel: None,
            jump: None,
            vertex_top,
            local_min: local_minima,
            is_left_bound: false,
            join_with: JoinWith::NoJoin,
        });
        idx
    }

    fn pop_local_minima(&mut self, y: i64) -> Option<u32> {
        let &lm = self.minima_list.get(self.current_locmin_iter)?;
        if self.verts[self.locmins[lm as usize].vertex as usize].pt.y != y {
            return None;
        }
        self.current_locmin_iter += 1;
        Some(lm)
    }

    fn insert_local_minima_into_ael(&mut self, bot_y: i64) {
        while let Some(local_minima) = self.pop_local_minima(bot_y) {
            let vertex = self.locmins[local_minima as usize].vertex;
            let flags = self.verts[vertex as usize].flags;
            let mut left_bound = if flags & OPEN_START != 0 {
                None
            } else {
                Some(self.new_active(local_minima, self.verts[vertex as usize].prev, -1))
            };
            let mut right_bound = if flags & OPEN_END != 0 {
                None
            } else {
                Some(self.new_active(local_minima, self.verts[vertex as usize].next, 1))
            };

            match (left_bound, right_bound) {
                (Some(l), Some(r)) => {
                    let (la, ra) = (&self.ae[l as usize], &self.ae[r as usize]);
                    if is_horizontal(la) {
                        if is_heading_right_horz(la) {
                            std::mem::swap(&mut left_bound, &mut right_bound);
                        }
                    } else if is_horizontal(ra) {
                        if is_heading_left_horz(ra) {
                            std::mem::swap(&mut left_bound, &mut right_bound);
                        }
                    } else if la.dx < ra.dx {
                        std::mem::swap(&mut left_bound, &mut right_bound);
                    }
                }
                (None, _) => {
                    left_bound = right_bound;
                    right_bound = None;
                }
                _ => {}
            }

            let lb = left_bound.unwrap();
            self.ae[lb as usize].is_left_bound = true;
            self.insert_left_edge(lb);

            let contributing = if self.is_open(lb) {
                self.set_wind_count_for_open_path_edge(lb);
                self.is_contributing_open(lb)
            } else {
                self.set_wind_count_for_closed_path_edge(lb);
                self.is_contributing_closed(lb)
            };

            if let Some(rb) = right_bound {
                self.ae[rb as usize].is_left_bound = false;
                self.ae[rb as usize].wind_cnt = self.ae[lb as usize].wind_cnt;
                self.ae[rb as usize].wind_cnt2 = self.ae[lb as usize].wind_cnt2;
                self.insert_right_edge(lb, rb);
                if contributing {
                    let bot = self.ae[lb as usize].bot;
                    self.add_local_min_poly(lb, rb, bot, true);
                    if !is_horizontal(&self.ae[lb as usize]) {
                        self.check_join_left(lb, bot, false);
                    }
                }

                while let Some(n) = self.ae[rb as usize].next_in_ael {
                    if !self.is_valid_ael_order(n, rb) {
                        break;
                    }
                    let bot = self.ae[rb as usize].bot;
                    self.intersect_edges(rb, n, bot);
                    self.swap_positions_in_ael(rb, n);
                }

                if is_horizontal(&self.ae[rb as usize]) {
                    self.push_horz(rb);
                } else {
                    let bot = self.ae[rb as usize].bot;
                    self.check_join_right(rb, bot, false);
                    self.scanline_list.push(self.ae[rb as usize].top.y);
                }
            } else if contributing {
                let bot = self.ae[lb as usize].bot;
                self.start_open_path(lb, bot);
            }

            if is_horizontal(&self.ae[lb as usize]) {
                self.push_horz(lb);
            } else {
                self.scanline_list.push(self.ae[lb as usize].top.y);
            }
        }
    }

    #[inline]
    fn push_horz(&mut self, e: u32) {
        self.ae[e as usize].next_in_sel = self.sel;
        self.sel = Some(e);
    }

    #[inline]
    fn pop_horz(&mut self) -> Option<u32> {
        let e = self.sel?;
        self.sel = self.ae[e as usize].next_in_sel;
        Some(e)
    }

    pub(super) fn new_outrec(&mut self) -> u32 {
        let idx = self.outrec_list.len() as u32;
        self.outrec_list.push(OutRec {
            idx,
            owner: None,
            front_edge: None,
            back_edge: None,
            pts: None,
            polypath: None,
            splits: None,
            recursive_split: None,
            bounds: Rect64::default(),
            path: Path64::new(),
            is_open: false,
            pip_index: None,
        });
        idx
    }

    fn add_local_min_poly(&mut self, e1: u32, e2: u32, pt: Point64, is_new: bool) -> u32 {
        let outrec = self.new_outrec();
        self.ae[e1 as usize].outrec = Some(outrec);
        self.ae[e2 as usize].outrec = Some(outrec);

        if self.is_open(e1) {
            self.outrec_list[outrec as usize].owner = None;
            self.outrec_list[outrec as usize].is_open = true;
            if self.ae[e1 as usize].wind_dx > 0 {
                self.set_sides(outrec, e1, e2);
            } else {
                self.set_sides(outrec, e2, e1);
            }
        } else {
            let prev_hot_edge = self.get_prev_hot_edge(e1);
            if let Some(phe) = prev_hot_edge {
                if self.using_polytree {
                    self.set_owner(outrec, self.ae[phe as usize].outrec.unwrap());
                }
                if self.outrec_is_ascending(phe) == is_new {
                    self.set_sides(outrec, e2, e1);
                } else {
                    self.set_sides(outrec, e1, e2);
                }
            } else {
                self.outrec_list[outrec as usize].owner = None;
                if is_new {
                    self.set_sides(outrec, e1, e2);
                } else {
                    self.set_sides(outrec, e2, e1);
                }
            }
        }

        let op = self.new_out_pt(pt, outrec);
        self.outrec_list[outrec as usize].pts = Some(op);
        op
    }

    #[inline]
    fn outrec_is_ascending(&self, hot_edge: u32) -> bool {
        Some(hot_edge) == self.outrec_list[self.ae[hot_edge as usize].outrec.unwrap() as usize].front_edge
    }

    fn swap_front_back_sides(&mut self, outrec: u32) {
        let pts = self.outrec_list[outrec as usize].pts.unwrap();
        let next = self.op[pts as usize].next;
        let o = &mut self.outrec_list[outrec as usize];
        std::mem::swap(&mut o.front_edge, &mut o.back_edge);
        o.pts = Some(next);
    }

    fn add_local_max_poly(&mut self, e1: u32, e2: u32, pt: Point64) -> Option<u32> {
        if is_joined(&self.ae[e1 as usize]) {
            self.split(e1, pt);
        }
        if is_joined(&self.ae[e2 as usize]) {
            self.split(e2, pt);
        }

        if self.is_front(e1) == self.is_front(e2) {
            if self.is_open_end(e1) {
                self.swap_front_back_sides(self.ae[e1 as usize].outrec.unwrap());
            } else if self.is_open_end(e2) {
                self.swap_front_back_sides(self.ae[e2 as usize].outrec.unwrap());
            } else {
                self.succeeded = false;
                return None;
            }
        }

        let mut result = self.add_out_pt(e1, pt);
        let or1 = self.ae[e1 as usize].outrec.unwrap();
        let or2 = self.ae[e2 as usize].outrec.unwrap();
        if or1 == or2 {
            self.outrec_list[or1 as usize].pts = Some(result);

            if self.using_polytree {
                match self.get_prev_hot_edge(e1) {
                    None => self.outrec_list[or1 as usize].owner = None,
                    Some(e) => self.set_owner(or1, self.ae[e as usize].outrec.unwrap()),
                }
            }

            self.uncouple_outrec(e1);
            result = self.outrec_list[or1 as usize].pts.unwrap();
            if let Some(owner) = self.outrec_list[or1 as usize].owner {
                if self.outrec_list[owner as usize].front_edge.is_none() {
                    self.outrec_list[or1 as usize].owner = self.get_real_outrec(Some(owner));
                }
            }
        } else if self.is_open(e1) {
            if self.ae[e1 as usize].wind_dx < 0 {
                self.join_outrec_paths(e1, e2);
            } else {
                self.join_outrec_paths(e2, e1);
            }
        } else if self.outrec_list[or1 as usize].idx < self.outrec_list[or2 as usize].idx {
            self.join_outrec_paths(e1, e2);
        } else {
            self.join_outrec_paths(e2, e1);
        }
        Some(result)
    }

    fn join_outrec_paths(&mut self, e1: u32, e2: u32) {
        let or1 = self.ae[e1 as usize].outrec.unwrap();
        let or2 = self.ae[e2 as usize].outrec.unwrap();
        let p1_st = self.outrec_list[or1 as usize].pts.unwrap();
        let p2_st = self.outrec_list[or2 as usize].pts.unwrap();
        let p1_end = self.op[p1_st as usize].next;
        let p2_end = self.op[p2_st as usize].next;
        if self.is_front(e1) {
            self.op[p2_end as usize].prev = p1_st;
            self.op[p1_st as usize].next = p2_end;
            self.op[p2_st as usize].next = p1_end;
            self.op[p1_end as usize].prev = p2_st;
            self.outrec_list[or1 as usize].pts = Some(p2_st);
            let fe = self.outrec_list[or2 as usize].front_edge;
            self.outrec_list[or1 as usize].front_edge = fe;
            if let Some(fe) = fe {
                self.ae[fe as usize].outrec = Some(or1);
            }
        } else {
            self.op[p1_end as usize].prev = p2_st;
            self.op[p2_st as usize].next = p1_end;
            self.op[p1_st as usize].next = p2_end;
            self.op[p2_end as usize].prev = p1_st;
            let be = self.outrec_list[or2 as usize].back_edge;
            self.outrec_list[or1 as usize].back_edge = be;
            if let Some(be) = be {
                self.ae[be as usize].outrec = Some(or1);
            }
        }

        {
            let o2 = &mut self.outrec_list[or2 as usize];
            o2.front_edge = None;
            o2.back_edge = None;
            o2.pts = None;
        }

        if self.is_open_end(e1) {
            self.outrec_list[or2 as usize].pts = self.outrec_list[or1 as usize].pts;
            self.outrec_list[or1 as usize].pts = None;
        } else {
            self.set_owner(or2, or1);
        }

        self.ae[e1 as usize].outrec = None;
        self.ae[e2 as usize].outrec = None;
    }

    fn add_out_pt(&mut self, e: u32, pt: Point64) -> u32 {
        let outrec = self.ae[e as usize].outrec.unwrap();
        let to_front = self.is_front(e);
        let op_front = self.outrec_list[outrec as usize].pts.unwrap();
        let op_back = self.op[op_front as usize].next;

        if to_front {
            if pt == self.op[op_front as usize].pt {
                return op_front;
            }
        } else if pt == self.op[op_back as usize].pt {
            return op_back;
        }

        let new_op = self.new_out_pt(pt, outrec);
        self.op[op_back as usize].prev = new_op;
        self.op[new_op as usize].prev = op_front;
        self.op[new_op as usize].next = op_back;
        self.op[op_front as usize].next = new_op;
        if to_front {
            self.outrec_list[outrec as usize].pts = Some(new_op);
        }
        new_op
    }

    fn start_open_path(&mut self, e: u32, pt: Point64) -> u32 {
        let outrec = self.new_outrec();
        self.outrec_list[outrec as usize].is_open = true;

        if self.ae[e as usize].wind_dx > 0 {
            self.outrec_list[outrec as usize].front_edge = Some(e);
            self.outrec_list[outrec as usize].back_edge = None;
        } else {
            self.outrec_list[outrec as usize].front_edge = None;
            self.outrec_list[outrec as usize].back_edge = Some(e);
        }

        self.ae[e as usize].outrec = Some(outrec);

        let op = self.new_out_pt(pt, outrec);
        self.outrec_list[outrec as usize].pts = Some(op);
        op
    }

    fn trim_horz(&mut self, horz_edge: u32, preserve_collinear: bool) {
        let mut was_trimmed = false;
        let mut pt = self.verts[self.next_vertex(horz_edge) as usize].pt;
        while pt.y == self.ae[horz_edge as usize].top.y {
            let h = &self.ae[horz_edge as usize];
            if preserve_collinear && ((pt.x < h.top.x) != (h.bot.x < h.top.x)) {
                break;
            }

            let nv = self.next_vertex(horz_edge);
            self.ae[horz_edge as usize].vertex_top = nv;
            self.ae[horz_edge as usize].top = pt;
            was_trimmed = true;
            if self.is_maxima(horz_edge) {
                break;
            }
            pt = self.verts[self.next_vertex(horz_edge) as usize].pt;
        }

        if was_trimmed {
            let h = &mut self.ae[horz_edge as usize];
            h.dx = get_dx(h.bot, h.top);
        }
    }

    fn update_edge_into_ael(&mut self, e: u32) {
        let nv = self.next_vertex(e);
        {
            let a = &mut self.ae[e as usize];
            a.bot = a.top;
            a.vertex_top = nv;
        }
        let top = self.verts[nv as usize].pt;
        {
            let a = &mut self.ae[e as usize];
            a.top = top;
            a.curr_x = a.bot.x;
            a.dx = get_dx(a.bot, a.top);
        }

        if is_joined(&self.ae[e as usize]) {
            let bot = self.ae[e as usize].bot;
            self.split(e, bot);
        }

        if is_horizontal(&self.ae[e as usize]) {
            if !self.is_open(e) {
                self.trim_horz(e, self.preserve_collinear);
            }
            return;
        }

        self.scanline_list.push(self.ae[e as usize].top.y);
        let bot = self.ae[e as usize].bot;
        self.check_join_left(e, bot, false);
        self.check_join_right(e, bot, true);
    }

    fn find_edge_with_matching_loc_min(&self, e: u32) -> Option<u32> {
        let a = &self.ae[e as usize];
        let mut result = a.next_in_ael;
        while let Some(r) = result {
            let ra = &self.ae[r as usize];
            if ra.local_min == a.local_min {
                return Some(r);
            } else if !is_horizontal(ra) && a.bot != ra.bot {
                result = None;
            } else {
                result = ra.next_in_ael;
            }
        }
        result = a.prev_in_ael;
        while let Some(r) = result {
            let ra = &self.ae[r as usize];
            if ra.local_min == a.local_min {
                return Some(r);
            } else if !is_horizontal(ra) && a.bot != ra.bot {
                return None;
            } else {
                result = ra.prev_in_ael;
            }
        }
        result
    }

    fn intersect_edges(&mut self, e1: u32, e2: u32, pt: Point64) {
        if self.has_open_paths && (self.is_open(e1) || self.is_open(e2)) {
            if self.is_open(e1) && self.is_open(e2) {
                return;
            }
            let (edge_o, edge_c) = if self.is_open(e1) { (e1, e2) } else { (e2, e1) };
            if is_joined(&self.ae[edge_c as usize]) {
                self.split(edge_c, pt);
            }

            if self.ae[edge_c as usize].wind_cnt.abs() != 1 {
                return;
            }
            match self.cliptype {
                ClipType::Union => {
                    if !self.is_hot_edge(edge_c) {
                        return;
                    }
                }
                _ => {
                    if self.polytype(edge_c) == PathType::Subject {
                        return;
                    }
                }
            }

            let wc = self.ae[edge_c as usize].wind_cnt;
            match self.fillrule {
                FillRule::Positive => {
                    if wc != 1 {
                        return;
                    }
                }
                FillRule::Negative => {
                    if wc != -1 {
                        return;
                    }
                }
                _ => {
                    if wc.abs() != 1 {
                        return;
                    }
                }
            }

            let result_op;
            if self.is_hot_edge(edge_o) {
                result_op = self.add_out_pt(edge_o, pt);
                let orec = self.ae[edge_o as usize].outrec.unwrap();
                if self.is_front(edge_o) {
                    self.outrec_list[orec as usize].front_edge = None;
                } else {
                    self.outrec_list[orec as usize].back_edge = None;
                }
                self.ae[edge_o as usize].outrec = None;
            } else {
                let lm_vertex = self.locmins[self.ae[edge_o as usize].local_min as usize].vertex;
                if pt == self.verts[lm_vertex as usize].pt && !self.is_open_end_vertex(lm_vertex) {
                    let e3 = self.find_edge_with_matching_loc_min(edge_o);
                    if let Some(e3) = e3.filter(|&e3| self.is_hot_edge(e3)) {
                        let e3or = self.ae[e3 as usize].outrec.unwrap();
                        self.ae[edge_o as usize].outrec = Some(e3or);
                        if self.ae[edge_o as usize].wind_dx > 0 {
                            self.set_sides(e3or, edge_o, e3);
                        } else {
                            self.set_sides(e3or, e3, edge_o);
                        }
                        return;
                    } else {
                        result_op = self.start_open_path(edge_o, pt);
                    }
                } else {
                    result_op = self.start_open_path(edge_o, pt);
                }
            }

            if self.has_z_callback() {
                self.set_z(edge_o, edge_c, result_op);
            }
            return;
        }

        if is_joined(&self.ae[e1 as usize]) {
            self.split(e1, pt);
        }
        if is_joined(&self.ae[e2 as usize]) {
            self.split(e2, pt);
        }

        let mut old_e1_windcnt;
        let old_e2_windcnt;
        if self.polytype(e1) == self.polytype(e2) {
            if self.fillrule == FillRule::EvenOdd {
                old_e1_windcnt = self.ae[e1 as usize].wind_cnt;
                self.ae[e1 as usize].wind_cnt = self.ae[e2 as usize].wind_cnt;
                self.ae[e2 as usize].wind_cnt = old_e1_windcnt;
            } else {
                let e2_wdx = self.ae[e2 as usize].wind_dx;
                let e1_wdx = self.ae[e1 as usize].wind_dx;
                let a1 = &mut self.ae[e1 as usize];
                if a1.wind_cnt + e2_wdx == 0 {
                    a1.wind_cnt = -a1.wind_cnt;
                } else {
                    a1.wind_cnt += e2_wdx;
                }
                let a2 = &mut self.ae[e2 as usize];
                if a2.wind_cnt - e1_wdx == 0 {
                    a2.wind_cnt = -a2.wind_cnt;
                } else {
                    a2.wind_cnt -= e1_wdx;
                }
            }
        } else if self.fillrule != FillRule::EvenOdd {
            let e2_wdx = self.ae[e2 as usize].wind_dx;
            let e1_wdx = self.ae[e1 as usize].wind_dx;
            self.ae[e1 as usize].wind_cnt2 += e2_wdx;
            self.ae[e2 as usize].wind_cnt2 -= e1_wdx;
        } else {
            let a1 = &mut self.ae[e1 as usize];
            a1.wind_cnt2 = if a1.wind_cnt2 == 0 { 1 } else { 0 };
            let a2 = &mut self.ae[e2 as usize];
            a2.wind_cnt2 = if a2.wind_cnt2 == 0 { 1 } else { 0 };
        }

        let (wc1, wc2) = (self.ae[e1 as usize].wind_cnt, self.ae[e2 as usize].wind_cnt);
        match self.fillrule {
            FillRule::EvenOdd | FillRule::NonZero => {
                old_e1_windcnt = wc1.abs();
                old_e2_windcnt = wc2.abs();
            }
            _ => {
                if self.fillrule == self.fillpos {
                    old_e1_windcnt = wc1;
                    old_e2_windcnt = wc2;
                } else {
                    old_e1_windcnt = -wc1;
                    old_e2_windcnt = -wc2;
                }
            }
        }

        let e1_windcnt_in_01 = old_e1_windcnt == 0 || old_e1_windcnt == 1;
        let e2_windcnt_in_01 = old_e2_windcnt == 0 || old_e2_windcnt == 1;

        let (hot1, hot2) = (self.is_hot_edge(e1), self.is_hot_edge(e2));
        if (!hot1 && !e1_windcnt_in_01) || (!hot2 && !e2_windcnt_in_01) {
            return;
        }

        let has_z = self.has_z_callback();
        if hot1 && hot2 {
            if (old_e1_windcnt != 0 && old_e1_windcnt != 1)
                || (old_e2_windcnt != 0 && old_e2_windcnt != 1)
                || (self.polytype(e1) != self.polytype(e2) && self.cliptype != ClipType::Xor)
            {
                let result_op = self.add_local_max_poly(e1, e2, pt);
                if has_z {
                    if let Some(r) = result_op {
                        self.set_z(e1, e2, r);
                    }
                }
            } else if self.is_front(e1) || self.ae[e1 as usize].outrec == self.ae[e2 as usize].outrec {
                let result_op = self.add_local_max_poly(e1, e2, pt);
                let op2 = self.add_local_min_poly(e1, e2, pt, false);
                if has_z {
                    if let Some(r) = result_op {
                        self.set_z(e1, e2, r);
                    }
                    self.set_z(e1, e2, op2);
                }
            } else {
                let result_op = self.add_out_pt(e1, pt);
                let op2 = self.add_out_pt(e2, pt);
                if has_z {
                    self.set_z(e1, e2, result_op);
                    self.set_z(e1, e2, op2);
                }
                self.swap_outrecs(e1, e2);
            }
        } else if hot1 {
            let result_op = self.add_out_pt(e1, pt);
            if has_z {
                self.set_z(e1, e2, result_op);
            }
            self.swap_outrecs(e1, e2);
        } else if hot2 {
            let result_op = self.add_out_pt(e2, pt);
            if has_z {
                self.set_z(e1, e2, result_op);
            }
            self.swap_outrecs(e1, e2);
        } else {
            let (w1, w2) = (self.ae[e1 as usize].wind_cnt2 as i64, self.ae[e2 as usize].wind_cnt2 as i64);
            let (e1_wc2, e2_wc2) = match self.fillrule {
                FillRule::EvenOdd | FillRule::NonZero => (w1.abs(), w2.abs()),
                _ => {
                    if self.fillrule == self.fillpos {
                        (w1, w2)
                    } else {
                        (-w1, -w2)
                    }
                }
            };

            if !self.is_same_poly_type(e1, e2) {
                let result_op = self.add_local_min_poly(e1, e2, pt, false);
                if has_z {
                    self.set_z(e1, e2, result_op);
                }
            } else if old_e1_windcnt == 1 && old_e2_windcnt == 1 {
                let mut result_op = None;
                match self.cliptype {
                    ClipType::Union => {
                        if e1_wc2 <= 0 && e2_wc2 <= 0 {
                            result_op = Some(self.add_local_min_poly(e1, e2, pt, false));
                        }
                    }
                    ClipType::Difference => {
                        if (self.polytype(e1) == PathType::Clip && e1_wc2 > 0 && e2_wc2 > 0)
                            || (self.polytype(e1) == PathType::Subject && e1_wc2 <= 0 && e2_wc2 <= 0)
                        {
                            result_op = Some(self.add_local_min_poly(e1, e2, pt, false));
                        }
                    }
                    ClipType::Xor => {
                        result_op = Some(self.add_local_min_poly(e1, e2, pt, false));
                    }
                    _ => {
                        if e1_wc2 > 0 && e2_wc2 > 0 {
                            result_op = Some(self.add_local_min_poly(e1, e2, pt, false));
                        }
                    }
                }
                if let Some(r) = result_op {
                    if has_z {
                        self.set_z(e1, e2, r);
                    }
                }
            }
        }
    }

    fn delete_from_ael(&mut self, e: u32) {
        let prev = self.ae[e as usize].prev_in_ael;
        let next = self.ae[e as usize].next_in_ael;
        if prev.is_none() && next.is_none() && Some(e) != self.actives {
            return;
        }
        match prev {
            Some(p) => self.ae[p as usize].next_in_ael = next,
            None => self.actives = next,
        }
        if let Some(n) = next {
            self.ae[n as usize].prev_in_ael = prev;
        }
        self.ae[e as usize].prev_in_ael = None;
        self.ae[e as usize].next_in_ael = None;
    }

    fn adjust_curr_x_and_copy_to_sel(&mut self, top_y: i64) {
        let mut e = self.actives;
        self.sel = e;
        while let Some(x) = e {
            let a = &mut self.ae[x as usize];
            a.prev_in_sel = a.prev_in_ael;
            a.next_in_sel = a.next_in_ael;
            a.jump = a.next_in_sel;
            a.curr_x = top_x(a, top_y);
            e = a.next_in_ael;
        }
    }

    pub(super) fn execute_internal(&mut self, ct: ClipType, fillrule: FillRule, use_polytrees: bool) -> bool {
        self.cliptype = ct;
        self.fillrule = fillrule;
        self.using_polytree = use_polytrees;
        self.reset();
        if ct == ClipType::NoClip {
            return true;
        }
        let Some(mut y) = self.pop_scanline() else {
            return true;
        };

        while self.succeeded {
            self.insert_local_minima_into_ael(y);
            while let Some(e) = self.pop_horz() {
                self.do_horizontal(e);
            }
            if !self.horz_seg_list.is_empty() {
                self.convert_horz_segs_to_joins();
                self.horz_seg_list.clear();
            }
            self.bot_y = y;
            match self.pop_scanline() {
                Some(ny) => y = ny,
                None => break,
            }
            self.do_intersections(y);
            self.do_top_of_scanbeam(y);
            while let Some(e) = self.pop_horz() {
                self.do_horizontal(e);
            }
        }
        if self.succeeded {
            self.process_horz_joins();
        }
        self.succeeded
    }

    fn pop_scanline(&mut self) -> Option<i64> {
        let y = self.scanline_list.pop()?;
        while self.scanline_list.peek() == Some(&y) {
            self.scanline_list.pop();
        }
        Some(y)
    }

    fn do_intersections(&mut self, top_y: i64) {
        if self.build_intersect_list(top_y) {
            self.process_intersect_list();
            self.intersect_nodes.clear();
        }
    }

    fn add_new_intersect_node(&mut self, e1: u32, e2: u32, top_y: i64) {
        let (a1, a2) = (&self.ae[e1 as usize], &self.ae[e2 as usize]);
        let mut ip = Point64::default();
        if !get_line_intersect_pt(a1.bot, a1.top, a2.bot, a2.top, &mut ip) {
            ip = Point64::new(a1.curr_x, top_y);
        }

        if ip.y > self.bot_y || ip.y < top_y {
            let abs_dx1 = a1.dx.abs();
            let abs_dx2 = a2.dx.abs();
            if abs_dx1 > 100.0 && abs_dx2 > 100.0 {
                if abs_dx1 > abs_dx2 {
                    ip = get_closest_point_on_segment(ip, a1.bot, a1.top);
                } else {
                    ip = get_closest_point_on_segment(ip, a2.bot, a2.top);
                }
            } else if abs_dx1 > 100.0 {
                ip = get_closest_point_on_segment(ip, a1.bot, a1.top);
            } else if abs_dx2 > 100.0 {
                ip = get_closest_point_on_segment(ip, a2.bot, a2.top);
            } else {
                if ip.y < top_y {
                    ip.y = top_y;
                } else {
                    ip.y = self.bot_y;
                }
                if abs_dx1 < abs_dx2 {
                    ip.x = top_x(a1, ip.y);
                } else {
                    ip.x = top_x(a2, ip.y);
                }
            }
        }
        self.intersect_nodes.push(IntersectNode { pt: ip, edge1: e1, edge2: e2 });
    }

    fn build_intersect_list(&mut self, top_y: i64) -> bool {
        match self.actives {
            Some(a) if self.ae[a as usize].next_in_ael.is_some() => {}
            _ => return false,
        }

        self.adjust_curr_x_and_copy_to_sel(top_y);

        let mut left = self.sel;
        while let Some(l) = left.filter(|&l| self.ae[l as usize].jump.is_some()) {
            let mut prev_base: Option<u32> = None;
            let mut left_inner = Some(l);
            while let Some(mut lft) = left_inner.filter(|&l| self.ae[l as usize].jump.is_some()) {
                let mut curr_base = lft;
                let mut right = self.ae[lft as usize].jump;
                let mut l_end = right;
                let r_end = self.ae[right.unwrap() as usize].jump;
                self.ae[lft as usize].jump = r_end;
                let mut lft_opt = Some(lft);
                while lft_opt != l_end && right != r_end {
                    lft = lft_opt.unwrap();
                    let r = right.unwrap();
                    if self.ae[r as usize].curr_x < self.ae[lft as usize].curr_x {
                        let mut tmp = self.ae[r as usize].prev_in_sel.unwrap();
                        loop {
                            self.add_new_intersect_node(tmp, r, top_y);
                            if tmp == lft {
                                break;
                            }
                            tmp = self.ae[tmp as usize].prev_in_sel.unwrap();
                        }

                        let tmp = r;
                        right = self.extract_from_sel(tmp);
                        l_end = right;
                        self.insert1_before2_in_sel(tmp, lft);
                        if lft == curr_base {
                            curr_base = tmp;
                            self.ae[curr_base as usize].jump = r_end;
                            match prev_base {
                                None => self.sel = Some(curr_base),
                                Some(pb) => self.ae[pb as usize].jump = Some(curr_base),
                            }
                        }
                    } else {
                        lft_opt = self.ae[lft as usize].next_in_sel;
                    }
                }
                prev_base = Some(curr_base);
                left_inner = r_end;
            }
            left = self.sel;
        }
        !self.intersect_nodes.is_empty()
    }

    fn edges_adjacent_in_ael(&self, inode: &IntersectNode) -> bool {
        let a1 = &self.ae[inode.edge1 as usize];
        a1.next_in_ael == Some(inode.edge2) || a1.prev_in_ael == Some(inode.edge2)
    }

    fn process_intersect_list(&mut self) {
        msvc_sort::sort(&mut self.intersect_nodes, |a, b| {
            if a.pt.y == b.pt.y { a.pt.x < b.pt.x } else { a.pt.y > b.pt.y }
        });

        for i in 0..self.intersect_nodes.len() {
            if !self.edges_adjacent_in_ael(&self.intersect_nodes[i]) {
                let mut j = i + 1;
                while !self.edges_adjacent_in_ael(&self.intersect_nodes[j]) {
                    j += 1;
                }
                self.intersect_nodes.swap(i, j);
            }

            let node = self.intersect_nodes[i];
            self.intersect_edges(node.edge1, node.edge2, node.pt);
            self.swap_positions_in_ael(node.edge1, node.edge2);

            self.ae[node.edge1 as usize].curr_x = node.pt.x;
            self.ae[node.edge2 as usize].curr_x = node.pt.x;
            self.check_join_left(node.edge2, node.pt, true);
            self.check_join_right(node.edge1, node.pt, true);
        }
    }

    fn swap_positions_in_ael(&mut self, e1: u32, e2: u32) {
        let next = self.ae[e2 as usize].next_in_ael;
        if let Some(n) = next {
            self.ae[n as usize].prev_in_ael = Some(e1);
        }
        let prev = self.ae[e1 as usize].prev_in_ael;
        if let Some(p) = prev {
            self.ae[p as usize].next_in_ael = Some(e2);
        }
        self.ae[e2 as usize].prev_in_ael = prev;
        self.ae[e2 as usize].next_in_ael = Some(e1);
        self.ae[e1 as usize].prev_in_ael = Some(e2);
        self.ae[e1 as usize].next_in_ael = next;
        if self.ae[e2 as usize].prev_in_ael.is_none() {
            self.actives = Some(e2);
        }
    }

    fn get_last_op(&self, hot_edge: u32) -> u32 {
        let outrec = self.ae[hot_edge as usize].outrec.unwrap();
        let o = &self.outrec_list[outrec as usize];
        let result = o.pts.unwrap();
        if Some(hot_edge) != o.front_edge { self.op[result as usize].next } else { result }
    }

    fn add_trial_horz_join(&mut self, op: u32) {
        if self.outrec_list[self.op[op as usize].outrec as usize].is_open {
            return;
        }
        self.horz_seg_list.push(HorzSegment { left_op: Some(op), right_op: None, left_to_right: true });
    }

    fn reset_horz_direction(&self, horz: u32, max_vertex: Option<u32>, horz_left: &mut i64, horz_right: &mut i64) -> bool {
        let h = &self.ae[horz as usize];
        if h.bot.x == h.top.x {
            *horz_left = h.curr_x;
            *horz_right = h.curr_x;
            let mut e = h.next_in_ael;
            while let Some(x) = e {
                if Some(self.ae[x as usize].vertex_top) == max_vertex {
                    break;
                }
                e = self.ae[x as usize].next_in_ael;
            }
            e.is_some()
        } else if h.curr_x < h.top.x {
            *horz_left = h.curr_x;
            *horz_right = h.top.x;
            true
        } else {
            *horz_left = h.top.x;
            *horz_right = h.curr_x;
            false
        }
    }

    fn do_horizontal(&mut self, horz: u32) {
        let horz_is_open = self.is_open(horz);
        let y = self.ae[horz as usize].bot.y;
        let vertex_max = if horz_is_open {
            self.get_curr_y_maxima_vertex_open(horz)
        } else {
            self.get_curr_y_maxima_vertex(horz)
        };

        let mut horz_left = 0;
        let mut horz_right = 0;
        let mut is_left_to_right = self.reset_horz_direction(horz, vertex_max, &mut horz_left, &mut horz_right);

        if self.is_hot_edge(horz) {
            let h = &self.ae[horz as usize];
            let pt = Point64::new_z(h.curr_x, y, h.bot.z);
            let op = self.add_out_pt(horz, pt);
            self.add_trial_horz_join(op);
        }

        loop {
            let mut e = if is_left_to_right {
                self.ae[horz as usize].next_in_ael
            } else {
                self.ae[horz as usize].prev_in_ael
            };

            while let Some(ex) = e {
                if Some(self.ae[ex as usize].vertex_top) == vertex_max {
                    if self.is_hot_edge(horz) && is_joined(&self.ae[ex as usize]) {
                        let top = self.ae[ex as usize].top;
                        self.split(ex, top);
                    }

                    if self.is_hot_edge(horz) {
                        while Some(self.ae[horz as usize].vertex_top) != vertex_max {
                            let top = self.ae[horz as usize].top;
                            self.add_out_pt(horz, top);
                            self.update_edge_into_ael(horz);
                        }
                        let top = self.ae[horz as usize].top;
                        if is_left_to_right {
                            self.add_local_max_poly(horz, ex, top);
                        } else {
                            self.add_local_max_poly(ex, horz, top);
                        }
                    }
                    self.delete_from_ael(ex);
                    self.delete_from_ael(horz);
                    return;
                }

                if vertex_max != Some(self.ae[horz as usize].vertex_top) || self.is_open_end(horz) {
                    let ecx = self.ae[ex as usize].curr_x;
                    if (is_left_to_right && ecx > horz_right) || (!is_left_to_right && ecx < horz_left) {
                        break;
                    }

                    if ecx == self.ae[horz as usize].top.x && !is_horizontal(&self.ae[ex as usize]) {
                        let pt = self.verts[self.next_vertex(horz) as usize].pt;
                        let special =
                            self.is_open(ex) && !self.is_same_poly_type(ex, horz) && !self.is_hot_edge(ex);
                        let tx = top_x(&self.ae[ex as usize], pt.y);
                        if is_left_to_right {
                            if special {
                                if tx > pt.x {
                                    break;
                                }
                            } else if tx >= pt.x {
                                break;
                            }
                        } else if special {
                            if tx < pt.x {
                                break;
                            }
                        } else if tx <= pt.x {
                            break;
                        }
                    }
                }

                let pt = Point64::new(self.ae[ex as usize].curr_x, self.ae[horz as usize].bot.y);
                if is_left_to_right {
                    self.intersect_edges(horz, ex, pt);
                    self.swap_positions_in_ael(horz, ex);
                    self.check_join_left(ex, pt, false);
                    self.ae[horz as usize].curr_x = self.ae[ex as usize].curr_x;
                    e = self.ae[horz as usize].next_in_ael;
                } else {
                    self.intersect_edges(ex, horz, pt);
                    self.swap_positions_in_ael(ex, horz);
                    self.check_join_right(ex, pt, false);
                    self.ae[horz as usize].curr_x = self.ae[ex as usize].curr_x;
                    e = self.ae[horz as usize].prev_in_ael;
                }

                if self.ae[horz as usize].outrec.is_some() {
                    let op = self.get_last_op(horz);
                    self.add_trial_horz_join(op);
                }
            }

            if horz_is_open && self.is_open_end(horz) {
                if self.is_hot_edge(horz) {
                    let top = self.ae[horz as usize].top;
                    self.add_out_pt(horz, top);
                    let orec = self.ae[horz as usize].outrec.unwrap();
                    if self.is_front(horz) {
                        self.outrec_list[orec as usize].front_edge = None;
                    } else {
                        self.outrec_list[orec as usize].back_edge = None;
                    }
                    self.ae[horz as usize].outrec = None;
                }
                self.delete_from_ael(horz);
                return;
            } else if self.verts[self.next_vertex(horz) as usize].pt.y != self.ae[horz as usize].top.y {
                break;
            }

            if self.is_hot_edge(horz) {
                let top = self.ae[horz as usize].top;
                self.add_out_pt(horz, top);
            }
            self.update_edge_into_ael(horz);

            is_left_to_right = self.reset_horz_direction(horz, vertex_max, &mut horz_left, &mut horz_right);
        }

        if self.is_hot_edge(horz) {
            let top = self.ae[horz as usize].top;
            let op = self.add_out_pt(horz, top);
            self.add_trial_horz_join(op);
        }

        self.update_edge_into_ael(horz);
    }

    fn do_top_of_scanbeam(&mut self, y: i64) {
        self.sel = None;
        let mut e = self.actives;
        while let Some(x) = e {
            if self.ae[x as usize].top.y == y {
                self.ae[x as usize].curr_x = self.ae[x as usize].top.x;
                if self.is_maxima(x) {
                    e = self.do_maxima(x);
                    continue;
                } else {
                    if self.is_hot_edge(x) {
                        let top = self.ae[x as usize].top;
                        self.add_out_pt(x, top);
                    }
                    self.update_edge_into_ael(x);
                    if is_horizontal(&self.ae[x as usize]) {
                        self.push_horz(x);
                    }
                }
            } else {
                self.ae[x as usize].curr_x = top_x(&self.ae[x as usize], y);
            }
            e = self.ae[x as usize].next_in_ael;
        }
    }

    fn do_maxima(&mut self, e: u32) -> Option<u32> {
        let prev_e = self.ae[e as usize].prev_in_ael;
        let mut next_e = self.ae[e as usize].next_in_ael;
        if self.is_open_end(e) {
            if self.is_hot_edge(e) {
                let top = self.ae[e as usize].top;
                self.add_out_pt(e, top);
            }
            if !is_horizontal(&self.ae[e as usize]) {
                if self.is_hot_edge(e) {
                    let orec = self.ae[e as usize].outrec.unwrap();
                    if self.is_front(e) {
                        self.outrec_list[orec as usize].front_edge = None;
                    } else {
                        self.outrec_list[orec as usize].back_edge = None;
                    }
                    self.ae[e as usize].outrec = None;
                }
                self.delete_from_ael(e);
            }
            return next_e;
        }

        let Some(max_pair) = self.get_maxima_pair(e) else {
            return next_e;
        };

        if is_joined(&self.ae[e as usize]) {
            let top = self.ae[e as usize].top;
            self.split(e, top);
        }
        if is_joined(&self.ae[max_pair as usize]) {
            let top = self.ae[max_pair as usize].top;
            self.split(max_pair, top);
        }

        while next_e != Some(max_pair) {
            let n = next_e.unwrap();
            let top = self.ae[e as usize].top;
            self.intersect_edges(e, n, top);
            self.swap_positions_in_ael(e, n);
            next_e = self.ae[e as usize].next_in_ael;
        }

        if self.is_open(e) {
            if self.is_hot_edge(e) {
                let top = self.ae[e as usize].top;
                self.add_local_max_poly(e, max_pair, top);
            }
            self.delete_from_ael(max_pair);
            self.delete_from_ael(e);
            return match prev_e {
                Some(p) => self.ae[p as usize].next_in_ael,
                None => self.actives,
            };
        }

        if self.is_hot_edge(e) {
            let top = self.ae[e as usize].top;
            self.add_local_max_poly(e, max_pair, top);
        }

        self.delete_from_ael(e);
        self.delete_from_ael(max_pair);
        match prev_e {
            Some(p) => self.ae[p as usize].next_in_ael,
            None => self.actives,
        }
    }

    fn split(&mut self, e: u32, pt: Point64) {
        if self.ae[e as usize].join_with == JoinWith::Right {
            self.ae[e as usize].join_with = JoinWith::NoJoin;
            let n = self.ae[e as usize].next_in_ael.unwrap();
            self.ae[n as usize].join_with = JoinWith::NoJoin;
            self.add_local_min_poly(e, n, pt, true);
        } else {
            self.ae[e as usize].join_with = JoinWith::NoJoin;
            let p = self.ae[e as usize].prev_in_ael.unwrap();
            self.ae[p as usize].join_with = JoinWith::NoJoin;
            self.add_local_min_poly(p, e, pt, true);
        }
    }

    fn check_join_left(&mut self, e: u32, pt: Point64, check_curr_x: bool) {
        let Some(prev) = self.ae[e as usize].prev_in_ael else {
            return;
        };
        if !self.is_hot_edge(e)
            || !self.is_hot_edge(prev)
            || is_horizontal(&self.ae[e as usize])
            || is_horizontal(&self.ae[prev as usize])
            || self.is_open(e)
            || self.is_open(prev)
        {
            return;
        }
        let (a, p) = (&self.ae[e as usize], &self.ae[prev as usize]);
        if (pt.y < a.top.y + 2 || pt.y < p.top.y + 2) && (a.bot.y > pt.y || p.bot.y > pt.y) {
            return;
        }

        if check_curr_x {
            if perpendic_dist_from_line_sqrd(pt, p.bot, p.top) > 0.25 {
                return;
            }
        } else if a.curr_x != p.curr_x {
            return;
        }
        if !is_collinear(a.top, pt, p.top) {
            return;
        }

        let e_idx = self.outrec_list[a.outrec.unwrap() as usize].idx;
        let p_idx = self.outrec_list[p.outrec.unwrap() as usize].idx;
        if e_idx == p_idx {
            self.add_local_max_poly(prev, e, pt);
        } else if e_idx < p_idx {
            self.join_outrec_paths(e, prev);
        } else {
            self.join_outrec_paths(prev, e);
        }
        self.ae[prev as usize].join_with = JoinWith::Right;
        self.ae[e as usize].join_with = JoinWith::Left;
    }

    fn check_join_right(&mut self, e: u32, pt: Point64, check_curr_x: bool) {
        let Some(next) = self.ae[e as usize].next_in_ael else {
            return;
        };
        if !self.is_hot_edge(e)
            || !self.is_hot_edge(next)
            || is_horizontal(&self.ae[e as usize])
            || is_horizontal(&self.ae[next as usize])
            || self.is_open(e)
            || self.is_open(next)
        {
            return;
        }
        let (a, n) = (&self.ae[e as usize], &self.ae[next as usize]);
        if (pt.y < a.top.y + 2 || pt.y < n.top.y + 2) && (a.bot.y > pt.y || n.bot.y > pt.y) {
            return;
        }

        if check_curr_x {
            if perpendic_dist_from_line_sqrd(pt, n.bot, n.top) > 0.35 {
                return;
            }
        } else if a.curr_x != n.curr_x {
            return;
        }
        if !is_collinear(a.top, pt, n.top) {
            return;
        }

        let e_idx = self.outrec_list[a.outrec.unwrap() as usize].idx;
        let n_idx = self.outrec_list[n.outrec.unwrap() as usize].idx;
        if e_idx == n_idx {
            self.add_local_max_poly(e, next, pt);
        } else if e_idx < n_idx {
            self.join_outrec_paths(e, next);
        } else {
            self.join_outrec_paths(next, e);
        }

        self.ae[e as usize].join_with = JoinWith::Right;
        self.ae[next as usize].join_with = JoinWith::Left;
    }
}
