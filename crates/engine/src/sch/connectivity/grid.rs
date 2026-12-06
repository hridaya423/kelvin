use std::collections::HashMap;

use crate::geom::V2;

const CELL: i64 = 254_000;
const MAX_CELLS: i64 = 4096;

pub(super) struct SegmentGrid {
    cells: HashMap<(i64, i64), Vec<u32>>,
    long: Vec<u32>,
}

impl SegmentGrid {
    pub(super) fn new(segments: impl IntoIterator<Item = (V2, V2, i32)>) -> SegmentGrid {
        let mut cells: HashMap<(i64, i64), Vec<u32>> = HashMap::new();
        let mut long = Vec::new();
        for (index, (a, b, margin)) in segments.into_iter().enumerate() {
            let margin = i64::from(margin);
            let (x0, x1) = ((i64::from(a.x.min(b.x)) - margin).div_euclid(CELL), (i64::from(a.x.max(b.x)) + margin).div_euclid(CELL));
            let (y0, y1) = ((i64::from(a.y.min(b.y)) - margin).div_euclid(CELL), (i64::from(a.y.max(b.y)) + margin).div_euclid(CELL));
            if (x1 - x0 + 1) * (y1 - y0 + 1) > MAX_CELLS {
                long.push(index as u32);
                continue;
            }
            for x in x0..=x1 {
                for y in y0..=y1 {
                    cells.entry((x, y)).or_default().push(index as u32);
                }
            }
        }
        SegmentGrid { cells, long }
    }

    pub(super) fn near(&self, point: V2) -> impl Iterator<Item = u32> + '_ {
        let cell = self.cells.get(&(i64::from(point.x).div_euclid(CELL), i64::from(point.y).div_euclid(CELL))).map_or(&[][..], Vec::as_slice);
        Merge { a: cell, b: &self.long }
    }
}

struct Merge<'a> {
    a: &'a [u32],
    b: &'a [u32],
}

impl Iterator for Merge<'_> {
    type Item = u32;

    fn next(&mut self) -> Option<u32> {
        match (self.a.first(), self.b.first()) {
            (Some(&a), Some(&b)) if a < b => {
                self.a = &self.a[1..];
                Some(a)
            }
            (Some(_), Some(&b)) => {
                self.b = &self.b[1..];
                Some(b)
            }
            (Some(&a), None) => {
                self.a = &self.a[1..];
                Some(a)
            }
            (None, Some(&b)) => {
                self.b = &self.b[1..];
                Some(b)
            }
            (None, None) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn near_lists_the_segments_whose_box_holds_the_point_in_order() {
        let far = V2::new(30_000_000, 30_000_000);
        let grid = SegmentGrid::new([
            (V2::new(0, 0), V2::new(1_000_000, 0), 1),
            (V2::new(500_000, -10), V2::new(500_000, 10), 1),
            (V2::new(-50_000_000, -50_000_000), far, 1),
            (far, V2::new(far.x + 10, far.y), 1),
        ]);
        assert_eq!(grid.near(V2::new(500_000, 0)).collect::<Vec<_>>(), vec![0, 1, 2]);
        assert_eq!(grid.near(V2::new(900_000, 5)).collect::<Vec<_>>(), vec![0, 2]);
        assert_eq!(grid.near(far).collect::<Vec<_>>(), vec![2, 3]);
        assert_eq!(grid.near(V2::new(-3_000_000, 7)).collect::<Vec<_>>(), vec![2]);
    }
}
