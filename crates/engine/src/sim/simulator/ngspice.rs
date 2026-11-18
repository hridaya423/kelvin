// Port of KiCad 10.0.8 eeschema/sim/ngspice.cpp. KiCad loads ngspice as a shared library; Kelvin runs the
// console program in batch mode, sends KiCad's commands in a control script, and reads every plot back from a
// binary raw file.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use crate::sim::SimError;

use super::SimType;
use super::raw::{Data, RawPlot, read_raw};

/// `NGSPICE_COMPATIBILITY_MODE`, the project setting `schematic.ngspice.model_mode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompatibilityMode {
    UserConfig,
    Ngspice,
    Pspice,
    Ltspice,
    LtPspice,
    Hspice,
}

impl CompatibilityMode {
    pub fn from_setting(value: i64) -> Option<CompatibilityMode> {
        use CompatibilityMode::*;
        [UserConfig, Ngspice, Pspice, Ltspice, LtPspice, Hspice].get(usize::try_from(value).ok()?).copied()
    }

    /// `NGSPICE::GetSettingCommands`.
    pub fn setting_commands(self) -> Vec<String> {
        let command = match self {
            CompatibilityMode::UserConfig => return Vec::new(),
            CompatibilityMode::Ngspice => "unset ngbehavior",
            CompatibilityMode::Pspice => "set ngbehavior=psa",
            CompatibilityMode::Ltspice => "set ngbehavior=lta",
            CompatibilityMode::LtPspice => "set ngbehavior=ltpsa",
            CompatibilityMode::Hspice => "set ngbehavior=hsa",
        };
        vec![command.to_string()]
    }
}

/// The ngspice console program.
#[derive(Debug, Clone, PartialEq)]
pub struct Ngspice {
    pub executable: PathBuf,
}

/// One batch run: commands before the circuit loads, the circuit, commands after it loads, the analysis, and
/// commands after the analysis.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Session {
    pub before: Vec<String>,
    pub netlist: String,
    pub after_load: Vec<String>,
    pub after_run: Vec<String>,
    /// The directory for the code models' input files (`ngCM_Input_Path`); the run's working directory.
    pub input_dir: Option<PathBuf>,
    pub timeout: Option<Duration>,
}

/// One ngspice plot with its name (`tran1`, `ac2`).
#[derive(Debug, Clone, PartialEq)]
pub struct Plot {
    pub name: String,
    pub raw: RawPlot,
}

/// What a run leaves: the console text, every plot, and the current plot.
#[derive(Debug, Clone, PartialEq)]
pub struct SimResults {
    pub log: String,
    pub plots: Vec<Plot>,
    pub current_plot: String,
}

const CURPLOT_MARK: &str = "KELVIN_CURPLOT ";
const PLOT_MARK: &str = "KELVIN_PLOT ";

static RUN_COUNTER: AtomicUsize = AtomicUsize::new(0);

impl Ngspice {
    /// The program that `KELVIN_NGSPICE` names, else `ngspice_con` or `ngspice` on the path.
    pub fn locate() -> Result<Ngspice, SimError> {
        if let Some(path) = std::env::var_os("KELVIN_NGSPICE") {
            let executable = PathBuf::from(path);
            if executable.is_file() {
                return Ok(Ngspice { executable });
            }
            return Err(SimError(format!("KELVIN_NGSPICE names '{}', which is not a file", executable.display())));
        }
        let names: &[&str] = if cfg!(windows) { &["ngspice_con.exe", "ngspice.exe"] } else { &["ngspice"] };
        let path = std::env::var_os("PATH").unwrap_or_default();
        std::env::split_paths(&path)
            .flat_map(|dir| names.iter().map(move |name| dir.join(name)))
            .find(|candidate| candidate.is_file())
            .map(|executable| Ngspice { executable })
            .ok_or_else(|| SimError("ngspice not found: set KELVIN_NGSPICE or put ngspice on the path".to_string()))
    }

    /// Runs one session in a private directory under the system temporary directory and deletes it afterwards.
    pub fn run(&self, session: &Session) -> Result<SimResults, SimError> {
        let run = RUN_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("kelvin-sim-{}-{run}", std::process::id()));
        if dir.to_string_lossy().contains(char::is_whitespace) {
            return Err(SimError(format!("ngspice cannot read a file under '{}': the path holds white space", dir.display())));
        }
        std::fs::create_dir_all(&dir).map_err(|e| SimError(format!("cannot create '{}': {e}", dir.display())))?;
        let result = self.run_in(&dir, session);
        let _ = std::fs::remove_dir_all(&dir);
        result
    }

    fn run_in(&self, dir: &Path, session: &Session) -> Result<SimResults, SimError> {
        let io = |e: std::io::Error| SimError(format!("ngspice run in '{}': {e}", dir.display()));
        let circuit = dir.join("circuit.cir");
        let raw = dir.join("plots.raw");
        let log = dir.join("log.txt");
        std::fs::write(&circuit, normalise_lines(&session.netlist)).map_err(io)?;
        std::fs::write(dir.join("control.cir"), control_script(session, &circuit, &raw)).map_err(io)?;
        let mut child = Command::new(&self.executable)
            .arg("-b")
            .arg("-o")
            .arg(&log)
            .arg(dir.join("control.cir"))
            .current_dir(session.input_dir.as_deref().unwrap_or(dir))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| SimError(format!("cannot start '{}': {e}", self.executable.display())))?;
        let started = Instant::now();
        loop {
            if child.try_wait().map_err(io)?.is_some() {
                break;
            }
            if session.timeout.is_some_and(|limit| started.elapsed() > limit) {
                let _ = child.kill();
                let _ = child.wait();
                return Err(SimError(format!("ngspice did not finish within {:?}", session.timeout.unwrap_or_default())));
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let text = String::from_utf8_lossy(&std::fs::read(&log).unwrap_or_default()).into_owned();
        let raw_plots = if raw.is_file() { read_raw(&std::fs::read(&raw).map_err(io)?)? } else { Vec::new() };
        Ok(collect_results(&text, raw_plots))
    }
}

/// `NGSPICE::LoadNetlist` hands ngspice one line per `std::getline`.
fn normalise_lines(netlist: &str) -> String {
    let mut text = String::new();
    for line in netlist.lines() {
        text.push_str(line);
        text.push('\n');
    }
    text
}

/// A path as a word of an ngspice command, which takes no quotes and no white space.
fn command_word(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// The control script: KiCad's start-up commands (`init_dll`), the session's commands around `source` and `run`,
/// then every plot appended to the raw file with its name on the console.
fn control_script(session: &Session, circuit: &Path, raw: &Path) -> String {
    let mut lines = vec!["* kelvin".to_string(), ".control".to_string()];
    lines.extend(["set noaskquit", "set nomoremode", "set filetype=binary"].map(str::to_string));
    lines.extend(session.before.iter().cloned());
    lines.push(format!("source {}", command_word(circuit)));
    lines.extend(session.after_load.iter().cloned());
    lines.push("run".to_string());
    lines.extend(session.after_run.iter().cloned());
    lines.push(format!("echo {CURPLOT_MARK}$curplot"));
    lines.push("set appendwrite".to_string());
    lines.push("foreach kelvin_plot $plots".to_string());
    lines.push(format!("echo {PLOT_MARK}$kelvin_plot"));
    lines.push("setplot $kelvin_plot".to_string());
    lines.push(format!("write {}", command_word(raw)));
    lines.push("end".to_string());
    lines.push("quit".to_string());
    lines.push(".endc".to_string());
    lines.push(".end".to_string());
    lines.join("\n") + "\n"
}

/// Splits the console text at the markers and pairs each written plot with its name.
fn collect_results(text: &str, raw_plots: Vec<RawPlot>) -> SimResults {
    let mut log = String::new();
    let mut current_plot = String::new();
    let mut names: Vec<(String, bool)> = Vec::new();
    let mut in_log = true;
    for line in text.lines() {
        if let Some(name) = line.strip_prefix(CURPLOT_MARK) {
            current_plot = name.trim().to_string();
            in_log = false;
        } else if let Some(name) = line.strip_prefix(PLOT_MARK) {
            names.push((name.trim().to_string(), false));
        } else if in_log {
            log.push_str(line);
            log.push('\n');
        } else if line.contains("raw file \"") {
            if let Some(last) = names.last_mut() {
                last.1 = true;
            }
        }
    }
    let plots = names
        .into_iter()
        .filter(|(_, written)| *written)
        .map(|(name, _)| name)
        .zip(raw_plots)
        .map(|(name, raw)| Plot { name, raw })
        .collect();
    SimResults { log, plots, current_plot }
}

/// ngspice's lookup of a vector name in a plot: without case, with `v(x)` for node `x` and `i(x)` for `x#branch`.
fn find_vector<'p>(plot: &'p RawPlot, name: &str) -> Option<&'p Data> {
    let lower = name.to_lowercase();
    let inner = |prefix: &str| lower.strip_prefix(prefix).and_then(|rest| rest.strip_suffix(')')).map(str::to_string);
    let candidates = [Some(lower.clone()), inner("v("), inner("i(").map(|name| format!("{name}#branch"))];
    candidates.iter().flatten().find_map(|candidate| plot.vectors.iter().find(|v| v.name.to_lowercase() == *candidate)).map(|v| &v.data)
}

impl SimResults {
    pub fn plot(&self, name: &str) -> Option<&Plot> {
        self.plots.iter().find(|plot| plot.name == name)
    }

    fn current(&self) -> Option<&RawPlot> {
        self.plot(&self.current_plot).map(|plot| &plot.raw)
    }

    /// `NGSPICE::CurrentPlotName`.
    pub fn current_plot_name(&self) -> &str {
        &self.current_plot
    }

    /// `NGSPICE::AllVectors`: the vectors of the current plot.
    pub fn all_vectors(&self) -> Vec<String> {
        self.current().map(|plot| plot.vectors.iter().map(|v| v.name.clone()).collect()).unwrap_or_default()
    }

    fn values<T>(&self, name: &str, max_len: Option<usize>, real: impl Fn(f64) -> T, complex: impl Fn(f64, f64) -> Option<T>) -> Vec<T> {
        if max_len == Some(0) {
            return Vec::new();
        }
        let Some(data) = self.current().and_then(|plot| find_vector(plot, name)) else { return Vec::new() };
        let length = max_len.map_or(data.len(), |max| max.min(data.len()));
        match data {
            Data::Real(values) => values[..length].iter().map(|&v| real(v)).collect(),
            Data::Complex(values) => values[..length].iter().filter_map(|&(re, im)| complex(re, im)).collect(),
        }
    }

    /// `NGSPICE::GetComplexVector`.
    pub fn get_complex_vector(&self, name: &str, max_len: Option<usize>) -> Vec<(f64, f64)> {
        self.values(name, max_len, |v| (v, 0.0), |re, im| Some((re, im)))
    }

    /// `NGSPICE::GetRealVector`.
    pub fn get_real_vector(&self, name: &str, max_len: Option<usize>) -> Vec<f64> {
        self.values(name, max_len, |v| v, |re, _| Some(re))
    }

    /// `NGSPICE::GetImaginaryVector`: empty for a real vector.
    pub fn get_imaginary_vector(&self, name: &str, max_len: Option<usize>) -> Vec<f64> {
        self.values(name, max_len, |_| None, |_, im| Some(Some(im))).into_iter().flatten().collect()
    }

    /// `NGSPICE::GetGainVector`.
    pub fn get_gain_vector(&self, name: &str, max_len: Option<usize>) -> Vec<f64> {
        self.values(name, max_len, |v| v, |re, im| Some(re.hypot(im)))
    }

    /// `NGSPICE::GetPhaseVector`.
    pub fn get_phase_vector(&self, name: &str, max_len: Option<usize>) -> Vec<f64> {
        self.values(name, max_len, |_| 0.0, |re, im| Some(im.atan2(re)))
    }

    /// `NGSPICE::GetXAxis`.
    pub fn get_x_axis(&self, sim_type: SimType) -> String {
        match sim_type {
            SimType::Ac | SimType::Sp | SimType::Noise | SimType::Fft => "frequency".to_string(),
            SimType::Dc => self.all_vectors().into_iter().find(|v| v.to_lowercase().ends_with("-sweep")).unwrap_or_else(|| "sweep".to_string()),
            SimType::Tran => "time".to_string(),
            _ => String::new(),
        }
    }
}
