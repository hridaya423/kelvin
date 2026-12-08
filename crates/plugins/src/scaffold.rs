use std::path::{Path, PathBuf};

use crate::error::Failure;
use crate::manifest::{FILE_NAME, Manifest, Runtime, valid_id};
use crate::reference;

const JS_ENTRY: &str = r#"const changed = [];
for (const part of kelvin.footprints(params.refs)) {
  // One row per field: {id, name, text, layer, shown, width, height, thickness, x, y}, lengths in nm.
  const { fields } = kelvin.query("board.footprint_field_table", { footprint: part.id });
  const value = fields.find((field) => field.name === "Value");
  if (value.shown) {
    kelvin.apply("item.set", { id: value.id, property: "Visible", value: false });
    changed.push(part.reference);
  }
}
return { changed: changed.length };
"#;

const PYTHON_ENTRY: &str = r#"def run(kelvin, params):
    parts = kelvin.footprints(params["refs"])
    for part in parts:
        print(part["reference"], kelvin.to_mm(part["x"]), kelvin.to_mm(part["y"]))
    return {"parts": len(parts)}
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
default = "*"
description = "References such as R1,C*, or @selection"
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
    if runtime == Runtime::Js {
        write("kelvin.d.ts", reference::TYPES)?;
        files.push("kelvin.d.ts");
    }
    Ok(Scaffolded { dir, files })
}
