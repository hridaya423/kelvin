use std::path::{Path, PathBuf};

fn sources(directory: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(directory).unwrap().filter_map(Result::ok) {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}

fn chain(from: &str) -> &str {
    let mut depth = 0u32;
    for (at, letter) in from.char_indices() {
        match letter {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' if depth == 0 => return &from[..at],
            ')' | ']' | '}' => depth -= 1,
            ';' | ',' if depth == 0 => return &from[..at],
            _ => {}
        }
    }
    from
}

#[test]
fn every_text_field_of_the_app_names_its_ink() {
    let call = concat!("text_input", "(");
    let mut files = Vec::new();
    sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut files);
    let mut fields = 0;
    let mut bare = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        for (at, _) in text.match_indices(call) {
            fields += 1;
            if !chain(&text[at..]).contains(".color(") {
                bare.push(format!("{}:{}", file.display(), text[..at].lines().count()));
            }
        }
    }
    assert!(fields > 20, "the scan found {fields} fields");
    assert!(bare.is_empty(), "Rune draws a field without a colour in white, which the light theme cannot show: {bare:#?}");
}
