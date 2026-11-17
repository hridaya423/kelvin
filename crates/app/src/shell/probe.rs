// Port of KiCad 10.0.8 eeschema/tools/sch_selection_tool.cpp (SCH_SELECTION_TOOL::ZoomFitCrossProbeBBox).

use kelvin_engine::geom::V2;

const DEFAULT_TEXT_SIZE_IU: f64 = 50.0 * 254.0;
const LUT: [(f64, f64); 8] = [(1.25, 16.0), (2.5, 12.0), (5.0, 8.0), (6.0, 6.0), (10.0, 4.0), (20.0, 2.0), (40.0, 1.5), (100.0, 1.0)];

/// The factor that divides the view scale so that a cross-probed box shows with the circuit around it, given the
/// world size of the visible screen. None when the box has no width, or when the scale is close enough already.
pub fn zoom_fit_cross_probe_bbox(lo: V2, hi: V2, screen: [f64; 2]) -> Option<f64> {
    let width = hi.x - lo.x;
    if width == 0 {
        return None;
    }
    let grow = (width as f32 * 0.2).round() as i32;
    let bb = [f64::from(width + 2 * grow), f64::from(hi.y - lo.y + 2 * grow)];
    let comp_ratio = bb[1] / DEFAULT_TEXT_SIZE_IU;
    let mut bent = if comp_ratio >= LUT[0].0 {
        LUT.windows(2)
            .find(|w| w[0].0 <= comp_ratio && w[1].0 >= comp_ratio)
            .map_or(LUT[LUT.len() - 1].1, |w| w[0].1 + (w[1].1 - w[0].1) * (comp_ratio - w[0].0) / (w[1].0 - w[0].0))
    } else {
        LUT[0].1
    };
    let screen = [screen[0].max(10.0), screen[1].max(10.0)];
    let mut ratio = (bb[1] / screen[1]).abs().max(-1.0);
    if bb[0] > screen[0] * ratio * bent {
        ratio = (bb[0] / screen[0]).abs().max((bb[1] / screen[1]).abs());
        bent = 1.0;
    }
    ratio *= bent;
    (!(0.5..=1.0).contains(&ratio)).then_some(ratio)
}
