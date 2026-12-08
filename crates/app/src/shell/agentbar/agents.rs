use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fmt;
use std::path::{Path, PathBuf};

use kelvin_ax::attach::TOKEN_VAR;
use serde::Deserialize;
use serde_json::json;

pub const BRIEF: &str = "You work inside Kelvin, a PCB editor, on the design the user has open. Reach it only through the kelvin tools. Name parts U1, pads U1.3, nets +3V3, layers F.Cu. The summary, check and render tools and kelvin.find use mm. edit and kelvin.apply take whole nanometres or a length with its unit such as 1.5mm; in execute, mm(1.5) writes nanometres, and toMm(x) turns the nanometres that reads such as kelvin.footprints give into mm. An edit, execute or plugin call that changes the design becomes one proposal that the user sees on the canvas and accepts or rejects; the call returns when they decide. Answer in two or three plain sentences.";

const SESSION_ID_MAX: usize = 128;
const PASSED_ENV: [&str; 19] = ["PATH", "HOME", "USER", "LOGNAME", "LANG", "TZ", "TMPDIR", "USERPROFILE", "USERNAME", "HOMEDRIVE", "HOMEPATH", "APPDATA", "LOCALAPPDATA", "SystemRoot", "SystemDrive", "TEMP", "TMP", "PATHEXT", "ComSpec"];
const PASSED_PREFIX: &str = "LC_";
const CODEX_OFF: [&str; 12] = ["shell_tool", "apps", "browser_use", "browser_use_external", "computer_use", "hooks", "image_generation", "in_app_browser", "plugins", "remote_plugin", "view_image", "tool_suggest"];
pub const CODEX_WITHOUT_CONFIG: &str = "Kelvin starts Codex without your config.toml, so its model and provider settings do not apply: sign in with `codex login`, or name your key in agents.json";
const CODEX_TOOL_TIMEOUT_SEC: u32 = 86_400;
const SHARED_TEMP: [&str; 3] = ["/tmp", "/private/tmp", "/var/tmp"];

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

    fn config_home(self) -> Option<&'static str> {
        match self {
            Like::Claude => Some("CLAUDE_CONFIG_DIR"),
            Like::Codex => Some("CODEX_HOME"),
            Like::Droid => None,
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
    env: BTreeMap<String, String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ConfigFile {
    agents: Vec<Configured>,
}

#[derive(Debug, PartialEq)]
pub enum ConfigError {
    Unreadable { file: PathBuf, cause: String },
    Malformed { file: PathBuf, cause: String },
    NoProgram { file: PathBuf, agent: String, program: String },
    UnsetVariable { file: PathBuf, agent: String, key: String, from: String },
    SameName { file: PathBuf, agent: String },
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            ConfigError::Unreadable { file, cause } => write!(f, "{}: {cause}", file.display()),
            ConfigError::Malformed { file, cause } => write!(f, "{}: {cause}; each agent needs name, like (claude, codex or droid) and program", file.display()),
            ConfigError::NoProgram { file, agent, program } => write!(f, "{}: agent {agent} names the program {program}, which is not on this computer", file.display()),
            ConfigError::UnsetVariable { file, agent, key, from } => write!(f, "{}: agent {agent} takes {key} from ${from}, which is not set; write $${from} for a literal $", file.display()),
            ConfigError::SameName { file, agent } => write!(f, "{}: two agents are named {agent}; give each its own name", file.display()),
        }
    }
}

pub struct Ask<'a> {
    pub prompt: &'a str,
    pub session: Option<&'a str>,
    pub kelvin: &'a Path,
    pub port: u16,
    pub token: &'a str,
    pub run: &'a str,
    pub work: &'a Path,
}

pub struct Launch {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub stdin: String,
    pub files: Vec<(PathBuf, String)>,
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

fn value_of(file: &Path, agent: &str, key: String, value: String, lookup: &impl Fn(&str) -> Option<String>) -> Result<(String, String), ConfigError> {
    if let Some(literal) = value.strip_prefix("$$") {
        return Ok((key, format!("${literal}")));
    }
    match value.strip_prefix('$') {
        Some(from) => match lookup(from) {
            Some(value) => Ok((key, value)),
            None => Err(ConfigError::UnsetVariable { file: file.to_path_buf(), agent: agent.to_owned(), key, from: from.to_owned() }),
        },
        None => Ok((key, value)),
    }
}

pub fn configured(file: &Path, dirs: &[PathBuf], lookup: impl Fn(&str) -> Option<String>) -> Result<Vec<Agent>, ConfigError> {
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(ConfigError::Unreadable { file: file.to_path_buf(), cause: error.to_string() }),
    };
    let config: ConfigFile = serde_json::from_str(&text).map_err(|error| ConfigError::Malformed { file: file.to_path_buf(), cause: error.to_string() })?;
    let mut agents: Vec<Agent> = Vec::new();
    for agent in config.agents {
        if agents.iter().any(|known| known.name == agent.name) {
            return Err(ConfigError::SameName { file: file.to_path_buf(), agent: agent.name });
        }
        let program = find_program(&agent.program, dirs).ok_or_else(|| ConfigError::NoProgram { file: file.to_path_buf(), agent: agent.name.clone(), program: agent.program.clone() })?;
        let env = agent.env.into_iter().map(|(key, value)| value_of(file, &agent.name, key, value, &lookup)).collect::<Result<_, _>>()?;
        agents.push(Agent { name: agent.name, like: agent.like, program, env, configured: true });
    }
    Ok(agents)
}

pub const CODEX_UNFENCED_ON_WINDOWS: &str = "Codex is not offered on Windows yet: Kelvin has not yet seen Codex's sandbox hold it to Kelvin's tools and folder there.";

pub fn offered(agents: Vec<Agent>) -> (Vec<Agent>, Option<&'static str>) {
    if !cfg!(windows) || !agents.iter().any(|agent| agent.like == Like::Codex) {
        return (agents, None);
    }
    (agents.into_iter().filter(|agent| agent.like != Like::Codex).collect(), Some(CODEX_UNFENCED_ON_WINDOWS))
}

pub fn listed(detected: Vec<Agent>, configured: Vec<Agent>) -> Vec<Agent> {
    let mut agents: Vec<Agent> = detected.into_iter().filter(|agent| !configured.iter().any(|own| own.name == agent.name)).collect();
    agents.extend(configured);
    agents
}

pub fn session_id_ok(id: &str) -> bool {
    !id.is_empty() && id.len() <= SESSION_ID_MAX && id.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

pub fn passed_env(like: Like, vars: impl IntoIterator<Item = (String, String)>) -> Vec<(String, String)> {
    let own = like.config_home();
    vars.into_iter().filter(|(key, _)| key.starts_with(PASSED_PREFIX) || PASSED_ENV.iter().chain(own.as_ref()).any(|name| name.eq_ignore_ascii_case(key))).collect()
}

fn toml_string(text: &str) -> String {
    serde_json::to_string(text).expect("strings serialize")
}

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|word| (*word).to_owned()).collect()
}

impl Agent {
    pub fn key(&self) -> String {
        format!("{}|{}", self.name, self.program.display())
    }

    pub fn launch(&self, ask: &Ask, vars: Vec<(String, String)>) -> Launch {
        let kelvin = ask.kelvin.to_string_lossy().into_owned();
        let port = ask.port.to_string();
        let work = ask.work.to_string_lossy().into_owned();
        let session = ask.session.filter(|id| session_id_ok(id));
        let home = vars.iter().find(|(key, _)| key == "HOME" || key == "USERPROFILE").map(|(_, value)| PathBuf::from(value));
        let mut env = passed_env(self.like, vars);
        env.retain(|(key, _)| !self.env.iter().any(|(own, _)| own == key));
        env.extend(self.env.iter().cloned());
        env.push(("KELVIN_AGENT_NAME".to_owned(), self.name.clone()));
        env.push(("KELVIN_AGENT_RUN".to_owned(), ask.run.to_owned()));
        env.push((TOKEN_VAR.to_owned(), ask.token.to_owned()));
        let server_env: serde_json::Map<String, serde_json::Value> = [("KELVIN_AGENT_NAME", self.name.as_str()), ("KELVIN_AGENT_RUN", ask.run), ("KELVIN_MCP_TOOLS", "legacy")].iter().map(|(key, value)| ((*key).to_owned(), json!(value))).collect();
        let mcp_config = json!({ "mcpServers": { "kelvin": { "type": "stdio", "command": kelvin, "args": ["mcp", "--attach", port], "env": server_env } } }).to_string();
        let mut files = Vec::new();
        let mut stdin = ask.prompt.to_owned();
        let args = match self.like {
            Like::Claude => {
                let mut args = words(&["-p", "--output-format", "stream-json", "--verbose", "--setting-sources", "user", "--mcp-config", &mcp_config, "--strict-mcp-config", "--tools", "", "--allowedTools", "mcp__kelvin", "--append-system-prompt", BRIEF]);
                if let Some(session) = session {
                    args.extend(words(&["--resume", session]));
                }
                args
            }
            Like::Codex => {
                let mut readable = vec![work.clone()];
                for dir in [self.program.parent().map(Path::to_path_buf), std::fs::canonicalize(&self.program).ok().and_then(|path| path.parent().map(Path::to_path_buf))].into_iter().flatten() {
                    if home.as_ref() == Some(&dir) {
                        continue;
                    }
                    let dir = dir.to_string_lossy().into_owned();
                    if !readable.contains(&dir) {
                        readable.push(dir);
                    }
                }
                let mut filesystem: Vec<String> = readable.iter().map(|dir| format!("{}=\"read\"", toml_string(dir))).collect();
                if cfg!(unix) {
                    filesystem.extend(SHARED_TEMP.iter().map(|dir| format!("{}=\"none\"", toml_string(dir))));
                }
                let filesystem = filesystem.join(",");
                let mut args = words(&["exec", "--json", "--ignore-user-config", "--skip-git-repo-check", "--ignore-rules", "-C", &work]);
                for feature in CODEX_OFF {
                    args.extend(words(&["--disable", feature]));
                }
                for setting in [
                    "approval_policy=\"never\"".to_owned(),
                    "web_search=\"disabled\"".to_owned(),
                    "default_permissions=\"kelvin\"".to_owned(),
                    format!("permissions.kelvin.filesystem={{\":minimal\"=\"read\",{filesystem}}}"),
                    format!("mcp_servers.kelvin.command={}", toml_string(&kelvin)),
                    format!("mcp_servers.kelvin.args=[\"mcp\",\"--attach\",\"{port}\"]"),
                    format!("mcp_servers.kelvin.env={{KELVIN_AGENT_NAME={},KELVIN_AGENT_RUN={},KELVIN_MCP_TOOLS=\"legacy\"}}", toml_string(&self.name), toml_string(ask.run)),
                    format!("mcp_servers.kelvin.env_vars=[\"{TOKEN_VAR}\"]"),
                    format!("mcp_servers.kelvin.tool_timeout_sec={CODEX_TOOL_TIMEOUT_SEC}"),
                ] {
                    args.extend(["-c".to_owned(), setting]);
                }
                if let Some(session) = session {
                    args.extend(words(&["resume", session]));
                } else {
                    stdin = format!("{BRIEF}\n\n{}", ask.prompt);
                }
                args.push("-".to_owned());
                args
            }
            Like::Droid => {
                files.push((ask.work.join(".factory").join("mcp.json"), mcp_config.clone()));
                let mut args = words(&["exec", "-o", "stream-json", "--cwd", &work, "--only-tools", "MCP:kelvin", "--append-system-prompt", BRIEF]);
                if let Some(session) = session {
                    args.extend(words(&["-s", session]));
                }
                args
            }
        };
        Launch { program: self.program.clone(), args, env, stdin, files }
    }
}
