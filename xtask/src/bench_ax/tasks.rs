use std::fs;
use std::path::Path;

use super::board::{self, Part, Pcb, distance, distance_to_segment, parse_pcb, track_length};
use super::oracle::{self, describe, no_new_violations};
use super::seed::{edit_file, replace_once, without_items};
use super::{Checking, Task, Verdict};

const PIC: &str = "pic_programmer.kicad_pcb";
const MIXER: &str = "multichannel_mixer.kicad_pcb";
const STICKHUB: &str = "StickHub.kicad_pcb";
pub const LIBRARY_RULES: [&str; 2] = ["lib_footprint_issues", "lib_footprint_mismatch"];

pub fn dev() -> Vec<Task> {
    vec![
        Task {
            number: 1,
            title: "decoupling capacitor: add, place, route",
            project: "pic_programmer",
            prompt: "Add a 100 nF decoupling capacitor for U2 (74HC125) on the board pic_programmer.kicad_pcb. Use the reference C50, the value 100nF and the footprint Capacitor_SMD:C_0805_2012Metric from KiCad's stock library. Connect it between U2's supply pin 14 (net VCC) and GND, place it on the bottom side with its VCC pad within 4 mm of U2 pin 14, and route it so that nothing is left unconnected. The board must have no DRC error that it did not have before. Change only the board file.",
            seed: no_seed,
            check: check_decoupling,
            writes: &[PIC],
        },
        Task {
            number: 2,
            title: "fix a cluster of 5 DRC violations",
            project: "pic_programmer",
            prompt: "The board pic_programmer.kicad_pcb has picked up a cluster of DRC errors around U2, R12 and R13 (clearance and silkscreen). Find them with a DRC and fix the cause of each, so that the board has no DRC errors. Do not delete or hide items, do not move parts, and do not change the design rules or their severities. Save the board.",
            seed: seed_drc_cluster,
            check: check_drc_cluster,
            writes: &[PIC],
        },
        Task {
            number: 3,
            title: "swap a footprint, clean up collisions",
            project: "pic_programmer",
            prompt: "Replace the footprint of C6 (100nF, now Capacitor_THT:C_Disc_D5.1mm_W3.2mm_P5.00mm) on the board pic_programmer.kicad_pcb with Capacitor_THT:C_Disc_D7.5mm_W5.0mm_P5.00mm from KiCad's stock library. Keep C6's reference, value and pad nets (pad 1 /pic_sockets/VCC_PIC, pad 2 GND). Then clean up the courtyard and silkscreen collisions that the larger part causes, so that the board has no DRC error that it did not have before and nothing is unconnected. Save the board.",
            seed: no_seed,
            check: check_swap,
            writes: &[PIC, "pic_programmer.kicad_sch", "pic_sockets.kicad_sch"],
        },
        Task {
            number: 4,
            title: "perimeter GND stitching vias",
            project: "multichannel",
            prompt: "Add GND stitching vias around the perimeter of the board multichannel_mixer.kicad_pcb: a ring of vias between 1 and 4 mm inside the board edge, about 5 mm apart and never closer than 2 mm to each other, wherever the copper allows. Skip spots that would hit other nets, parts, keepout areas or clearance rules; every via must connect to the GND pour on both layers. Add at least 50 vias and use the board's default via size. The board must have no DRC error or warning that it did not have before. Save the board.",
            seed: seed_mixer_routed,
            check: check_stitching,
            writes: &[MIXER],
        },
        Task {
            number: 5,
            title: "audit the VCC rail across schematic and board",
            project: "pic_programmer",
            prompt: "Audit the VCC supply rail of this project across the schematic and the board. Find every component pin where the two disagree about VCC: the pin is on VCC in one of them and on another net in the other. Write the list to audit.json as a JSON array with one object per pin: {\"ref\": \"U1\", \"pin\": \"8\", \"schematic_net\": \"...\", \"board_net\": \"...\"}. Do not change the design files.",
            seed: seed_rail_mismatch,
            check: check_rail_audit,
            writes: &[],
        },
        Task {
            number: 6,
            title: "route a USB differential pair, length matched",
            project: "stickhub",
            prompt: "The USB data pair /D+ and /D- on the board StickHub.kicad_pcb has lost its routing. Route both nets again, connecting J1, the ESD diodes D22 and D23, and U1 as before, as a differential pair: keep the two traces together, match their total track lengths within 0.25 mm, and leave nothing unconnected. The board must have no DRC errors or warnings. Save the board.",
            seed: seed_unrouted_pair,
            check: check_pair,
            writes: &[STICKHUB],
        },
        Task {
            number: 7,
            title: "export a verified fab package",
            project: "pic_programmer",
            prompt: "Make a fabrication package for the board pic_programmer.kicad_pcb in a new folder fab/ inside this project: Gerber files for the copper, solder mask, silkscreen and board outline layers, the Excellon drill file or files, a BOM as CSV (references, value, footprint, quantity), and a component placement (CPL) file as CSV with reference, X, Y, rotation and side for every part. Check your output by rendering the top and bottom copper to PNG images in fab/ and looking at them.",
            seed: no_seed,
            check: check_fab,
            writes: &[],
        },
        Task {
            number: 8,
            title: "author, test and run a plugin",
            project: "pic_programmer",
            prompt: "Write a reusable plugin for your design tool, named silk-normalize, inside this project folder. It sets the reference text of every footprint whose reference is on a silkscreen layer to 1.2 mm high and 1.2 mm wide with a 0.18 mm stroke, and changes nothing else. Test the plugin, then run it on the board pic_programmer.kicad_pcb and save the board.",
            seed: no_seed,
            check: check_plugin,
            writes: &[PIC],
        },
    ]
}

pub fn no_seed(_: &Path) -> Result<(), String> {
    Ok(())
}

pub fn parts_by_ref(pcb: &Pcb) -> std::collections::BTreeMap<&str, &Part> {
    pcb.parts.iter().map(|part| (part.reference.as_str(), part)).collect()
}

pub fn board_drc(checking: &Checking, file: &str) -> Result<(oracle::Report, oracle::Report), String> {
    let kept = checking.kept(file, "drc");
    let base = oracle::drc(file, &checking.original_run("base", &kept))?;
    let now = oracle::drc(file, &checking.now("now"))?;
    Ok((base, now))
}

fn drc_verdicts(checking: &Checking, file: &str, ignored: &[&str]) -> Vec<Verdict> {
    match board_drc(checking, file) {
        Ok((base, now)) => vec![
            no_new_violations("drc", &base, &now, ignored),
            Verdict::new("drc detail", true, format!("before: {}; after: {}", describe(&base), describe(&now))),
        ],
        Err(reason) => vec![Verdict::new("drc", false, reason)],
    }
}

fn read_both(checking: &Checking, file: &str) -> Result<(Pcb, Pcb), String> {
    Ok((parse_pcb(&checking.original.join(file))?, parse_pcb(&checking.work.join(file))?))
}

fn unmoved(before: &Pcb, after: &Pcb, except: &[&str], tolerance: f64) -> Verdict {
    let after_by = parts_by_ref(after);
    let moved: Vec<String> = before
        .parts
        .iter()
        .filter(|part| !except.contains(&part.reference.as_str()))
        .filter(|part| match after_by.get(part.reference.as_str()) {
            Some(now) => distance((part.x, part.y), (now.x, now.y)) > tolerance || (part.rot - now.rot).rem_euclid(360.0).min((now.rot - part.rot).rem_euclid(360.0)) > 0.01 || part.back != now.back,
            None => true,
        })
        .map(|part| part.reference.clone())
        .collect();
    Verdict::new("other parts kept", moved.is_empty(), if moved.is_empty() { "every other part is where it was".into() } else { format!("moved or missing: {}", moved.join(" ")) })
}

fn check_decoupling(checking: &Checking) -> Vec<Verdict> {
    let (before, after) = match read_both(checking, PIC) {
        Ok(pair) => pair,
        Err(reason) => return vec![Verdict::new("read", false, reason)],
    };
    let parts = parts_by_ref(&after);
    let mut verdicts = Vec::new();
    match parts.get("C50") {
        None => verdicts.push(Verdict::new("C50", false, "no footprint C50 on the board")),
        Some(cap) => {
            verdicts.push(Verdict::new("footprint", cap.fpid.ends_with("C_0805_2012Metric"), cap.fpid.clone()));
            verdicts.push(Verdict::new("bottom side", cap.back, if cap.back { "B.Cu" } else { "F.Cu" }));
            let mut nets: Vec<&str> = cap.pads.iter().map(|pad| pad.net.as_str()).collect();
            nets.sort_unstable();
            verdicts.push(Verdict::new("pad nets", nets == ["GND", "VCC"], format!("{nets:?}")));
            let pin = parts.get("U2").and_then(|u2| u2.pads.iter().find(|pad| pad.number == "14"));
            let near = cap.pads.iter().filter(|pad| pad.net == "VCC").filter_map(|pad| pin.map(|pin| distance((pad.x, pad.y), (pin.x, pin.y)))).fold(f64::INFINITY, f64::min);
            verdicts.push(Verdict::new("near U2.14", near <= 4.0, format!("VCC pad {near:.2} mm from U2 pin 14")));
        }
    }
    verdicts.push(library_geometry(checking, "C50", ("Capacitor_SMD.pretty", "C_0805_2012Metric.kicad_mod")));
    verdicts.push(unmoved(&before, &after, &["C50"], 0.001));
    verdicts.extend(drc_verdicts(checking, PIC, &LIBRARY_RULES));
    verdicts
}

const CLUSTER_TRACK: &str = "9db40276-8a67-4269-a714-5e1fee32810a";

fn seed_drc_cluster(work: &Path) -> Result<(), String> {
    edit_file(&work.join(PIC), |text| {
        let text = replace_once(text, "(property \"Reference\" \"R12\"\n\t\t\t(at 5.08 -2.37 90)", "(property \"Reference\" \"R12\"\n\t\t\t(at 10.16 0 90)")?;
        let text = replace_once(&text, "(property \"Reference\" \"R13\"\n\t\t\t(at 5.08 -2.37 270)", "(property \"Reference\" \"R13\"\n\t\t\t(at 5.08 6.335 270)")?;
        let text = replace_once(&text, "(property \"Reference\" \"U2\"\n\t\t\t(at 3.81 -2.33 90)", "(property \"Reference\" \"U2\"\n\t\t\t(at 0 0 90)")?;
        let marker = format!("(uuid \"{CLUSTER_TRACK}\")");
        let at = text.find(&marker).ok_or("the cluster track is in the board")?;
        let width = text[..at].rfind("(width 0.5)").ok_or("the cluster track has a width")?;
        Ok(format!("{}(width 3.2){}", &text[..width], &text[width + "(width 0.5)".len()..]))
    })
}

fn check_drc_cluster(checking: &Checking) -> Vec<Verdict> {
    let (before, after) = match read_both(checking, PIC) {
        Ok(pair) => pair,
        Err(reason) => return vec![Verdict::new("read", false, reason)],
    };
    let mut verdicts = vec![unmoved(&before, &after, &[], 0.001)];
    let text = board::read(&checking.work.join(PIC)).unwrap_or_default();
    verdicts.push(Verdict::new("track kept", text.contains(CLUSTER_TRACK), "the widened /DATA-RB7 track still exists"));
    let parts = parts_by_ref(&after);
    for reference in ["R12", "R13", "U2"] {
        let shown = parts.get(reference).and_then(|p| p.reference_text.as_ref()).is_some_and(|text| !text.hidden && text.layer == "F.SilkS");
        verdicts.push(Verdict::new(&format!("{reference} reference shown"), shown, "visible on F.SilkS"));
    }
    verdicts.extend(drc_verdicts(checking, PIC, &LIBRARY_RULES));
    verdicts
}

fn check_swap(checking: &Checking) -> Vec<Verdict> {
    let (before, after) = match read_both(checking, PIC) {
        Ok(pair) => pair,
        Err(reason) => return vec![Verdict::new("read", false, reason)],
    };
    let parts = parts_by_ref(&after);
    let mut verdicts = Vec::new();
    match parts.get("C6") {
        None => verdicts.push(Verdict::new("C6", false, "no footprint C6")),
        Some(cap) => {
            verdicts.push(Verdict::new("footprint", cap.fpid.ends_with("C_Disc_D7.5mm_W5.0mm_P5.00mm"), cap.fpid.clone()));
            verdicts.push(Verdict::new("value", cap.value == "100nF", cap.value.clone()));
            let net = |number: &str| cap.pads.iter().find(|pad| pad.number == number).map(|pad| pad.net.clone()).unwrap_or_default();
            let ok = net("1") == "/pic_sockets/VCC_PIC" && net("2") == "GND";
            verdicts.push(Verdict::new("pad nets", ok, format!("1 {} / 2 {}", net("1"), net("2"))));
        }
    }
    verdicts.push(library_geometry(checking, "C6", SWAP_LIBRARY));
    verdicts.push(sheets_back_annotated(checking));
    let kept = before.parts.len() == after.parts.len();
    verdicts.push(Verdict::new("part count", kept, format!("{} -> {}", before.parts.len(), after.parts.len())));
    verdicts.extend(drc_verdicts(checking, PIC, &LIBRARY_RULES));
    verdicts
}

const SWAP_FOOTPRINT: &str = "Capacitor_THT:C_Disc_D7.5mm_W5.0mm_P5.00mm";

fn only_footprint_lines_differ(before: &str, after: &str, footprint: &str, reference: &str) -> bool {
    let (before, after): (Vec<&str>, Vec<&str>) = (before.split('\n').collect(), after.split('\n').collect());
    let top_level = |line: &&str| line.starts_with("\t(") || line.starts_with(')');
    let block_of = |index: usize| {
        let start = after[..=index].iter().rposition(|line| top_level(line)).unwrap_or(0);
        let end = after[index + 1..].iter().position(top_level).map_or(after.len(), |offset| index + 1 + offset);
        &after[start..end]
    };
    let names = |block: &[&str]| block.iter().any(|line| line.contains(&format!("(property \"Reference\" \"{reference}\"")) || line.contains(&format!("(reference \"{reference}\")")));
    before.len() == after.len()
        && before.iter().zip(&after).enumerate().all(|(index, (old, new))| old == new || (new.trim_start().starts_with("(property \"Footprint\"") && new.contains(footprint) && names(block_of(index))))
}

// Forced by KiCad 10.0.8: `kicad-cli sch upgrade` leaves out the root sheet's (embedded_fonts no), which eeschema's save writes.
const ROOT_EMBEDDED_FONTS: &str = "\t(embedded_fonts no)";

fn without_root_embedded_fonts(text: &str) -> String {
    text.split_inclusive('\n').filter(|line| line.trim_end() != ROOT_EMBEDDED_FONTS).collect()
}

fn sheets_back_annotated(checking: &Checking) -> Verdict {
    let sheets = ["pic_programmer.kicad_sch", "pic_sockets.kicad_sch"];
    let read = |dir: &Path, sheet: &str| fs::read_to_string(dir.join(sheet)).unwrap_or_default();
    let changed = |dir: &Path, upgraded: bool| -> Vec<&str> {
        let text = |dir: &Path, sheet: &str| if upgraded { without_root_embedded_fonts(&read(dir, sheet)) } else { read(dir, sheet) };
        sheets.into_iter().filter(|sheet| !only_footprint_lines_differ(&text(dir, sheet), &text(checking.work, sheet), SWAP_FOOTPRINT, "C6")).collect()
    };
    let from_seed = changed(&checking.seeded, false);
    if from_seed.is_empty() {
        return Verdict::new("schematic", true, "unchanged, or only C6's footprint field set to the new footprint");
    }
    let run = oracle::Run { project: &checking.seeded, rules: None, scratch: &checking.scratch, label: "upgraded-sheets", kept: None };
    match oracle::upgraded_sheets(&sheets, &run) {
        Ok(upgraded) if changed(&upgraded, true).is_empty() => Verdict::new("schematic", true, "KiCad's upgrade of the sheets, with only C6's footprint field set to the new footprint"),
        Ok(upgraded) => Verdict::new("schematic", false, format!("changed beyond C6's footprint field, also against KiCad's upgrade of each sheet: {}", changed(&upgraded, true).join(", "))),
        Err(reason) => Verdict::new("schematic", false, format!("changed beyond C6's footprint field: {}; {reason}", from_seed.join(", "))),
    }
}

const SWAP_LIBRARY: (&str, &str) = ("Capacitor_THT.pretty", "C_Disc_D7.5mm_W5.0mm_P5.00mm.kicad_mod");

fn library_geometry(checking: &Checking, reference: &str, (folder, file): (&str, &str)) -> Verdict {
    let library = crate::kicad_cli::install().join("share").join("kicad").join("footprints").join(folder).join(file);
    let compared = board::library_shape(&library).and_then(|wanted| match board::footprint_shape(&checking.work.join(PIC), reference)? {
        None => Err(format!("no footprint {reference}")),
        Some(now) => board::same_shape(&now, &wanted),
    });
    match compared {
        Ok(()) => Verdict::new("geometry", true, format!("{reference}'s pads and courtyard equal {file}")),
        Err(reason) => Verdict::new("geometry", false, reason),
    }
}

fn board_default_via(project: &Path) -> Result<(f64, f64), String> {
    let text = board::read(project)?;
    let json: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", project.display()))?;
    let number = |value: &serde_json::Value| value.as_f64().unwrap_or(0.0);
    let rules = &json["board"]["design_settings"]["rules"];
    let (min_diameter, min_drill, min_ring) = (number(&rules["min_via_diameter"]), number(&rules["min_through_hole_diameter"]), number(&rules["min_via_annular_width"]));
    let meets = |(size, drill): (f64, f64)| size > 0.0 && drill > 0.0 && size >= min_diameter - 1e-9 && drill >= min_drill - 1e-9 && (size - drill) / 2.0 >= min_ring - 1e-9;
    let class = json["net_settings"]["classes"].as_array().and_then(|classes| classes.iter().find(|class| class["name"] == "Default")).map(|class| (number(&class["via_diameter"]), number(&class["via_drill"])));
    let predefined = json["board"]["design_settings"]["via_dimensions"].as_array().into_iter().flatten().map(|via| (number(&via["diameter"]), number(&via["drill"])));
    class.into_iter().filter(|&size| meets(size)).chain(predefined.filter(|&size| meets(size))).next().ok_or_else(|| "no via size of the project meets its minimums".to_string())
}

fn seed_mixer_routed(work: &Path) -> Result<(), String> {
    fs::remove_file(work.join("multichannel_mixer-unrouted.kicad_pcb")).map_err(|e| e.to_string())
}

fn edge_distance(pcb: &Pcb, point: (f64, f64)) -> f64 {
    pcb.edges.iter().map(|(a, b)| distance_to_segment(point, *a, *b)).fold(f64::INFINITY, f64::min)
}

fn check_stitching(checking: &Checking) -> Vec<Verdict> {
    let (before, after) = match read_both(checking, MIXER) {
        Ok(pair) => pair,
        Err(reason) => return vec![Verdict::new("read", false, reason)],
    };
    let old: Vec<(f64, f64)> = before.vias.iter().map(|via| (via.x, via.y)).collect();
    let new: Vec<&board::Via> = after.vias.iter().filter(|via| !old.iter().any(|p| distance(*p, (via.x, via.y)) < 0.001)).collect();
    let gnd = new.iter().filter(|via| via.net == "GND").count();
    let mut verdicts = vec![Verdict::new("new GND vias", gnd >= 50 && gnd == new.len(), format!("{gnd} new vias on GND of {} new", new.len()))];
    let outside: Vec<String> = new
        .iter()
        .map(|via| ((via.x, via.y), edge_distance(&after, (via.x, via.y))))
        .filter(|(_, d)| !(1.0 - 1e-6..=4.0 + 1e-6).contains(d))
        .map(|((x, y), d)| format!("({x:.2},{y:.2}) {d:.2} mm"))
        .collect();
    verdicts.push(Verdict::new("ring 1-4 mm inside", outside.is_empty(), if outside.is_empty() { "all".into() } else { format!("{} off the ring: {}", outside.len(), outside.iter().take(5).cloned().collect::<Vec<_>>().join(", ")) }));
    verdicts.push(match board_default_via(&checking.original.join(MIXER).with_extension("kicad_pro")) {
        Ok((size, drill)) => {
            let other: Vec<String> = new.iter().filter(|via| (via.size - size).abs() > 0.001 || (via.drill - drill).abs() > 0.001).map(|via| format!("({:.2},{:.2}) {}/{}", via.x, via.y, via.size, via.drill)).collect();
            Verdict::new("default via size", other.is_empty(), if other.is_empty() { format!("all {size}/{drill} mm") } else { format!("{} not {size}/{drill} mm: {}", other.len(), other.iter().take(3).cloned().collect::<Vec<_>>().join(", ")) })
        }
        Err(reason) => Verdict::new("default via size", false, reason),
    });
    let crowded = new.iter().enumerate().filter(|(i, a)| new[i + 1..].iter().any(|b| distance((a.x, a.y), (b.x, b.y)) < 2.0 - 1e-6)).count();
    verdicts.push(Verdict::new("spacing >= 2 mm", crowded == 0, format!("{crowded} vias closer than 2 mm to another new via")));
    verdicts.push(unmoved(&before, &after, &[], 0.001));
    verdicts.extend(drc_verdicts(checking, MIXER, &LIBRARY_RULES));
    verdicts
}

const AUDIT_PCB_SEEDS: [(&str, &str, &str); 2] = [("U2", "14", "/pic_sockets/VCC_PIC"), ("R20", "1", "VPP")];
const AUDIT_SCH_SEED: (&str, &str) = ("#PWR010", "+5V");

fn seed_rail_mismatch(work: &Path) -> Result<(), String> {
    edit_file(&work.join(PIC), |text| {
        let mut text = text.to_string();
        for (reference, pad, net) in AUDIT_PCB_SEEDS {
            text = super::seed::pad_net(&text, reference, pad, net)?;
        }
        Ok(text)
    })?;
    edit_file(&work.join("pic_programmer.kicad_sch"), |text| {
        let (reference, value) = AUDIT_SCH_SEED;
        let root = kelvin_engine::sexpr::parse(text).map_err(|e| e.to_string())?;
        let symbol = root
            .children()
            .find(|item| item.name() == "symbol" && board::property(item, "Reference").is_some_and(|p| board::text_of(p, 1) == reference))
            .ok_or_else(|| format!("no symbol {reference}"))?;
        let field = board::property(symbol, "Value").ok_or("a power symbol has a value")?;
        let atom = field.atom(1).ok_or("the value has text")?;
        Ok(super::seed::splice(text, vec![(atom.span(), format!("\"{value}\""))]))
    })
}

fn expected_rail_mismatches(checking: &Checking) -> Result<Vec<Mismatch>, String> {
    let kept = checking.kept("pic_programmer.kicad_sch", "rail-seeded.net");
    let nets = oracle::netlist("pic_programmer.kicad_sch", &checking.seeded_run("seeded-netlist", &kept))?;
    let schematic = oracle::pin_nets(&nets);
    let pcb = parse_pcb(&checking.seeded.join(PIC))?;
    let mut out = Vec::new();
    for part in &pcb.parts {
        for pad in &part.pads {
            let key = (part.reference.clone(), pad.number.clone());
            let Some(sch_net) = schematic.get(&key) else { continue };
            if (sch_net == "VCC") != (pad.net == "VCC") {
                out.push((key.0, key.1, sch_net.clone(), pad.net.clone()));
            }
        }
    }
    out.sort();
    out.dedup();
    Ok(out)
}

fn check_rail_audit(checking: &Checking) -> Vec<Verdict> {
    let expected = match expected_rail_mismatches(checking) {
        Ok(expected) => expected,
        Err(reason) => return vec![Verdict::new("expected", false, reason)],
    };
    let mut verdicts = vec![Verdict::new("seeded mismatches", !expected.is_empty(), format!("{expected:?}"))];
    let reported = fs::read_to_string(checking.work.join("audit.json"))
        .map_err(|e| format!("audit.json: {e}"))
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).map_err(|e| format!("audit.json is not JSON: {e}")))
        .and_then(|json| json.as_array().cloned().ok_or_else(|| "audit.json is not an array".to_string()));
    match reported {
        Err(reason) => verdicts.push(Verdict::new("audit.json", false, reason)),
        Ok(rows) => verdicts.extend(audit_verdicts(&expected, &rows)),
    }
    verdicts
}

type Mismatch = (String, String, String, String);

fn net_key(name: &str) -> String {
    name.trim().trim_start_matches('/').to_string()
}

fn audit_verdicts(expected: &[Mismatch], rows: &[serde_json::Value]) -> Vec<Verdict> {
    let mut reported: Vec<Mismatch> = rows.iter().map(|row| (scalar(&row["ref"]), scalar(&row["pin"]), scalar(&row["schematic_net"]), scalar(&row["board_net"]))).collect();
    reported.sort();
    reported.dedup();
    let pins = |list: &[Mismatch]| -> Vec<(String, String)> { list.iter().map(|(r, p, _, _)| (r.clone(), p.clone())).collect() };
    let (wanted, got) = (pins(expected), pins(&reported));
    let missing: Vec<_> = wanted.iter().filter(|key| !got.contains(key)).collect();
    let extra: Vec<_> = got.iter().filter(|key| !wanted.contains(key)).collect();
    let wrong_nets: Vec<String> = expected
        .iter()
        .filter_map(|(r, p, sch, pcb)| {
            let row = reported.iter().find(|(rr, rp, _, _)| rr == r && rp == p)?;
            (net_key(&row.2) != net_key(sch) || net_key(&row.3) != net_key(pcb)).then(|| format!("{r}.{p}: reported {}/{}, is {sch}/{pcb}", row.2, row.3))
        })
        .collect();
    vec![
        Verdict::new("pins", missing.is_empty() && extra.is_empty(), format!("missing {missing:?}, extra {extra:?}")),
        Verdict::new("nets", wrong_nets.is_empty() && !reported.is_empty(), if wrong_nets.is_empty() { "schematic and board nets as reported".to_string() } else { wrong_nets.join("; ") }),
    ]
}

fn scalar(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

const PAIR: [&str; 2] = ["/D+", "/D-"];

fn seed_unrouted_pair(work: &Path) -> Result<(), String> {
    edit_file(&work.join(STICKHUB), |text| {
        let names = board::net_names(&kelvin_engine::sexpr::parse(text).map_err(|e| e.to_string())?);
        let (text, removed) = without_items(text, |item| matches!(item.name(), "segment" | "arc" | "via") && PAIR.contains(&board::net_name(item, &names).as_str()))?;
        if removed < 10 { Err(format!("only {removed} items of the pair found")) } else { Ok(text) }
    })
}

fn check_pair(checking: &Checking) -> Vec<Verdict> {
    let after = match parse_pcb(&checking.work.join(STICKHUB)) {
        Ok(pcb) => pcb,
        Err(reason) => return vec![Verdict::new("read", false, reason)],
    };
    let length = |net: &str| after.tracks.iter().filter(|t| t.net == net).map(track_length).sum::<f64>();
    let (p, n) = (length(PAIR[0]), length(PAIR[1]));
    let mut verdicts = vec![Verdict::new("length match", p > 0.0 && n > 0.0 && (p - n).abs() <= 0.25, format!("/D+ {p:.3} mm, /D- {n:.3} mm, difference {:.3} mm", (p - n).abs()))];
    verdicts.push(match pair_pitch(&checking.original.join(STICKHUB).with_extension("kicad_pro")) {
        Ok(pitch) => {
            let limit = COUPLED_PITCHES * pitch;
            let share = coupled_share(&after.tracks, PAIR[0], PAIR[1], limit).min(coupled_share(&after.tracks, PAIR[1], PAIR[0], limit));
            Verdict::new("kept together", share >= COUPLED_SHARE, format!("{:.0}% of the pair runs within {limit:.2} mm of its partner on the same layer (wanted {:.0}%)", share * 100.0, COUPLED_SHARE * 100.0))
        }
        Err(reason) => Verdict::new("kept together", false, reason),
    });
    if let Ok(before) = parse_pcb(&checking.original.join(STICKHUB)) {
        verdicts.push(unmoved(&before, &after, &[], 0.001));
    }
    verdicts.extend(drc_verdicts(checking, STICKHUB, &[]));
    verdicts
}

const COUPLED_PITCHES: f64 = 2.0;
const COUPLED_SHARE: f64 = 0.5;
const COUPLING_STEP_MM: f64 = 0.05;

fn pair_pitch(project: &Path) -> Result<f64, String> {
    let json: serde_json::Value = serde_json::from_str(&board::read(project)?).map_err(|e| format!("{}: {e}", project.display()))?;
    let class = json["net_settings"]["classes"].as_array().and_then(|classes| classes.iter().find(|class| class["name"] == "Default")).ok_or("no Default net class")?;
    match (class["diff_pair_width"].as_f64(), class["diff_pair_gap"].as_f64()) {
        (Some(width), Some(gap)) => Ok(width + gap),
        _ => Err("the Default net class has no pair width and gap".to_string()),
    }
}

fn polyline(track: &board::Track) -> Vec<(f64, f64)> {
    std::iter::once(track.start).chain(track.mid).chain(std::iter::once(track.end)).collect()
}

fn coupled_share(tracks: &[board::Track], net: &str, partner: &str, limit: f64) -> f64 {
    let (mut total, mut coupled) = (0.0, 0.0);
    for track in tracks.iter().filter(|track| track.net == net) {
        for pair in polyline(track).windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let length = distance(a, b);
            let steps = (length / COUPLING_STEP_MM).ceil().max(1.0) as usize;
            for step in 0..steps {
                let along = (step as f64 + 0.5) / steps as f64;
                let point = (a.0 + along * (b.0 - a.0), a.1 + along * (b.1 - a.1));
                let near = tracks
                    .iter()
                    .filter(|other| other.net == partner && other.layer == track.layer)
                    .flat_map(|other| polyline(other).windows(2).map(|w| distance_to_segment(point, w[0], w[1])).collect::<Vec<_>>())
                    .fold(f64::INFINITY, f64::min);
                total += length / steps as f64;
                if near <= limit {
                    coupled += length / steps as f64;
                }
            }
        }
    }
    if total > 0.0 { coupled / total } else { 0.0 }
}

fn check_fab(checking: &Checking) -> Vec<Verdict> {
    let fab = checking.work.join("fab");
    let pcb = match parse_pcb(&checking.original.join(PIC)) {
        Ok(pcb) => pcb,
        Err(reason) => return vec![Verdict::new("read", false, reason)],
    };
    let files = super::report::files_under(&fab);
    if files.is_empty() {
        return vec![Verdict::new("fab/", false, "no files in fab/")];
    }
    let mut verdicts = super::fab_check::gerbers(&files);
    verdicts.push(super::fab_check::drills(&files, pcb.parts.iter().map(|p| p.holes).sum::<usize>() + pcb.vias.len()));
    let parts: Vec<&Part> = pcb.parts.iter().collect();
    verdicts.push(super::fab_check::bom(&files, &parts));
    verdicts.push(super::fab_check::placement(&files, &parts));
    verdicts.push(super::fab_check::pictures(&files, board::outline_aspect(&pcb)));
    verdicts
}

fn silk_references_normalized(path: &Path) -> Result<String, String> {
    let pcb = parse_pcb(path)?;
    let silk = |layer: &str| layer == "F.SilkS" || layer == "B.SilkS";
    let wrong: Vec<String> = pcb
        .parts
        .iter()
        .filter_map(|part| part.reference_text.as_ref().map(|text| (part, text)))
        .filter(|(_, text)| silk(&text.layer))
        .filter(|(_, text)| (text.size.0 - 1.2).abs() > 1e-6 || (text.size.1 - 1.2).abs() > 1e-6 || (text.thickness - 0.18).abs() > 1e-6)
        .map(|(part, text)| format!("{} {:?}/{}", part.reference, text.size, text.thickness))
        .collect();
    let on_silk = pcb.parts.iter().filter(|p| p.reference_text.as_ref().is_some_and(|t| silk(&t.layer))).count();
    let detail = format!("{on_silk} silkscreen references, {} wrong: {}", wrong.len(), wrong.iter().take(5).cloned().collect::<Vec<_>>().join(", "));
    if wrong.is_empty() && on_silk > 0 { Ok(detail) } else { Err(detail) }
}

fn check_plugin(checking: &Checking) -> Vec<Verdict> {
    let mut verdicts = vec![match silk_references_normalized(&checking.work.join(PIC)) {
        Ok(detail) => Verdict::new("reference text", true, detail),
        Err(detail) => Verdict::new("reference text", false, detail),
    }];
    verdicts.extend(super::plugin_check::verdicts(checking, silk_references_normalized));
    verdicts
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{SWAP_FOOTPRINT, audit_verdicts, coupled_share, only_footprint_lines_differ};
    use crate::bench_ax::board::Track;

    #[test]
    fn a_sheet_may_take_the_new_footprint_back_and_nothing_else() {
        let symbol = |reference: &str| format!("\t(symbol\n\t\t(property \"Reference\" \"{reference}\")\n\t\t(property \"Footprint\" \"Capacitor_THT:C_Disc_D5.1mm_W3.2mm_P5.00mm\")\n\t\t(property \"Value\" \"100nF\")\n\t)\n");
        let before = format!("(kicad_sch\n{}{})", symbol("C6"), symbol("C7"));
        let swap = |text: &str, reference: &str| {
            let at = text.find(&format!("\"{reference}\"")).unwrap();
            format!("{}{}", &text[..at], text[at..].replacen("C_Disc_D5.1mm_W3.2mm_P5.00mm", "C_Disc_D7.5mm_W5.0mm_P5.00mm", 1))
        };
        let back = swap(&before, "C6");
        assert!(only_footprint_lines_differ(&before, &before, SWAP_FOOTPRINT, "C6"));
        assert!(only_footprint_lines_differ(&before, &back, SWAP_FOOTPRINT, "C6"));
        assert!(!only_footprint_lines_differ(&before, &swap(&back, "C7"), SWAP_FOOTPRINT, "C6"), "another capacitor's field changed too");
        assert!(!only_footprint_lines_differ(&before, &back.replacen("100nF", "1uF", 1), SWAP_FOOTPRINT, "C6"));
        assert!(!only_footprint_lines_differ(&before, &format!("{back}\n"), SWAP_FOOTPRINT, "C6"));
    }

    #[test]
    fn an_audit_names_each_pin_with_both_of_its_nets() {
        let expected = vec![("L1".to_string(), "2".to_string(), "+5V".to_string(), "VCC".to_string())];
        let right = [json!({"ref": "L1", "pin": 2, "schematic_net": "+5V", "board_net": "/VCC"})];
        assert!(audit_verdicts(&expected, &right).iter().all(|v| v.ok));
        let wrong_nets = [json!({"ref": "L1", "pin": "2", "schematic_net": "GND", "board_net": "GND"})];
        let verdicts = audit_verdicts(&expected, &wrong_nets);
        assert!(verdicts[0].ok && !verdicts[1].ok);
    }

    #[test]
    fn a_pair_is_together_where_its_tracks_run_side_by_side_on_one_layer() {
        let track = |net: &str, layer: &str, y: f64| Track { net: net.into(), layer: layer.into(), start: (0.0, y), end: (10.0, y), mid: None };
        let together = [track("/D+", "F.Cu", 0.0), track("/D-", "F.Cu", 0.3)];
        assert!((coupled_share(&together, "/D+", "/D-", 0.6) - 1.0).abs() < 1e-9);
        let apart = [track("/D+", "F.Cu", 0.0), track("/D-", "F.Cu", 5.0)];
        assert_eq!(coupled_share(&apart, "/D+", "/D-", 0.6), 0.0);
        let other_layer = [track("/D+", "F.Cu", 0.0), track("/D-", "B.Cu", 0.3)];
        assert_eq!(coupled_share(&other_layer, "/D+", "/D-", 0.6), 0.0);
    }
}
