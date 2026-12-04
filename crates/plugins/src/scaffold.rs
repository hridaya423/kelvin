use std::path::{Path, PathBuf};

use crate::error::Failure;
use crate::manifest::{FILE_NAME, Manifest, Runtime, valid_id};
use crate::reference;
use crate::trust;

const JS_ENTRY: &str = r#"const parts = kelvin.footprints(params.refs);
const grid = mm(params.grid_mm);
for (const part of parts) {
  console.log(`${part.reference} at ${toMm(part.x)}, ${toMm(part.y)}`);
}
return { parts: parts.length, grid_mm: toMm(grid) };
"#;

const PYTHON_ENTRY: &str = r#"def run(kelvin, params):
    parts = kelvin.footprints(params["refs"])
    for part in parts:
        print(part["reference"], kelvin.to_mm(part["x"]), kelvin.to_mm(part["y"]))
    return {"parts": len(parts), "grid_mm": params["grid_mm"]}
"#;

fn manifest(id: &str, name: &str, description: &str, runtime: Runtime) -> String {
    let (runtime, entry) = match runtime {
        Runtime::Js => ("js", "index.js"),
        Runtime::Python => ("python", "plugin.py"),
    };
    let quoted = |text: &str| toml::Value::String(text.to_string()).to_string();
    format!(
        r#"id = {id}
name = {name}
version = "0.1.0"
description = {description}
runtime = "{runtime}"
entry = "{entry}"
mounts = ["palette", "panel", "mcp"]
permissions = ["board.read", "board.write"]

[[params]]
name = "refs"
kind = "ref"
default = "@selection"
description = "References such as R1,C*, or @selection"

[[params]]
name = "grid_mm"
kind = "length_mm"
default = 1.27
min = 0.01
max = 25.4
"#,
        id = quoted(id),
        name = quoted(name),
        description = quoted(description),
    )
}

pub struct Scaffolded {
    pub dir: PathBuf,
    pub files: Vec<&'static str>,
}

pub fn scaffold(root: &Path, id: &str, name: Option<&str>, description: &str, runtime: Runtime) -> Result<Scaffolded, Failure> {
    if !valid_id(id) {
        return Err(Failure::new("bad id", id, "an id is lower-case letters, digits, - and _", "such as via-stitch"));
    }
    let dir = root.join(id);
    if dir.join(FILE_NAME).exists() {
        return Err(Failure::new("the plugin exists", dir.display().to_string(), "it already has a manifest", "edit its files, or pick another id"));
    }
    let title = name.map_or_else(
        || {
            let words = id.replace(['-', '_'], " ");
            let mut letters = words.chars();
            letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
        },
        str::to_string,
    );
    let text = manifest(id, &title, description, runtime);
    let parsed = Manifest::parse(&text)?;
    let (entry, source, entry_name) = match runtime {
        Runtime::Js => (parsed.entry.clone(), JS_ENTRY, "index.js"),
        Runtime::Python => (parsed.entry.clone(), PYTHON_ENTRY, "plugin.py"),
    };
    let write = |file: &str, text: &str| {
        let path = dir.join(file);
        std::fs::write(&path, text).map_err(|error| Failure::new("cannot write the plugin", path.display().to_string(), error.to_string(), ""))
    };
    if let Some(taken) = [entry.as_str(), "kelvin.d.ts"].iter().map(|file| dir.join(file)).find(|path| path.exists()) {
        return Err(Failure::new("the folder is in use", taken.display().to_string(), "scaffold does not overwrite files", "pick another id, or write kelvin-plugin.toml beside the file"));
    }
    std::fs::create_dir_all(&dir).map_err(|error| Failure::new("cannot make the plugin folder", dir.display().to_string(), error.to_string(), ""))?;
    write(FILE_NAME, &text)?;
    write(&entry, source)?;
    let mut files = vec![FILE_NAME, entry_name];
    match runtime {
        Runtime::Js => {
            write("kelvin.d.ts", reference::TYPES)?;
            files.push("kelvin.d.ts");
        }
        Runtime::Python => trust::trust(&dir)?,
    }
    Ok(Scaffolded { dir, files })
}
