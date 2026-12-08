use super::*;

fn project() -> PathBuf {
    let board = copied("pic_programmer", "pic_programmer");
    let source = PathBuf::from(std::env::var("KELVIN_REF").expect("KELVIN_REF is set")).join("kicad/demos/pic_programmer");
    for sheet in ["pic_programmer.kicad_sch", "pic_sockets.kicad_sch"] {
        std::fs::copy(source.join(sheet), board.with_file_name(sheet)).unwrap();
    }
    board.with_extension("kicad_pro")
}

fn identities(erc: bool, saved: bool) -> CheckArgs {
    CheckArgs { erc, identities: true, saved, ..CheckArgs::default() }
}

#[test]
fn the_saved_check_reads_the_files_whatever_the_open_design_holds_and_writes_nothing() {
    let board = copied("pic_programmer", "pic_programmer");
    let mut engine = Engine::open(&board).unwrap();
    let on_disk = checked(&engine, identities(false, false));
    edited(&mut engine, serde_json::json!([{ "command": "board.add_via", "args": { "at": [20.0, 20.0], "diameter": 0.6, "drill": 0.3 } }]));
    let before = std::fs::read(&board).unwrap();
    let saved = checked(&engine, identities(false, true));
    assert_eq!(std::fs::read(&board).unwrap(), before, "a check of the saved files writes nothing");
    assert_eq!((saved.errors, saved.warnings), (on_disk.errors, on_disk.warnings));
    let live = checked(&engine, identities(false, false));
    assert!(live.errors + live.warnings > saved.errors + saved.warnings, "only the open design has the via");
    engine.save().unwrap();
    let after = checked(&engine, identities(false, true));
    assert_eq!((after.errors, after.warnings), (live.errors, live.warnings), "the baseline moves with the files");
}

fn everything_in(folder: &std::path::Path) -> std::collections::BTreeMap<PathBuf, Vec<u8>> {
    std::fs::read_dir(folder).unwrap().flatten().map(|entry| (entry.path(), std::fs::read(entry.path()).unwrap_or_default())).collect()
}

#[test]
fn the_saved_checks_of_a_project_leave_its_folder_as_it_was() {
    let project = project();
    let engine = Engine::open(&project).unwrap();
    let before = everything_in(project.parent().unwrap());
    for erc in [false, true] {
        let report = checked(&engine, identities(erc, true));
        assert!(report.unread.is_none(), "{:?}", report.unread);
    }
    assert!(everything_in(project.parent().unwrap()) == before, "a check of the saved files adds, removes and changes no file");
}

#[test]
fn the_saved_check_keys_on_what_the_files_say_and_not_on_their_size_or_time() {
    let board = copied("pic_programmer", "pic_programmer");
    let engine = Engine::open(&board).unwrap();
    let first = checked(&engine, identities(false, true));
    let text = std::fs::read_to_string(&board).unwrap();
    let modified = std::fs::metadata(&board).unwrap().modified().unwrap();
    let at = text.find("(segment").expect("a track");
    let layer = at + text[at..].find(".Cu\")").unwrap() - 1;
    let other = if &text[layer..=layer] == "F" { "B" } else { "F" };
    let flipped = format!("{}{other}{}", &text[..layer], &text[layer + 1..]);
    assert_eq!(flipped.len(), text.len());
    std::fs::write(&board, flipped).unwrap();
    std::fs::File::options().write(true).open(&board).unwrap().set_modified(modified).unwrap();
    let second = checked(&engine, identities(false, true));
    assert_ne!((second.errors, second.warnings), (first.errors, first.warnings), "one track went to the other side of the board");
}

#[test]
fn every_override_that_changes_what_a_check_finds_changes_the_rules_fingerprint() {
    let mut engine = Engine::open(&project()).unwrap();
    let fingerprint = |engine: &Engine, erc| checked(engine, identities(erc, false)).ruleset.expect("identity checks carry it");
    let board = engine.ax().board().unwrap().clone();
    let part = board.footprints.iter().find(|footprint| footprint.reference() == "U2").expect("U2");
    let (footprint, pad) = (part.uuid.to_string(), part.pads[0].uuid.to_string());
    let calls = [
        ("board.set_pad_properties", serde_json::json!({ "selection": [pad], "clearance": 1000 })),
        ("board.set_pad_properties", serde_json::json!({ "selection": [pad], "solder_mask_margin": 1000 })),
        ("board.set_pad_properties", serde_json::json!({ "selection": [pad], "zone_connection": "none" })),
        ("board.set_pad_properties", serde_json::json!({ "selection": [pad], "pad_to_die_length": 1000000 })),
        ("board.set_footprint_properties", serde_json::json!({ "selection": [footprint], "clearance": 1000 })),
        ("board.set_footprint_properties", serde_json::json!({ "selection": [footprint], "allow_solder_mask_bridges": true })),
        ("board.set_footprint_properties", serde_json::json!({ "selection": [footprint], "zone_connection": "none" })),
        ("board.set_footprint_properties", serde_json::json!({ "selection": [footprint], "board_only": true })),
        ("mask_paste.set", serde_json::json!({ "allow_soldermask_bridges_in_fps": true })),
        ("mask_paste.set", serde_json::json!({ "solder_mask_to_copper_clearance": 10000 })),
        ("mask_paste.set", serde_json::json!({ "tent_vias_front": false })),
    ];
    let mut held = fingerprint(&engine, false);
    for (command, args) in calls {
        engine.apply_batch(&[crate::core::Call { command: command.into(), args: args.clone() }]).unwrap_or_else(|error| panic!("{command} {args}: {error:?}"));
        let now = fingerprint(&engine, false);
        assert_ne!(now, held, "{command} {args}");
        held = now;
    }
    edited(&mut engine, serde_json::json!([{ "command": "item.move", "args": { "ids": ["R1"], "dx": 0.1, "dy": 0.0 } }]));
    assert_eq!(fingerprint(&engine, false), held, "moving a part is no change of rules");
    let erc = fingerprint(&engine, true);
    engine.apply_batch(&[crate::core::Call { command: "schematic_formatting.set".into(), args: serde_json::json!({ "connection_grid_size": 25400 }) }]).unwrap();
    assert_ne!(fingerprint(&engine, true), erc, "schematic_formatting.set connection_grid_size");
}
