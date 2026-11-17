// Port of KiCad 10.0.8 pcbnew/router/pns_meander_placer_base.h and pns_meander_placer_base.cpp.

use crate::geom::V2;

use super::pns_item::ItemRef;
use super::pns_meander::{MeanderSettings, MeanderShape, MeanderType, MeanderedLine};

const LENGTH_TARGET_TOLERANCE: i32 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TuningStatus {
    TooShort = 0,
    TooLong,
    Tuned,
}

pub trait MeanderPlacerBase {
    fn meander_settings(&self) -> &MeanderSettings;

    fn update_settings(&mut self, settings: &MeanderSettings);

    fn clearance(&self) -> i32;

    fn check_fit(&self, _result: &MeanderedLine, _shape: &MeanderShape) -> bool {
        false
    }

    fn amplitude_step(&mut self, sign: i32) {
        let mut settings = self.meander_settings().clone();
        settings.max_amplitude = (settings.max_amplitude + sign * settings.step).max(settings.min_amplitude);
        self.update_settings(&settings);
    }
}

pub fn find_amplitude_binary_search(
    placer: &dyn MeanderPlacerBase,
    copy: &mut MeanderShape,
    target_length: i32,
    min_amp: i32,
    max_amp: i32,
) -> i32 {
    if min_amp == max_amp {
        return max_amp;
    }

    copy.resize(placer, min_amp);
    let min_len = copy.current_length() as i32;

    copy.resize(placer, max_amp);
    let max_len = copy.current_length() as i32;

    if min_len > target_length {
        return 0;
    }
    if max_len < target_length {
        return 0;
    }

    let min_error = min_len - target_length;
    let max_error = max_len - target_length;

    if min_error.abs() < LENGTH_TARGET_TOLERANCE || max_error.abs() < LENGTH_TARGET_TOLERANCE {
        return if min_error.abs() < max_error.abs() { min_amp } else { max_amp };
    }

    let left = find_amplitude_binary_search(placer, copy, target_length, min_amp, (min_amp + max_amp) / 2);
    if left != 0 {
        return left;
    }

    let right = find_amplitude_binary_search(placer, copy, target_length, (min_amp + max_amp) / 2, max_amp);
    if right != 0 {
        return right;
    }

    0
}

pub fn find_amplitude_for_length(placer: &dyn MeanderPlacerBase, m: &MeanderShape, target_length: i32, min_amp: i32, max_amp: i32) -> i32 {
    let mut copy = m.clone();
    copy.set_target_baseline_length(m.baseline_length());

    let initial_guess = m.amplitude() as i64 - (m.current_length() - target_length as i64) / 2;

    if initial_guess >= min_amp as i64 && initial_guess <= max_amp as i64 {
        copy.resize(placer, min_amp);
        if (copy.current_length() - target_length as i64).abs() < LENGTH_TARGET_TOLERANCE as i64 {
            return initial_guess as i32;
        }
    }

    find_amplitude_binary_search(placer, &mut copy, target_length, min_amp, max_amp)
}

fn is_tunable(m: &MeanderShape) -> bool {
    m.type_() != MeanderType::Corner && m.type_() != MeanderType::Arc
}

pub fn tune_line_length(placer: &dyn MeanderPlacerBase, tuned: &mut MeanderedLine, elongation: i64) {
    let mut max_elongation: i64 = 0;
    let mut min_elongation: i64 = 0;
    let mut finished = false;

    for m in tuned.meanders().iter_mut() {
        if !is_tunable(m) {
            continue;
        }
        let mut end = m.clone();
        let end_type = if m.type_() == MeanderType::Start || m.type_() == MeanderType::Single {
            MeanderType::Single
        } else {
            MeanderType::Finish
        };

        end.set_type(end_type);
        end.recalculate(placer);

        let max_end_elongation = end.current_length() - end.baseline_length() as i64;

        if max_elongation + max_end_elongation > elongation {
            if !finished {
                m.set_type(end_type);
                m.recalculate(placer);

                if end_type == MeanderType::Single {
                    let end_min_elongation = m.min_tunable_length(placer) - m.baseline_length() as i64;
                    if min_elongation + end_min_elongation >= elongation {
                        m.make_empty(placer);
                    }
                }
                finished = true;
            } else {
                m.make_empty(placer);
            }
        }

        max_elongation += m.current_length() - m.baseline_length() as i64;
        min_elongation += m.min_tunable_length(placer) - m.baseline_length() as i64;
    }

    let mut remaining_elongation = elongation;
    let mut meander_count = 0;

    for m in tuned.meanders().iter() {
        if is_tunable(m) && m.type_() != MeanderType::Empty {
            remaining_elongation -= m.current_length() - m.baseline_length() as i64;
            meander_count += 1;
        }
    }

    let mut len_reduction_left = -remaining_elongation;
    let mut meanders_left = meander_count;

    if len_reduction_left < 0 || meanders_left == 0 {
        return;
    }

    for m in tuned.meanders().iter_mut() {
        if is_tunable(m) && m.type_() != MeanderType::Empty {
            let len_reduction_here = len_reduction_left / meanders_left as i64;
            let initial_len = m.current_length();
            let min_ampl = m.min_amplitude(placer);

            let mut amp = find_amplitude_for_length(placer, m, (initial_len - len_reduction_here) as i32, min_ampl, m.amplitude());

            if amp < min_ampl {
                amp = min_ampl;
            }

            let baseline = m.baseline_length();
            m.set_target_baseline_length(baseline);
            m.resize(placer, amp);

            len_reduction_left -= initial_len - m.current_length();
            meanders_left -= 1;

            if meanders_left == 0 {
                break;
            }
        }
    }
}

pub fn get_snapped_start_point(start_item: ItemRef<'_>, start_point: V2) -> V2 {
    if let Some(segment) = start_item.as_segment() {
        return segment.seg().nearest_point(start_point);
    }
    let arc = start_item.as_arc().expect("snapped start item is a segment or an arc");
    let a0 = arc.anchor(0);
    let a1 = arc.anchor(1);
    if (a0 - start_point).squared_euclidean_norm() <= (a1 - start_point).squared_euclidean_norm() {
        a0
    } else {
        a1
    }
}
