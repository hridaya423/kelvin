use serde_json::{json, Value};

use crate::fab::stackup::default_planes;
use crate::pcb::board::Board;
use crate::pcb::board_bbox::board_edges_bbox;
use crate::pcb::design_settings::BoardDesignSettings;
use crate::pcb::impedance::typed_power_layers;
use crate::pcb::layer::{Lset, PcbLayerId, UNDEFINED_LAYER};
use crate::pcb::netclass;
use crate::pcb::track::BoardTrack;
use crate::project::project_file::NetClass;

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::setup::tuning::solved_width;
use super::CommandError;

const PROFILES: &str = "tuning_profiles.tuning_profiles_impedance_geometric";
const DEFAULT_GAP: i32 = 150_000;

pub(super) const SET: CommandDef = CommandDef {
    name: "board_stackup.impedance_targets",
    effects: &[],
    title: "Set impedance targets",
    description: "Binds net classes to impedance targets such as 50 ohm single, 90 ohm USB or 100 ohm differential. \
                  For each target it writes a tuning profile whose track widths (and pair gaps) hold the impedance \
                  on every signal layer of the board's stackup, solved by KiCad's tuning profile calculator, and \
                  sets it as the tuning profile of the named classes. While routing such a net the router then takes \
                  the width of the layer it is on, also after a layer switch. A class that has its own track width \
                  (diff pair width for a differential target) keeps it and is listed as kept. A layer whose width is under \
                  the board's minimum track width gets no width and is listed with the reason. Reference planes are \
                  the inner layers typed power in Board Setup when there are any, else the inner layers with a netted \
                  zone over at least half the board that carry no more than 2 % of the board's track length, as long \
                  as the second and next to last copper layers are among them; else the second and next to last copper \
                  layers of the stackup that carry no more than that or hold such a zone. On a two-layer board the \
                  plane is the layer with such a zone. A signal layer's references are its nearest copper layers that \
                  are planes or, on a board without power types, hold such a zone: an outer layer is solved only over the copper layer next to it, and \
                  an inner layer only between references with one other signal layer between them at most; every \
                  other layer is listed with the reason. The report lists the planes that hold no such zone yet, since \
                  the widths assume a poured plane there, and the pours on signal layers, which are the references of \
                  the layers next to them.",
    args: &[
        ArgDef::new(
            "targets",
            ArgKind::Json,
            "The targets: objects with netclass, ohms, and type (single or differential, default single); a \
             differential target may give gap in nanometres (default the class's diff pair gap, else 0.15 mm).",
        )
        .required(),
        ArgDef::new("planes", ArgKind::Texts, "The reference plane layers, such as In1.Cu, instead of the ones found on the board."),
    ],
    kicad_actions: &[],
    run: set,
};

struct Target {
    netclass: String,
    ohms: f64,
    gap: Option<i32>,
}

fn targets(args: &Args) -> Result<Vec<Target>, CommandError> {
    let Value::Array(given) = args.json("targets") else { return Err(CommandError::argument("targets", "the value is a list".to_string())) };
    if given.is_empty() {
        return Err(CommandError::argument("targets", "name at least one target".to_string()));
    }
    given
        .iter()
        .enumerate()
        .map(|(index, entry)| {
            let arg = format!("targets[{index}]");
            let netclass = entry.get("netclass").and_then(Value::as_str).filter(|name| !name.is_empty()).ok_or_else(|| CommandError::argument(&arg, "netclass names a net class".to_string()))?;
            let ohms = entry.get("ohms").and_then(Value::as_f64).filter(|ohms| *ohms > 1.0 && *ohms < 500.0).ok_or_else(|| CommandError::argument(&arg, "ohms is a number between 1 and 500".to_string()))?;
            let differential = match entry.get("type").and_then(Value::as_str).unwrap_or("single") {
                "single" => false,
                "differential" => true,
                other => return Err(CommandError::argument(&arg, format!("type is single or differential, not {other:?}"))),
            };
            let gap = match entry.get("gap") {
                Some(value) => Some(value.as_i64().and_then(|gap| i32::try_from(gap).ok()).filter(|gap| *gap > 0).ok_or_else(|| CommandError::argument(&arg, "gap is a length in nanometres".to_string()))?),
                None => None,
            };
            if gap.is_some() && !differential {
                return Err(CommandError::argument(&arg, "only a differential target has a gap".to_string()));
            }
            Ok(Target { netclass: netclass.to_owned(), ohms, gap: if differential { Some(gap.unwrap_or(0)) } else { None } })
        })
        .collect()
}

fn copper(board: &Board) -> Vec<PcbLayerId> {
    Lset::all_cu_mask(board.copper_layer_count).cu_stack()
}

fn covering(board: &Board, layer: PcbLayerId) -> bool {
    let outline = board_edges_bbox(board);
    let board_area = outline.width() as f64 * outline.height() as f64;
    board.zones.iter().any(|zone| {
        if zone.net <= 0 || zone.is_rule_area || !zone.layers.contains(layer) {
            return false;
        }
        let Some(chain) = zone.outline.first() else { return false };
        let (mut low, mut high) = ((i64::MAX, i64::MAX), (i64::MIN, i64::MIN));
        for point in &chain.points {
            low = (low.0.min(i64::from(point.x)), low.1.min(i64::from(point.y)));
            high = (high.0.max(i64::from(point.x)), high.1.max(i64::from(point.y)));
        }
        board_area > 0.0 && (high.0 - low.0) as f64 * (high.1 - low.1) as f64 >= 0.5 * board_area
    })
}

const ROUTED_SHARE: f64 = 0.02;

fn track_length(board: &Board, on: impl Fn(PcbLayerId) -> bool) -> f64 {
    board
        .tracks
        .iter()
        .filter_map(|track| match track {
            BoardTrack::Track(track) if on(track.layer) => Some((f64::from(track.end.x) - f64::from(track.start.x)).hypot(f64::from(track.end.y) - f64::from(track.start.y))),
            _ => None,
        })
        .sum()
}

fn routed(board: &Board, layer: PcbLayerId) -> bool {
    track_length(board, |on| on == layer) > ROUTED_SHARE * track_length(board, |_| true)
}


fn holds_both_outer_layers(stack: &[PcbLayerId], planes: &[PcbLayerId]) -> bool {
    planes.contains(&stack[1]) && planes.contains(&stack[stack.len() - 2])
}

pub fn planes(board: &Board) -> Vec<PcbLayerId> {
    let stack = copper(board);
    if stack.len() <= 2 {
        let poured: Vec<PcbLayerId> = stack.iter().copied().filter(|layer| covering(board, *layer)).collect();
        return if poured.len() == 1 { poured } else { Vec::new() };
    }
    let inner = &stack[1..stack.len() - 1];
    let free = |layer: &PcbLayerId| !routed(board, *layer);
    let typed_anywhere = typed_power_layers(board);
    let typed: Vec<PcbLayerId> = inner.iter().copied().filter(|layer| typed_anywhere.contains(layer)).collect();
    if !typed.is_empty() {
        return typed;
    }
    let poured: Vec<PcbLayerId> = inner.iter().copied().filter(|layer| covering(board, *layer) && free(layer)).collect();
    Some(poured)
        .filter(|candidate| holds_both_outer_layers(&stack, candidate))
        .unwrap_or_else(|| default_planes(stack.len()).into_iter().map(|index| stack[index]).filter(|layer| free(layer) || covering(board, *layer)).collect())
}

pub fn pours_on_signal_layers(board: &Board, planes: &[PcbLayerId]) -> Vec<PcbLayerId> {
    copper(board).into_iter().filter(|layer| !planes.contains(layer) && covering(board, *layer)).collect()
}

fn lie_between(stack: &[PcbLayerId], from: usize, to: usize, signal: usize) -> String {
    let names: Vec<String> = (from + 1..to).filter(|&at| at != signal).map(|at| stack[at].name()).collect();
    match names.len() {
        1 => format!("{} lies", names[0]),
        2..=3 => format!("{} lie", names.join(", ")),
        count => format!("{count} other copper layers lie"),
    }
}

fn named_planes(board: &Board, args: &Args) -> Result<Vec<PcbLayerId>, CommandError> {
    let Some(names) = args.opt_texts("planes") else { return Ok(planes(board)) };
    let stack = copper(board);
    names
        .iter()
        .map(|name| PcbLayerId::name_to_layer(name).filter(|layer| stack.contains(layer)).ok_or_else(|| CommandError::argument("planes", format!("{name} is not a copper layer of the board"))))
        .collect()
}

fn profile_name(ohms: f64, differential: bool) -> String {
    let ohms = if ohms.fract() == 0.0 { format!("{}", ohms as i64) } else { format!("{ohms}") };
    if differential { format!("{ohms} ohm differential") } else { format!("{ohms} ohm") }
}

fn own_width(class: &NetClass, differential: bool) -> Option<f64> {
    if class.name == netclass::DEFAULT {
        return None;
    }
    if differential { class.diff_pair_width } else { class.track_width }
}

pub fn layer_rows(board: &Board, planes: &[PcbLayerId], ohms: f64, gap: Option<i32>, minimum: i32) -> (Vec<Value>, Vec<Value>) {
    let stack = copper(board);
    let typed = !typed_power_layers(board).is_empty();
    let reference: Vec<bool> = stack.iter().map(|layer| planes.contains(layer) || !typed && covering(board, *layer)).collect();
    let (mut rows, mut skipped) = (Vec::new(), Vec::new());
    for (index, &signal) in stack.iter().enumerate() {
        if planes.contains(&signal) {
            continue;
        }
        let above = (0..index).rev().find(|&at| reference[at]);
        let below = (index + 1..stack.len()).find(|&at| reference[at]);
        let last = stack.len() - 1;
        let reached = match (index, above, below) {
            (0, _, Some(1)) => Ok((None, Some(stack[1]))),
            (0, _, Some(plane)) => Err(format!("{} between it and its nearest reference {}, and a width solved through other copper would not hold", lie_between(&stack, 0, plane, 0), stack[plane].name())),
            (at, Some(plane), _) if at == last && plane + 1 == last => Ok((Some(stack[plane]), None)),
            (at, Some(plane), _) if at == last => Err(format!("{} between it and its nearest reference {}, and a width solved through other copper would not hold", lie_between(&stack, plane, last, last), stack[plane].name())),
            (0, _, None) => Err("no plane on the board side of it".to_owned()),
            (at, None, _) if at == last => Err("no plane on the board side of it".to_owned()),
            (_, Some(top), Some(bottom)) if bottom - top <= 3 => Ok((Some(stack[top]), Some(stack[bottom]))),
            (_, Some(top), Some(bottom)) => Err(format!("{} between its references {} and {}; a stripline holds one other signal layer at most", lie_between(&stack, top, bottom, index), stack[top].name(), stack[bottom].name())),
            _ => Err("an inner layer needs a plane above and below it".to_owned()),
        };
        let (top, bottom) = match reached {
            Ok(references) => references,
            Err(reason) => {
                skipped.push(json!({ "layer": signal.name(), "reason": reason }));
                continue;
            }
        };
        let names = (top.map(PcbLayerId::name), bottom.map(PcbLayerId::name));
        match solved_width(board, signal, names.0.as_deref(), names.1.as_deref(), ohms, gap) {
            Ok((width, _)) if width < minimum => skipped.push(json!({
                "layer": signal.name(),
                "width": width,
                "reason": format!(
                    "{} mm is under the board's minimum track width {} mm, and KiCad's rule for the profile (at least the minimum, at most this width) would flag every track; lower the minimum in Board Setup to route it",
                    f64::from(width) / 1e6,
                    f64::from(minimum) / 1e6
                ),
            })),
            Ok((width, delay)) => {
                rows.push(json!({
                "signal_layer": signal.name(),
                "top_reference_layer": top.unwrap_or(UNDEFINED_LAYER).name(),
                "bottom_reference_layer": bottom.unwrap_or(UNDEFINED_LAYER).name(),
                "width": width,
                "diff_pair_gap": gap.unwrap_or(0),
                "delay": delay,
                }));
            }
            Err(error) => skipped.push(json!({ "layer": signal.name(), "reason": error.to_string() })),
        }
    }
    (rows, skipped)
}

fn set(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let targets = targets(args)?;
    let board = commit.design().board.as_ref().map(|(_, board)| board.clone()).ok_or_else(|| CommandError::Refused("the project has no board".to_string()))?;
    let planes = named_planes(&board, args)?;
    let project = commit.project_file()?;
    let classes = project.net_settings().classes;
    let minimum = BoardDesignSettings::load(Some(project), &board).track_min_width;
    let mut profiles = Vec::new();
    let mut report = Vec::new();
    let mut bind: Vec<(String, String)> = Vec::new();
    for target in &targets {
        let class = classes.iter().find(|class| class.name == target.netclass).ok_or_else(|| {
            let names: Vec<&str> = classes.iter().map(|class| class.name.as_str()).collect();
            CommandError::argument("targets", format!("the project has no net class {:?}; its classes are {}", target.netclass, names.join(", ")))
        })?;
        let gap = target.gap.map(|gap| if gap > 0 { gap } else { class.diff_pair_gap.map_or(DEFAULT_GAP, |mm| (mm * 1e6).round() as i32) });
        let name = profile_name(target.ohms, gap.is_some());
        let (rows, skipped) = layer_rows(&board, &planes, target.ohms, gap, minimum);
        if rows.is_empty() {
            let reasons: Vec<String> = skipped.iter().map(|row| format!("{}: {}", row["layer"].as_str().unwrap_or_default(), row["reason"].as_str().unwrap_or_default())).collect();
            let fix = if typed_power_layers(&board).is_empty() { ". Type the board's plane layers power in Board Setup > Board Editor Layers, or name them in planes" } else { "" };
            return Err(CommandError::Refused(format!("no signal layer of the board can hold {name}{fix}:\n  {}", reasons.join("\n  "))));
        }
        let kept = own_width(class, gap.is_some());
        if kept.is_none() {
            bind.push((class.name.clone(), name.clone()));
        }
        report.push(json!({ "netclass": class.name, "profile": name, "layers": rows, "skipped": skipped, "kept_own_width_mm": kept }));
        profiles.retain(|profile: &Value| profile["profile_name"] != name.as_str());
        profiles.push(json!({
            "profile_name": name,
            "type": i32::from(gap.is_some()),
            "target_impedance": target.ohms,
            "enable_time_domain_tuning": false,
            "layer_entries": rows,
            "via_prop_delay": 0,
            "via_overrides": [],
        }));
    }
    commit.edit_project(|file| {
        let mut all = match file.get(PROFILES) {
            Some(Value::Array(existing)) => existing.clone(),
            _ => Vec::new(),
        };
        all.retain(|existing| !profiles.iter().any(|profile| profile["profile_name"] == existing["profile_name"]));
        all.extend(profiles);
        if file.get("tuning_profiles.meta").is_none() {
            file.set("tuning_profiles.meta", json!({ "version": 0 }));
        }
        file.set(PROFILES, Value::Array(all));
        if let Some(Value::Array(classes)) = file.get("net_settings.classes").cloned() {
            let classes = classes
                .into_iter()
                .map(|mut class| {
                    let profile = bind.iter().find(|(name, _)| class.get("name").and_then(Value::as_str) == Some(name.as_str())).map(|(_, profile)| profile.clone());
                    if let (Some(profile), Value::Object(fields)) = (profile, &mut class) {
                        fields.insert("tuning_profile".to_string(), Value::String(profile));
                    }
                    class
                })
                .collect();
            file.set("net_settings.classes", Value::Array(classes));
        }
        Ok(())
    })?;
    let unpoured: Vec<String> = planes.iter().filter(|layer| !covering(&board, **layer)).map(|layer| layer.name()).collect();
    let stranded: Vec<String> = pours_on_signal_layers(&board, &planes).into_iter().map(|layer| layer.name()).collect();
    commit.output(json!({ "planes": planes.iter().map(|layer| layer.name()).collect::<Vec<_>>(), "planes_without_zone": unpoured, "pours_on_signal_layers": stranded, "targets": report }));
    Ok(())
}

#[cfg(test)]
#[path = "impedance_targets_tests.rs"]
mod tests;
