use std::collections::HashMap;
use std::path::Path;

const KICAD: &str = "D:/kelvin/ref/kicad";

pub(super) fn available() -> bool {
    Path::new(KICAD).join("pcbnew/tools/pcb_selection_tool.cpp").is_file()
}

fn read(path: &str) -> String {
    std::fs::read_to_string(Path::new(KICAD).join(path)).unwrap_or_else(|error| panic!("{path}: {error}"))
}

pub(super) fn action_ids() -> HashMap<String, String> {
    let mut ids = HashMap::new();
    for file in ["pcbnew/tools/pcb_actions.cpp", "common/tool/actions.cpp", "eeschema/tools/sch_actions.cpp", "pcbnew/router/router_tool.cpp"] {
        let text = read(file);
        let mut rest = text.as_str();
        while let Some(at) = rest.find("TOOL_ACTION ") {
            rest = &rest[at + "TOOL_ACTION ".len()..];
            let Some(open) = rest.find('(') else { break };
            let identifier = rest[..open].trim().to_owned();
            let Some(name_at) = rest.find(".Name( \"") else { break };
            if rest[..name_at].contains("TOOL_ACTION ") {
                continue;
            }
            let after = &rest[name_at + ".Name( \"".len()..];
            if let Some(end) = after.find('"') {
                ids.insert(identifier, after[..end].to_owned());
            }
        }
    }
    ids
}

pub(super) fn class_menu(file: &str, class: &str) -> Vec<String> {
    let text = read(file);
    let start = text.find(class).unwrap_or_else(|| panic!("{class} in {file}"));
    let body = &text[start..];
    let body = &body[..body.find("\n};").expect("the class ends")];
    let ids = action_ids();
    body.lines()
        .map(str::trim)
        .filter(|line| !line.starts_with("//"))
        .filter_map(|line| {
            if line.starts_with("AppendSeparator") {
                return Some(String::new());
            }
            let argument = line.strip_prefix("Add( ")?.split(" )").next()?;
            if let Some(class) = argument.strip_prefix("new ") {
                return Some(format!("menu:{}", class.trim_end_matches("()")));
            }
            Some(action_id(&ids, argument))
        })
        .collect()
}

fn action_id(ids: &HashMap<String, String>, identifier: &str) -> String {
    ids.get(identifier).or_else(|| ids.get(&identifier.replace("PCB_ACTIONS::", "ACTIONS::").replace("SCH_ACTIONS::", "ACTIONS::"))).unwrap_or_else(|| panic!("no action named {identifier}")).clone()
}

fn split_arguments(body: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let (mut depth, mut current) = (0i32, String::new());
    for c in body.chars() {
        match c {
            '(' | '{' | '[' => depth += 1,
            ')' | '}' | ']' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(std::mem::take(&mut current).trim().to_owned());
                continue;
            }
            _ => {}
        }
        current.push(c);
    }
    parts.push(current.trim().to_owned());
    parts
}

pub(super) fn conditional_menu(file: &str, from: &str, until: &str, receiver: &str, menus: &[(&str, &str)]) -> Vec<String> {
    let text = read(file);
    let start = text.find(from).unwrap_or_else(|| panic!("{from} in {file}"));
    let body = &text[start..];
    let body = &body[..body.find(until).unwrap_or_else(|| panic!("{until} in {file}"))];
    let ids = action_ids();
    let mut tokens = Vec::new();
    for statement in body.split(';') {
        let statement = statement.lines().filter(|line| !line.trim().starts_with("//")).collect::<Vec<_>>().join(" ");
        let statement = statement.trim();
        let Some(at) = statement.find(receiver).filter(|&at| at == 0 || !statement.as_bytes()[at - 1].is_ascii_alphanumeric()) else { continue };
        let call = &statement[at + receiver.len()..];
        let Some(open) = call.find('(') else { continue };
        let verb = call[..open].rsplit(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or_default();
        let rest = call[open + 1..].trim_end().strip_suffix(')').unwrap_or_else(|| panic!("{statement}"));
        let arguments = split_arguments(rest);
        let order = |at: usize| arguments.get(at).filter(|text| !text.is_empty()).cloned().unwrap_or_else(|| "-1".to_owned());
        match verb {
            "AddItem" | "AddCheckItem" => {
                let id = action_id(&ids, &arguments[0]);
                tokens.push(format!("{id}@{}", order(2)));
            }
            "AddMenu" => {
                let variable = arguments[0].trim_end_matches(".get()");
                let title = menus.iter().find(|(name, _)| *name == variable).unwrap_or_else(|| panic!("no menu named {variable}")).1;
                tokens.push(format!("menu:{title}@{}", order(2)));
            }
            "AddSeparator" => {
                let order = if arguments[0].chars().all(|c| c.is_ascii_digit()) && !arguments[0].is_empty() { arguments[0].clone() } else { order(1) };
                tokens.push(format!("-@{order}"));
            }
            _ => {}
        }
    }
    tokens
}
