use crate::calc::{coupled_microstrip, coupled_stripline, microstrip, stripline};

use super::board::Board;
use super::board_stackup::board_stackup;
use super::layer::PcbLayerId;
use super::setup::{Stackup, StackupItemType};

const FREQUENCY_HZ: f64 = 1e9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineModel {
    Microstrip,
    Stripline,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrackImpedance {
    pub ohms: f64,
    pub model: LineModel,
    pub references: Vec<PcbLayerId>,
    pub stackup_from_board: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Slab {
    height_nm: f64,
    epsilon_r: f64,
    tan_delta: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Neighbour {
    layer: PcbLayerId,
    slab: Slab,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Section {
    copper_nm: f64,
    above: Option<Neighbour>,
    below: Option<Neighbour>,
}

pub fn track_impedance(board: &Board, layer: PcbLayerId, width: i32, pair_gap: Option<i32>) -> Option<TrackImpedance> {
    let section = section(&board_stackup(board), layer)?;
    let metres = |nm: f64| nm * 1e-9;
    let width_m = metres(f64::from(width));
    let copper_m = metres(section.copper_nm);
    let (ohms, model, references) = match (section.above, section.below) {
        (Some(above), Some(below)) => {
            let plane_m = metres(above.slab.height_nm + section.copper_nm + below.slab.height_nm);
            let slab = blend(&[above.slab, below.slab])?;
            let ohms = match pair_gap {
                None => {
                    stripline::analyse(&stripline::StriplineInput {
                        epsilon_r: slab.epsilon_r,
                        tan_delta: slab.tan_delta,
                        frequency_hz: FREQUENCY_HZ,
                        substrate_height_m: plane_m,
                        distance_to_top_plane_m: metres(above.slab.height_nm),
                        conductor_thickness_m: copper_m,
                        width_m,
                        ..stripline::StriplineInput::default()
                    })
                    .z0_ohm
                }
                Some(gap) => {
                    coupled_stripline::analyse(&coupled_stripline::CoupledStriplineInput {
                        epsilon_r: slab.epsilon_r,
                        frequency_hz: FREQUENCY_HZ,
                        substrate_height_m: plane_m,
                        conductor_thickness_m: copper_m,
                        width_m,
                        spacing_m: metres(f64::from(gap)),
                        ..coupled_stripline::CoupledStriplineInput::default()
                    })
                    .z_diff_ohm
                }
            };
            (ohms, LineModel::Stripline, vec![above.layer, below.layer])
        }
        (Some(only), None) | (None, Some(only)) => {
            let ohms = match pair_gap {
                None => {
                    microstrip::analyse(&microstrip::MicrostripInput {
                        epsilon_r: only.slab.epsilon_r,
                        tan_delta: only.slab.tan_delta,
                        frequency_hz: FREQUENCY_HZ,
                        substrate_height_m: metres(only.slab.height_nm),
                        conductor_thickness_m: copper_m,
                        width_m,
                        ..microstrip::MicrostripInput::default()
                    })
                    .z0_ohm
                }
                Some(gap) => {
                    coupled_microstrip::analyse(&coupled_microstrip::CoupledMicrostripInput {
                        epsilon_r: only.slab.epsilon_r,
                        tan_delta: only.slab.tan_delta,
                        frequency_hz: FREQUENCY_HZ,
                        substrate_height_m: metres(only.slab.height_nm),
                        conductor_thickness_m: copper_m,
                        width_m,
                        spacing_m: metres(f64::from(gap)),
                        ..coupled_microstrip::CoupledMicrostripInput::default()
                    })
                    .z_diff_ohm
                }
            };
            (ohms, LineModel::Microstrip, vec![only.layer])
        }
        (None, None) => return None,
    };
    (ohms.is_finite() && ohms > 0.0).then(|| TrackImpedance { ohms, model, references, stackup_from_board: board.design.has_stackup })
}

fn blend(slabs: &[Slab]) -> Option<Slab> {
    let height_nm: f64 = slabs.iter().map(|slab| slab.height_nm).sum();
    (height_nm > 0.0).then(|| Slab {
        height_nm,
        epsilon_r: slabs.iter().map(|slab| slab.epsilon_r * slab.height_nm).sum::<f64>() / height_nm,
        tan_delta: slabs.iter().map(|slab| slab.tan_delta * slab.height_nm).sum::<f64>() / height_nm,
    })
}

fn section(stackup: &Stackup, layer: PcbLayerId) -> Option<Section> {
    let copper: Vec<usize> = (0..stackup.items.len()).filter(|&i| stackup.items[i].item_type == StackupItemType::Copper).collect();
    let at = copper.iter().position(|&i| stackup.items[i].layer == layer)?;
    let between = |from: usize, to: usize| -> Option<Slab> {
        let slabs: Vec<Slab> = stackup.items[from + 1..to]
            .iter()
            .filter(|item| item.item_type == StackupItemType::Dielectric)
            .flat_map(|item| &item.sublayers)
            .map(|prms| Slab { height_nm: f64::from(prms.thickness), epsilon_r: prms.epsilon_r, tan_delta: prms.loss_tangent })
            .collect();
        blend(&slabs)
    };
    let neighbour = |other: usize, from: usize, to: usize| Some(Neighbour { layer: stackup.items[other].layer, slab: between(from, to)? });
    let own = copper[at];
    Some(Section {
        copper_nm: f64::from(stackup.items[own].sublayers.first()?.thickness),
        above: at.checked_sub(1).and_then(|previous| neighbour(copper[previous], copper[previous], own)),
        below: copper.get(at + 1).and_then(|&next| neighbour(next, own, next)),
    })
}

#[cfg(test)]
#[path = "impedance_tests.rs"]
mod tests;
