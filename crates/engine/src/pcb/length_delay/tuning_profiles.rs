// Port of KiCad 10.0.8 include/project/tuning_profiles.h (the profile data, without the settings serialisation).

use std::collections::BTreeMap;

use crate::pcb::layer::{PcbLayerId, UNDEFINED_LAYER};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DelayProfileViaOverrideEntry {
    pub signal_layer_from: PcbLayerId,
    pub signal_layer_to: PcbLayerId,
    pub via_layer_from: PcbLayerId,
    pub via_layer_to: PcbLayerId,
    pub delay: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DelayProfileTrackPropagationEntry {
    pub signal_layer: PcbLayerId,
    pub top_reference_layer: PcbLayerId,
    pub bottom_reference_layer: PcbLayerId,
    pub width: i32,
    pub diff_pair_gap: i32,
    pub delay: i32,
    pub enable_time_domain_tuning: bool,
}

impl Default for DelayProfileTrackPropagationEntry {
    fn default() -> Self {
        DelayProfileTrackPropagationEntry {
            signal_layer: UNDEFINED_LAYER,
            top_reference_layer: UNDEFINED_LAYER,
            bottom_reference_layer: UNDEFINED_LAYER,
            width: 0,
            diff_pair_gap: 0,
            delay: 0,
            enable_time_domain_tuning: false,
        }
    }
}

impl DelayProfileTrackPropagationEntry {
    pub fn get_delay(&self, force: bool) -> i32 {
        if self.enable_time_domain_tuning || force { self.delay } else { 0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProfileType {
    Single,
    Differential,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TuningProfile {
    pub profile_name: String,
    pub type_: ProfileType,
    pub target_impedance: f64,
    pub enable_time_domain_tuning: bool,
    pub track_propagation_entries: Vec<DelayProfileTrackPropagationEntry>,
    pub via_propagation_delay: i32,
    pub via_overrides: Vec<DelayProfileViaOverrideEntry>,
    pub track_propagation_entries_map: BTreeMap<PcbLayerId, DelayProfileTrackPropagationEntry>,
}
