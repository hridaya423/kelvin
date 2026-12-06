use std::collections::HashMap;

const CELL: i64 = 5_000_000;
const MOST_CELLS: i64 = 64;

#[derive(Default)]
pub struct BoxGrid {
    cells: HashMap<[i64; 2], Vec<u32>>,
    large: Vec<u32>,
    len: u32,
}

fn cells_of(lo: [i64; 2], hi: [i64; 2]) -> ([i64; 2], [i64; 2], i64) {
    let first = lo.map(|value| value.div_euclid(CELL));
    let last = hi.map(|value| value.div_euclid(CELL));
    let count = (last[0] - first[0] + 1).saturating_mul(last[1] - first[1] + 1);
    (first, last, count)
}

impl BoxGrid {
    pub fn of(boxes: impl Iterator<Item = Option<([i64; 2], [i64; 2])>>) -> BoxGrid {
        let mut grid = BoxGrid::default();
        for found in boxes {
            let id = grid.len;
            grid.len += 1;
            let Some((lo, hi)) = found else { continue };
            let (first, last, count) = cells_of(lo, hi);
            if count > MOST_CELLS {
                grid.large.push(id);
                continue;
            }
            for x in first[0]..=last[0] {
                for y in first[1]..=last[1] {
                    grid.cells.entry([x, y]).or_default().push(id);
                }
            }
        }
        grid
    }

    pub fn near(&self, lo: [i64; 2], hi: [i64; 2]) -> Vec<u32> {
        let (first, last, count) = cells_of(lo, hi);
        if count > i64::from(self.len) {
            return (0..self.len).collect();
        }
        let mut found = self.large.clone();
        for x in first[0]..=last[0] {
            for y in first[1]..=last[1] {
                found.extend(self.cells.get(&[x, y]).into_iter().flatten());
            }
        }
        found.sort_unstable();
        found.dedup();
        found
    }
}
