use std::collections::{BTreeMap, BTreeSet};
use std::hash::{DefaultHasher, Hash, Hasher};

use super::Engine;
use crate::kiid::Kiid;
use crate::library::manager::LibraryManager;
use crate::pcb::board::Board;
use crate::pcb::design_settings::BoardDesignSettings;
use crate::pcb::footprint::{FP_BOARD_ONLY, Footprint};
use crate::pcb::pad::PadProp;
use crate::pcb::padstack::ZONE_CONNECTION_INHERITED;
use crate::pcb::zone::{TeardropType, Zone};

const PROJECT_SECTIONS: [&str; 6] = ["erc", "schematic.connection_grid_size", "component_class_settings", "board.design_settings.rules", "board.design_settings.rule_severities", "board.design_settings.drc_exclusions"];
const SAME_REACH_NM: i64 = 100;

#[derive(Debug, Clone, Default)]
struct PartRules {
    text: String,
    reach: Vec<i64>,
}

impl PartRules {
    fn is_plain(&self) -> bool {
        self.text.is_empty() && self.reach.is_empty()
    }

    fn same(&self, other: &PartRules) -> bool {
        self.text == other.text && self.reach.len() == other.reach.len() && self.reach.iter().zip(&other.reach).all(|(a, b)| (a - b).abs() <= SAME_REACH_NM)
    }
}

#[derive(Debug, Clone)]
struct Part {
    fpid: String,
    reference: String,
    rules: PartRules,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct RuleState {
    shared: u64,
    areas: BTreeSet<String>,
    parts: BTreeMap<Kiid, Part>,
    pours: BTreeMap<Kiid, String>,
}

impl RuleState {
    pub(crate) fn of(engine: &Engine) -> RuleState {
        let design = engine.design();
        let project = engine.project.as_ref().map(|project| &project.file);
        let mut hasher = DefaultHasher::new();
        for section in PROJECT_SECTIONS {
            project.and_then(|file| file.get(section)).map(ToString::to_string).hash(&mut hasher);
        }
        let mut classes = project.and_then(|file| file.get("net_settings")).cloned();
        if let Some(classes) = classes.as_mut().and_then(|value| value.as_object_mut()) {
            classes.remove("net_colors");
        }
        classes.map(|value| value.to_string()).hash(&mut hasher);
        design.drc_rules.hash(&mut hasher);
        let names_matter = design.drc_rules.is_some();
        let mut state = RuleState::default();
        if let Some((_, board)) = &design.board {
            format!("{:?}", BoardDesignSettings::load(project, board)).hash(&mut hasher);
            let setup = &board.design;
            (setup.allow_soldermask_bridges_in_fps, setup.tent_vias_front, setup.tent_vias_back, format!("{:?}", board.enabled_layers)).hash(&mut hasher);
            (setup.has_stackup, format!("{:?}", setup.stackup)).hash(&mut hasher);
            if names_matter {
                board.layers.iter().for_each(|layer| layer.user_name.hash(&mut hasher));
            }
            state.read(board, names_matter);
        }
        state.shared = hasher.finish();
        state
    }

    fn read(&mut self, board: &Board, names_matter: bool) {
        for footprint in &board.footprints {
            let rules = part_rules(footprint);
            let part = self.parts.entry(footprint.uuid).or_insert_with(|| Part { fpid: footprint.fpid.format(), reference: footprint.reference().to_owned(), rules: PartRules::default() });
            part.rules.text.push_str(&rules.text);
            part.rules.reach.extend(rules.reach);
        }
        for zone in board.zones.iter() {
            if zone.is_rule_area {
                self.areas.insert(format!("{} {} {:?} {:?} {:?}", zone.uuid, zone.name, zone.layers, forbidden(zone), zone.outline));
            } else if zone.teardrop_type == TeardropType::None {
                let name = if names_matter { zone.name.as_str() } else { "" };
                self.pours.insert(zone.uuid, format!("{} {name}", zone.clearance));
            }
        }
    }

    pub(crate) fn changed_from(&self, before: &RuleState, libraries: &LibraryManager) -> Vec<String> {
        let mut changed = Vec::new();
        if self.shared != before.shared {
            changed.push("the design rules or board settings".to_owned());
        }
        if self.areas != before.areas {
            changed.push("a rule area of the board".to_owned());
        }
        for (uuid, part) in &self.parts {
            match before.parts.get(uuid).filter(|old| old.fpid == part.fpid) {
                Some(old) if !old.rules.same(&part.rules) => changed.push(format!("the check settings of {}", part.reference)),
                Some(_) => {}
                None if part.rules.is_plain() => {}
                None if libraries.footprint(&part.fpid).is_ok_and(|original| part_rules(&original).same(&part.rules)) => {}
                None => changed.push(format!("{} carries check settings that its library footprint does not", part.reference)),
            }
        }
        if self.pours.iter().any(|(uuid, settings)| before.pours.get(uuid).is_some_and(|old| old != settings)) {
            changed.push("the clearance or name of a copper pour".to_owned());
        }
        changed
    }
}

fn forbidden(zone: &Zone) -> [bool; 5] {
    [zone.do_not_allow_tracks, zone.do_not_allow_vias, zone.do_not_allow_pads, zone.do_not_allow_zone_fills, zone.do_not_allow_footprints]
}

fn part_rules(footprint: &Footprint) -> PartRules {
    let mut text = Vec::new();
    let own = (footprint.clearance, footprint.solder_mask_margin, (footprint.zone_connection != ZONE_CONNECTION_INHERITED).then_some(footprint.zone_connection));
    if own != (None, None, None) {
        text.push(format!("own {own:?}"));
    }
    let allowed = (footprint.allow_solder_mask_bridges, footprint.allow_missing_courtyard, footprint.attributes & FP_BOARD_ONLY != 0);
    if allowed != (false, false, false) {
        text.push(format!("allowed {allowed:?}"));
    }
    if !footprint.net_tie_pad_groups.is_empty() || footprint.duplicate_pad_numbers_are_jumpers || !footprint.jumper_pad_groups.is_empty() {
        text.push(format!("tied {:?} {} {:?}", footprint.net_tie_pad_groups, footprint.duplicate_pad_numbers_are_jumpers, footprint.jumper_pad_groups));
    }
    let mut pads: Vec<String> = footprint
        .pads
        .iter()
        .filter_map(|pad| {
            let mut layers: Vec<_> = pad.padstack.copper_props.values().map(|props| (props.clearance, props.zone_connection.filter(|&to| to != ZONE_CONNECTION_INHERITED))).filter(|props| *props != (None, None)).collect();
            layers.sort();
            layers.dedup();
            let mut masks = [pad.padstack.solder_mask_margin, pad.padstack.back_solder_mask_margin];
            masks.sort();
            let die = (pad.pad_to_die_length, pad.pad_to_die_delay);
            (!layers.is_empty() || masks != [None, None] || die != (0, 0) || pad.property != PadProp::None).then(|| format!("pad {} {layers:?} {masks:?} {die:?} {:?}", pad.number, pad.property))
        })
        .collect();
    pads.sort();
    text.extend(pads);
    let mut reach = Vec::new();
    for zone in &footprint.zones {
        text.push(format!("zone {} {} {} {:?}", zone.is_rule_area, zone.name, zone.clearance, forbidden(zone)));
        let mut corners: Vec<i64> = zone.outline.iter().flat_map(|ring| &ring.points).map(|corner| f64::from(corner.x - footprint.pos.x).hypot(f64::from(corner.y - footprint.pos.y)).round() as i64).collect();
        corners.sort_unstable();
        reach.extend(corners);
    }
    PartRules { text: text.join("; "), reach }
}
