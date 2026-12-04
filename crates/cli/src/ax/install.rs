use std::ops::Range;
use std::path::{Path, PathBuf};

use kelvin_engine::ax::{AxError, Fault};
use serde_json::{Value, json};

pub fn install(client: &str, exe: &str, skill: &str, force: bool) -> Result<Vec<String>, AxError> {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).ok_or_else(|| AxError::new(Fault::Refused, None, "HOME is not set", "set HOME and run again"))?;
    match client {
        "claude-code" => with_skill(&home.join(".claude/skills/kelvin/SKILL.md"), skill, force, &["claude", "mcp", "add", "--scope", "user", "kelvin", "--", exe, "mcp"]),
        "codex" => with_skill(&home.join(".agents/skills/kelvin/SKILL.md"), skill, force, &["codex", "mcp", "add", "kelvin", "--", exe, "mcp"]),
        "cursor" => Ok(vec![cursor(&home.join(".cursor/mcp.json"), exe)?]),
        other => Err(AxError::argument("--install", format!("no client is named {other}"), "pass claude-code, codex or cursor")),
    }
}

enum Skill {
    Current,
    Absent,
    Theirs(String),
}

fn with_skill(path: &Path, skill: &str, force: bool, command: &[&str]) -> Result<Vec<String>, AxError> {
    let held = match std::fs::read_to_string(path) {
        Ok(text) if text == skill => Skill::Current,
        Ok(text) => Skill::Theirs(text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Skill::Absent,
        Err(error) => return Err(io_error(path, &error, "nothing was installed")),
    };
    if matches!(held, Skill::Theirs(_)) && !force {
        return Err(AxError::new(
            Fault::Refused,
            Some(&path.to_string_lossy()),
            "a different SKILL.md is already there; nothing was installed",
            "keep it, or run again with --force to replace it (the old file is kept beside it as SKILL.md.bak)",
        ));
    }
    let registered = register(command)?;
    let wrote = write_skill(path, skill, held).map_err(|error| AxError::new(Fault::Refused, Some(&path.to_string_lossy()), format!("kelvin is registered ({registered}), but the skill was not written: {}", error.cause), error.hint))?;
    Ok(vec![registered, wrote])
}

fn write_skill(path: &Path, skill: &str, held: Skill) -> Result<String, AxError> {
    let backup = match held {
        Skill::Current => return Ok(format!("kept {}, already current", path.display())),
        Skill::Absent => None,
        Skill::Theirs(text) => {
            let backup = free_name(path);
            replace(&backup, &text)?;
            Some(backup)
        }
    };
    std::fs::create_dir_all(path.parent().expect("a skill path has a folder")).map_err(|error| io_error(path, &error, "nothing was written"))?;
    replace(path, skill)?;
    Ok(match backup {
        Some(backup) => format!("wrote {}, the old one is {}", path.display(), backup.display()),
        None => format!("wrote {}", path.display()),
    })
}

fn free_name(path: &Path) -> PathBuf {
    let numbered = |k: u32| path.with_extension(if k == 1 { "md.bak".to_owned() } else { format!("md.bak{k}") });
    (1..).map(numbered).find(|candidate| !candidate.exists()).expect("some backup name is free")
}

fn replace(path: &Path, text: &str) -> Result<(), AxError> {
    let temporary = path.with_extension("kelvin-tmp");
    std::fs::write(&temporary, text).map_err(|error| io_error(path, &error, "nothing was written"))?;
    std::fs::rename(&temporary, path).map_err(|error| {
        let _ = std::fs::remove_file(&temporary);
        io_error(path, &error, "nothing was written")
    })
}

fn io_error(path: &Path, error: &std::io::Error, outcome: &str) -> AxError {
    AxError::new(Fault::Refused, Some(&path.to_string_lossy()), format!("{error}; {outcome}"), "check that the folder can be written, then run again")
}

fn register(command: &[&str]) -> Result<String, AxError> {
    let line = command.join(" ");
    match std::process::Command::new(command[0]).args(&command[1..]).output() {
        Ok(output) if output.status.success() => Ok(format!("ran {line}")),
        Ok(output) => {
            let told = String::from_utf8_lossy(if output.stderr.is_empty() { &output.stdout } else { &output.stderr }).trim().to_owned();
            Err(AxError::new(Fault::Refused, Some(command[0]), format!("`{line}` ended with {}: {told}; nothing was installed", output.status), "fix what the client says, or run the line by hand"))
        }
        Err(error) => Err(AxError::new(Fault::Refused, Some(command[0]), format!("could not run {}: {error}; nothing was installed", command[0]), format!("install the client, or run `{line}` where it is"))),
    }
}

fn cursor(path: &Path, exe: &str) -> Result<String, AxError> {
    let failed = |cause: String| AxError::new(Fault::Refused, Some(&path.to_string_lossy()), format!("{cause}; nothing was written"), "fix or move the file, then run again");
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            std::fs::create_dir_all(path.parent().expect("a config path has a folder")).map_err(|error| failed(error.to_string()))?;
            replace(path, &format!("{{\n  \"mcpServers\": {{\n    \"kelvin\": {}\n  }}\n}}\n", entry_text(exe, "    ")))?;
            return Ok(format!("wrote {}", path.display()));
        }
        Err(error) => return Err(failed(error.to_string())),
    };
    let config: Value = serde_json::from_str(&text).map_err(|error| failed(format!("the file is not JSON: {error}")))?;
    let mut wanted = config.clone();
    let servers = wanted.as_object_mut().ok_or_else(|| failed("the file is not a JSON object".to_owned()))?.entry("mcpServers").or_insert_with(|| json!({}));
    let servers = servers.as_object_mut().ok_or_else(|| failed("mcpServers is not an object".to_owned()))?;
    let kelvin = servers.entry("kelvin").or_insert_with(|| json!({}));
    let kelvin = kelvin.as_object_mut().ok_or_else(|| failed("mcpServers.kelvin is not an object".to_owned()))?;
    kelvin.insert("command".to_owned(), json!(exe));
    kelvin.insert("args".to_owned(), json!(["mcp"]));
    if wanted == config {
        return Ok(format!("kept {}, already current", path.display()));
    }
    let patched = merged(&text, exe).ok_or_else(|| failed("the file could not be read as one JSON object".to_owned()))?;
    if serde_json::from_str::<Value>(&patched).ok().as_ref() != Some(&wanted) {
        return Err(failed("the merge would not give the expected configuration".to_owned()));
    }
    replace(path, &patched)?;
    Ok(format!("updated {}", path.display()))
}

fn entry_text(exe: &str, indent: &str) -> String {
    format!("{{\n{indent}  \"command\": {},\n{indent}  \"args\": [\"mcp\"]\n{indent}}}", json!(exe))
}

struct Member {
    key: String,
    value: Range<usize>,
}

struct Object {
    open: usize,
    close: usize,
    members: Vec<Member>,
}

fn merged(text: &str, exe: &str) -> Option<String> {
    let root = object_at(text, skip_space(text, 0))?;
    let Some(servers) = root.members.iter().find(|member| member.key == "mcpServers") else {
        return Some(insert(text, &root, "mcpServers", |indent| format!("{{\n{indent}  \"kelvin\": {}\n{indent}}}", entry_text(exe, &format!("{indent}  ")))));
    };
    let servers = object_at(text, servers.value.start)?;
    let Some(kelvin) = servers.members.iter().find(|member| member.key == "kelvin") else {
        return Some(insert(text, &servers, "kelvin", |indent| entry_text(exe, indent)));
    };
    let kelvin = object_at(text, kelvin.value.start)?;
    let mut edits: Vec<(Range<usize>, String)> = Vec::new();
    let mut missing: Vec<(&str, Value)> = Vec::new();
    for (key, value) in [("command", json!(exe)), ("args", json!(["mcp"]))] {
        match kelvin.members.iter().find(|member| member.key == key) {
            Some(member) => edits.push((member.value.clone(), value.to_string())),
            None => missing.push((key, value)),
        }
    }
    let mut out = text.to_owned();
    if !missing.is_empty() {
        let added: Vec<String> = missing.iter().map(|(key, value)| format!("{}: {value}", json!(key))).collect();
        let separator = if kelvin.members.is_empty() { "" } else { ", " };
        edits.push((kelvin.close..kelvin.close, format!("{separator}{}", added.join(", "))));
    }
    edits.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
    for (range, value) in edits {
        out.replace_range(range, &value);
    }
    Some(out)
}

fn insert(text: &str, object: &Object, key: &str, value: impl Fn(&str) -> String) -> String {
    let indent = object.members.first().map_or_else(|| "  ".to_owned(), |member| line_indent(text, member.value.start));
    let line_start = text[..object.close].rfind('\n').map_or(0, |at| at + 1);
    let closing_indent: String = text[line_start..object.close].chars().take_while(|c| c.is_whitespace()).collect();
    let body = format!("{}: {}", json!(key), value(&indent));
    let mut out = text.to_owned();
    match object.members.last() {
        Some(last) => out.insert_str(last.value.end, &format!(",\n{indent}{body}")),
        None => out.replace_range(object.open + 1..object.close, &format!("\n{indent}{body}\n{closing_indent}")),
    }
    out
}

fn line_indent(text: &str, at: usize) -> String {
    let line_start = text[..at].rfind('\n').map_or(0, |at| at + 1);
    text[line_start..].chars().take_while(|c| c.is_whitespace()).collect()
}

fn skip_space(text: &str, mut at: usize) -> usize {
    let bytes = text.as_bytes();
    while at < bytes.len() && bytes[at].is_ascii_whitespace() {
        at += 1;
    }
    at
}

fn object_at(text: &str, open: usize) -> Option<Object> {
    let bytes = text.as_bytes();
    if bytes.get(open) != Some(&b'{') {
        return None;
    }
    let mut members = Vec::new();
    let mut at = skip_space(text, open + 1);
    if bytes.get(at) == Some(&b'}') {
        return Some(Object { open, close: at, members });
    }
    loop {
        let key_end = value_end(text, at)?;
        let key: String = serde_json::from_str(&text[at..key_end]).ok()?;
        at = skip_space(text, key_end);
        if bytes.get(at) != Some(&b':') {
            return None;
        }
        let start = skip_space(text, at + 1);
        let end = value_end(text, start)?;
        members.push(Member { key, value: start..end });
        at = skip_space(text, end);
        match bytes.get(at) {
            Some(b',') => at = skip_space(text, at + 1),
            Some(b'}') => return Some(Object { open, close: at, members }),
            _ => return None,
        }
    }
}

fn value_end(text: &str, start: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut depth = 0usize;
    let mut at = start;
    let mut in_string = false;
    while at < bytes.len() {
        let byte = bytes[at];
        if in_string {
            match byte {
                b'\\' => at += 1,
                b'"' => {
                    in_string = false;
                    if depth == 0 {
                        return Some(at + 1);
                    }
                }
                _ => {}
            }
        } else {
            match byte {
                b'"' => in_string = true,
                b'{' | b'[' => depth += 1,
                b'}' | b']' if depth == 0 => return Some(at),
                b'}' | b']' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(at + 1);
                    }
                }
                b',' if depth == 0 => return Some(at),
                byte if depth == 0 && byte.is_ascii_whitespace() => return Some(at),
                _ => {}
            }
        }
        at += 1;
    }
    (depth == 0 && !in_string).then_some(at)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("kelvin-install-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn cursor_keeps_the_users_keys_their_order_and_the_entrys_env() {
        let path = scratch("cursor").join("mcp.json");
        let before = "{\n  \"zzTop\": 1,\n  \"mcpServers\": {\n    \"zeta\": { \"env\": { \"B\": \"1\", \"A\": \"2\" } },\n    \"kelvin\": { \"command\": \"/old/kelvin\", \"args\": [\"serve\"], \"env\": { \"KICAD_CLI\": \"/x/kicad-cli\" } }\n  },\n  \"big\": 12345678901234567890,\n  \"aFirst\": true\n}\n";
        std::fs::write(&path, before).unwrap();
        assert_eq!(cursor(&path, "/new/kelvin").unwrap(), format!("updated {}", path.display()));
        let after = std::fs::read_to_string(&path).unwrap();
        assert_eq!(after, before.replace("\"/old/kelvin\"", "\"/new/kelvin\"").replace("[\"serve\"]", "[\"mcp\"]"));
        assert_eq!(cursor(&path, "/new/kelvin").unwrap(), format!("kept {}, already current", path.display()));
        let other = "{\n    \"mcpServers\": {\n        \"zeta\": {}\n    },\n    \"aFirst\": 1\n}";
        std::fs::write(&path, other).unwrap();
        cursor(&path, "/k").unwrap();
        let after = std::fs::read_to_string(&path).unwrap();
        assert_eq!(after, "{\n    \"mcpServers\": {\n        \"zeta\": {},\n        \"kelvin\": {\n          \"command\": \"/k\",\n          \"args\": [\"mcp\"]\n        }\n    },\n    \"aFirst\": 1\n}");
        let fresh = path.with_file_name("fresh.json");
        cursor(&fresh, "/k").unwrap();
        assert_eq!(std::fs::read_to_string(&fresh).unwrap(), "{\n  \"mcpServers\": {\n    \"kelvin\": {\n      \"command\": \"/k\",\n      \"args\": [\"mcp\"]\n    }\n  }\n}\n");
        std::fs::write(&path, "{\"theme\": \"dark\"}").unwrap();
        cursor(&path, "/k").unwrap();
        let after: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(after, json!({ "theme": "dark", "mcpServers": { "kelvin": { "command": "/k", "args": ["mcp"] } } }));
        std::fs::write(&path, "// comment\n{}").unwrap();
        assert!(cursor(&path, "/k").unwrap_err().cause.contains("nothing was written"));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "// comment\n{}");
    }

    #[test]
    fn a_users_skill_is_kept_unless_forced_and_then_backed_up() {
        let dir = scratch("skill");
        let path = dir.join("kelvin/SKILL.md");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "my own notes").unwrap();
        let refused = with_skill(&path, "generated", false, &["kelvin-no-such-client"]).unwrap_err();
        assert!(refused.cause.contains("nothing was installed"), "{}", refused.cause);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "my own notes");
        let unregistered = with_skill(&path, "generated", true, &["kelvin-no-such-client"]).unwrap_err();
        assert!(unregistered.cause.contains("could not run kelvin-no-such-client") && unregistered.cause.contains("nothing was installed"), "{}", unregistered.cause);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "my own notes");
        assert!(!path.with_extension("md.bak").exists());
        let wrote = write_skill(&path, "generated", Skill::Theirs("my own notes".to_owned())).unwrap();
        assert!(wrote.contains("SKILL.md.bak"), "{wrote}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "generated");
        assert_eq!(std::fs::read_to_string(path.with_extension("md.bak")).unwrap(), "my own notes");
        write_skill(&path, "newer", Skill::Theirs("generated".to_owned())).unwrap();
        assert_eq!(std::fs::read_to_string(path.with_extension("md.bak")).unwrap(), "my own notes");
        assert_eq!(std::fs::read_to_string(path.with_extension("md.bak2")).unwrap(), "generated");
        assert_eq!(write_skill(&path, "newer", Skill::Current).unwrap(), format!("kept {}, already current", path.display()));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_client_that_refuses_reports_its_own_words() {
        let failed = register(&["sh", "-c", "echo 'MCP server kelvin already exists' >&2; exit 1"]).unwrap_err();
        assert!(failed.cause.contains("MCP server kelvin already exists") && failed.cause.contains("nothing was installed"), "{}", failed.cause);
    }
}
