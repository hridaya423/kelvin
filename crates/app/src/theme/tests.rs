use std::path::{Path, PathBuf};

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("the source folder reads") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            if path.file_name().is_some_and(|name| name != "theme" && name != "tests") {
                sources(&path, out);
            }
        } else if path.extension().is_some_and(|e| e == "rs") && !path.file_stem().and_then(|s| s.to_str()).is_some_and(|stem| stem == "tests" || stem.ends_with("_tests")) {
            out.push(path);
        }
    }
}

fn starts_number(rest: &str) -> bool {
    rest.trim_start().starts_with(|c: char| c.is_ascii_digit() || c == '.' || c == '-')
}

fn literals(line: &str) -> Vec<&'static str> {
    let mut found = Vec::new();
    for (call, kind) in [(".radius(", "radius"), ("oklch(", "colour"), ("oklcha(", "colour"), ("Color::rgb(", "colour"), ("Color::rgba(", "colour"), ("Color::from_rgb(", "colour")] {
        let mut from = 0;
        while let Some(at) = line[from..].find(call) {
            let end = from + at + call.len();
            if starts_number(&line[end..]) {
                found.push(kind);
            }
            from = end;
        }
    }
    if line.contains("TextStyle::new(") || line.contains("TextStyle {") {
        found.push("type size");
    }
    found
}

#[test]
fn radii_type_sizes_and_colours_come_from_the_theme() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    sources(&root, &mut files);
    let mut faults = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(&file).expect("a source file reads");
        let lines: Vec<&str> = text.lines().collect();
        let mut in_tests = false;
        for (no, line) in lines.iter().enumerate() {
            if line.trim_start().starts_with("#[cfg(test)]") && lines.get(no + 1).is_some_and(|next| next.trim_end().ends_with('{')) {
                in_tests = true;
            }
            if in_tests {
                continue;
            }
            for kind in literals(line) {
                faults.push(format!("{}:{}: a literal {kind}; use a token of crate::theme", file.strip_prefix(&root).unwrap_or(&file).display(), no + 1));
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
