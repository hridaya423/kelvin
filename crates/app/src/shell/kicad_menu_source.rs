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
    for file in ["pcbnew/tools/pcb_actions.cpp", "common/tool/actions.cpp", "eeschema/tools/sch_actions.cpp"] {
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
            Some(ids.get(argument).unwrap_or_else(|| panic!("no action named {argument}")).clone())
        })
        .collect()
}
