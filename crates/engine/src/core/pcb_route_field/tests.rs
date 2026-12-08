use std::cmp::Reverse;
use std::collections::BinaryHeap;

use super::open::{Entry, Open};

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
