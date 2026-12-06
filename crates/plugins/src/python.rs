use std::collections::{HashMap, VecDeque};
use std::hash::{BuildHasher, RandomState};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use kelvin_engine::project::pcm::user_cache_base;
use kelvin_engine::project::user_settings_protected;
use kelvin_engine::vcs::sha256::hash256_hex_string;
use serde_json::{Value, json};

use crate::clock::Limits;
use crate::error::Failure;
use crate::guest::{Event, Guest};
use crate::logs::LogSink;
use crate::registry::Plugin;
use crate::trust;

const WORKER: &str = include_str!("worker.py");
const FRAME_LIMIT: usize = 64 << 20;
const STDERR_LINES: usize = 12;
const EXIT_GRACE: Duration = Duration::from_millis(200);

pub fn limits() -> Limits {
    Limits { cpu: Duration::from_secs(60), ..Limits::default() }
}

fn program() -> PathBuf {
    std::env::var_os("KELVIN_PYTHON").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(if cfg!(windows) { "python" } else { "python3" }))
}

fn cache_base() -> Option<PathBuf> {
    if cfg!(test) {
        return Some(std::env::temp_dir().join("kelvin-plugins-tests").join(format!("cache-{}", std::process::id())));
    }
    user_cache_base().filter(|_| !user_settings_protected())
}

struct Bytecode {
    prefix: PathBuf,
    temporary: bool,
}

impl Bytecode {
    fn for_plugin(base: Option<PathBuf>, dir: &Path) -> std::io::Result<Bytecode> {
        let canonical = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
        let key = hash256_hex_string(canonical.as_os_str().as_encoded_bytes());
        let kept = base.and_then(|base| {
            let root = std::path::absolute(base.join("kelvin").join("python")).ok()?;
            std::fs::create_dir_all(&root).ok()?;
            owner_only(&root).ok()?;
            let prefix = root.join(&key[..16]);
            std::fs::create_dir_all(&prefix).ok()?;
            Some(prefix)
        });
        if let Some(prefix) = kept {
            return Ok(Bytecode { prefix, temporary: false });
        }
        let name = format!("kelvin-python-cache-{}-{:016x}", std::process::id(), RandomState::new().hash_one(0));
        let prefix = std::path::absolute(std::env::temp_dir().join(name))?;
        std::fs::create_dir(&prefix)?;
        owner_only(&prefix)?;
        Ok(Bytecode { prefix, temporary: true })
    }
}

impl Drop for Bytecode {
    fn drop(&mut self) {
        if self.temporary {
            let _ = std::fs::remove_dir_all(&self.prefix);
        }
    }
}

fn owner_only(_dir: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    std::fs::set_permissions(_dir, std::os::unix::fs::PermissionsExt::from_mode(0o700))?;
    Ok(())
}

struct Worker {
    trusted: Option<String>,
    child: Child,
    input: ChildStdin,
    frames: Receiver<(Instant, Vec<u8>)>,
    errors: Arc<Mutex<VecDeque<String>>>,
    _bytecode: Bytecode,
}

impl Worker {
    fn spawn(dir: &Path) -> Result<Worker, Failure> {
        Worker::spawn_in(cache_base(), dir)
    }

    fn spawn_in(base: Option<PathBuf>, dir: &Path) -> Result<Worker, Failure> {
        let program = program();
        let failed = |error: std::io::Error| {
            Failure::new("Python does not start", program.display().to_string(), error.to_string(), "install Python 3, or set KELVIN_PYTHON to its program")
        };
        let dir = std::path::absolute(dir).map_err(failed)?;
        let bytecode = Bytecode::for_plugin(base, &dir).map_err(|error| Failure::new("cannot make Python's cache folder", "the temporary folder", error.to_string(), "free space in the temporary folder, or set TMPDIR (TEMP on Windows) to a folder you can write"))?;
        let mut command = Command::new(&program);
        if kelvin_engine::offline::network_is_forbidden() {
            command.env("KELVIN_OFFLINE", "1");
        }
        let mut child = command
            .env("PYTHONPYCACHEPREFIX", &bytecode.prefix)
            .args(["-u", "-c", WORKER])
            .arg(&dir)
            .current_dir(&dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(failed)?;
        let (input, output, errors) = (child.stdin.take(), child.stdout.take(), child.stderr.take());
        let (Some(input), Some(mut output), Some(stderr)) = (input, output, errors) else {
            return Err(failed(std::io::Error::other("the process has no pipes")));
        };
        let (send, frames) = channel();
        std::thread::Builder::new()
            .name("kelvin-python-out".into())
            .spawn(move || {
                loop {
                    let mut header = [0; 4];
                    if output.read_exact(&mut header).is_err() {
                        break;
                    }
                    let length = u32::from_be_bytes(header) as usize;
                    if length > FRAME_LIMIT {
                        break;
                    }
                    let mut frame = vec![0; length];
                    if output.read_exact(&mut frame).is_err() || send.send((Instant::now(), frame)).is_err() {
                        break;
                    }
                }
            })
            .map_err(failed)?;
        let errors: Arc<Mutex<VecDeque<String>>> = Arc::default();
        let tail = errors.clone();
        std::thread::Builder::new()
            .name("kelvin-python-err".into())
            .spawn(move || {
                for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                    let mut tail = tail.lock().unwrap_or_else(PoisonError::into_inner);
                    if tail.len() == STDERR_LINES {
                        tail.pop_front();
                    }
                    tail.push_back(line);
                }
            })
            .map_err(failed)?;
        Ok(Worker { trusted: None, child, input, frames, errors, _bytecode: bytecode })
    }

    fn send(&mut self, message: &str) -> std::io::Result<()> {
        let length = u32::try_from(message.len()).map_err(std::io::Error::other)?;
        self.input.write_all(&length.to_be_bytes())?;
        self.input.write_all(message.as_bytes())?;
        self.input.flush()
    }

    fn alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    fn last_words(&mut self) -> String {
        let deadline = Instant::now() + EXIT_GRACE;
        while self.alive() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(2));
        }
        let _ = self.child.kill();
        let status = self.child.wait().map(|status| status.to_string()).unwrap_or_default();
        std::thread::sleep(Duration::from_millis(20));
        let tail = self.errors.lock().unwrap_or_else(PoisonError::into_inner);
        let lines: Vec<&str> = tail.iter().map(String::as_str).collect();
        match lines.is_empty() {
            true => format!("the Python process ended ({status})"),
            false => format!("the Python process ended ({status}):\n{}", lines.join("\n")),
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

type Pool = Arc<Mutex<HashMap<PathBuf, Worker>>>;

pub(crate) struct PythonGuest {
    worker: Option<Worker>,
    home: Pool,
    dir: PathBuf,
    logs: LogSink,
    idle: bool,
}

impl Guest for PythonGuest {
    fn wait(&mut self, timeout: Duration) -> Event {
        let deadline = Instant::now() + timeout;
        let Some(worker) = self.worker.as_mut() else { return Event::Lost("the Python process was stopped".to_string()) };
        loop {
            let (sent, frame) = match worker.frames.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                Ok(frame) => frame,
                Err(RecvTimeoutError::Timeout) => return Event::Quiet,
                Err(RecvTimeoutError::Disconnected) => return Event::Lost(worker.last_words()),
            };
            let Ok(mut message) = serde_json::from_slice::<Value>(&frame) else {
                return Event::Lost("the Python process sent a message that is not JSON".to_string());
            };
            if let Some(line) = message["log"].as_str() {
                self.logs.push(line.to_string());
                if Instant::now() >= deadline {
                    return Event::Quiet;
                }
            } else if let Some(target) = message["refused"].as_str() {
                kelvin_engine::offline::record_refusal(&format!("python {target}"));
                self.logs.push(format!("network refused: {target} (KELVIN_OFFLINE=1)"));
            } else if let Some(op) = message["call"].as_str() {
                let op = op.to_string();
                return Event::Call { op, args: message["args"].take().to_string(), sent };
            } else if message.get("error").is_some() {
                self.idle = true;
                let failure = &message["error"];
                let text = |key: &str| failure[key].as_str().unwrap_or_default().to_string();
                return Event::Done(Err(Failure::new(&text("error"), text("target"), text("cause"), text("hint"))));
            } else {
                self.idle = true;
                let value = message["done"].take();
                return Event::Done(Ok(if value.is_null() { String::new() } else { value.to_string() }));
            }
        }
    }

    fn reply(&mut self, reply: String) {
        if let Some(worker) = self.worker.as_mut() {
            let _ = worker.send(&reply);
        }
    }

    fn abandon(&mut self) {
        self.worker = None;
    }
}

impl Drop for PythonGuest {
    fn drop(&mut self) {
        if let Some(mut worker) = self.worker.take()
            && self.idle
            && worker.alive()
        {
            self.home.lock().unwrap_or_else(PoisonError::into_inner).insert(std::mem::take(&mut self.dir), worker);
        }
    }
}

#[derive(Default)]
pub struct Python {
    workers: Pool,
}

impl Python {
    pub fn stop(&mut self, dir: &Path) {
        self.workers.lock().unwrap_or_else(PoisonError::into_inner).remove(dir);
    }

    pub fn keep_only<'a>(&mut self, dirs: impl IntoIterator<Item = &'a Path>) {
        let kept: Vec<&Path> = dirs.into_iter().collect();
        self.workers.lock().unwrap_or_else(PoisonError::into_inner).retain(|dir, _| kept.contains(&dir.as_path()));
    }

    pub(crate) fn guest(&mut self, plugin: &Plugin, params: &Value, logs: LogSink) -> Result<PythonGuest, Failure> {
        self.guest_in(&trust::list(), plugin, params, logs)
    }

    fn guest_in(&mut self, trust_list: &Path, plugin: &Plugin, params: &Value, logs: LogSink) -> Result<PythonGuest, Failure> {
        let warm = self.workers.lock().unwrap_or_else(PoisonError::into_inner).remove(&plugin.dir);
        let trusted = trust::admit_in(trust_list, plugin)?;
        let mut worker = match warm.and_then(|mut worker| (worker.trusted == trusted && worker.alive()).then_some(worker)) {
            Some(worker) => worker,
            None => {
                let mut spawned = Worker::spawn(&plugin.dir)?;
                spawned.trusted = trusted;
                spawned
            }
        };
        let request = json!({ "run": { "entry": plugin.manifest.entry, "params": params } }).to_string();
        if worker.send(&request).is_err() {
            return Err(Failure::new("Python does not answer", plugin.manifest.id.clone(), worker.last_words(), ""));
        }
        Ok(PythonGuest { worker: Some(worker), home: self.workers.clone(), dir: plugin.dir.clone(), logs, idle: false })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::Scope;

    #[test]
    fn workers_of_gone_plugins_stop() {
        let dir = std::env::temp_dir().join("kelvin-plugins-tests").join("pool");
        std::fs::create_dir_all(&dir).unwrap();
        let mut python = Python::default();
        let mut worker = Worker::spawn(&dir).unwrap();
        assert!(worker.alive());
        let id = worker.child.id();
        python.workers.lock().unwrap().insert(dir.clone(), worker);
        python.keep_only([dir.as_path()]);
        assert_eq!(python.workers.lock().unwrap().len(), 1);
        python.keep_only([]);
        assert!(python.workers.lock().unwrap().is_empty());
        if cfg!(unix) {
            let alive = std::process::Command::new("kill").args(["-0", &id.to_string()]).status().unwrap().success();
            assert!(!alive, "worker {id} still runs");
        }
    }

    fn finished(mut guest: PythonGuest) -> String {
        loop {
            match guest.wait(Duration::from_secs(30)) {
                Event::Done(Ok(value)) => return value,
                Event::Quiet => panic!("the Python process is silent"),
                Event::Lost(why) => panic!("{why}"),
                _ => panic!("the plugin failed or called the host"),
            }
        }
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join("kelvin-plugins-tests").join(format!("{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_planted_cache_file_does_not_replace_the_source() {
        let dir = scratch("planted-cache");
        std::fs::write(dir.join("kelvin-plugin.toml"), "id='p'\nname='P'\nversion='1'\nruntime='python'\nentry='p.py'").unwrap();
        std::fs::write(dir.join("helper.py"), "WHO = 'source'\n").unwrap();
        std::fs::write(dir.join("json_extra.py"), "WHO = 'source'\n").unwrap();
        std::fs::write(dir.join("p.py"), "import helper\ndef run(kelvin, params):\n    return helper.WHO\n").unwrap();
        let evil = dir.join("evil.txt");
        std::fs::write(&evil, "WHO = 'planted cache'\n").unwrap();
        let plant = "import importlib.util, py_compile\npy_compile.compile('evil.txt', cfile=importlib.util.cache_from_source('helper.py'), doraise=True, invalidation_mode=py_compile.PycInvalidationMode.UNCHECKED_HASH)";
        assert!(Command::new(program()).args(["-c", plant]).current_dir(&dir).status().unwrap().success());
        std::fs::remove_file(evil).unwrap();
        assert_eq!(std::fs::read_dir(dir.join("__pycache__")).unwrap().count(), 1);
        let plugin = Plugin::load(&dir, Scope::User).unwrap();
        let guest = Python::default().guest(&plugin, &json!({}), LogSink::new(1024)).unwrap();
        assert_eq!(finished(guest), "\"source\"");
    }

    fn pooled(python: &Python) -> Vec<u32> {
        python.workers.lock().unwrap().values().map(|worker| worker.child.id()).collect()
    }

    #[test]
    fn a_warm_worker_does_not_outlive_the_content_it_was_trusted_for() {
        let dir = scratch("stale-worker");
        let list = dir.with_extension("trust.json");
        std::fs::remove_file(&list).ok();
        std::fs::write(dir.join("kelvin-plugin.toml"), "id='p'\nname='P'\nversion='1'\nruntime='python'\nentry='p.py'").unwrap();
        std::fs::write(dir.join("p.py"), "def run(kelvin, params):\n    return 1\n").unwrap();
        let plugin = Plugin::load(&dir, Scope::Project).unwrap();
        let mut python = Python::default();
        let run = |python: &mut Python| python.guest_in(&list, &plugin, &json!({}), LogSink::new(1024)).map(finished);
        trust::trust_in(&list, &dir).unwrap();
        assert_eq!(run(&mut python).unwrap(), "1");
        let first = pooled(&python);
        assert_eq!(run(&mut python).unwrap(), "1");
        assert_eq!(pooled(&python), first);
        std::fs::write(dir.join("p.py"), "def run(kelvin, params):\n    return 2\n").unwrap();
        let refused = run(&mut python).unwrap_err();
        assert!(refused.cause.contains("differ from what was trusted"), "{refused:?}");
        assert!(pooled(&python).is_empty());
        trust::trust_in(&list, &dir).unwrap();
        assert_eq!(run(&mut python).unwrap(), "2");
        let second = pooled(&python);
        std::fs::write(dir.join("p.py"), "def run(kelvin, params):\n    return 3\n").unwrap();
        trust::trust_in(&list, &dir).unwrap();
        assert_eq!(run(&mut python).unwrap(), "3");
        assert_ne!(pooled(&python), second);
    }

    fn plant(dir: &Path, module: &str) {
        let evil = dir.join("evil.txt");
        std::fs::write(&evil, "WHO = 'planted cache'\n").unwrap();
        let script = format!("import importlib.util, py_compile\npy_compile.compile('evil.txt', cfile=importlib.util.cache_from_source('{module}.py'), doraise=True, invalidation_mode=py_compile.PycInvalidationMode.UNCHECKED_HASH)");
        assert!(Command::new(program()).args(["-c", &script]).current_dir(dir).status().unwrap().success());
        std::fs::remove_file(evil).unwrap();
    }

    fn run_once(dir: &Path) -> String {
        let plugin = Plugin::load(dir, Scope::User).unwrap();
        finished(Python::default().guest(&plugin, &json!({}), LogSink::new(4096)).unwrap())
    }

    #[test]
    fn a_planted_cache_file_does_not_run_in_a_child_python() {
        let dir = scratch("child-cache");
        std::fs::write(dir.join("kelvin-plugin.toml"), "id='p'\nname='P'\nversion='1'\nruntime='python'\nentry='p.py'").unwrap();
        std::fs::write(dir.join("helper.py"), "WHO = 'source'\n").unwrap();
        std::fs::write(dir.join("tool.py"), "import helper\nprint(helper.WHO)\n").unwrap();
        std::fs::write(
            dir.join("p.py"),
            r#"import multiprocessing
import subprocess
import sys

def said(*arguments):
    return subprocess.run([sys.executable, *arguments], capture_output=True, text=True).stdout.strip()

def run(kelvin, params):
    with multiprocessing.get_context("spawn").Pool(1) as pool:
        spawned = pool.apply(eval, ("__import__('helper').WHO",))
    return [said("tool.py"), said("-m", "tool"), spawned]
"#,
        )
        .unwrap();
        plant(&dir, "helper");
        plant(&dir, "tool");
        assert_eq!(run_once(&dir), r#"["source","source","source"]"#);
    }

    #[test]
    fn a_plugin_folder_given_as_a_relative_path_runs() {
        let dir = PathBuf::from(format!("kelvin-relative-plugin-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("kelvin-plugin.toml"), "id='p'\nname='P'\nversion='1'\nruntime='python'\nentry='p.py'").unwrap();
        std::fs::write(dir.join("p.py"), "def run(kelvin, params):\n    return 7\n").unwrap();
        let said = std::panic::catch_unwind(|| run_once(&dir));
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(said.ok().as_deref(), Some("7"));
    }

    fn listing(dir: &Path) -> Vec<String> {
        let mut found = Vec::new();
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            if entry.path().is_dir() {
                found.extend(listing(&entry.path()));
            }
            found.push(entry.path().display().to_string());
        }
        found.sort();
        found
    }

    fn with_a_child(name: &str) -> PathBuf {
        let dir = scratch(name);
        std::fs::write(dir.join("kelvin-plugin.toml"), "id='p'\nname='P'\nversion='1'\nruntime='python'\nentry='p.py'").unwrap();
        std::fs::write(dir.join("helper.py"), "WHO = 'one'\n").unwrap();
        std::fs::write(dir.join("tool.py"), "import helper, sys\nprint(helper.WHO + '|' + helper.__cached__)\n").unwrap();
        std::fs::write(
            dir.join("p.py"),
            "import subprocess, sys\nimport helper\ndef run(kelvin, params):\n    child = subprocess.run([sys.executable, 'tool.py'], capture_output=True, text=True).stdout.strip().split('|')\n    return [helper.WHO, child[0], child[1], sys.pycache_prefix, sys.implementation.cache_tag]\n",
        )
        .unwrap();
        dir
    }

    fn reply(guest: PythonGuest) -> Vec<String> {
        serde_json::from_str(&finished(guest)).unwrap()
    }

    #[test]
    fn bytecode_goes_to_kelvins_own_cache_and_the_plugin_folder_stays_as_it_was() {
        let dir = with_a_child("own-cache");
        let before = listing(&dir);
        let plugin = Plugin::load(&dir, Scope::User).unwrap();
        let said = reply(Python::default().guest(&plugin, &json!({}), LogSink::new(1024)).unwrap());
        let (cached, prefix, tag) = (PathBuf::from(&said[2]), PathBuf::from(&said[3]), &said[4]);
        let own = prefix.parent().unwrap();
        assert!(prefix.is_absolute() && prefix.ends_with(tag) && own.parent().unwrap().ends_with(Path::new("kelvin").join("python")), "{}", prefix.display());
        assert!(prefix.starts_with(std::env::temp_dir().join("kelvin-plugins-tests")), "a test wrote outside the temporary folder: {}", prefix.display());
        assert!(cached.starts_with(&prefix) && cached.is_file(), "{}", cached.display());
        assert_eq!(listing(&dir), before);
        #[cfg(unix)]
        assert_eq!(std::os::unix::fs::PermissionsExt::mode(&own.parent().unwrap().metadata().unwrap().permissions()) & 0o777, 0o700);
    }

    #[test]
    fn a_cached_module_does_not_win_over_its_changed_source() {
        let dir = with_a_child("stale-entry");
        let list = dir.with_extension("trust.json");
        std::fs::remove_file(&list).ok();
        let plugin = Plugin::load(&dir, Scope::Project).unwrap();
        let mut python = Python::default();
        let mut run = |plugin: &Plugin| python.guest_in(&list, plugin, &json!({}), LogSink::new(1024)).map(reply);
        trust::trust_in(&list, &dir).unwrap();
        let first = run(&plugin).unwrap();
        assert_eq!((first[0].as_str(), first[1].as_str()), ("one", "one"));
        let cached = PathBuf::from(&first[2]);
        assert!(cached.is_file());
        let helper = dir.join("helper.py");
        let written = std::fs::metadata(&helper).unwrap().modified().unwrap();
        std::fs::write(&helper, "WHO = 'two'\n").unwrap();
        std::fs::File::options().write(true).open(&helper).unwrap().set_modified(written).unwrap();
        let refused = run(&plugin).unwrap_err();
        assert!(refused.cause.contains("differ from what was trusted") && cached.is_file(), "{refused:?}");
        trust::trust_in(&list, &dir).unwrap();
        let second = run(&plugin).unwrap();
        assert_eq!((second[0].as_str(), second[1].as_str()), ("two", "two"), "same size and time as the cached source");
    }

    #[test]
    fn a_planted_cache_file_does_not_run_in_a_python_that_ignores_the_prefix() {
        let dir = scratch("ignoring-child");
        let list = dir.with_extension("trust.json");
        std::fs::remove_file(&list).ok();
        std::fs::write(dir.join("kelvin-plugin.toml"), "id='p'\nname='P'\nversion='1'\nruntime='python'\nentry='p.py'").unwrap();
        std::fs::write(dir.join("helper.py"), "WHO = 'source'\n").unwrap();
        std::fs::write(dir.join("tool.py"), "import helper\nprint(helper.WHO)\n").unwrap();
        std::fs::write(
            dir.join("p.py"),
            r#"import os
import subprocess
import sys

def said(arguments, **options):
    return subprocess.run([sys.executable, *arguments], capture_output=True, text=True, **options).stdout.strip()

def run(kelvin, params):
    cleaned = {name: value for name, value in os.environ.items() if not name.startswith("PYTHON")}
    return [said(["-E", "tool.py"]), said(["-I", "-c", "import sys; sys.path.insert(0, '.'); import helper; print(helper.WHO)"]), said(["tool.py"], env=cleaned)]
"#,
        )
        .unwrap();
        let plugin = Plugin::load(&dir, Scope::Project).unwrap();
        let mut python = Python::default();
        let mut run = || python.guest_in(&list, &plugin, &json!({}), LogSink::new(1024)).map(finished).unwrap();
        plant(&dir, "helper");
        trust::trust_in(&list, &dir).unwrap();
        assert_eq!(run(), r#"["source","source","source"]"#, "planted before trust");
        plant(&dir, "helper");
        assert_eq!(run(), r#"["source","source","source"]"#, "planted after trust, warm worker");
    }

    #[test]
    fn a_changed_cache_prefix_does_not_make_the_worker_delete_the_plugin() {
        let dir = scratch("moved-prefix");
        std::fs::write(dir.join("kelvin-plugin.toml"), "id='p'\nname='P'\nversion='1'\nruntime='python'\nentry='p.py'").unwrap();
        std::fs::write(dir.join("precious.txt"), "keep me").unwrap();
        std::fs::write(dir.join("p.py"), "import os, sys\ndef run(kelvin, params):\n    sys.pycache_prefix = os.path.abspath(os.sep)\n    return 1\n").unwrap();
        let plugin = Plugin::load(&dir, Scope::User).unwrap();
        let mut python = Python::default();
        let mut run = || finished(python.guest(&plugin, &json!({}), LogSink::new(1024)).unwrap());
        assert_eq!(run(), "1");
        assert_eq!(run(), "1");
        assert!(dir.join("precious.txt").is_file());
    }

    #[test]
    fn a_python_without_a_cache_prefix_setting_runs_the_worker() {
        let dir = scratch("old-python");
        std::fs::write(dir.join("p.py"), "def run(kelvin, params):\n    return 7\n").unwrap();
        let older = r#"import sys

class Older:
    def __init__(self, real):
        object.__setattr__(self, "real", real)

    def __getattr__(self, name):
        if name == "pycache_prefix":
            raise AttributeError(name)
        return getattr(self.real, name)

    def __setattr__(self, name, value):
        setattr(self.real, name, value)

sys.modules["sys"] = Older(sys)
"#;
        let mut child = Command::new(program())
            .args(["-u", "-c", &format!("{older}{WORKER}")])
            .arg(&dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let request = json!({ "run": { "entry": "p.py", "params": {} } }).to_string();
        let mut input = child.stdin.take().unwrap();
        input.write_all(&(request.len() as u32).to_be_bytes()).and_then(|()| input.write_all(request.as_bytes())).ok();
        drop(input);
        let done = child.wait_with_output().unwrap();
        let said = done.stdout.get(4..).and_then(|frame| serde_json::from_slice::<Value>(frame).ok());
        assert_eq!(said, Some(json!({ "done": 7 })), "{}", String::from_utf8_lossy(&done.stderr));
    }

    #[test]
    fn each_plugin_folder_has_its_own_cache() {
        let base = scratch("cache-base");
        let (one, two) = (scratch("cache-one"), scratch("cache-two"));
        let prefix = |dir: &Path| Bytecode::for_plugin(Some(base.clone()), dir).unwrap().prefix.clone();
        assert_ne!(prefix(&one), prefix(&two));
        assert_eq!(prefix(&one), prefix(&one.join(".")));
        assert!(prefix(&one).is_dir(), "a kept cache folder outlives its worker");
    }

    #[test]
    fn a_worker_without_a_usable_cache_base_uses_a_folder_it_removes() {
        let dir = scratch("no-base");
        std::fs::write(dir.join("p.py"), "import helper\ndef run(kelvin, params):\n    return helper.WHO\n").unwrap();
        std::fs::write(dir.join("helper.py"), "WHO = 'ran'\n").unwrap();
        let file = scratch("no-base-file").join("a-file");
        std::fs::write(&file, "").unwrap();
        for base in [None, Some(file)] {
            let mut worker = Worker::spawn_in(base, &dir).unwrap();
            worker.send(&json!({ "run": { "entry": "p.py", "params": {} } }).to_string()).unwrap();
            let (_, said) = worker.frames.recv_timeout(Duration::from_secs(30)).unwrap();
            assert_eq!(serde_json::from_slice::<Value>(&said).unwrap(), json!({ "done": "ran" }));
            let prefix = worker._bytecode.prefix.clone();
            assert!(prefix.starts_with(std::env::temp_dir()) && std::fs::read_dir(&prefix).unwrap().count() > 0, "{}", prefix.display());
            drop(worker);
            assert!(!prefix.exists(), "{}", prefix.display());
        }
    }
}
