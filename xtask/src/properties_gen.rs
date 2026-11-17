use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use super::properties::{Registration, Scan, scan_source};

fn snake(ident: &str) -> String {
    let mut out = String::new();
    for (i, c) in ident.chars().enumerate() {
        if c.is_uppercase() {
            if i > 0 {
                out.push('_');
            }
            out.extend(c.to_lowercase());
        } else if c.is_alphanumeric() {
            out.push(c);
        } else {
            out.push('_');
        }
    }
    out
}

fn slug(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect();
    s.trim_matches('_').to_string()
}

fn chain_calls(chain: &str) -> Vec<(String, String)> {
    let mut calls = Vec::new();
    let bytes = chain.as_bytes();
    let mut i = 0;
    while let Some(p) = chain[i..].find(".Set") {
        let start = i + p + 1;
        let name_end = chain[start..].find('(').map(|q| start + q).unwrap_or(chain.len());
        let name = chain[start..name_end].to_string();
        let mut depth = 0;
        let mut j = name_end;
        while j < bytes.len() {
            match bytes[j] {
                b'(' => depth += 1,
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                _ => {}
            }
            j += 1;
        }
        calls.push((name, chain[name_end + 1..j.min(chain.len())].trim().to_string()));
        i = j.min(chain.len());
        if i >= chain.len() {
            break;
        }
    }
    calls
}

fn kind_of(reg: &Registration, enum_types: &mut BTreeSet<String>) -> String {
    let ty = reg.ty.replace("const ", "").replace(' ', "");
    if reg.is_enum {
        return match ty.as_str() {
            "PCB_LAYER_ID" => "K::Enum(Choices::AllLayers)".into(),
            "int" if reg.display.contains("PT_NET") => "K::Enum(Choices::Nets)".into(),
            other => {
                enum_types.insert(other.to_string());
                format!("K::Enum(Choices::Fixed(crate::properties::enums::{}))", other.replace("::", "_").to_uppercase())
            }
        };
    }
    match ty.as_str() {
        "int" => "K::Int".into(),
        "double" => "K::Double".into(),
        "bool" => "K::Bool".into(),
        "wxString" => "K::Str".into(),
        "std::optional<int>" => "K::OptInt".into(),
        "std::optional<double>" => "K::OptDouble".into(),
        "COLOR4D" | "KIGFX::COLOR4D" => "K::Color".into(),
        "EDA_ANGLE" => "K::Angle".into(),
        "unsigned" | "unsignedint" | "uint32_t" => "K::Uint".into(),
        "longlongint" | "int64_t" | "longlong" => "K::Long".into(),
        other => {
            eprintln!("unknown property type {other} for {} {}", reg.class, reg.name.clone().unwrap_or_default());
            "K::Int".into()
        }
    }
}

fn fn_for(expr: &str, stem: &str, class: &str, prop: &str, suffix: &str, stubs: &mut BTreeSet<String>) -> String {
    let expr = expr.trim();
    let name = if expr.starts_with('[') || expr.contains("INSPECTABLE") || expr.is_empty() {
        format!("{}_{}_{suffix}", class.to_lowercase(), slug(prop))
    } else {
        let _ = stem;
        snake(expr)
    };
    stubs.insert(name.clone());
    name
}

fn display_of(text: &str) -> &'static str {
    for (needle, value) in [
        ("PT_SIZE", "Display::Size"),
        ("PT_AREA", "Display::Area"),
        ("PT_COORD", "Display::Coord"),
        ("PT_DECIDEGREE", "Display::Decidegree"),
        ("PT_DEGREE", "Display::Degree"),
        ("PT_RATIO", "Display::Ratio"),
        ("PT_TIME", "Display::Time"),
        ("PT_NET", "Display::Net"),
    ] {
        if text.contains(needle) {
            return value;
        }
    }
    "Display::Default"
}

fn coord_of(text: &str) -> &'static str {
    for (needle, value) in [
        ("ABS_X_COORD", "CoordType::AbsX"),
        ("ABS_Y_COORD", "CoordType::AbsY"),
        ("REL_X_COORD", "CoordType::RelX"),
        ("REL_Y_COORD", "CoordType::RelY"),
    ] {
        if text.contains(needle) {
            return value;
        }
    }
    "CoordType::NotACoord"
}

fn property_line(reg: &Registration, stem: &str, enum_types: &mut BTreeSet<String>, stubs: &mut BTreeSet<String>) -> String {
    let name = reg.name.clone().unwrap_or_default();
    let mut line = format!("Property {{ name: {name:?}, ");
    if !reg.group.is_empty() {
        let _ = write!(line, "group: {:?}, ", reg.group);
    }
    let _ = write!(line, "kind: {}, ", kind_of(reg, enum_types));
    let display = display_of(&reg.display);
    if display != "Display::Default" {
        let _ = write!(line, "display: {display}, ");
    }
    let coord = coord_of(&reg.all_args);
    if coord != "CoordType::NotACoord" {
        let _ = write!(line, "coord: {coord}, ");
    }
    if reg.base != reg.class {
        let _ = write!(line, "base: {:?}, ", reg.base);
    }
    let mut hidden = Vec::new();
    let mut notes = Vec::new();
    for (call, arg) in chain_calls(&reg.chain) {
        match call.as_str() {
            "SetIsHiddenFromPropertiesManager" => hidden.push("HIDE_PROPERTIES_MANAGER"),
            "SetIsHiddenFromLibraryEditors" => hidden.push("HIDE_LIBRARY_EDITORS"),
            "SetIsHiddenFromDesignEditors" => hidden.push("HIDE_DESIGN_EDITORS"),
            "SetIsHiddenFromRulesEditor" => hidden.push("HIDE_RULES_EDITOR"),
            "SetAvailableFunc" => {
                let f = fn_for(&arg, stem, &reg.class, &name, "avail", stubs);
                let _ = write!(line, "avail: Some({f}), ");
            }
            "SetWriteableFunc" => {
                let f = fn_for(&arg, stem, &reg.class, &name, "writable", stubs);
                let _ = write!(line, "writable: Some({f}), ");
            }
            "SetValidator" => {
                if arg.contains("PositiveIntValidator") {
                    line.push_str("validator: Some(Validator::PositiveInt), ");
                } else if arg.contains("PositiveRatioValidator") {
                    line.push_str("validator: Some(Validator::PositiveRatio), ");
                } else {
                    notes.push("validator");
                }
            }
            "SetChoicesFunc" => {}
            _ => {}
        }
    }
    if !hidden.is_empty() {
        let _ = write!(line, "hidden: {}, ", hidden.join(" | "));
    }
    if reg.setter.contains("NO_SETTER") {
        line.push_str("read_only: true, ");
    }
    let note = if notes.is_empty() { "getter and setter not ported".to_string() } else { format!("getter, setter and {} not ported", notes.join(", ")) };
    let _ = write!(line, "incomplete: {note:?}, ..D }},");
    line
}

pub fn generate() -> ExitCode {
    let scan: Scan = scan_source();
    let out_dir = PathBuf::from("crates/engine/src/properties/tables");
    fs::create_dir_all(&out_dir).expect("create tables directory");
    let mut classes: BTreeSet<String> = scan.classes.iter().cloned().collect();
    classes.extend(scan.registrations.iter().map(|r| r.class.clone()));
    classes.extend(scan.inherits.iter().map(|(a, _)| a.clone()));
    classes.extend(scan.masks.iter().map(|(a, _, _)| a.clone()));
    let mut by_file: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for class in &classes {
        let Some(file) = scan.class_files.get(class).and_then(|f| f.iter().next()) else {
            eprintln!("class {class} has no file");
            continue;
        };
        by_file.entry(file.clone()).or_default().push(class.clone());
    }
    let mut enum_types = BTreeSet::new();
    let mut modules = Vec::new();
    let mut all = Vec::new();
    for (file, file_classes) in &by_file {
        let stem = file.rsplit('/').next().unwrap().trim_end_matches(".cpp").to_string();
        let module = if modules.contains(&stem) { format!("{stem}_2") } else { stem.clone() };
        modules.push(module.clone());
        let mut stubs = BTreeSet::new();
        let mut body = String::new();
        let _ = writeln!(body, "// Port of KiCad 10.0.8 {file} (the property registrations).\n\nuse crate::properties::prelude::*;\n");
        for class in file_classes {
            let props: Vec<&Registration> = scan.registrations.iter().filter(|r| &r.class == class && &r.file == file).collect();
            let bases: Vec<String> = scan.inherits.iter().filter(|(a, _)| a == class).map(|(_, b)| format!("{b:?}")).collect();
            let replaced: Vec<String> = scan.replaced_by.iter().filter(|(c, _, _)| c == class).map(|(_, b, n)| format!("({b:?}, {n:?})")).collect();
            let masked: Vec<String> = scan.masks.iter().filter(|(a, _, _)| a == class).map(|(_, b, n)| format!("({b:?}, {n:?})")).collect();
            let mut overrides = |which: u8, stubs: &mut BTreeSet<String>| -> Vec<String> {
                let set = if which == 1 { &scan.avail_overrides } else { &scan.write_overrides };
                set.iter()
                    .filter(|(a, _, _)| a == class)
                    .map(|(a, b, n)| {
                        let raw = scan.override_expr.get(&(which, a.clone(), b.clone(), n.clone())).cloned().unwrap_or_default();
                        let expr = raw.split('\u{1}').nth(1).unwrap_or("");
                        let f = fn_for(expr, &stem, class, n, if which == 1 { "avail" } else { "writable" }, stubs);
                        format!("({b:?}, {n:?}, {f})")
                    })
                    .collect()
            };
            let avail_list = overrides(1, &mut stubs).join(", ");
            let write_list = overrides(2, &mut stubs).join(", ");
            let _ = writeln!(body, "pub static {class}: Class = Class {{");
            let _ = writeln!(body, "    name: {class:?},");
            let _ = writeln!(body, "    bases: &[{}],", bases.join(", "));
            let _ = writeln!(body, "    props: &[");
            for reg in props {
                let _ = writeln!(body, "        {}", property_line(reg, &stem, &mut enum_types, &mut stubs));
            }
            let _ = writeln!(body, "    ],");
            let _ = writeln!(body, "    replaced: &[{}],", replaced.join(", "));
            let _ = writeln!(body, "    masked: &[{}],", masked.join(", "));
            let _ = writeln!(body, "    avail_overrides: &[{}],", avail_list);
            let _ = writeln!(body, "    write_overrides: &[{}],", write_list);
            let _ = writeln!(body, "}};\n");
            all.push(format!("&{module}::{class}"));
        }
        for stub in &stubs {
            let _ = writeln!(body, "fn {stub}(_: &Cx, _: &ItemRef) -> bool {{\n    pending()\n}}\n");
        }
        fs::write(out_dir.join(format!("{module}.rs")), body).expect("write table");
    }
    let mut index = String::new();
    for module in &modules {
        let _ = writeln!(index, "pub mod {module};");
    }
    let _ = writeln!(index, "\npub static ALL: &[&crate::properties::Class] = &[");
    for entry in &all {
        let _ = writeln!(index, "    {entry},");
    }
    let _ = writeln!(index, "];");
    fs::write(out_dir.join("mod.rs"), index).expect("write index");
    println!("enum types used by properties:");
    for t in &enum_types {
        let entries = scan.enum_maps.iter().filter(|(n, _)| n == t).flat_map(|(_, e)| e.iter()).map(|(s, l)| format!("{s}={l}")).collect::<Vec<_>>();
        println!("{t}: {}", entries.join("; "));
    }
    println!("enum maps without a property:");
    for (n, e) in &scan.enum_maps {
        if !enum_types.contains(n) {
            println!("{n}: {}", e.iter().map(|(s, l)| format!("{s}={l}")).collect::<Vec<_>>().join("; "));
        }
    }
    ExitCode::SUCCESS
}
