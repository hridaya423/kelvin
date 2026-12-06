// Port of KiCad 10.0.8 thirdparty/clipper2/Clipper2Lib/src/clipper.engine.cpp (ProcessHorzJoins and PointInPolygon over the output rings).
// Clipper2 is copyright Angus Johnson 2010-2026 and is under the Boost Software License 1.0 (https://www.boost.org/LICENSE_1_0.txt).

use super::core::{Point64, PointInPolygonResult, cross_product_sign};
use super::engine::OutPt;

pub(super) struct RingTags {
    uf_parent: Vec<u32>,
    root_to_outrec: Vec<u32>,
    outrec_root: Vec<u32>,
    ring_len: Vec<u32>,
}

impl RingTags {
    pub(super) fn new(outrec_count: usize, mut get_real: impl FnMut(u32) -> u32) -> Self {
        let mut uf_parent = Vec::with_capacity(outrec_count + 64);
        let mut root_to_outrec = Vec::with_capacity(outrec_count + 64);
        let mut outrec_root = Vec::with_capacity(outrec_count + 64);
        let ring_len = vec![0u32; outrec_count];
        for o in 0..outrec_count as u32 {
            let real = get_real(o);
            uf_parent.push(real);
            root_to_outrec.push(o);
            outrec_root.push(o);
        }
        RingTags { uf_parent, root_to_outrec, outrec_root, ring_len }
    }

    #[inline]
    pub(super) fn add_len(&mut self, root: u32) {
        self.ring_len[root as usize] += 1;
    }

    #[inline]
    pub(super) fn len_of_root(&self, root: u32) -> u32 {
        self.ring_len[root as usize]
    }

    #[inline]
    pub(super) fn find_root(&mut self, mut tag: u32) -> u32 {
        let mut root = tag;
        while self.uf_parent[root as usize] != root {
            root = self.uf_parent[root as usize];
        }
        while self.uf_parent[tag as usize] != root {
            let next = self.uf_parent[tag as usize];
            self.uf_parent[tag as usize] = root;
            tag = next;
        }
        root
    }

    #[inline]
    pub(super) fn outrec_of(&mut self, tag: u32) -> u32 {
        let r = self.find_root(tag);
        self.root_to_outrec[r as usize]
    }

    #[inline]
    pub(super) fn root_of_outrec(&self, outrec: u32) -> u32 {
        self.outrec_root[outrec as usize]
    }

    pub(super) fn merge(&mut self, or1: u32, or2: u32) {
        let r1 = self.outrec_root[or1 as usize];
        let r2 = self.outrec_root[or2 as usize];
        if r1 != r2 {
            self.uf_parent[r2 as usize] = r1;
            self.root_to_outrec[r1 as usize] = or1;
            self.ring_len[r1 as usize] += self.ring_len[r2 as usize];
            self.ring_len[r2 as usize] = 0;
        }
    }

    pub(super) fn swap_outrecs(&mut self, or1: u32, or2: u32) {
        let r1 = self.outrec_root[or1 as usize];
        let r2 = self.outrec_root[or2 as usize];
        self.outrec_root[or1 as usize] = r2;
        self.outrec_root[or2 as usize] = r1;
        self.root_to_outrec[r2 as usize] = or1;
        self.root_to_outrec[r1 as usize] = or2;
    }
    pub(super) fn split(&mut self, ops: &mut [OutPt], or1: u32, or2: u32, op_a: u32, op_b: u32) {
        while self.outrec_root.len() <= or2 as usize {
            let idx = self.outrec_root.len() as u32;
            self.outrec_root.push(idx);
        }
        let mut a = op_a;
        let mut b = op_b;
        let a_smaller = loop {
            a = ops[a as usize].next;
            b = ops[b as usize].next;
            if a == op_a {
                break true;
            }
            if b == op_b {
                break false;
            }
        };

        let new_tag = self.uf_parent.len() as u32;
        self.uf_parent.push(new_tag);
        self.ring_len.push(0);
        let r_old = self.outrec_root[or1 as usize];

        let mut cnt = 0u32;
        if a_smaller {
            self.root_to_outrec.push(or1);
            self.outrec_root[or1 as usize] = new_tag;
            self.root_to_outrec[r_old as usize] = or2;
            self.outrec_root[or2 as usize] = r_old;
            let mut cur = op_a;
            loop {
                ops[cur as usize].outrec = new_tag;
                cnt += 1;
                cur = ops[cur as usize].next;
                if cur == op_a {
                    break;
                }
            }
        } else {
            self.root_to_outrec.push(or2);
            self.outrec_root[or2 as usize] = new_tag;
            let mut cur = op_b;
            loop {
                ops[cur as usize].outrec = new_tag;
                cnt += 1;
                cur = ops[cur as usize].next;
                if cur == op_b {
                    break;
                }
            }
        }
        self.ring_len[new_tag as usize] = cnt;
        self.ring_len[r_old as usize] = self.ring_len[r_old as usize].saturating_sub(cnt);
    }
}

pub(super) struct DynamicStripeIndex {
    stripes: Vec<Vec<(u32, u32)>>,
    tall_edges: Vec<(u32, u32)>,
    y_min: i64,
    stripe_height: i64,
    stripe_count: i32,
}

impl DynamicStripeIndex {
    pub(super) fn build(ops: &[OutPt], tags: &mut RingTags) -> Option<Self> {
        if ops.len() < 2048 {
            return None;
        }
        let mut y_min = i64::MAX;
        let mut y_max = i64::MIN;
        let mut edge_count = 0usize;
        for (u, o) in ops.iter().enumerate() {
            let v = o.next as usize;
            if v != u {
                let root = tags.find_root(o.outrec);
                tags.add_len(root);
                let py = o.pt.y;
                if py < y_min { y_min = py; }
                if py > y_max { y_max = py; }
                edge_count += 1;
            }
        }
        if edge_count < 2048 || y_max <= y_min {
            return None;
        }
        let stripe_count = ((edge_count as f64).sqrt() as i32).clamp(16, 4096);
        let y_range = y_max - y_min;
        let stripe_height = ((y_range + stripe_count as i64 - 1) / stripe_count as i64).max(1);
        let mut idx = DynamicStripeIndex {
            stripes: vec![Vec::new(); stripe_count as usize],
            tall_edges: Vec::new(),
            y_min,
            stripe_height,
            stripe_count,
        };
        for u in 0..ops.len() as u32 {
            let v = ops[u as usize].next;
            if v != u {
                idx.insert_edge(ops, u, v);
            }
        }
        Some(idx)
    }

    #[inline]
    fn y_to_stripe(&self, y: i64) -> i32 {
        let s = (y - self.y_min) / self.stripe_height;
        if s < 0 { 0 } else if s >= self.stripe_count as i64 { self.stripe_count - 1 } else { s as i32 }
    }

    #[inline]
    pub(super) fn insert_edge(&mut self, ops: &[OutPt], u: u32, v: u32) {
        let a = ops[u as usize].pt;
        let b = ops[v as usize].pt;
        if a.x == b.x && a.y == b.y {
            return;
        }
        let s_min = self.y_to_stripe(a.y.min(b.y));
        let s_max = self.y_to_stripe(a.y.max(b.y));
        if s_max - s_min > 16 {
            self.tall_edges.push((u, v));
        } else {
            for s in s_min..=s_max {
                self.stripes[s as usize].push((u, v));
            }
        }
    }

    pub(super) fn point_in_ring(
        &self,
        ops: &[OutPt],
        tags: &mut RingTags,
        pt: Point64,
        target_root: u32,
    ) -> PointInPolygonResult {
        let stripe = &self.stripes[self.y_to_stripe(pt.y) as usize];
        let mut inside = false;
        for &(u, v) in stripe.iter().chain(self.tall_edges.iter()) {
            let ou = &ops[u as usize];
            if ou.next != v {
                continue;
            }
            if tags.find_root(ou.outrec) != target_root {
                continue;
            }
            let a = ou.pt;
            let b = ops[v as usize].pt;
            let cross = cross_product_sign(a, b, pt);
            if cross == 0
                && pt.x >= a.x.min(b.x)
                && pt.x <= a.x.max(b.x)
                && pt.y >= a.y.min(b.y)
                && pt.y <= a.y.max(b.y)
            {
                return PointInPolygonResult::IsOn;
            }
            if (a.y > pt.y) != (b.y > pt.y) && (if b.y > pt.y { cross > 0 } else { cross < 0 }) {
                inside = !inside;
            }
        }
        if inside { PointInPolygonResult::IsInside } else { PointInPolygonResult::IsOutside }
    }
}
