// Port of KiCad 10.0.8 common/api/api_plugin_manager.cpp (processPluginDependencies, RecreatePluginEnvironment, recreateCancelledPlugin, HandlePythonInterpreterChanged, cancelPluginJobs, processNextJob).

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard};

use super::manifest::{ApiPlugin, PluginRuntimeType};
use super::python::{self, ProcessResult};

#[derive(Clone, Copy, PartialEq, Eq)]
enum JobType {
    CreateEnv,
    SetupEnv,
    InstallRequirements,
}

#[derive(Clone)]
struct Job {
    kind: JobType,
    identifier: String,
    plugin_path: PathBuf,
}

struct Plan {
    interpreter: PathBuf,
    args: Vec<String>,
    environment: Vec<(String, String)>,
}

pub(super) struct Shared {
    interpreter: PathBuf,
    environments: PathBuf,
    pub(super) offline: bool,
    python_plugins: BTreeMap<String, PathBuf>,
    pub(super) ready: BTreeSet<String>,
    busy: BTreeSet<String>,
    jobs: VecDeque<Job>,
    running_pids: BTreeMap<String, u32>,
    cancelled: BTreeSet<String>,
    messages: Vec<String>,
    running: bool,
}

pub(super) type State = Arc<Mutex<Shared>>;

pub(super) fn lock(state: &State) -> MutexGuard<'_, Shared> {
    state.lock().expect("no plugin job thread panics while it holds the plugin state")
}

pub(super) fn system_root() -> Option<(String, String)> {
    cfg!(windows).then(|| ("SYSTEMROOT".to_string(), std::env::var("SYSTEMROOT").unwrap_or_default()))
}

fn environment_error(result: &ProcessResult) -> String {
    let error = result.error.trim();
    let error = if error.is_empty() { format!("error code {}", result.code) } else { error.to_string() };
    format!("could not create plugin environment: {error}")
}

#[cfg(windows)]
fn kill_with_children(pid: u32) {
    let _ = Command::new("taskkill").args(["/PID", &pid.to_string(), "/T", "/F"]).stdout(Stdio::null()).stderr(Stdio::null()).status();
}

#[cfg(not(windows))]
fn kill_with_children(pid: u32) {
    let pid = pid.to_string();
    let _ = Command::new("pkill").args(["-TERM", "-P", &pid]).stdout(Stdio::null()).stderr(Stdio::null()).status();
    let _ = Command::new("kill").args(["-TERM", &pid]).stdout(Stdio::null()).stderr(Stdio::null()).status();
}

impl Shared {
    pub(super) fn new(interpreter: &Path, environments: &Path) -> Shared {
        Shared {
            interpreter: interpreter.to_path_buf(),
            environments: environments.to_path_buf(),
            offline: kelvin_engine::offline::network_is_forbidden(),
            python_plugins: BTreeMap::new(),
            ready: BTreeSet::new(),
            busy: BTreeSet::new(),
            jobs: VecDeque::new(),
            running_pids: BTreeMap::new(),
            cancelled: BTreeSet::new(),
            messages: Vec::new(),
            running: false,
        }
    }

    pub(super) fn environments(&self) -> &Path {
        &self.environments
    }

    pub(super) fn take_messages(&mut self) -> Vec<String> {
        std::mem::take(&mut self.messages)
    }

    pub(super) fn process_plugin_dependencies(&mut self, plugins: &BTreeMap<String, ApiPlugin>) {
        self.python_plugins = plugins.values().filter(|plugin| plugin.runtime == PluginRuntimeType::Python).map(|plugin| (plugin.identifier.clone(), plugin.base_path().to_path_buf())).collect();
        for (identifier, plugin) in plugins {
            if self.busy.contains(identifier) {
                continue;
            }
            if plugin.runtime != PluginRuntimeType::Python {
                self.ready.insert(identifier.clone());
                continue;
            }
            let plugin_path = plugin.base_path().to_path_buf();
            let Some(environment) = python::python_environment(&self.environments, identifier) else { continue };
            if self.offline {
                self.refuse(identifier);
                if environment.join("pyvenv.cfg").is_file() && python::is_venv_usable(&environment) && !python::is_venv_stale(&environment, &self.interpreter.to_string_lossy()) {
                    self.ready.insert(identifier.clone());
                } else {
                    self.report_offline(identifier);
                }
                continue;
            }
            self.busy.insert(identifier.clone());
            let job = |kind| Job { kind, identifier: identifier.clone(), plugin_path: plugin_path.clone() };
            if environment.join("pyvenv.cfg").is_file() {
                let broken = !python::is_venv_usable(&environment);
                let stale = python::is_venv_stale(&environment, &self.interpreter.to_string_lossy());
                if broken || stale {
                    if self.recreate_plugin_environment(identifier) {
                        continue;
                    }
                } else {
                    self.jobs.push_back(job(JobType::InstallRequirements));
                    continue;
                }
            }
            self.jobs.push_back(job(JobType::CreateEnv));
        }
    }

    pub(super) fn recreate_plugin_environment(&mut self, identifier: &str) -> bool {
        let Some(plugin_path) = self.python_plugins.get(identifier).cloned() else { return false };
        let Some(environment) = python::python_environment(&self.environments, identifier) else { return false };
        if self.offline {
            self.refuse(identifier);
            self.report_offline(identifier);
            return false;
        }
        if environment.is_dir() && fs::remove_dir_all(&environment).is_ok() {
            self.jobs.push_back(Job { kind: JobType::CreateEnv, identifier: identifier.to_string(), plugin_path });
            return true;
        }
        false
    }

    fn recreate_cancelled_plugin(&mut self, identifier: &str) {
        self.cancelled.remove(identifier);
        self.busy.remove(identifier);
        if !self.recreate_plugin_environment(identifier) {
            return;
        }
        self.busy.insert(identifier.to_string());
    }

    fn cancel_plugin_jobs(&mut self, identifier: &str) -> bool {
        self.jobs.retain(|job| job.identifier != identifier);
        let pid = self.running_pids.remove(identifier);
        if let Some(pid) = pid {
            kill_with_children(pid);
        }
        self.cancelled.insert(identifier.to_string());
        pid.is_some()
    }

    pub(super) fn handle_python_interpreter_changed(&mut self, interpreter: &Path) -> bool {
        self.interpreter = interpreter.to_path_buf();
        let mut added_any_jobs = false;
        let identifiers: Vec<String> = self.python_plugins.keys().cloned().collect();
        for identifier in identifiers {
            let Some(environment) = python::python_environment(&self.environments, &identifier) else { continue };
            if !python::is_venv_stale(&environment, &self.interpreter.to_string_lossy()) {
                continue;
            }
            self.ready.remove(&identifier);
            if self.busy.contains(&identifier) {
                if !self.cancel_plugin_jobs(&identifier) {
                    self.recreate_cancelled_plugin(&identifier);
                    added_any_jobs = true;
                }
            } else {
                self.busy.insert(identifier.clone());
                if self.recreate_plugin_environment(&identifier) {
                    added_any_jobs = true;
                } else {
                    self.busy.remove(&identifier);
                }
            }
        }
        added_any_jobs
    }

    fn refuse(&self, identifier: &str) {
        kelvin_engine::offline::record_refusal(&format!("pip {identifier}"));
    }

    fn report_offline(&mut self, identifier: &str) {
        self.messages.push(format!("Plugin '{identifier}': its Python environment is not made, {}", kelvin_engine::offline::REFUSAL));
    }

    fn report(&mut self, job: &Job, message: &str) {
        self.messages.push(format!("Plugin '{}': {message}", job.identifier));
    }

    fn plan(&mut self, job: &Job) -> Option<Plan> {
        match job.kind {
            JobType::CreateEnv => {
                let environment = python::python_environment(&self.environments, &job.identifier).unwrap_or_else(|| self.environments.join(&job.identifier));
                Some(Plan {
                    interpreter: self.interpreter.clone(),
                    args: ["-m".to_string(), "venv".to_string(), "--system-site-packages".to_string(), environment.to_string_lossy().into_owned()].to_vec(),
                    environment: system_root().into_iter().collect(),
                })
            }
            JobType::SetupEnv => {
                let home = python::python_environment(&self.environments, &job.identifier);
                let Some(interpreter) = python::virtual_python(&self.environments, &job.identifier) else {
                    self.report(job, "missing plugin environment");
                    return None;
                };
                let environment = home.map(|home| ("VIRTUAL_ENV".to_string(), home.to_string_lossy().into_owned())).into_iter().chain(system_root()).collect();
                Some(Plan { interpreter, args: ["-m", "pip", "install", "--upgrade", "pip"].map(str::to_string).to_vec(), environment })
            }
            JobType::InstallRequirements => {
                let home = python::python_environment(&self.environments, &job.identifier);
                let requirements = job.plugin_path.join("requirements.txt");
                let Some(interpreter) = python::virtual_python(&self.environments, &job.identifier) else {
                    self.report(job, "missing plugin environment");
                    return None;
                };
                if fs::read(&requirements).is_err() {
                    self.report(job, "requirements.txt could not be read");
                    return None;
                }
                let mut args = ["-m", "pip", "install", "--no-input", "--isolated", "--only-binary", ":all:", "--require-virtualenv", "--exists-action", "i", "-r"].map(str::to_string).to_vec();
                args.push(requirements.to_string_lossy().into_owned());
                let environment = system_root().into_iter().chain(home.map(|home| ("VIRTUAL_ENV".to_string(), home.to_string_lossy().into_owned()))).collect();
                Some(Plan { interpreter, args, environment })
            }
        }
    }

    fn finish(&mut self, job: &Job, result: &ProcessResult) {
        if result.code != 0 {
            self.report(job, &environment_error(result));
        }
        match job.kind {
            JobType::CreateEnv => self.jobs.push_back(Job { kind: JobType::SetupEnv, ..job.clone() }),
            JobType::SetupEnv => self.jobs.push_back(Job { kind: JobType::InstallRequirements, ..job.clone() }),
            JobType::InstallRequirements if result.code == 0 => {
                self.ready.insert(job.identifier.clone());
                self.busy.remove(&job.identifier);
            }
            JobType::InstallRequirements => {}
        }
    }
}

pub(super) fn run_queue(state: &State) {
    let mut guard = lock(state);
    if guard.running {
        return;
    }
    guard.running = true;
    loop {
        let Some(job) = guard.jobs.pop_front() else {
            guard.running = false;
            return;
        };
        guard = run_job(state, guard, job);
    }
}

fn run_job<'a>(state: &'a State, mut guard: MutexGuard<'a, Shared>, job: Job) -> MutexGuard<'a, Shared> {
    let Some(plan) = guard.plan(&job) else { return guard };
    let child = match python::spawn(&plan.interpreter, &plan.args, &plan.environment, None) {
        Ok(child) => child,
        Err(_) => {
            guard.finish(&job, &ProcessResult { code: -1, error: python::PROCESS_NOT_CREATED.to_string() });
            return guard;
        }
    };
    guard.running_pids.insert(job.identifier.clone(), child.id());
    drop(guard);
    let result = python::finish(child);
    let mut guard = lock(state);
    guard.running_pids.remove(&job.identifier);
    if guard.cancelled.contains(&job.identifier) {
        guard.recreate_cancelled_plugin(&job.identifier);
        return guard;
    }
    guard.finish(&job, &result);
    guard
}
