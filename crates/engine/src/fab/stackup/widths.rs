use crate::calc::coupled_microstrip::{self, CoupledMicrostripInput, SynthesisTarget};
use crate::calc::coupled_stripline::{self, CoupledStriplineInput};
use crate::calc::microstrip::{self, MicrostripInput};
use crate::calc::stripline::{self, StriplineInput};

use super::Preset;

const SINGLE_OHM: f64 = 50.0;
const DIFFERENTIAL_OHM: [f64; 2] = [90.0, 100.0];
const TOLERANCE: f64 = 0.01;
const WIDTH_RANGE_M: (f64, f64) = (10e-6, 10e-3);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Differential {
    pub ohm: f64,
    pub width: Option<i32>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Line {
    Microstrip { reference: usize, height: i32 },
    Stripline { above: usize, below: usize, height_above: i32, height_below: i32 },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub index: usize,
    pub line: Line,
    pub epsilon_r: f64,
    pub single: Option<i32>,
    pub differential: [Differential; 2],
}

pub fn default_planes(copper: usize) -> Vec<usize> {
    match copper {
        0..=2 => Vec::new(),
        count => vec![1, count - 2],
    }
}

struct Span {
    height: i32,
    dielectric: f64,
    weighted: f64,
}

fn span(preset: &Preset, from: usize, to: usize) -> Span {
    let (low, high) = (from.min(to), from.max(to));
    let between = &preset.between[low..high];
    let dielectric: f64 = between.iter().map(|layer| f64::from(layer.thickness)).sum();
    let weighted = between.iter().map(|layer| f64::from(layer.thickness) * layer.epsilon_r).sum();
    let inner: i32 = preset.copper[low + 1..high].iter().sum();
    Span { height: between.iter().map(|layer| layer.thickness).sum::<i32>() + inner, dielectric, weighted }
}

fn metres(iu: i32) -> f64 {
    f64::from(iu) * 1e-9
}

fn nanometres(metres: f64) -> i32 {
    (metres * 1e9).round() as i32
}

fn reached(found: f64, target: f64) -> bool {
    ((found - target) / target).abs() <= TOLERANCE
}

fn checked(width: f64, ohm: f64, target: f64) -> Option<i32> {
    (width.is_finite() && width >= WIDTH_RANGE_M.0 && width <= WIDTH_RANGE_M.1 && reached(ohm, target)).then(|| nanometres(width))
}

fn microstrip_single(height: f64, copper: f64, epsilon_r: f64) -> Option<i32> {
    let input = MicrostripInput { epsilon_r, substrate_height_m: height, conductor_thickness_m: copper, width_m: height, z0_ohm: SINGLE_OHM, ..MicrostripInput::default() };
    let width = microstrip::synthesize(&input).result.width_m;
    checked(width, microstrip::analyse(&MicrostripInput { width_m: width, ..input }).z0_ohm, SINGLE_OHM)
}

fn microstrip_differential(height: f64, copper: f64, epsilon_r: f64, gap: f64, ohm: f64) -> Option<i32> {
    let input = CoupledMicrostripInput { epsilon_r, substrate_height_m: height, conductor_thickness_m: copper, width_m: height, spacing_m: gap, z0_odd_ohm: ohm / 2.0, z0_even_ohm: ohm / 2.0, ..CoupledMicrostripInput::default() };
    let width = coupled_microstrip::synthesize(&input, SynthesisTarget::FixSpacing).result.width_m;
    checked(width, coupled_microstrip::analyse(&CoupledMicrostripInput { width_m: width, ..input }).z_diff_ohm, ohm)
}

fn stripline_single(above: f64, below: f64, copper: f64, epsilon_r: f64) -> Option<i32> {
    let input = StriplineInput { epsilon_r, substrate_height_m: above + copper + below, distance_to_top_plane_m: above, conductor_thickness_m: copper, width_m: above.min(below), z0_ohm: SINGLE_OHM, ..StriplineInput::default() };
    let width = stripline::synthesize(&input).result.width_m;
    checked(width, stripline::analyse(&StriplineInput { width_m: width, ..input }).z0_ohm, SINGLE_OHM)
}

fn stripline_pair(above: f64, below: f64, copper: f64, epsilon_r: f64, gap: f64, width: f64) -> f64 {
    let centred = |distance: f64| {
        let input = CoupledStriplineInput { epsilon_r, substrate_height_m: 2.0 * distance + copper, conductor_thickness_m: copper, width_m: width, spacing_m: gap, ..CoupledStriplineInput::default() };
        coupled_stripline::analyse(&input).z_diff_ohm
    };
    2.0 / (1.0 / centred(above) + 1.0 / centred(below))
}

fn stripline_differential(above: f64, below: f64, copper: f64, epsilon_r: f64, gap: f64, ohm: f64) -> Option<i32> {
    let (mut narrow, mut wide) = WIDTH_RANGE_M;
    for _ in 0..60 {
        let middle = (narrow * wide).sqrt();
        if stripline_pair(above, below, copper, epsilon_r, gap, middle) > ohm {
            narrow = middle;
        } else {
            wide = middle;
        }
    }
    checked(narrow, stripline_pair(above, below, copper, epsilon_r, gap, narrow), ohm)
}

pub fn widths(preset: &Preset, planes: &[usize], gap: i32) -> Vec<Layer> {
    let count = preset.copper.len();
    let gap = metres(gap);
    let signals = (0..count).filter(|index| !planes.contains(index));
    signals
        .filter_map(|index| {
            let copper = metres(preset.copper[index]);
            let plane = |other: &usize| planes.contains(other) || count == 2 && planes.is_empty();
            let above = (0..index).rev().find(plane);
            let below = (index + 1..count).find(plane);
            if index == 0 || index == count - 1 {
                let reference = below.or(above)?;
                let span = span(preset, index, reference);
                let epsilon_r = span.weighted / span.dielectric;
                let height = metres(span.height);
                return Some(Layer {
                    index,
                    line: Line::Microstrip { reference, height: span.height },
                    epsilon_r,
                    single: microstrip_single(height, copper, epsilon_r),
                    differential: DIFFERENTIAL_OHM.map(|ohm| Differential { ohm, width: microstrip_differential(height, copper, epsilon_r, gap, ohm) }),
                });
            }
            let (above, below) = (above?, below?);
            let (upper, lower) = (span(preset, index, above), span(preset, index, below));
            let epsilon_r = (upper.weighted + lower.weighted) / (upper.dielectric + lower.dielectric);
            let (to_upper, to_lower) = (metres(upper.height), metres(lower.height));
            Some(Layer {
                index,
                line: Line::Stripline { above, below, height_above: upper.height, height_below: lower.height },
                epsilon_r,
                single: stripline_single(to_upper, to_lower, copper, epsilon_r),
                differential: DIFFERENTIAL_OHM.map(|ohm| Differential { ohm, width: stripline_differential(to_upper, to_lower, copper, epsilon_r, gap, ohm) }),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jlc_four_layer_outer_widths_are_near_the_published_ones() {
        let preset = Preset::find("jlcpcb-4-7628").expect("preset");
        let layers = widths(preset, &default_planes(4), 150_000);
        assert_eq!(layers.iter().map(|layer| layer.index).collect::<Vec<_>>(), [0, 3]);
        let single = layers[0].single.expect("50 ohm width");
        assert!((300_000..450_000).contains(&single), "{single}");
        let pair: Vec<i32> = layers[0].differential.iter().map(|found| found.width.expect("pair width")).collect();
        assert!(pair[0] > pair[1] && pair[0] < single, "{pair:?} {single}");
    }

    #[test]
    fn inner_layers_of_six_are_stripline_between_their_planes() {
        let preset = Preset::find("jlcpcb-6-3313").expect("preset");
        let layers = widths(preset, &default_planes(6), 150_000);
        assert_eq!(layers.iter().map(|layer| layer.index).collect::<Vec<_>>(), [0, 2, 3, 5]);
        assert_eq!(layers[1].line, Line::Stripline { above: 1, below: 4, height_above: 550_000, height_below: 674_000 });
        assert!(layers[1].single.is_some());
    }
}
