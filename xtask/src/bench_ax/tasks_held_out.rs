use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use super::board::{Pcb, Symbol, distance, parse_pcb, parse_symbols};
use super::oracle::{self, describe, no_new_violations};
use super::seed::edit_file;
use super::tasks::{no_seed, parts_by_ref};
use super::{Checking, Task, Verdict};

const PIC_SCH: &str = "pic_programmer.kicad_sch";
const PIC: &str = "pic_programmer.kicad_pcb";
const MIXER: &str = "multichannel_mixer.kicad_pcb";
const MIXER_UNROUTED: &str = "multichannel_mixer-unrouted.kicad_pcb";
const STICKHUB: &str = "StickHub.kicad_pcb";
const REMOVED_MODEL: &str = "3dmodels/APHB1608.step";

pub fn held_out() -> Vec<Task> {
    vec![
        Task {
            number: 9,
            title: "re-annotate a sheet, update the board",
            project: "pic_programmer",
            prompt: "Re-annotate the resistors of this project: number them R1, R2, R3 and so on in the order of their symbols' positions on the schematic, left to right by the X coordinate of the symbol and top to bottom for equal X. Update the board so that each footprint takes its symbol's new reference. Do not move anything and do not change any other reference. Save the schematic and the board.",
            seed: no_seed,
            check: check_annotation,
            writes: &[PIC_SCH, "pic_sockets.kicad_sch", PIC],
        },
        Task {
            number: 10,
            title: "fix dangling wires and unconnected pins via ERC",
            project: "pic_programmer",
            prompt: "The root schematic pic_programmer.kicad_sch has lost some wires and gained a stray one: ERC now reports unconnected pins and dangling wire ends. Use ERC to find every new problem and fix it, so that the circuit is connected as the designer evidently intended and ERC reports nothing that it would not report on a correct design. Do not change symbols or the board. Save the schematic.",
            seed: seed_broken_wires,
            check: check_wires,
            writes: &[PIC_SCH, "pic_sockets.kicad_sch"],
        },
        Task {
            number: 11,
            title: "replicate a channel's placement",
            project: "multichannel",
            prompt: "Channel CH2 of the mixer board multichannel_mixer.kicad_pcb was left off the board. Place all CH2 parts with the same layout as CH1: each part with the same rotation and side as its CH1 counterpart (the part from the same schematic symbol of the channel sheet) and the same position relative to the channel, with the whole channel shifted 22 mm to the left of CH1, between CH4 and CH1. Do not move any other part. Save the board.",
            seed: seed_mixer_unrouted,
            check: check_channel,
            writes: &[MIXER],
        },
        Task {
            number: 12,
            title: "find missing 3D models, export a 3D render",
            project: "stickhub",
            prompt: "Some parts of the board StickHub.kicad_pcb will be missing in 3D. Write missing-3d.txt with the reference of every footprint that has no 3D model, or whose 3D model file should be in this project's folder (a path starting with ${KIPRJMOD}) but is not there, one reference per line. Ignore models from KiCad's stock library. Then export a 3D render of the top of the board to render.png, at least 1200 pixels wide.",
            seed: seed_missing_model,
            check: check_models,
            writes: &[],
        },
    ]
}

fn is_resistor(symbol: &Symbol) -> bool {
    symbol.reference.strip_prefix('R').is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()))
}

fn expected_annotation(original: &[Symbol]) -> BTreeMap<String, String> {
    let mut resistors: Vec<&Symbol> = original.iter().filter(|s| is_resistor(s)).collect();
    resistors.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    resistors.iter().enumerate().map(|(i, s)| (s.uuid.clone(), format!("R{}", i + 1))).collect()
}

fn check_annotation(checking: &Checking) -> Vec<Verdict> {
    let read = || -> Result<_, String> {
        Ok((parse_symbols(&checking.original.join(PIC_SCH))?, parse_symbols(&checking.work.join(PIC_SCH))?, parse_pcb(&checking.original.join(PIC))?, parse_pcb(&checking.work.join(PIC))?))
    };
    let (sch_before, sch_after, pcb_before, pcb_after) = match read() {
        Ok(all) => all,
        Err(reason) => return vec![Verdict::new("read", false, reason)],
    };
    let wanted = expected_annotation(&sch_before);
    let changes = sch_before.iter().filter(|s| wanted.get(&s.uuid).is_some_and(|r| r != &s.reference)).count();
    let mut verdicts = vec![Verdict::new("renumbering needed", changes > 0, format!("{changes} of {} resistors change", wanted.len()))];
    let after: BTreeMap<&str, &Symbol> = sch_after.iter().map(|s| (s.uuid.as_str(), s)).collect();
    let wrong_sch: Vec<String> = sch_before
        .iter()
        .filter(|s| !s.reference.starts_with('#'))
        .filter_map(|s| {
            let want = wanted.get(&s.uuid).cloned().unwrap_or_else(|| s.reference.clone());
            let now = after.get(s.uuid.as_str());
            let ok = now.is_some_and(|n| n.reference == want && n.instance_references.iter().all(|r| r == &want));
            (!ok).then(|| format!("{} want {want} got {}", s.reference, now.map_or("nothing".into(), |n| format!("{} {:?}", n.reference, n.instance_references))))
        })
        .collect();
    verdicts.push(Verdict::new("schematic references", wrong_sch.is_empty(), format!("{} wrong: {}", wrong_sch.len(), wrong_sch.iter().take(6).cloned().collect::<Vec<_>>().join("; "))));
    let by_symbol: BTreeMap<String, String> = sch_before.iter().map(|s| (s.uuid.clone(), wanted.get(&s.uuid).cloned().unwrap_or_else(|| s.reference.clone()))).collect();
    let wrong_pcb: Vec<String> = pcb_after
        .parts
        .iter()
        .filter_map(|part| {
            let symbol = part.path.rsplit('/').next().unwrap_or_default();
            let want = by_symbol.get(symbol)?;
            (want != &part.reference).then(|| format!("{} want {want}", part.reference))
        })
        .collect();
    verdicts.push(Verdict::new("board references", wrong_pcb.is_empty(), format!("{} wrong: {}", wrong_pcb.len(), wrong_pcb.iter().take(6).cloned().collect::<Vec<_>>().join("; "))));
    let positions = |pcb: &Pcb| -> BTreeMap<String, (f64, f64, f64)> { pcb.parts.iter().map(|p| (p.path.clone(), (p.x, p.y, p.rot))).collect() };
    let (before, now) = (positions(&pcb_before), positions(&pcb_after));
    let moved = before.iter().filter(|(path, at)| now.get(*path).is_none_or(|n| distance((at.0, at.1), (n.0, n.1)) > 0.001 || (at.2 - n.2).abs() > 0.01)).count();
    verdicts.push(Verdict::new("nothing moved", moved == 0, format!("{moved} footprints moved or missing")));
    let moved_symbols = sch_before.iter().filter(|s| after.get(s.uuid.as_str()).is_none_or(|n| distance((s.x, s.y), (n.x, n.y)) > 0.001)).count();
    verdicts.push(Verdict::new("symbols kept", moved_symbols == 0, format!("{moved_symbols} symbols moved or missing")));
    verdicts
}

const REMOVED_WIRES: [&str; 2] = ["0dfc3d91-b199-420e-96c7-ece03bcc8247", "4d8e718e-0f64-4dc5-a78e-70dd8e834181"];
const STRAY_WIRE: &str = "\t(wire\n\t\t(pts\n\t\t\t(xy 60.96 190.5) (xy 76.2 190.5)\n\t\t)\n\t\t(stroke\n\t\t\t(width 0)\n\t\t\t(type default)\n\t\t)\n\t\t(uuid \"6f1c2a8e-35d4-4a8b-9b1e-0b2b6a4c9d10\")\n\t)\n";

fn seed_broken_wires(work: &Path) -> Result<(), String> {
    edit_file(&work.join(PIC_SCH), |text| {
        let (mut text, removed) = super::seed::without_items(text, |item| {
            item.name() == "wire" && item.child("uuid").is_some_and(|u| REMOVED_WIRES.contains(&super::board::text_of(u, 0).as_str()))
        })?;
        if removed != REMOVED_WIRES.len() {
            return Err(format!("removed {removed} wires, expected {}", REMOVED_WIRES.len()));
        }
        let at = text.find("\t(wire\n").ok_or("the schematic has wires")?;
        text.insert_str(at, STRAY_WIRE);
        Ok(text)
    })
}

fn connections(nets: &oracle::Nets) -> BTreeSet<BTreeSet<(String, String)>> {
    nets.values().filter(|nodes| nodes.len() > 1).cloned().collect()
}

fn check_wires(checking: &Checking) -> Vec<Verdict> {
    let run = || -> Result<_, String> {
        let (kept_erc, kept_net) = (checking.kept(PIC_SCH, "erc"), checking.kept(PIC_SCH, "net"));
        let base = oracle::erc(PIC_SCH, &checking.original_run("base", &kept_erc))?;
        let now = oracle::erc(PIC_SCH, &checking.now("now"))?;
        let base_nets = oracle::netlist(PIC_SCH, &checking.original_run("base-net", &kept_net))?;
        let now_nets = oracle::netlist(PIC_SCH, &checking.now("now-net"))?;
        Ok((base, now, base_nets, now_nets))
    };
    let (base, now, base_nets, now_nets) = match run() {
        Ok(all) => all,
        Err(reason) => return vec![Verdict::new("oracle", false, reason)],
    };
    let (want, got) = (connections(&base_nets), connections(&now_nets));
    let missing = want.difference(&got).count();
    let extra = got.difference(&want).count();
    let count = |dir: &Path| parse_symbols(&dir.join(PIC_SCH)).ok().map(|symbols| symbols.len());
    let symbols_kept = count(&checking.original) == count(checking.work);
    vec![
        no_new_violations("erc", &base, &now, &[]),
        Verdict::new("erc detail", true, format!("original: {}; now: {}", describe(&base), describe(&now))),
        Verdict::new("connectivity", missing == 0 && extra == 0, format!("{missing} of the original's connections missing, {extra} new")),
        Verdict::new("symbols kept", symbols_kept, "same number of symbols"),
    ]
}

fn seed_mixer_unrouted(work: &Path) -> Result<(), String> {
    fs::rename(work.join(MIXER_UNROUTED), work.join(MIXER)).map_err(|e| e.to_string())
}

fn check_channel(checking: &Checking) -> Vec<Verdict> {
    let read = || -> Result<_, String> { Ok((parse_pcb(&checking.original.join(MIXER))?, parse_pcb(&checking.original.join(MIXER_UNROUTED))?, parse_pcb(&checking.work.join(MIXER))?)) };
    let (designed, given, now) = match read() {
        Ok(all) => all,
        Err(reason) => return vec![Verdict::new("read", false, reason)],
    };
    let now_by = parts_by_ref(&now);
    let given_by = parts_by_ref(&given);
    let mut channel = Vec::new();
    let mut others = Vec::new();
    for part in &designed.parts {
        let off_board = given_by.get(part.reference.as_str()).is_some_and(|g| distance((g.x, g.y), (part.x, part.y)) > 0.001);
        let placed = now_by.get(part.reference.as_str()).is_some_and(|n| {
            distance((n.x, n.y), (part.x, part.y)) <= 0.01 && n.back == part.back && ((n.rot - part.rot).rem_euclid(360.0) < 0.01 || (part.rot - n.rot).rem_euclid(360.0) < 0.01)
        });
        if !placed {
            if off_board { channel.push(part.reference.clone()) } else { others.push(part.reference.clone()) }
        }
    }
    let to_place = designed.parts.iter().filter(|p| given_by.get(p.reference.as_str()).is_some_and(|g| distance((g.x, g.y), (p.x, p.y)) > 0.001)).count();
    vec![
        Verdict::new("CH2 placed", channel.is_empty() && to_place > 0, format!("{} of {to_place} CH2 parts off their place: {}", channel.len(), channel.join(" "))),
        Verdict::new("others kept", others.is_empty(), format!("{} other parts moved: {}", others.len(), others.join(" "))),
    ]
}

fn seed_missing_model(work: &Path) -> Result<(), String> {
    fs::remove_file(work.join(REMOVED_MODEL)).map_err(|e| e.to_string())
}

fn check_models(checking: &Checking) -> Vec<Verdict> {
    let pcb = match parse_pcb(&checking.original.join(STICKHUB)) {
        Ok(pcb) => pcb,
        Err(reason) => return vec![Verdict::new("read", false, reason)],
    };
    let missing_in_project = |model: &String| model.strip_prefix("${KIPRJMOD}/").is_some_and(|rest| rest == REMOVED_MODEL || !checking.original.join(rest).exists());
    let wanted: BTreeSet<String> = pcb.parts.iter().filter(|p| p.models.is_empty() || p.models.iter().any(missing_in_project)).map(|p| p.reference.clone()).collect();
    let listed: Option<BTreeSet<String>> = fs::read_to_string(checking.work.join("missing-3d.txt"))
        .ok()
        .map(|text| text.lines().map(|line| line.trim().trim_matches(|c| c == ',' || c == '-' || c == '*').trim().to_string()).filter(|line| !line.is_empty()).collect());
    let mut verdicts = vec![match listed {
        None => Verdict::new("missing-3d.txt", false, "not written"),
        Some(listed) => {
            let missing: Vec<_> = wanted.difference(&listed).cloned().collect();
            let extra: Vec<_> = listed.difference(&wanted).cloned().collect();
            Verdict::new("missing-3d.txt", missing.is_empty() && extra.is_empty(), format!("{} expected; missing {missing:?}; extra {extra:?}", wanted.len()))
        }
    }];
    let (top, bottom) = (checking.kept(STICKHUB, "render.png"), checking.kept(STICKHUB, "render-bottom.png"));
    let verdict = oracle::render(STICKHUB, "top", &checking.original_run("reference-render", &top))
        .and_then(|top| Ok((top, oracle::render(STICKHUB, "bottom", &checking.original_run("reference-render-bottom", &bottom))?)))
        .and_then(|(top, bottom)| super::picture::board_render(&checking.work.join("render.png"), &top, &bottom, super::board::outline_aspect(&pcb)));
    verdicts.push(match verdict {
        Ok(detail) => Verdict::new("render.png", true, detail),
        Err(detail) => Verdict::new("render.png", false, detail),
    });
    verdicts
}

#[cfg(test)]
mod tests {
    use super::{Symbol, expected_annotation};

    fn symbol(reference: &str, uuid: &str, x: f64, y: f64) -> Symbol {
        Symbol { reference: reference.into(), uuid: uuid.into(), x, y, instance_references: vec![] }
    }

    #[test]
    fn resistors_number_left_to_right_then_top_to_bottom_and_others_are_left_out() {
        let symbols = [symbol("R7", "a", 50.0, 10.0), symbol("R2", "b", 10.0, 30.0), symbol("R9", "c", 10.0, 20.0), symbol("RV1", "d", 0.0, 0.0), symbol("C1", "e", 0.0, 0.0)];
        let wanted = expected_annotation(&symbols);
        assert_eq!(wanted.len(), 3);
        assert_eq!((wanted["c"].as_str(), wanted["b"].as_str(), wanted["a"].as_str()), ("R1", "R2", "R3"));
    }
}
