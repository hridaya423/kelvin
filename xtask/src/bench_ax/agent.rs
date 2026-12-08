use std::collections::BTreeMap;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

pub const MODEL: &str = "claude-sonnet-5-5";
const BUILT_IN_TOOLS: &str = "Bash,Read,Write,Edit,Glob,Grep";
const BUDGET_USD: &str = "15";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Arm {
    Kelvin,
    Kicad,
}

impl Arm {
    pub fn parse(word: &str) -> Result<Arm, String> {
        match word {
            "kelvin" => Ok(Arm::Kelvin),
            "kicad" => Ok(Arm::Kicad),
            other => Err(format!("arm {other:?} is not kelvin or kicad")),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Arm::Kelvin => "kelvin",
            Arm::Kicad => "kicad",
        }
    }

    pub fn tools_note(self) -> String {
        let stock = stock_dir(self).map(|path| path.display().to_string()).unwrap_or_else(|| "not installed".into());
        match self {
            Arm::Kelvin => format!(
                "Your tools: Kelvin, a design engine that reads and writes KiCad 10 files: the `kelvin` MCP tools, and the `kelvin` shell command on PATH. Do not use KiCad's own programs (kicad-cli, pcbnew), even if you find them. KiCad's stock libraries are in {stock} (footprints, symbols, 3dmodels)."
            ),
            Arm::Kicad => format!(
                "Your tools: KiCad 10.0.8 without its GUI: `kicad-cli` and KiCad's Python with the `pcbnew` module (`kipython script.py`), both on PATH. KiCad's stock libraries are in {stock} (footprints, symbols, 3dmodels)."
            ),
        }
    }
}

pub fn mcp_tools() -> &'static str {
    if std::env::var("KELVIN_MCP_TOOLS").is_ok_and(|word| word == "legacy") { "legacy" } else { "default" }
}

fn stock_dir(arm: Arm) -> Option<PathBuf> {
    match arm {
        Arm::Kelvin => kelvin_engine::project::env_vars::stock_data_dir(),
        Arm::Kicad => Some(crate::kicad_cli::install().join("share").join("kicad")),
    }
}

fn install_kelvin(client: &Path, kelvin: &Path) -> Result<Value, String> {
    let claude = client.join(".claude");
    fs::create_dir_all(&claude).map_err(|e| e.to_string())?;
    let done = Command::new(kelvin).args(["ax", "setup", "--install", "claude-code"]).env("CLAUDE_CONFIG_DIR", &claude).output().map_err(|e| format!("run {}: {e}", kelvin.display()))?;
    if !done.status.success() {
        return Err(format!("kelvin ax setup failed: {}{}", String::from_utf8_lossy(&done.stdout), String::from_utf8_lossy(&done.stderr)));
    }
    let written = claude.join(".claude.json");
    let text = fs::read_to_string(&written).map_err(|e| format!("read {}: {e}", written.display()))?;
    let registered: Value = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", written.display()))?;
    Ok(json!({"mcpServers": registered["mcpServers"]}))
}

fn tool_path(arm: Arm, run_dir: &Path, kelvin: Option<&Path>) -> Result<PathBuf, String> {
    let bin = run_dir.join("bin");
    fs::create_dir_all(&bin).map_err(|e| e.to_string())?;
    match (arm, kelvin) {
        (Arm::Kelvin, Some(kelvin)) => {
            let script = format!("#!/bin/sh\nexec \"{}\" \"$@\"\n", kelvin.display());
            write_script(&bin.join("kelvin"), &script)?;
        }
        _ => {
            for (name, script) in crate::kicad_cli::agent_wrappers() {
                write_script(&bin.join(name), &script)?;
            }
        }
    }
    Ok(bin)
}

fn write_script(path: &Path, text: &str) -> Result<(), String> {
    fs::write(path, text).map_err(|e| format!("write {}: {e}", path.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn run(arm: Arm, run_dir: &Path, kelvin: Option<&Path>, limit: Duration) -> Result<Value, String> {
    let work = run_dir.join("work");
    let config = run_dir.join("mcp.json");
    let client = run_dir.join("client");
    let servers = match (arm, kelvin) {
        (Arm::Kelvin, Some(kelvin)) => install_kelvin(&client, kelvin)?,
        _ => json!({"mcpServers": {}}),
    };
    crate::bench_ax::write_json(&config, &servers)?;
    let bin = tool_path(arm, run_dir, kelvin)?;
    let path = std::env::join_paths(std::iter::once(bin).chain(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())))
        .map_err(|e| e.to_string())?;
    let transcript = run_dir.join("transcript.jsonl");
    let mut command = Command::new(claude_program());
    command
        .current_dir(&work)
        .args(["-p", "--model", MODEL, "--output-format", "stream-json", "--verbose"])
        .args(["--strict-mcp-config", "--mcp-config"])
        .arg(&config)
        .args(["--permission-mode", "bypassPermissions", "--no-session-persistence", "--max-budget-usd", BUDGET_USD])
        .env("PATH", path)
        .env("CLAUDE_CODE_DISABLE_AUTO_MEMORY", "1")
        .stdin(File::open(run_dir.join("prompt.txt")).map_err(|e| e.to_string())?)
        .stdout(File::create(&transcript).map_err(|e| e.to_string())?)
        .stderr(File::create(run_dir.join("stderr.txt")).map_err(|e| e.to_string())?);
    match arm {
        Arm::Kicad => {
            command.args(["--setting-sources", "", "--disable-slash-commands", "--tools", BUILT_IN_TOOLS]);
            command.envs(crate::kicad_cli::private_environment());
        }
        Arm::Kelvin => {
            command.args(["--setting-sources", "project", "--tools", &format!("{BUILT_IN_TOOLS},Skill"), "--add-dir"]).arg(&client);
            command.env("CLAUDE_CODE_DISABLE_BUNDLED_SKILLS", "1");
        }
    }
    let started_at = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let started = Instant::now();
    let ended = crate::oracle_run::run_child(&mut command, limit);
    let wall_s = started.elapsed().as_secs_f64();
    let text = fs::read_to_string(&transcript).map_err(|e| e.to_string())?;
    let mut record = summarize(&text);
    record["arm"] = json!(arm.name());
    if arm == Arm::Kelvin {
        record["mcp_tools"] = json!(mcp_tools());
    }
    record["wall_s"] = json!((wall_s * 10.0).round() / 10.0);
    record["started_unix"] = json!(started_at);
    record["host"] = json!(if cfg!(windows) { "windows-pc" } else { "macbook" });
    record["exit"] = match ended {
        Ok(code) => json!(code),
        Err(reason) => json!(reason),
    };
    Ok(record)
}

fn claude_program() -> PathBuf {
    std::env::var_os("BENCH_AX_CLAUDE").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("claude"))
}

pub fn summarize(transcript: &str) -> Value {
    let mut tools: BTreeMap<String, u64> = BTreeMap::new();
    let mut result_bytes = 0usize;
    let mut init = Value::Null;
    let mut result = Value::Null;
    for line in transcript.lines() {
        let Ok(event) = serde_json::from_str::<Value>(line) else { continue };
        match event["type"].as_str() {
            Some("system") if event["subtype"] == "init" => init = event,
            Some("assistant") => {
                for block in event["message"]["content"].as_array().into_iter().flatten() {
                    if block["type"] == "tool_use" {
                        *tools.entry(block["name"].as_str().unwrap_or("?").to_string()).or_default() += 1;
                    }
                }
            }
            Some("user") => {
                for block in event["message"]["content"].as_array().into_iter().flatten() {
                    if block["type"] == "tool_result" {
                        result_bytes += tool_result_bytes(&block["content"]);
                    }
                }
            }
            Some("result") => result = event,
            _ => {}
        }
    }
    let mut input = 0u64;
    let mut cache_read = 0u64;
    let mut cache_write = 0u64;
    let mut output = 0u64;
    let mut cost = 0f64;
    let mut models = Vec::new();
    for (model, usage) in result["modelUsage"].as_object().into_iter().flatten() {
        input += usage["inputTokens"].as_u64().unwrap_or(0);
        cache_read += usage["cacheReadInputTokens"].as_u64().unwrap_or(0);
        cache_write += usage["cacheCreationInputTokens"].as_u64().unwrap_or(0);
        output += usage["outputTokens"].as_u64().unwrap_or(0);
        cost += usage["costUSD"].as_f64().unwrap_or(0.0);
        models.push(model.clone());
    }
    let calls: u64 = tools.values().sum();
    let mcp_calls: u64 = tools.iter().filter(|(name, _)| name.starts_with("mcp__")).map(|(_, n)| n).sum();
    json!({
        "model": init["model"],
        "models_billed": models,
        "claude_code": init["claude_code_version"],
        "tools_offered": init["tools"].as_array().map(|list| list.len()).unwrap_or(0),
        "mcp_servers": init["mcp_servers"],
        "tokens": {
            "input": input,
            "cache_read": cache_read,
            "cache_write": cache_write,
            "output": output,
            "total": input + cache_read + cache_write + output,
        },
        "cost_usd": (cost * 10000.0).round() / 10000.0,
        "turns": result["num_turns"],
        "tool_calls": {"total": calls, "mcp": mcp_calls, "by_tool": tools},
        "tool_result_bytes": result_bytes,
        "stop": result["subtype"],
        "is_error": result["is_error"],
        "final": result["result"],
    })
}

fn tool_result_bytes(content: &Value) -> usize {
    match content {
        Value::String(text) => text.len(),
        Value::Array(blocks) => blocks
            .iter()
            .map(|block| match block["type"].as_str() {
                Some("text") => block["text"].as_str().map_or(0, str::len),
                Some("image") => block["source"]["data"].as_str().map_or(0, str::len),
                _ => 0,
            })
            .sum(),
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::summarize;

    #[test]
    fn a_transcript_gives_tokens_calls_and_tool_output() {
        let transcript = [
            r#"{"type":"system","subtype":"init","model":"claude-sonnet-5-5","claude_code_version":"2.1.336","tools":["Bash","mcp__kelvin__find"],"mcp_servers":[]}"#,
            r#"{"type":"assistant","message":{"content":[{"type":"text","text":"x"},{"type":"tool_use","name":"mcp__kelvin__find","input":{}}]}}"#,
            r#"{"type":"user","message":{"content":[{"type":"tool_result","content":[{"type":"text","text":"12345"}]}]}}"#,
            r#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Bash","input":{}}]}}"#,
            r#"{"type":"user","message":{"content":[{"type":"tool_result","content":"abc"}]}}"#,
            r#"{"type":"result","subtype":"success","is_error":false,"num_turns":3,"result":"done","modelUsage":{"claude-sonnet-5-5":{"inputTokens":10,"outputTokens":5,"cacheReadInputTokens":100,"cacheCreationInputTokens":20,"costUSD":0.5},"claude-haiku-5-5":{"inputTokens":7,"outputTokens":1,"cacheReadInputTokens":0,"cacheCreationInputTokens":0,"costUSD":0.01}}}"#,
        ]
        .join("\n");
        let record = summarize(&transcript);
        assert_eq!(record["tokens"]["total"], 143);
        assert_eq!(record["tool_calls"]["total"], 2);
        assert_eq!(record["tool_calls"]["mcp"], 1);
        assert_eq!(record["tool_result_bytes"], 8);
        assert_eq!(record["turns"], 3);
    }
}
