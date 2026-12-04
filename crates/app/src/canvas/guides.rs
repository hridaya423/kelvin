use kelvin_engine::geom::V2;

const SAME: i64 = 10;
const MAX_LINES: usize = 2;
const MAX_MET: usize = 3;
const MAX_GAPS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Extent {
    pub lo: V2,
    pub hi: V2,
    pub origin: Option<V2>,
}

impl Extent {
    pub fn new(a: V2, b: V2) -> Extent {
        Extent { lo: V2::new(a.x.min(b.x), a.y.min(b.y)), hi: V2::new(a.x.max(b.x), a.y.max(b.y)), origin: None }
    }

    pub fn moved(self, by: V2) -> Extent {
        Extent { lo: self.lo + by, hi: self.hi + by, origin: self.origin.map(|origin| origin + by) }
    }

    pub fn mirrored_x(self) -> Extent {
        let flip = |p: V2| V2::new(-p.x, p.y);
        Extent { origin: self.origin.map(flip), ..Extent::new(flip(self.lo), flip(self.hi)) }
    }

    pub fn union(self, other: Extent) -> Extent {
        Extent {
            lo: V2::new(self.lo.x.min(other.lo.x), self.lo.y.min(other.lo.y)),
            hi: V2::new(self.hi.x.max(other.hi.x), self.hi.y.max(other.hi.y)),
            origin: None,
        }
    }

    fn range(&self, axis: usize) -> [i64; 2] {
        [along(self.lo, axis), along(self.hi, axis)]
    }

    fn size(&self, axis: usize) -> i64 {
        let [lo, hi] = self.range(axis);
        hi - lo
    }

    fn mid(&self, axis: usize) -> i64 {
        let [lo, hi] = self.range(axis);
        lo + (hi - lo) / 2
    }

    fn features(&self, axis: usize) -> impl Iterator<Item = (i64, Feature)> {
        let [lo, hi] = self.range(axis);
        let flat = lo == hi;
        [
            Some((lo, Feature::Edge)),
            (!flat).then_some((hi, Feature::Edge)),
            (!flat).then(|| (self.mid(axis), Feature::Centre)),
            self.origin.map(|origin| (along(origin, axis), Feature::Centre)),
        ]
        .into_iter()
        .flatten()
    }

    fn overlaps(&self, other: &Extent, axis: usize) -> bool {
        let ([a, b], [c, d]) = (self.range(axis), other.range(axis));
        b.min(d) > a.max(c)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Feature {
    Edge,
    Centre,
}

#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub extent: Extent,
    pub axes: [bool; 2],
    pub spaced: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub axis: usize,
    pub at: i32,
    pub span: [i32; 2],
    pub marks: Vec<V2>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gap {
    pub axis: usize,
    pub from: i32,
    pub to: i32,
    pub cross: i32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Guided {
    pub by: V2,
    pub lines: Vec<Line>,
    pub gaps: Vec<Gap>,
    pub held: [bool; 2],
}

pub struct Request<'a> {
    pub moving: Extent,
    pub targets: &'a [Target],
    pub raw: V2,
    pub grid: V2,
    pub tolerance: i32,
    pub magnet: [bool; 2],
}

fn along(p: V2, axis: usize) -> i64 {
    i64::from(if axis == 0 { p.x } else { p.y })
}

fn point(axis: usize, on_axis: i64, across: i64) -> V2 {
    let (a, c) = (clamp(on_axis), clamp(across));
    if axis == 0 { V2::new(a, c) } else { V2::new(c, a) }
}

fn clamp(v: i64) -> i32 {
    v.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

pub fn solve(request: &Request) -> Guided {
    let mut by = [along(request.grid, 0), along(request.grid, 1)];
    let mut held = [false; 2];
    for axis in 0..2 {
        if !request.magnet[axis] {
            continue;
        }
        if let Some(offset) = snap_axis(request, axis) {
            held[axis] = offset != by[axis];
            by[axis] = offset;
        }
    }
    let by = V2::new(clamp(by[0]), clamp(by[1]));
    let placed = request.moving.moved(by);
    Guided { by, lines: lines(&placed, request.targets), gaps: gaps(&placed, request.targets), held }
}

fn snap_axis(request: &Request, axis: usize) -> Option<i64> {
    let moving = &request.moving;
    let raw = along(request.raw, axis);
    let grid = along(request.grid, axis);
    let tolerance = i64::from(request.tolerance);
    let mut best: Option<(bool, i64, i64)> = None;
    let mut offer = |offset: i64| {
        let distance = (offset - raw).abs();
        if distance > tolerance {
            return;
        }
        let candidate = ((offset - grid).abs() > SAME, distance, offset);
        if best.is_none_or(|kept| (candidate.0, candidate.1) < (kept.0, kept.1)) {
            best = Some(candidate);
        }
    };
    for target in request.targets.iter().filter(|t| t.axes[axis]) {
        for (from, kind) in moving.features(axis) {
            for (to, _) in target.extent.features(axis).filter(|(_, k)| *k == kind) {
                offer(to - from);
            }
        }
    }
    let mut probe = [along(request.grid, 0), along(request.grid, 1)];
    probe[axis] = raw;
    let probe = moving.moved(V2::new(clamp(probe[0]), clamp(probe[1])));
    let row = row(&probe, request.targets, axis);
    let [lo, hi] = moving.range(axis);
    let before = row.iter().filter(|t| t.mid(axis) < probe.mid(axis)).max_by_key(|t| t.range(axis)[1]);
    let after = row.iter().filter(|t| t.mid(axis) > probe.mid(axis)).min_by_key(|t| t.range(axis)[0]);
    if let (Some(before), Some(after)) = (before, after) {
        let room = after.range(axis)[0] - before.range(axis)[1] - moving.size(axis);
        if room > 2 * SAME {
            offer(before.range(axis)[1] + room / 2 - lo);
        }
    }
    for pair in row.windows(2) {
        let gap = pair[1].range(axis)[0] - pair[0].range(axis)[1];
        if gap <= SAME {
            continue;
        }
        if let Some(before) = before {
            offer(before.range(axis)[1] + gap - lo);
        }
        if let Some(after) = after {
            offer(after.range(axis)[0] - gap - hi);
        }
    }
    best.map(|(_, _, offset)| offset)
}

fn row(placed: &Extent, targets: &[Target], axis: usize) -> Vec<Extent> {
    let mut row: Vec<Extent> = targets.iter().filter(|t| t.spaced && placed.overlaps(&t.extent, 1 - axis)).map(|t| t.extent).collect();
    row.sort_by_key(|e| e.range(axis));
    row
}

struct Match {
    at: i64,
    centred: bool,
    met: Vec<(i64, Extent, Feature)>,
}

fn lines(placed: &Extent, targets: &[Target]) -> Vec<Line> {
    let mut out = Vec::new();
    for axis in 0..2 {
        let across = 1 - axis;
        let mut found: Vec<Match> = Vec::new();
        for target in targets.iter().filter(|t| t.axes[axis]) {
            for (mine, kind) in placed.features(axis) {
                for (theirs, _) in target.extent.features(axis).filter(|(_, k)| *k == kind) {
                    if (theirs - mine).abs() > SAME {
                        continue;
                    }
                    let index = found.iter().position(|m| (m.at - theirs).abs() <= SAME).unwrap_or_else(|| {
                        found.push(Match { at: theirs, centred: false, met: Vec::new() });
                        found.len() - 1
                    });
                    let entry = &mut found[index];
                    entry.centred |= kind == Feature::Centre;
                    let away = (target.extent.mid(across) - placed.mid(across)).abs();
                    if !entry.met.iter().any(|(_, extent, _)| *extent == target.extent) {
                        entry.met.push((away, target.extent, kind));
                    }
                }
            }
        }
        found.sort_by(|a, b| b.centred.cmp(&a.centred).then(b.met.len().cmp(&a.met.len())).then(a.at.cmp(&b.at)));
        let shown = if found.first().is_some_and(|m| m.centred) { 1 } else { MAX_LINES };
        out.extend(found.into_iter().take(shown).map(|mut m| {
            m.met.sort_by_key(|&(away, ..)| away);
            m.met.truncate(MAX_MET);
            let mut span = placed.range(across);
            let mut marks: Vec<V2> = Vec::new();
            for (extent, kind) in std::iter::once((*placed, m.met[0].2)).chain(m.met.iter().map(|&(_, extent, kind)| (extent, kind))) {
                let [a, b] = extent.range(across);
                span = [span[0].min(a), span[1].max(b)];
                let ends = if kind == Feature::Centre { vec![extent.mid(across)] } else { vec![a, b] };
                for end in ends {
                    let mark = point(axis, m.at, end);
                    if !marks.contains(&mark) {
                        marks.push(mark);
                    }
                }
            }
            Line { axis, at: clamp(m.at), span: span.map(clamp), marks }
        }));
    }
    out
}

fn gaps(placed: &Extent, targets: &[Target]) -> Vec<Gap> {
    let mut out: Vec<Gap> = Vec::new();
    for axis in 0..2 {
        let row = row(placed, targets, axis);
        let before = row.iter().filter(|t| t.range(axis)[1] <= placed.range(axis)[0] + SAME).max_by_key(|t| t.range(axis)[1]);
        let after = row.iter().filter(|t| t.range(axis)[0] >= placed.range(axis)[1] - SAME).min_by_key(|t| t.range(axis)[0]);
        let mine_before = before.map(|b| (b, placed, placed.range(axis)[0] - b.range(axis)[1]));
        let mine_after = after.map(|a| (placed, a, a.range(axis)[0] - placed.range(axis)[1]));
        let mut found: Vec<Gap> = Vec::new();
        for (low, high, gap) in [mine_before, mine_after].into_iter().flatten() {
            if gap <= SAME {
                continue;
            }
            let others = row.windows(2).filter(|pair| (pair[1].range(axis)[0] - pair[0].range(axis)[1] - gap).abs() <= 2 * SAME);
            let mirrored = [mine_before, mine_after].into_iter().flatten().filter(|(l, _, g)| !std::ptr::eq(*l, low) && (g - gap).abs() <= 2 * SAME);
            let matching: Vec<(Extent, Extent)> = others.map(|pair| (pair[0], pair[1])).chain(mirrored.map(|(l, h, _)| (*l, *h))).collect();
            if matching.is_empty() {
                continue;
            }
            for (low, high) in std::iter::once((*low, *high)).chain(matching) {
                let across = 1 - axis;
                let ([a, b], [c, d]) = (low.range(across), high.range(across));
                let cross = (a.max(c) + b.min(d)) / 2;
                let gap = Gap { axis, from: clamp(low.range(axis)[1]), to: clamp(high.range(axis)[0]), cross: clamp(cross) };
                if !found.iter().any(|g| g.from == gap.from && g.to == gap.to) {
                    found.push(gap);
                }
            }
        }
        found.sort_by_key(|g| (i64::from(g.from) - placed.mid(axis)).abs());
        found.truncate(MAX_GAPS);
        out.extend(found);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const MM: i32 = 1_000_000;

    fn body(x: i32, y: i32, w: i32, h: i32) -> Extent {
        Extent::new(V2::new(x * MM, y * MM), V2::new((x + w) * MM, (y + h) * MM))
    }

    fn part(x: i32, y: i32, w: i32, h: i32) -> Target {
        Target { extent: body(x, y, w, h), axes: [true; 2], spaced: true }
    }

    fn ask(moving: Extent, targets: &[Target], raw: V2, grid: V2) -> Guided {
        solve(&Request { moving, targets, raw, grid, tolerance: MM / 2, magnet: [true; 2] })
    }

    #[test]
    fn without_a_guide_in_reach_the_part_goes_where_the_grid_snap_puts_it() {
        let targets = [part(40, 40, 3, 3)];
        let guided = ask(body(0, 0, 4, 2), &targets, V2::new(10_130_000, 7_870_000), V2::new(10_000_000, 8_000_000));
        assert_eq!(guided.by, V2::new(10_000_000, 8_000_000));
        assert!(guided.lines.is_empty() && guided.gaps.is_empty() && guided.held == [false, false]);
    }

    #[test]
    fn an_edge_within_reach_pulls_the_part_off_the_grid_onto_the_line() {
        let targets = [part(20, 20, 3, 3)];
        let raw = V2::new(19_800_000, 5 * MM);
        let guided = ask(body(0, 0, 4, 2), &targets, raw, V2::new(19 * MM, 5 * MM));
        assert_eq!(guided.by.x, 20 * MM, "the left edge of the part lands on the left edge of the target");
        assert_eq!(guided.held, [true, false]);
        let line = guided.lines.iter().find(|l| l.axis == 0).expect("a vertical line");
        assert_eq!(line.at, 20 * MM);
        assert_eq!(line.span, [5 * MM, 23 * MM], "the line spans the part and the target");
    }

    #[test]
    fn a_centre_aligns_to_a_centre_and_never_to_an_edge() {
        let targets = [part(20, 20, 4, 4)];
        let moving = body(0, 0, 2, 2);
        let centred = ask(moving, &targets, V2::new(20_700_000, 0), V2::new(20_700_000, 0));
        assert_eq!(centred.by.x, 21 * MM);
        let mid_to_edge = ask(moving, &targets, V2::new(18_900_000, 0), V2::new(18_900_000, 0));
        assert_eq!(mid_to_edge.by.x, 18_900_000, "the centre of the part is not pulled to an edge");
    }

    #[test]
    fn a_part_between_two_neighbours_snaps_to_equal_gaps_and_marks_both() {
        let targets = [part(0, 0, 2, 2), part(20, 0, 2, 2)];
        let moving = body(0, 0, 4, 2);
        let raw = V2::new(8_800_000, 0);
        let guided = ask(moving, &targets, raw, V2::new(8_500_000, 0));
        assert_eq!(guided.by.x, 9 * MM, "7 mm of room on each side");
        let widths: Vec<i32> = guided.gaps.iter().filter(|g| g.axis == 0).map(|g| g.to - g.from).collect();
        assert_eq!(widths, [7 * MM, 7 * MM]);
    }

    #[test]
    fn a_part_continues_the_rhythm_of_a_row() {
        let targets = [part(0, 0, 2, 2), part(5, 0, 2, 2)];
        let moving = body(0, 0, 2, 2);
        let guided = ask(moving, &targets, V2::new(9_700_000, 0), V2::new(9_500_000, 0));
        assert_eq!(guided.by.x, 10 * MM, "the same 3 mm gap again");
        let gaps: Vec<[i32; 2]> = guided.gaps.iter().filter(|g| g.axis == 0).map(|g| [g.from, g.to]).collect();
        assert!(gaps.contains(&[7 * MM, 10 * MM]) && gaps.contains(&[2 * MM, 5 * MM]), "{gaps:?}");
    }

    #[test]
    fn an_alignment_that_the_grid_already_meets_wins_over_a_closer_one_off_the_grid() {
        let targets = [part(20, 30, 3, 3), Target { extent: Extent::new(V2::new(19_700_000, 40 * MM), V2::new(19_700_000, 41 * MM)), axes: [true, false], spaced: false }];
        let guided = ask(body(0, 0, 4, 2), &targets, V2::new(19_750_000, 0), V2::new(20 * MM, 0));
        assert_eq!(guided.by.x, 20 * MM);
        assert_eq!(guided.held, [false, false]);
        assert!(guided.lines.iter().any(|l| l.axis == 0 && l.at == 20 * MM));
    }

    #[test]
    fn a_locked_axis_keeps_the_grid_but_still_shows_what_it_meets() {
        let targets = [part(20, 0, 3, 3)];
        let request = Request { moving: body(0, 0, 4, 2), targets: &targets, raw: V2::new(19_800_000, 100_000), grid: V2::new(19_500_000, 0), tolerance: MM / 2, magnet: [false, false] };
        let guided = solve(&request);
        assert_eq!(guided.by, V2::new(19_500_000, 0));
        assert!(guided.lines.iter().any(|l| l.axis == 1 && l.at == 0), "the top edges meet");
    }
}
