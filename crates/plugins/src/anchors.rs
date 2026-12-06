use kelvin_engine::core::{Call, Engine};
use serde_json::{Value, json};

use crate::error::Failure;
use crate::reads;

const ENDS: [&str; 2] = ["from", "to"];

fn pad_name(text: &str) -> Option<(&str, &str)> {
    let (reference, number) = text.rsplit_once([':', '.'])?;
    (reference.starts_with(|c: char| c.is_alphabetic()) && !reference.starts_with("id:") && !number.is_empty()).then_some((reference, number))
}

pub(crate) fn named_pads(engine: &Engine, calls: &mut [Call]) -> Result<(), Failure> {
    for (index, call) in calls.iter_mut().enumerate().filter(|(_, call)| call.command == "board.route") {
        for end in ENDS {
            let Some((reference, number)) = call.args.get(end).and_then(Value::as_str).and_then(pad_name).map(|(reference, number)| (reference.to_owned(), number.to_owned())) else { continue };
            let target = format!("calls[{index}] board.route {end}");
            let pads = reads::pads(engine, Some(std::slice::from_ref(&reference)))?;
            let Some(pad) = pads.iter().find(|pad| pad["number"] == number.as_str()) else {
                let numbers: Vec<&str> = pads.iter().filter_map(|pad| pad["number"].as_str()).collect();
                return Err(Failure::new("no such pad", target, format!("{reference} has no pad {number}"), format!("the pads of {reference} are {}", numbers.join(", "))));
            };
            call.args[end] = json!([pad["x"], pad["y"]]);
        }
    }
    Ok(())
}
