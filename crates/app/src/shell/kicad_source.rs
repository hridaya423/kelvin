use std::path::Path;

const ROOT: &str = "D:/kelvin/ref/kicad";
const ACTION_FILES: [&str; 3] = ["common/tool/actions.cpp", "gerbview/tools/gerbview_actions.cpp", "3d-viewer/3d_viewer/tools/eda_3d_actions.cpp"];

pub fn has(file: &str) -> bool {
    Path::new(ROOT).join(file).is_file()
}

pub fn read(file: &str) -> String {
    std::fs::read_to_string(Path::new(ROOT).join(file)).unwrap_or_else(|error| panic!("{file}: {error}"))
}

pub fn action_id(identifier: &str) -> String {
    let needle = format!(" {identifier}( TOOL_ACTION_ARGS()");
    for file in ACTION_FILES {
        let text = read(file).replace(":: ", "::");
        let Some(at) = text.find(&needle) else { continue };
        let rest = &text[at..];
        let start = rest.find(".Name( \"").expect("the action has a name") + ".Name( \"".len();
        return rest[start..start + rest[start..].find('"').expect("the name ends")].to_owned();
    }
    panic!("no action {identifier} in the KiCad source");
}

pub fn toolbar_actions(file: &str) -> Vec<String> {
    let mut ids = Vec::new();
    for line in read(file).lines().map(str::trim) {
        for call in [".AppendAction( ", ".AddAction( ", "config.AppendAction( "] {
            if let Some(at) = line.find(call) {
                let identifier = line[at + call.len()..].split([' ', ')']).next().expect("an identifier");
                let id = action_id(identifier);
                if !ids.contains(&id) {
                    ids.push(id);
                }
                break;
            }
        }
    }
    ids
}
