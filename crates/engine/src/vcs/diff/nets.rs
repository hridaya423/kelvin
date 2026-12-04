use std::collections::{BTreeMap, BTreeSet};

use crate::geom::box2::Box2I;
use crate::kiid::Kiid;
use crate::pcb::board::Board;
use crate::pcb::item_bbox::pad_bbox;
use crate::pcb::track::BoardTrack;

use super::board::{length, Boards};
use super::{joined, Change, ItemKind, Property, Status};

#[derive(Default)]
struct Use {
    pads: BTreeSet<(Kiid, String)>,
    labels: Vec<String>,
    tracks: usize,
    vias: usize,
    zones: usize,
    items: Vec<Kiid>,
    area: Option<Box2I>,
}

fn uses(board: &Board) -> BTreeMap<&str, Use> {
    let mut nets: BTreeMap<&str, Use> = BTreeMap::new();
    for footprint in board.footprints.iter() {
        for pad in &footprint.pads {
            let name = board.net_name(pad.net);
            if name.is_empty() {
                continue;
            }
            let net = nets.entry(name).or_default();
            net.pads.insert((footprint.uuid, pad.number.clone()));
            net.labels.push(format!("{}.{}", footprint.reference(), pad.number));
            net.items.push(pad.uuid);
            net.area = joined(net.area, Some(pad_bbox(pad, board.design.max_error)));
        }
    }
    for track in board.tracks.iter() {
        let (code, via) = match track {
            BoardTrack::Track(track) => (track.net, false),
            BoardTrack::Via(via) => (via.net, true),
        };
        let name = board.net_name(code);
        if name.is_empty() {
            continue;
        }
        let net = nets.entry(name).or_default();
        if via {
            net.vias += 1;
        } else {
            net.tracks += 1;
        }
        net.items.push(track.uuid());
    }
    for zone in board.zones.iter() {
        let name = board.net_name(zone.net);
        if !name.is_empty() {
            let net = nets.entry(name).or_default();
            net.zones += 1;
            net.items.push(zone.uuid);
        }
    }
    nets
}

fn counted(count: usize, noun: &str) -> Option<String> {
    (count > 0).then(|| format!("{count} {noun}{}", if count == 1 { "" } else { "s" }))
}

fn inventory(net: &Use) -> String {
    [counted(net.pads.len(), "pad"), counted(net.tracks, "track"), counted(net.vias, "via"), counted(net.zones, "zone")].into_iter().flatten().collect::<Vec<_>>().join(", ")
}

fn listed(labels: &[String]) -> String {
    const SHOWN: usize = 6;
    let mut labels = labels.to_vec();
    labels.sort();
    match labels.len() {
        0 => String::new(),
        n if n <= SHOWN => labels.join(", "),
        n => format!("{} and {} more", labels[..SHOWN].join(", "), n - SHOWN),
    }
}

fn record(status: Status, name: &str) -> Change {
    let mut change = Change::new(status, ItemKind::Net, name);
    change.net = name.to_string();
    change
}

pub(super) fn net_changes(boards: &Boards) -> Vec<Change> {
    let (before, after) = (uses(boards.before), uses(boards.after));
    let mut gone: Vec<(&str, &Use)> = before.iter().filter(|(name, _)| !after.contains_key(*name)).map(|(&name, net)| (name, net)).collect();
    let mut changes = Vec::new();
    for (&name, net) in after.iter().filter(|(name, _)| !before.contains_key(*name)) {
        let renamed = gone.iter().position(|(_, old)| !net.pads.is_empty() && old.pads == net.pads);
        if let Some(at) = renamed {
            let (old_name, old) = gone.remove(at);
            let mut change = record(Status::Changed, name);
            change.properties.push(Property::new("renamed from", "", old_name));
            change.description = inventory(net);
            change.before = old.items.clone();
            change.after = net.items.clone();
            change.before_area = old.area;
            change.after_area = net.area;
            changes.push(change);
            continue;
        }
        let mut change = record(Status::Added, name);
        change.description = inventory(net);
        if !net.labels.is_empty() {
            change.properties.push(Property::new("connects", "", listed(&net.labels)));
        }
        change.after = net.items.clone();
        change.after_area = net.area;
        changes.push(change);
    }
    for (name, net) in gone {
        let mut change = record(Status::Removed, name);
        change.description = inventory(net);
        if !net.labels.is_empty() {
            change.properties.push(Property::new("connected", "", listed(&net.labels)));
        }
        change.before = net.items.clone();
        change.before_area = net.area;
        changes.push(change);
    }
    changes
}

fn setting(name: impl Into<String>, before: impl Into<String>, after: impl Into<String>) -> Change {
    let name = name.into();
    let mut change = Change::new(Status::Changed, ItemKind::Setup, name.clone());
    change.properties.push(Property::new(name, before, after));
    change
}

pub(super) fn setup_changes(boards: &Boards) -> Vec<Change> {
    let (before, after) = (boards.before, boards.after);
    let mut changes = Vec::new();
    let mut compare = |name: &str, a: String, b: String| {
        if a != b {
            changes.push(setting(name, a, b));
        }
    };
    compare("copper layers", before.copper_layer_count.to_string(), after.copper_layer_count.to_string());
    compare("board thickness", length(before.design.board_thickness), length(after.design.board_thickness));
    compare("title", before.title_block.title.clone(), after.title_block.title.clone());
    compare("revision", before.title_block.revision.clone(), after.title_block.revision.clone());
    compare("date", before.title_block.date.clone(), after.title_block.date.clone());
    compare("company", before.title_block.company.clone(), after.title_block.company.clone());
    compare("solder mask expansion", length(before.design.solder_mask_expansion), length(after.design.solder_mask_expansion));
    compare("minimum mask web", length(before.design.solder_mask_min_width), length(after.design.solder_mask_min_width));
    compare("solder paste margin", length(before.design.solder_paste_margin), length(after.design.solder_paste_margin));
    let names = |board: &Board| board.enabled_layers.seq().iter().map(|&layer| super::board::layer_name(board, layer)).collect::<BTreeSet<_>>();
    let (a, b) = (names(before), names(after));
    if a != b {
        let join = |set: Vec<&String>| set.into_iter().cloned().collect::<Vec<_>>().join(", ");
        changes.push(setting("enabled layers", join(a.difference(&b).collect()), join(b.difference(&a).collect())));
    }
    if before.design.has_stackup != after.design.has_stackup || before.design.stackup != after.design.stackup {
        changes.push(setting("board stackup", "", ""));
    }
    if before.title_block.comments != after.title_block.comments {
        changes.push(setting("title block comments", "", ""));
    }
    changes
}
