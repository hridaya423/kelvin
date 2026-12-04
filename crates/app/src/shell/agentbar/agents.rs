use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::json;

pub const BRIEF: &str = "You work inside Kelvin, a PCB editor, on the design the user has open. Reach it only through the kelvin tools. Name parts U1, pads U1.3, nets +3V3, layers F.Cu; lengths are mm. Each edit call becomes one proposal that the user sees on the canvas and accepts or rejects; the call returns when they decide. Answer in two or three plain sentences.";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Like {
    Claude,
    Codex,
    Droid,
}

impl Like {
    pub const ALL: [Like; 3] = [Like::Claude, Like::Codex, Like::Droid];

    fn program(self) -> &'static str {
        match self {
            Like::Claude => "claude",
            Like::Codex => "codex",
            Like::Droid => "droid",
        }
    }

    fn shown(self) -> &'static str {
        match self {
            Like::Claude => "Claude",
            Like::Codex => "Codex",
            Like::Droid => "Droid",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Agent {
    pub name: String,
    pub like: Like,
    pub program: PathBuf,
    pub env: Vec<(String, String)>,
    pub configured: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Configured {
    name: String,
    like: Like,
    program: String,
    #[serde(default)]
    env: std::collections::BTreeMap<String, String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ConfigFile {
    agents: Vec<Configured>,
}

pub struct Ask<'a> {
    pub prompt: &'a str,
    pub session: Option<&'a str>,
    pub kelvin: &'a Path,
    pub port: u16,
    pub run: &'a str,
    pub mcp_file: &'a Path,
}

pub struct Launch {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub mcp_config: String,
}

fn executable(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        path.metadata().is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        path.is_file()
    }
}

fn names_of(program: &str) -> Vec<String> {
    if cfg!(windows) { ["exe", "cmd", "bat"].iter().map(|ext| format!("{program}.{ext}")).collect() } else { vec![program.to_owned()] }
}

pub fn search_dirs(path: Option<&OsStr>, home: Option<&Path>) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = path.map(|path| std::env::split_paths(path).collect()).unwrap_or_default();
    if let Some(home) = home {
        dirs.extend([".local/bin", ".claude/local", ".npm-global/bin", ".bun/bin", ".factory/bin"].iter().map(|dir| home.join(dir)));
    }
    if cfg!(unix) {
        dirs.extend(["/opt/homebrew/bin", "/usr/local/bin"].iter().map(PathBuf::from));
    }
    dirs
}

pub fn find_program(program: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    if program.contains(std::path::MAIN_SEPARATOR) || program.contains('/') {
        let path = PathBuf::from(program);
        return executable(&path).then_some(path);
    }
    dirs.iter().flat_map(|dir| names_of(program).into_iter().map(move |name| dir.join(name))).find(|candidate| executable(candidate))
}

pub fn detect(dirs: &[PathBuf]) -> Vec<Agent> {
    Like::ALL.iter().filter_map(|&like| find_program(like.program(), dirs).map(|program| Agent { name: like.shown().to_owned(), like, program, env: Vec::new(), configured: false })).collect()
}

pub fn configured(file: &Path, dirs: &[PathBuf]) -> Result<Vec<Agent>, String> {
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(format!("{}: {error}", file.display())),
    };
    let config: ConfigFile = serde_json::from_str(&text).map_err(|error| format!("{}: {error}; each agent needs name, like (claude, codex or droid) and program", file.display()))?;
    config
        .agents
        .into_iter()
        .map(|agent| {
            let program = find_program(&agent.program, dirs).ok_or_else(|| format!("{}: agent {} names the program {}, which is not on this computer", file.display(), agent.name, agent.program))?;
            let env = agent
                .env
                .into_iter()
                .map(|(key, value)| match value.strip_prefix('$') {
                    Some(from) => std::env::var(from).map(|value| (key.clone(), value)).map_err(|_| format!("{}: agent {} takes {key} from ${from}, which is not set", file.display(), agent.name)),
                    None => Ok((key, value)),
                })
                .collect::<Result<_, _>>()?;
            Ok(Agent { name: agent.name, like: agent.like, program, env, configured: true })
        })
        .collect()
}

fn toml_string(text: &str) -> String {
    serde_json::to_string(text).expect("strings serialize")
}

impl Agent {
    pub fn launch(&self, ask: &Ask) -> Launch {
        let kelvin = ask.kelvin.to_string_lossy().into_owned();
        let port = ask.port.to_string();
        let mut env = self.env.clone();
        env.push(("KELVIN_AGENT_NAME".to_owned(), self.name.clone()));
        env.push(("KELVIN_AGENT_RUN".to_owned(), ask.run.to_owned()));
        let server_env: serde_json::Map<String, serde_json::Value> = [("KELVIN_AGENT_NAME", self.name.as_str()), ("KELVIN_AGENT_RUN", ask.run)].iter().map(|(key, value)| ((*key).to_owned(), json!(value))).collect();
        let mcp_config = json!({ "mcpServers": { "kelvin": { "type": "stdio", "command": kelvin, "args": ["mcp", "--attach", port], "env": server_env } } }).to_string();
        let file = ask.mcp_file.to_string_lossy().into_owned();
        let words = |list: &[&str]| list.iter().map(|word| (*word).to_owned()).collect::<Vec<String>>();
        let args = match self.like {
            Like::Claude => {
                let mut args = words(&["-p", ask.prompt, "--output-format", "stream-json", "--verbose", "--mcp-config", &file, "--strict-mcp-config", "--allowedTools", "mcp__kelvin", "--tools", "", "--append-system-prompt", BRIEF]);
                if let Some(session) = ask.session {
                    args.extend(words(&["--resume", session]));
                }
                args
            }
            Like::Codex => {
                let mut args = words(&["exec"]);
                if let Some(session) = ask.session {
                    args.extend(words(&["resume", session]));
                }
                args.extend(words(&["--json", "--skip-git-repo-check", "-s", "read-only"]));
                for setting in [
                    format!("mcp_servers.kelvin.command={}", toml_string(&kelvin)),
                    format!("mcp_servers.kelvin.args=[\"mcp\",\"--attach\",\"{port}\"]"),
                    format!("mcp_servers.kelvin.env={{KELVIN_AGENT_NAME={},KELVIN_AGENT_RUN={}}}", toml_string(&self.name), toml_string(ask.run)),
                ] {
                    args.extend(["-c".to_owned(), setting]);
                }
                let prompt = if ask.session.is_some() { ask.prompt.to_owned() } else { format!("{BRIEF}\n\n{}", ask.prompt) };
                args.push(prompt);
                args
            }
            Like::Droid => {
                let mut args = words(&["exec", "-o", "stream-json", "--settings", &file, "--append-system-prompt", BRIEF]);
                if let Some(session) = ask.session {
                    args.extend(words(&["-s", session]));
                }
                args.push(ask.prompt.to_owned());
                args
            }
        };
        Launch { program: self.program.clone(), args, env, mcp_config }
    }
}
