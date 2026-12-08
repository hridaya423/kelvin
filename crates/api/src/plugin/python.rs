// Port of KiCad 10.0.8 scripting/python_manager.cpp (the environment paths, GetVenvInterpreter, IsVenvUsable, IsVenvStale, Execute).

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use super::is_file_executable;

const MAX_OUTPUT_LEN: u64 = 1024 * 1024;

pub struct ProcessResult {
    pub code: i32,
    pub error: String,
}

pub fn python_environment(environments: &Path, namespace: &str) -> Option<PathBuf> {
    let path = environments.join(namespace);
    fs::create_dir_all(&path).ok()?;
    Some(path)
}

pub fn venv_python_path(environment: &Path) -> PathBuf {
    if cfg!(windows) {
        environment.join("Scripts").join("pythonw.exe")
    } else {
        environment.join("bin").join("python")
    }
}

pub fn virtual_python(environments: &Path, namespace: &str) -> Option<PathBuf> {
    let python = venv_python_path(&python_environment(environments, namespace)?);
    is_file_executable(&python).then_some(python)
}

fn config_value(environment: &Path, key: &str) -> Option<String> {
    let text = fs::read(environment.join("pyvenv.cfg")).ok()?;
    let text = String::from_utf8_lossy(&text);
    let lines: Vec<&str> = text.lines().collect();
    let examined = lines.len().saturating_sub(1);
    lines[..examined].iter().map(|line| line.trim()).find(|line| line.starts_with(key)).map(|line| line.split_once('=').map_or("", |(_, value)| value).trim().to_string())
}

pub fn venv_interpreter(environment: &Path) -> Option<String> {
    config_value(environment, "executable").filter(|executable| !executable.is_empty())
}

pub fn is_venv_usable(environment: &Path) -> bool {
    if !is_file_executable(&venv_python_path(environment)) {
        return false;
    }
    venv_interpreter(environment).map_or(true, |interpreter| is_file_executable(Path::new(&interpreter)))
}

fn canonicalize_path(path: &str) -> PathBuf {
    #[cfg(unix)]
    if let Ok(resolved) = fs::canonicalize(path) {
        return resolved;
    }
    super::normalize_dots(&std::path::absolute(path).unwrap_or_else(|_| PathBuf::from(path)))
}

pub fn is_venv_stale(environment: &Path, configured_interpreter: &str) -> bool {
    if let Some(executable) = venv_interpreter(environment) {
        return canonicalize_path(&executable) != canonicalize_path(configured_interpreter);
    }
    if !environment.join("pyvenv.cfg").is_file() {
        return false;
    }
    let Some(home) = config_value(environment, "home").filter(|home| !home.is_empty()) else { return false };
    canonicalize_path(&home) != canonicalize_path(configured_interpreter).parent().map(Path::to_path_buf).unwrap_or_default()
}

fn read_capped(mut stream: impl Read) -> String {
    let mut bytes = Vec::new();
    let _ = stream.by_ref().take(MAX_OUTPUT_LEN).read_to_end(&mut bytes);
    String::from_utf8_lossy(&bytes).into_owned()
}

pub const PROCESS_NOT_CREATED: &str = "Process could not be created";

pub fn spawn(interpreter: &Path, args: &[String], environment: &[(String, String)], directory: Option<&Path>) -> std::io::Result<Child> {
    let mut command = Command::new(interpreter);
    command.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    if !environment.is_empty() {
        command.env_clear().envs(environment.iter().cloned());
    }
    kelvin_engine::offline::tell_child(&mut command);
    if let Some(directory) = directory {
        command.current_dir(directory);
    }
    command.spawn()
}

pub fn finish(mut child: Child) -> ProcessResult {
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let error_reader = std::thread::spawn(move || stderr.map(read_capped).unwrap_or_default());
    if let Some(stdout) = stdout {
        read_capped(stdout);
    }
    let error = error_reader.join().unwrap_or_default();
    let code = child.wait().ok().and_then(|status| status.code()).unwrap_or(-1);
    ProcessResult { code, error }
}

pub fn execute(interpreter: &Path, args: &[String], environment: &[(String, String)], directory: Option<&Path>) -> ProcessResult {
    match spawn(interpreter, args, environment, directory) {
        Ok(child) => finish(child),
        Err(_) => ProcessResult { code: -1, error: PROCESS_NOT_CREATED.to_string() },
    }
}
