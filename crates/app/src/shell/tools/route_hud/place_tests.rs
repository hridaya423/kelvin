use super::*;

const SIZE: [f32; 2] = [204.0, 64.0];

fn open() -> Around {
    Around { cursor: [700.0, 450.0], viewport: [1440.0, 872.0], heading: [60.0, 0.0], ..Around::default() }
}

fn placed(around: &Around, held: Option<Spot>) -> (Spot, Rect) {
    place(around, SIZE, held).expect("a place for the card")
}


fn every_place(around: &Around, size: [f32; 2], held: Option<Spot>) -> Option<(Spot, Rect)> {
    let mut best: Option<(f32, Spot, Rect)> = None;
    let mut consider = |spot: Spot| {
        let r = rect_at(around, spot, size);
        if allowed(around, r) {
            let price = cost(around, r, spot, held == Some(spot));
            if best.is_none_or(|(least, ..)| price < least) {
                best = Some((price, spot, r));
            }
        }
        best.map(|(price, ..)| price)
    };
    let mut least = held.and_then(&mut consider);
    for gap in 0..GAPS.len() {
        for side in 0..SIDES.len() {
            least = consider(Spot::Beside { gap, side });
        }
    }
    if least.is_none_or(|price| price >= TARGET_COST - HOLD) {
        let columns = ((around.viewport[0] - size[0] - 2.0 * EDGE) / GRID_STEP).max(0.0) as usize;
        let rows = ((around.viewport[1] - size[1] - 2.0 * EDGE) / GRID_STEP).max(0.0) as usize;
        for row in 0..=rows {
            for column in 0..=columns {
                consider(Spot::Fixed([EDGE + column as f32 * GRID_STEP, EDGE + row as f32 * GRID_STEP]));
            }
        }
    }
    best.map(|(_, spot, r)| (spot, r))
}

#[test]
fn a_crowded_head_gets_the_place_that_trying_every_place_finds() {
    let mut seed = 0x2545_f491_u32;
    let mut next = |below: f32| {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        (seed % 10_000) as f32 / 10_000.0 * below
    };
    let mut fallbacks = 0;
    for scene in 0..60 {
        let mut around = open();
        around.cursor = [300.0 + next(840.0), 200.0 + next(470.0)];
        around.heading = [next(80.0) - 40.0, next(80.0) - 40.0];
        let ring = 40.0 + next(200.0);
        for k in 0..24 {
            let angle = k as f32 / 24.0 * std::f32::consts::TAU;
            let at = [around.cursor[0] + ring * angle.cos(), around.cursor[1] + ring * angle.sin()];
            around.targets.push([at[0] - 30.0, at[1] - 30.0, at[0] + 30.0, at[1] + 30.0]);
        }
        if scene % 2 == 0 {
            for row in -6..=6 {
                for column in -6..=6 {
                    let at = [around.cursor[0] + column as f32 * 70.0, around.cursor[1] + row as f32 * 70.0];
                    around.targets.push([at[0] - 30.0, at[1] - 30.0, at[0] + 30.0, at[1] + 30.0]);
                }
            }
        }
        for _ in 0..300 {
            let at = [next(1440.0), next(872.0)];
            around.pads.push([at[0], at[1], at[0] + 4.0 + next(40.0), at[1] + 4.0 + next(40.0)]);
        }
        around.track = vec![(vec![[next(1440.0), next(872.0)], around.cursor], 3.0)];
        if scene % 3 == 0 {
            around.panels = vec![[0.0, 0.0, 260.0, 872.0], [1180.0, 0.0, 1440.0, 300.0]];
        }
        let held = (scene % 4 == 1).then(|| Spot::Fixed([EDGE + 24.0 * (next(40.0) as usize as f32), EDGE + 24.0 * (next(25.0) as usize as f32)]));
        let found = place(&around, SIZE, held);
        assert_eq!(found, every_place(&around, SIZE, held), "scene {scene}");
        fallbacks += usize::from(found.is_some_and(|(spot, _)| matches!(spot, Spot::Fixed(_))));
    }
    assert!(fallbacks >= 20, "the scenes reach the search over the whole view: {fallbacks}");
}
