use super::layer::PcbLayerId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZoneLayerOverride {
    None,
    ForceFlashed,
    ForceNoZoneConnection,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct ZoneLayerOverrides {
    present: u64,
    flashed: u64,
    unconnected: u64,
}

impl ZoneLayerOverrides {
    fn bit(layer: PcbLayerId) -> u64 {
        if (0..64).contains(&layer.0) { 1 << layer.0 } else { 0 }
    }

    pub fn get(&self, layer: PcbLayerId) -> Option<ZoneLayerOverride> {
        if self.present & Self::bit(layer) == 0 {
            return None;
        }
        Some(if self.flashed & Self::bit(layer) != 0 {
            ZoneLayerOverride::ForceFlashed
        } else if self.unconnected & Self::bit(layer) != 0 {
            ZoneLayerOverride::ForceNoZoneConnection
        } else {
            ZoneLayerOverride::None
        })
    }

    pub fn insert(&mut self, layer: PcbLayerId, value: ZoneLayerOverride) {
        let bit = Self::bit(layer);
        self.present |= bit;
        self.flashed &= !bit;
        self.unconnected &= !bit;
        match value {
            ZoneLayerOverride::ForceFlashed => self.flashed |= bit,
            ZoneLayerOverride::ForceNoZoneConnection => self.unconnected |= bit,
            ZoneLayerOverride::None => {}
        }
    }

    pub fn clear(&mut self) {
        *self = ZoneLayerOverrides::default();
    }

    pub fn drop_unforced(&mut self) {
        self.present &= self.flashed | self.unconnected;
    }

    pub fn reset_values(&mut self) {
        self.flashed = 0;
        self.unconnected = 0;
    }

    pub fn iter(&self) -> impl Iterator<Item = (PcbLayerId, ZoneLayerOverride)> + '_ {
        (0..64).filter_map(|id| self.get(PcbLayerId(id)).map(|value| (PcbLayerId(id), value)))
    }
}

impl std::fmt::Debug for ZoneLayerOverrides {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_map().entries(self.iter()).finish()
    }
}

impl Extend<(PcbLayerId, ZoneLayerOverride)> for ZoneLayerOverrides {
    fn extend<I: IntoIterator<Item = (PcbLayerId, ZoneLayerOverride)>>(&mut self, pairs: I) {
        for (layer, value) in pairs {
            self.insert(layer, value);
        }
    }
}

impl FromIterator<(PcbLayerId, ZoneLayerOverride)> for ZoneLayerOverrides {
    fn from_iter<I: IntoIterator<Item = (PcbLayerId, ZoneLayerOverride)>>(pairs: I) -> ZoneLayerOverrides {
        let mut overrides = ZoneLayerOverrides::default();
        overrides.extend(pairs);
        overrides
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::super::layer::{PcbLayerId, B_CU, F_CU, IN1_CU, IN30_CU};
    use super::{ZoneLayerOverride, ZoneLayerOverrides};

    #[test]
    fn dropping_the_unforced_entries_keeps_what_a_map_retain_keeps() {
        let values = [ZoneLayerOverride::None, ZoneLayerOverride::ForceFlashed, ZoneLayerOverride::ForceNoZoneConnection];
        let layers = [F_CU, B_CU, IN1_CU, IN30_CU];
        for case in 0..4usize.pow(layers.len() as u32) {
            let entries: Vec<(PcbLayerId, ZoneLayerOverride)> = layers
                .iter()
                .enumerate()
                .filter_map(|(at, &layer)| values.get(case / 4usize.pow(at as u32) % 4).map(|&value| (layer, value)))
                .collect();
            let mut map: BTreeMap<PcbLayerId, ZoneLayerOverride> = entries.iter().copied().collect();
            let mut masks: ZoneLayerOverrides = entries.iter().copied().collect();
            assert_eq!(format!("{masks:?}"), format!("{map:?}"));
            map.retain(|_, value| *value != ZoneLayerOverride::None);
            masks.drop_unforced();
            assert_eq!(masks, map.iter().map(|(&layer, &value)| (layer, value)).collect());
            assert!(masks.iter().eq(map.into_iter()), "case {case}");
        }
    }
}
