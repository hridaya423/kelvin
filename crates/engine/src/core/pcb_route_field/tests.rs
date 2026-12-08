use std::cmp::Reverse;
use std::collections::BinaryHeap;

use super::levels::{Levels, Spot};
use super::open::{Entry, Open};
use super::{stamp, CAP, TILE};
use crate::geom::seg::Seg;
use crate::geom::shape::ShapeRef;
use crate::geom::shape_arc::ShapeArc;
use crate::geom::V2;

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % u64::from(sides)) as u32
    }
}

#[test]
fn the_bucket_open_list_gives_the_entries_in_the_order_of_one_heap() {
    for seed in 1..200u64 {
        let mut dice = Dice(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        let spread = [3, 700, 90_000][dice.roll(3) as usize];
        let mut open = Open::default();
        let mut model: BinaryHeap<Reverse<Entry>> = BinaryHeap::new();
        let mut floor = dice.roll(100_000);
        for _ in 0..600 {
            if dice.roll(5) < 3 {
                let priority = floor.saturating_sub(if dice.roll(8) == 0 { dice.roll(spread) } else { 0 }) + dice.roll(spread);
                let entry = Entry { priority, estimate: dice.roll(4), layer: dice.roll(32) as u8, x: dice.roll(20_000) as i32 - 10_000, y: dice.roll(3) as i32 - 1 };
                open.push(entry);
                model.push(Reverse(entry));
            } else {
                let expected = model.pop().map(|Reverse(entry)| entry);
                assert_eq!(open.pop(), expected, "seed {seed}");
                floor = expected.map_or(floor, |entry| entry.priority);
            }
        }
        while let Some(Reverse(expected)) = model.pop() {
            assert_eq!(open.pop(), Some(expected), "seed {seed}");
        }
        assert_eq!(open.pop(), None);
    }
}

fn one_cell_at_a_time(shape: &ShapeRef<'_>, corner: V2, pitch: i32, reach: i32) -> (Vec<i32>, usize) {
    let mut cells = vec![CAP; (TILE * TILE) as usize];
    let mut touched = 0;
    let bbox = shape.bbox(reach + CAP);
    for iy in 0..TILE {
        for ix in 0..TILE {
            let at = V2::new(corner.x + ix * pitch, corner.y + iy * pitch);
            let near = |value: i32, low: i32, high: i32, origin: i32| value >= (low - origin).div_euclid(pitch) && value <= (high - origin).div_euclid(pitch);
            if !(near(ix, bbox.left(), bbox.right(), corner.x) && near(iy, bbox.top(), bbox.bottom(), corner.y)) {
                continue;
            }
            let mut actual = 0;
            if shape.collide_seg(&Seg::new(at, at), reach + CAP, Some(&mut actual), None) {
                let cell = &mut cells[(iy * TILE + ix) as usize];
                *cell = (*cell).min(actual - reach);
                touched += 1;
            }
        }
    }
    (cells, touched)
}

fn same_as_one_cell_at_a_time(shape: &ShapeRef<'_>, corner: V2, pitch: i32, reach: i32, what: &str) -> usize {
    let mut cells = vec![CAP; (TILE * TILE) as usize];
    let touched = stamp(&mut cells, corner, pitch, shape, reach);
    let (expected, expected_touched) = one_cell_at_a_time(shape, corner, pitch, reach);
    assert_eq!((cells, touched), (expected, expected_touched), "{what}");
    touched
}

#[test]
fn an_arc_stamp_is_the_distance_of_every_cell_to_the_arc() {
    let mut dice = Dice(0x2545_f491_4f6c_dd1d);
    let mut touched = 0;
    for trial in 0..3_000 {
        let mut point = |sides: u32| V2::new(dice.roll(sides) as i32 - sides as i32 / 2, dice.roll(sides) as i32 - sides as i32 / 2);
        let sides = [200_000, 2_000_000, 20_000_000][trial % 3];
        let (start, mid, end) = (point(sides), point(sides), point(sides));
        let end = if trial % 17 == 0 { start } else if trial % 11 == 0 { V2::new(start.x + 3_000, start.y) } else { end };
        let mid = if trial % 13 == 0 { V2::new((start.x + end.x) / 2, (start.y + end.y) / 2 + 1) } else { mid };
        let arc = ShapeArc::new(start, mid, end, [0, 100_000, 800_000][dice.roll(3) as usize]);
        let near = [start, mid, end][dice.roll(3) as usize];
        let corner = V2::new(near.x - dice.roll(1_600_000) as i32, near.y - dice.roll(1_600_000) as i32);
        let reach = dice.roll(600_000) as i32;
        touched += same_as_one_cell_at_a_time(&ShapeRef::Arc(&arc), corner, 50_000, reach, &format!("trial {trial}: {arc:?} {corner:?} {reach}"));
    }
    assert!(touched > 100_000, "{touched}");
}

#[test]
fn the_levels_of_the_neck_search_give_the_spots_in_the_order_of_one_heap() {
    for seed in 1..300u64 {
        let mut dice = Dice(seed.wrapping_mul(0xd6e8_feb8_6659_fd93));
        let mut open = Levels::default();
        let mut model: BinaryHeap<Reverse<(u32, u32, Spot)>> = BinaryHeap::new();
        let start = (dice.roll(5), 0, (dice.roll(3) as u8, 0, 0));
        open.push(start.0, start.1, start.2);
        model.push(Reverse(start));
        let mut pushed = 1;
        loop {
            let expected = model.pop().map(|Reverse(entry)| entry);
            assert_eq!(open.pop(), expected, "seed {seed}");
            let Some((worst, steps, _)) = expected else { break };
            for _ in 0..dice.roll(4) {
                if pushed < 500 {
                    let worse = worst + if dice.roll(4) == 0 { dice.roll(4) } else { 0 };
                    let spot = (dice.roll(3) as u8, dice.roll(40) as i32 - 20, dice.roll(40) as i32 - 20);
                    open.push(worse, steps + 1, spot);
                    model.push(Reverse((worse, steps + 1, spot)));
                    pushed += 1;
                }
            }
        }
    }
}
