// Port of KiCad 10.0.8 thirdparty/rtree/geometry/rtree.h (Insert, Remove, RemoveAll and Search, 2 dimensions, 8 and 4 nodes).

use std::num::Wrapping;
use std::ops::{Add, Neg, Sub};

const MAXNODES: usize = 8;
const MINNODES: usize = MAXNODES / 2;

pub trait RTreeElem: Copy + Ord {
    type Real: Copy + PartialOrd + Add<Output = Self::Real> + Sub<Output = Self::Real> + Neg<Output = Self::Real>;

    fn real(v: i32) -> Self::Real;
    fn half_extent(min: Self, max: Self) -> Self::Real;
    fn unit_sphere_volume() -> Self::Real;
    fn mul(a: Self::Real, b: Self::Real) -> Self::Real;
}

const UNIT_SPHERE_VOLUME_2D: f32 = 3.141593;

impl RTreeElem for i64 {
    type Real = Wrapping<i64>;

    fn real(v: i32) -> Wrapping<i64> {
        Wrapping(v as i64)
    }

    fn half_extent(min: i64, max: i64) -> Wrapping<i64> {
        Wrapping((max.wrapping_sub(min) as f32 * 0.5f32) as i64)
    }

    fn unit_sphere_volume() -> Wrapping<i64> {
        Wrapping(UNIT_SPHERE_VOLUME_2D as i64)
    }

    fn mul(a: Wrapping<i64>, b: Wrapping<i64>) -> Wrapping<i64> {
        a * b
    }
}

impl RTreeElem for i32 {
    type Real = f64;

    fn real(v: i32) -> f64 {
        v as f64
    }

    fn half_extent(min: i32, max: i32) -> f64 {
        (max as f64 - min as f64) * 0.5f32 as f64
    }

    fn unit_sphere_volume() -> f64 {
        UNIT_SPHERE_VOLUME_2D as f64
    }

    fn mul(a: f64, b: f64) -> f64 {
        a * b
    }
}

#[derive(Debug, Clone, Copy)]
struct Rect<E> {
    min: [E; 2],
    max: [E; 2],
}

#[derive(Debug, Clone, Copy)]
enum Link<D> {
    Child(usize),
    Data(D),
}

#[derive(Debug, Clone, Copy)]
struct Branch<E, D> {
    rect: Rect<E>,
    link: Link<D>,
}

#[derive(Debug, Clone)]
struct Node<E, D> {
    level: i32,
    branch: Vec<Branch<E, D>>,
}

struct PartitionVars<E: RTreeElem, D> {
    partition: [i32; MAXNODES + 1],
    total: usize,
    min_fill: usize,
    taken: [bool; MAXNODES + 1],
    count: [usize; 2],
    cover: [Rect<E>; 2],
    area: [E::Real; 2],
    branch_buf: Vec<Branch<E, D>>,
    cover_split_area: E::Real,
}

pub struct RTree<D, E: RTreeElem> {
    nodes: Vec<Node<E, D>>,
    root: usize,
    free: Vec<usize>,
}

fn combine_rect<E: RTreeElem>(a: &Rect<E>, b: &Rect<E>) -> Rect<E> {
    Rect {
        min: [a.min[0].min(b.min[0]), a.min[1].min(b.min[1])],
        max: [a.max[0].max(b.max[0]), a.max[1].max(b.max[1])],
    }
}

fn calc_rect_volume<E: RTreeElem>(rect: &Rect<E>) -> E::Real {
    let mut sum_of_squares = E::real(0);
    for index in 0..2 {
        let half_extent = E::half_extent(rect.min[index], rect.max[index]);
        sum_of_squares = sum_of_squares + E::mul(half_extent, half_extent);
    }
    E::mul(sum_of_squares, E::unit_sphere_volume())
}

fn overlap<E: RTreeElem>(a: &Rect<E>, b: &Rect<E>) -> bool {
    (0..2).all(|index| !(a.min[index] > b.max[index] || b.min[index] > a.max[index]))
}

impl<D: Copy + PartialEq, E: RTreeElem> Default for RTree<D, E> {
    fn default() -> RTree<D, E> {
        RTree::new()
    }
}

impl<D: Copy + PartialEq, E: RTreeElem> RTree<D, E> {
    pub fn new() -> RTree<D, E> {
        RTree { nodes: vec![Node { level: 0, branch: Vec::with_capacity(MAXNODES) }], root: 0, free: Vec::new() }
    }

    fn alloc_node(&mut self) -> usize {
        let node = Node { level: -1, branch: Vec::with_capacity(MAXNODES) };
        match self.free.pop() {
            Some(index) => {
                self.nodes[index] = node;
                index
            }
            None => {
                self.nodes.push(node);
                self.nodes.len() - 1
            }
        }
    }

    fn free_node(&mut self, node: usize) {
        self.nodes[node].branch.clear();
        self.free.push(node);
    }

    pub fn insert(&mut self, min: [E; 2], max: [E; 2], data_id: D) {
        let rect = Rect { min, max };
        self.insert_rect(&rect, Link::Data(data_id), 0);
    }

    pub fn remove(&mut self, min: [E; 2], max: [E; 2], data_id: D) -> bool {
        let rect = Rect { min, max };
        self.remove_rect(&rect, data_id)
    }

    pub fn remove_all(&mut self) {
        *self = RTree::new();
    }

    fn remove_rect(&mut self, rect: &Rect<E>, id: D) -> bool {
        let mut re_insert_list = Vec::new();
        let root = self.root;
        if self.remove_rect_rec(rect, id, root, &mut re_insert_list) {
            return true;
        }
        while let Some(temp_node) = re_insert_list.pop() {
            let level = self.nodes[temp_node].level;
            for index in 0..self.nodes[temp_node].branch.len() {
                let b = self.nodes[temp_node].branch[index];
                self.insert_rect(&b.rect, b.link, level);
            }
            self.free_node(temp_node);
        }
        let root = self.root;
        if self.nodes[root].branch.len() == 1 && self.nodes[root].level > 0 {
            let Link::Child(temp_node) = self.nodes[root].branch[0].link else { unreachable!() };
            self.free_node(root);
            self.root = temp_node;
        }
        false
    }

    fn remove_rect_rec(&mut self, rect: &Rect<E>, id: D, node: usize, list: &mut Vec<usize>) -> bool {
        if self.nodes[node].level > 0 {
            for index in 0..self.nodes[node].branch.len() {
                if !overlap(rect, &self.nodes[node].branch[index].rect) {
                    continue;
                }
                let Link::Child(child) = self.nodes[node].branch[index].link else { unreachable!() };
                if !self.remove_rect_rec(rect, id, child, list) {
                    if self.nodes[child].branch.len() >= MINNODES {
                        self.nodes[node].branch[index].rect = self.node_cover(child);
                    } else {
                        list.push(child);
                        self.nodes[node].branch.swap_remove(index);
                    }
                    return false;
                }
            }
            true
        } else {
            for index in 0..self.nodes[node].branch.len() {
                if matches!(self.nodes[node].branch[index].link, Link::Data(d) if d == id) {
                    self.nodes[node].branch.swap_remove(index);
                    return false;
                }
            }
            true
        }
    }

    pub fn search(&self, min: [E; 2], max: [E; 2], mut visitor: impl FnMut(D) -> bool) -> i32 {
        let rect = Rect { min, max };
        let mut found_count = 0;
        self.search_rec(self.root, &rect, &mut found_count, &mut visitor);
        found_count
    }

    fn insert_rect_rec(&mut self, rect: &Rect<E>, id: Link<D>, node: usize, level: i32) -> Option<usize> {
        if self.nodes[node].level > level {
            let index = self.pick_branch(rect, node);
            let Link::Child(child) = self.nodes[node].branch[index].link else { unreachable!() };
            match self.insert_rect_rec(rect, id, child, level) {
                None => {
                    let b = &mut self.nodes[node].branch[index];
                    b.rect = combine_rect(rect, &b.rect);
                    None
                }
                Some(other_node) => {
                    self.nodes[node].branch[index].rect = self.node_cover(child);
                    let branch = Branch { rect: self.node_cover(other_node), link: Link::Child(other_node) };
                    self.add_branch(&branch, node)
                }
            }
        } else if self.nodes[node].level == level {
            let branch = Branch { rect: *rect, link: id };
            self.add_branch(&branch, node)
        } else {
            unreachable!("RTree insertion below the leaf level")
        }
    }

    fn insert_rect(&mut self, rect: &Rect<E>, id: Link<D>, level: i32) -> bool {
        let root = self.root;
        match self.insert_rect_rec(rect, id, root, level) {
            Some(new_node) => {
                let new_root = self.alloc_node();
                self.nodes[new_root].level = self.nodes[root].level + 1;
                let branch = Branch { rect: self.node_cover(root), link: Link::Child(root) };
                self.add_branch(&branch, new_root);
                let branch = Branch { rect: self.node_cover(new_node), link: Link::Child(new_node) };
                self.add_branch(&branch, new_root);
                self.root = new_root;
                true
            }
            None => false,
        }
    }

    fn node_cover(&self, node: usize) -> Rect<E> {
        let branches = &self.nodes[node].branch;
        let mut rect = branches[0].rect;
        for b in &branches[1..] {
            rect = combine_rect(&rect, &b.rect);
        }
        rect
    }

    fn add_branch(&mut self, branch: &Branch<E, D>, node: usize) -> Option<usize> {
        if self.nodes[node].branch.len() < MAXNODES {
            self.nodes[node].branch.push(*branch);
            None
        } else {
            Some(self.split_node(node, branch))
        }
    }

    fn pick_branch(&self, rect: &Rect<E>, node: usize) -> usize {
        let mut first_time = true;
        let mut best_incr = E::real(-1);
        let mut best_area = E::real(0);
        let mut best = 0;
        for (index, b) in self.nodes[node].branch.iter().enumerate() {
            let area = calc_rect_volume(&b.rect);
            let temp_rect = combine_rect(rect, &b.rect);
            let increase = calc_rect_volume(&temp_rect) - area;
            if increase < best_incr || first_time {
                best = index;
                best_area = area;
                best_incr = increase;
                first_time = false;
            } else if increase == best_incr && area < best_area {
                best = index;
                best_area = area;
                best_incr = increase;
            }
        }
        best
    }

    fn split_node(&mut self, node: usize, branch: &Branch<E, D>) -> usize {
        let level = self.nodes[node].level;
        let mut par_vars = self.get_branches(node, branch);
        choose_partition(&mut par_vars, MINNODES);
        let new_node = self.alloc_node();
        self.nodes[new_node].level = level;
        self.nodes[node].level = level;
        for index in 0..par_vars.total {
            let target = if par_vars.partition[index] == 0 { node } else { new_node };
            self.add_branch(&par_vars.branch_buf[index], target);
        }
        new_node
    }

    fn get_branches(&mut self, node: usize, branch: &Branch<E, D>) -> PartitionVars<E, D> {
        let mut branch_buf = std::mem::take(&mut self.nodes[node].branch);
        branch_buf.push(*branch);
        self.nodes[node].branch = Vec::with_capacity(MAXNODES);
        self.nodes[node].level = -1;
        let mut cover_split = branch_buf[0].rect;
        for b in &branch_buf[1..] {
            cover_split = combine_rect(&cover_split, &b.rect);
        }
        PartitionVars {
            partition: [-1; MAXNODES + 1],
            total: branch_buf.len(),
            min_fill: 0,
            taken: [false; MAXNODES + 1],
            count: [0; 2],
            cover: [cover_split; 2],
            area: [E::real(0); 2],
            branch_buf,
            cover_split_area: calc_rect_volume(&cover_split),
        }
    }

    fn search_rec(&self, node: usize, rect: &Rect<E>, found_count: &mut i32, visitor: &mut impl FnMut(D) -> bool) -> bool {
        for b in &self.nodes[node].branch {
            if !overlap(rect, &b.rect) {
                continue;
            }
            match b.link {
                Link::Child(child) => {
                    if !self.search_rec(child, rect, found_count, visitor) {
                        return false;
                    }
                }
                Link::Data(id) => {
                    *found_count += 1;
                    if !visitor(id) {
                        return false;
                    }
                }
            }
        }
        true
    }
}

fn choose_partition<E: RTreeElem, D>(par_vars: &mut PartitionVars<E, D>, min_fill: usize) {
    par_vars.min_fill = min_fill;
    pick_seeds(par_vars);
    let mut chosen = 0;
    let mut better_group = 0;
    while par_vars.count[0] + par_vars.count[1] < par_vars.total
        && par_vars.count[0] < par_vars.total - par_vars.min_fill
        && par_vars.count[1] < par_vars.total - par_vars.min_fill
    {
        let mut biggest_diff = E::real(-1);
        for index in 0..par_vars.total {
            if par_vars.taken[index] {
                continue;
            }
            let cur_rect = &par_vars.branch_buf[index].rect;
            let rect0 = combine_rect(cur_rect, &par_vars.cover[0]);
            let rect1 = combine_rect(cur_rect, &par_vars.cover[1]);
            let growth0 = calc_rect_volume(&rect0) - par_vars.area[0];
            let growth1 = calc_rect_volume(&rect1) - par_vars.area[1];
            let mut diff = growth1 - growth0;
            let group;
            if diff >= E::real(0) {
                group = 0;
            } else {
                group = 1;
                diff = -diff;
            }
            if diff > biggest_diff {
                biggest_diff = diff;
                chosen = index;
                better_group = group;
            } else if diff == biggest_diff && par_vars.count[group] < par_vars.count[better_group] {
                chosen = index;
                better_group = group;
            }
        }
        classify(chosen, better_group, par_vars);
    }
    if par_vars.count[0] + par_vars.count[1] < par_vars.total {
        let group = if par_vars.count[0] >= par_vars.total - par_vars.min_fill { 1 } else { 0 };
        for index in 0..par_vars.total {
            if !par_vars.taken[index] {
                classify(index, group, par_vars);
            }
        }
    }
}

fn pick_seeds<E: RTreeElem, D>(par_vars: &mut PartitionVars<E, D>) {
    let mut seed0 = 0;
    let mut seed1 = 0;
    let area: Vec<E::Real> = par_vars.branch_buf.iter().map(|b| calc_rect_volume(&b.rect)).collect();
    let mut worst = -par_vars.cover_split_area - E::real(1);
    for index_a in 0..par_vars.total - 1 {
        for index_b in index_a + 1..par_vars.total {
            let one_rect = combine_rect(&par_vars.branch_buf[index_a].rect, &par_vars.branch_buf[index_b].rect);
            let waste = calc_rect_volume(&one_rect) - area[index_a] - area[index_b];
            if waste >= worst {
                worst = waste;
                seed0 = index_a;
                seed1 = index_b;
            }
        }
    }
    classify(seed0, 0, par_vars);
    classify(seed1, 1, par_vars);
}

fn classify<E: RTreeElem, D>(index: usize, group: usize, par_vars: &mut PartitionVars<E, D>) {
    par_vars.partition[index] = group as i32;
    par_vars.taken[index] = true;
    let rect = par_vars.branch_buf[index].rect;
    par_vars.cover[group] =
        if par_vars.count[group] == 0 { rect } else { combine_rect(&rect, &par_vars.cover[group]) };
    par_vars.area[group] = calc_rect_volume(&par_vars.cover[group]);
    par_vars.count[group] += 1;
}
