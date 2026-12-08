use super::*;
use crate::kiid::Kiid;

#[test]
fn a_handle_is_the_first_digits_of_the_id_after_its_zeros() {
    let legacy = Kiid::parse("4a3f1c2b").unwrap();
    assert_eq!(handles::handle(legacy), "#4a3f1c2b");
    let random = Kiid::parse("9db40276-8a67-4269-a714-5e1fee32810a").unwrap();
    assert_eq!(handles::handle(random), "#9db402");
}

#[test]
fn the_handles_of_a_check_name_the_items_that_the_violation_holds() {
    let engine = Engine::open(&copied("multichannel", "multichannel_mixer")).unwrap();
    let report = checked(&engine, CheckArgs::default());
    let mut handled = 0;
    for spot in report.rules.iter().flat_map(|group| &group.violations) {
        for handle in spot.ids.split(' ').filter(|handle| !handle.is_empty()) {
            handled += 1;
            match handles::lookup(&engine, handle) {
                Ok(Some(uuid)) => assert_eq!(handles::handle(uuid), handle),
                Ok(None) => panic!("{handle} is not a handle"),
                Err(error) => assert_eq!(error.error, Fault::Ambiguous, "{handle}: {error:?}"),
            }
        }
    }
    assert!(handled > 0);
}

#[test]
fn a_handle_reaches_a_track_that_has_no_name() {
    let engine = Engine::open(&copied("pic_programmer", "pic_programmer")).unwrap();
    let track = handles::lookup(&engine, "#9db402").unwrap().expect("the track of the cluster task has this handle");
    assert_eq!(track, Kiid::parse("9db40276-8a67-4269-a714-5e1fee32810a").unwrap());
    assert!(matches!(handles::lookup(&engine, "#zz"), Ok(None)));
    assert_eq!(handles::lookup(&engine, "#fffff0000").unwrap_err().error, Fault::NotFound);
}

#[test]
fn a_handle_that_two_items_share_is_refused_with_longer_ones() {
    let engine = Engine::open(&copied("multichannel", "multichannel_mixer")).unwrap();
    let mut keys: Vec<String> = handles::every_id(&engine).iter().map(|uuid| uuid.to_string().replace('-', "").trim_start_matches('0').to_owned()).collect();
    keys.sort();
    keys.dedup();
    let shared = keys.windows(2).find(|pair| pair[0].len() > 8 && pair[1].len() > 8 && pair[0][..4] == pair[1][..4]).expect("two items of this board share four digits");
    let error = handles::lookup(&engine, &format!("#{}", &shared[0][..4])).unwrap_err();
    assert_eq!(error.error, Fault::Ambiguous);
    assert!(error.choices.len() >= 2, "{error:?}");
    for longer in &error.choices {
        assert!(handles::lookup(&engine, longer).unwrap().is_some(), "{longer}");
    }
}

fn pad_forms(engine: &Engine) {
    let ax = engine.ax();
    let (dot, colon) = (ax.inspect("U2.14").unwrap().0, ax.inspect("U2:14").unwrap().0);
    assert_eq!(serde_json::to_value(&dot).unwrap(), serde_json::to_value(&colon).unwrap());
    let around = |name: &str| {
        let mut value = serde_json::to_value(ax.near(&Place::Name(name.into()), 5.0, 10).unwrap()).unwrap();
        value["near"] = serde_json::Value::Null;
        value
    };
    assert_eq!(around("U2.14"), around("U2:14"));
    assert_eq!(ax.board_items_named("U2:14").unwrap(), ax.board_items_named("U2.14").unwrap());
    for command in ["board.route", "board.route_diff_pair"] {
        let call = |from: &str, to: &str| Call { command: command.to_owned(), args: serde_json::json!({ "from": from, "to": to }) };
        let (dot, colon) = (ax.resolve(&[call("U2.14", "C1.1")]).unwrap(), ax.resolve(&[call("U2:14", "C1:1")]).unwrap());
        assert_eq!(dot[0].args, colon[0].args, "{command}");
        assert!(dot[0].args["from"].as_str().is_some_and(|from| from.ends_with(":14")), "{command}: {}", dot[0].args);
    }
    let wire = |from: &str| Call { command: "wire.connect".to_owned(), args: serde_json::json!({ "from": from, "to": "R1.1" }) };
    assert_eq!(ax.resolve(&[wire("U1.8")]).unwrap()[0].args, ax.resolve(&[wire("U1:8")]).unwrap()[0].args);
}

#[test]
fn a_pad_is_named_with_a_dot_or_a_colon_on_every_surface_that_takes_one() {
    let engine = Engine::open(&copied("pic_programmer", "pic_programmer")).unwrap();
    pad_forms(&engine);
}

#[test]
fn an_unknown_command_names_the_nearest_one() {
    for (wrong, right) in [("zone.fill_all", "zone.fill"), ("board.stitch_via", "board.stitch_vias")] {
        let error = unknown_name(AxError::new(Fault::Refused, None, "no command", ""), wrong, "command");
        assert!(error.hint.contains(&format!("`{right}`")), "{wrong}: {}", error.hint);
    }
}

#[test]
fn a_rule_area_or_a_keepout_is_a_zone_kind() {
    for word in ["zone", "rule_area", "keepout"] {
        let query: super::find::Query = serde_json::from_value(serde_json::json!({ "kind": word })).unwrap();
        assert_eq!(query.kind, Some(super::find::Kind::Zone), "{word}");
    }
}

#[test]
fn a_part_row_gives_its_sheet_models_courtyard_and_at() {
    let engine = Engine::open(&copied("multichannel", "multichannel_mixer")).unwrap();
    let query: find::Query = serde_json::from_value(serde_json::json!({ "kind": "part", "limit": 1000, "fields": ["ref", "at", "sheet_path", "models", "courtyard"] })).unwrap();
    let found = serde_json::to_value(engine.ax().find(&query).unwrap()).unwrap();
    let rows = found["parts"].as_array().unwrap();
    assert!(rows.iter().all(|row| row["x"].is_number() && row["y"].is_number() && row["sheet_path"].is_string()), "{:?}", rows.first());
    assert!(rows.iter().any(|row| row["sheet_path"].as_str().is_some_and(|sheet| sheet.contains("CH1"))));
    assert!(rows.iter().any(|row| row["courtyard"].as_str().is_some_and(|value| value.split(',').count() == 4)));
    assert!(rows.iter().any(|row| row["models"].as_str().is_some_and(|value| !value.is_empty())));
}
