// Port of KiCad 10.0.8 eeschema/sim/ngspice.cpp. KiCad loads ngspice as a shared library, starts a circuit with
// `ngSpice_Circ`, runs it in the background thread of the library with `bg_run`, and reads the plots with
// `ngSpice_AllPlots`, `ngSpice_AllVecs` and `ngGet_Vec_Info`. Kelvin does the same.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::sim::SimError;

use super::SimType;
use super::raw::{Data, RawPlot, Vector};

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

#[derive(Debug, Clone, PartialEq)]
pub struct Ngspice {
    pub library: PathBuf,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Session {
    pub before: Vec<String>,
    pub netlist: String,
    pub after_load: Vec<String>,
    pub after_run: Vec<String>,
    pub input_dir: Option<PathBuf>,
    pub timeout: Option<Duration>,
    pub live: Live<SimResults>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Plot {
    pub name: String,
    pub raw: RawPlot,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SimResults {
    pub log: String,
    pub plots: Vec<Plot>,
    pub current_plot: String,
}

pub const CANCELLED: &str = "The simulation was stopped.";

pub const REFRESH_INTERVAL: Duration = Duration::from_millis(50);

pub struct Live<T>(pub Option<std::sync::Arc<dyn Fn(T) + Send + Sync>>);

impl<T> Clone for Live<T> {
    fn clone(&self) -> Self {
        Live(self.0.clone())
    }
}

impl<T> Default for Live<T> {
    fn default() -> Self {
        Live(None)
    }
}

impl<T> std::fmt::Debug for Live<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Live({})", if self.0.is_some() { "set" } else { "none" })
    }
}

impl<T> PartialEq for Live<T> {
    fn eq(&self, _: &Live<T>) -> bool {
        true
    }
}

#[derive(Debug, Clone, Default)]
pub struct CancelFlag(pub Option<std::sync::Arc<AtomicBool>>);

impl PartialEq for CancelFlag {
    fn eq(&self, _: &CancelFlag) -> bool {
        true
    }
}

pub const NOT_FOUND: &str = "The simulator library, ngspice, was not found.";

const LOAD_FAILED: &str = "Unable to load ngspice shared library. Please check your install.";

#[cfg(windows)]
const LIBRARY_NAMES: &[&str] = &["ngspice.dll"];
#[cfg(target_os = "macos")]
const LIBRARY_NAMES: &[&str] = &["libngspice.dylib", "libngspice.0.dylib"];
#[cfg(all(unix, not(target_os = "macos")))]
const LIBRARY_NAMES: &[&str] = &["libngspice.so", "libngspice.so.0"];

const CODE_MODEL_FOLDERS: &[&str] = &["../eeschema/ngspice", "../lib/ngspice", "../../lib/ngspice", "lib/ngspice", "ngspice"];
const SPICEINIT_FOLDERS: &[&str] = &[".", "../share/kicad", "../share", "../../share/kicad", "../../share"];

type SendChar = extern "C" fn(*mut c_char, c_int, *mut c_void) -> c_int;
type ControlledExit = extern "C" fn(c_int, bool, bool, c_int, *mut c_void) -> c_int;
type BgThreadRunning = extern "C" fn(bool, c_int, *mut c_void) -> c_int;

#[repr(C)]
#[derive(Clone, Copy)]
struct NgComplex {
    real: f64,
    imag: f64,
}

#[repr(C)]
struct VectorInfo {
    name: *mut c_char,
    kind: c_int,
    flags: i16,
    real: *mut f64,
    complex: *mut NgComplex,
    length: c_int,
}

struct Loaded {
    _library: libloading::Library,
    command: unsafe extern "C" fn(*mut c_char) -> c_int,
    circ: unsafe extern "C" fn(*mut *mut c_char) -> c_int,
    vec_info: unsafe extern "C" fn(*mut c_char) -> *mut VectorInfo,
    input_path: Option<unsafe extern "C" fn(*const c_char) -> c_int>,
    cur_plot: unsafe extern "C" fn() -> *mut c_char,
    all_plots: unsafe extern "C" fn() -> *mut *mut c_char,
    all_vecs: unsafe extern "C" fn(*mut c_char) -> *mut *mut c_char,
    running: unsafe extern "C" fn() -> bool,
}

static INSTANCE: Mutex<Option<Loaded>> = Mutex::new(None);
static OUTPUT: Mutex<String> = Mutex::new(String::new());
static STARTED: AtomicBool = AtomicBool::new(false);
static FINISHED: AtomicBool = AtomicBool::new(false);
static EXITED: AtomicBool = AtomicBool::new(false);
static EXITED_AT: Mutex<Option<Instant>> = Mutex::new(None);

const EXIT_SETTLE: Duration = Duration::from_secs(1);
const HALT_SETTLE: Duration = Duration::from_millis(500);
const THREAD_END_LIMIT: Duration = Duration::from_secs(30);

fn output() -> MutexGuard<'static, String> {
    OUTPUT.lock().unwrap_or_else(PoisonError::into_inner)
}

extern "C" fn send_char(what: *mut c_char, _id: c_int, _user: *mut c_void) -> c_int {
    if what.is_null() {
        return 0;
    }
    let text = unsafe { CStr::from_ptr(what) }.to_string_lossy();
    let line = ["stdout ", "stderr "].iter().find(|prefix| text.len() >= prefix.len() && text[..prefix.len()].eq_ignore_ascii_case(prefix)).map_or(&*text, |prefix| &text[prefix.len()..]);
    let mut log = output();
    log.push_str(line);
    log.push('\n');
    0
}

extern "C" fn send_stat(_what: *mut c_char, _id: c_int, _user: *mut c_void) -> c_int {
    0
}

extern "C" fn controlled_exit(_status: c_int, _immediate: bool, _exit_on_quit: bool, _id: c_int, _user: *mut c_void) -> c_int {
    *EXITED_AT.lock().unwrap_or_else(PoisonError::into_inner) = Some(Instant::now());
    EXITED.store(true, Ordering::SeqCst);
    0
}

extern "C" fn background_thread_running(finished: bool, _id: c_int, _user: *mut c_void) -> c_int {
    if finished {
        FINISHED.store(true, Ordering::SeqCst);
    } else {
        STARTED.store(true, Ordering::SeqCst);
    }
    0
}

fn library_folders(named: Option<&Path>) -> Vec<PathBuf> {
    let mut folders: Vec<PathBuf> = Vec::new();
    folders.extend(named.and_then(Path::parent).map(Path::to_path_buf));
    if let Some(dir) = std::env::current_exe().ok().and_then(|exe| exe.parent().map(Path::to_path_buf)) {
        folders.extend([dir.join("ngspice").join("bin"), dir.join("ngspice"), dir]);
    }
    folders.extend(crate::project::env_vars::install_bin_dir());
    let path = std::env::var_os("PATH").unwrap_or_default();
    folders.extend(std::env::split_paths(&path));
    folders
}

fn open_library(path: &Path) -> Result<libloading::Library, SimError> {
    #[cfg(windows)]
    let library = unsafe { libloading::os::windows::Library::load_with_flags(path, 0x0000_0008).map(libloading::Library::from) };
    #[cfg(not(windows))]
    let library = unsafe { libloading::Library::new(path) };
    library.map_err(|_| SimError(LOAD_FAILED.to_string()))
}

fn run_text(loaded: &Loaded, command: &str) -> bool {
    let Ok(command) = CString::new(command) else { return false };
    unsafe { (loaded.command)(command.as_ptr().cast_mut()) == 0 }
}

fn text_array(array: *mut *mut c_char) -> Vec<String> {
    let mut names = Vec::new();
    let mut at = array;
    while !at.is_null() && unsafe { !(*at).is_null() } {
        names.push(unsafe { CStr::from_ptr(*at) }.to_string_lossy().into_owned());
        at = unsafe { at.add(1) };
    }
    names
}

fn first_folder_with(base: &Path, folders: &[&str], file: &str) -> Option<PathBuf> {
    folders.iter().map(|folder| base.join(folder)).find(|folder| folder.join(file).is_file())
}

fn forward(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn unload(loaded: Option<Loaded>) {
    let Some(loaded) = loaded else { return };
    let waited = Instant::now();
    while unsafe { (loaded.running)() } && waited.elapsed() < Duration::from_secs(30) {
        std::thread::sleep(Duration::from_millis(10));
    }
    let exited = EXITED_AT.lock().unwrap_or_else(PoisonError::into_inner).take();
    if let Some(remaining) = exited.and_then(|at| EXIT_SETTLE.checked_sub(at.elapsed())) {
        std::thread::sleep(remaining);
    }
    drop(loaded);
}

fn load(path: &Path) -> Result<Loaded, SimError> {
    let library = open_library(path)?;
    macro_rules! symbol {
        ($name:literal) => {
            *unsafe { library.get(concat!($name, "\0").as_bytes()) }.map_err(|_| SimError(LOAD_FAILED.to_string()))?
        };
    }
    let init: unsafe extern "C" fn(Option<SendChar>, Option<SendChar>, Option<ControlledExit>, *mut c_void, *mut c_void, Option<BgThreadRunning>, *mut c_void) -> c_int = symbol!("ngSpice_Init");
    let loaded = Loaded {
        command: symbol!("ngSpice_Command"),
        circ: symbol!("ngSpice_Circ"),
        vec_info: symbol!("ngGet_Vec_Info"),
        input_path: unsafe { library.get(b"ngCM_Input_Path\0") }.ok().map(|symbol| *symbol),
        cur_plot: symbol!("ngSpice_CurPlot"),
        all_plots: symbol!("ngSpice_AllPlots"),
        all_vecs: symbol!("ngSpice_AllVecs"),
        running: symbol!("ngSpice_running"),
        _library: library,
    };
    unsafe { init(Some(send_char), Some(send_stat), Some(controlled_exit), std::ptr::null_mut(), std::ptr::null_mut(), Some(background_thread_running), std::ptr::null_mut()) };
    let base = path.parent().unwrap_or(Path::new("."));
    let code_models = first_folder_with(base, CODE_MODEL_FOLDERS, "spice2poly.cm");
    if let Some(folder) = &code_models {
        run_text(&loaded, &format!("set __CMPATH=\"{}\"", forward(folder)));
    }
    let spiceinit = SPICEINIT_FOLDERS.iter().map(|folder| base.join(folder).join("spiceinit")).find_map(|file| std::fs::read_to_string(file).ok());
    match (&spiceinit, &code_models) {
        (Some(text), _) => text.lines().for_each(|line| {
            run_text(&loaded, line);
        }),
        (None, Some(folder)) => {
            let mut files: Vec<PathBuf> = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path()).filter(|file| file.is_file()).collect();
            files.sort();
            for file in files {
                run_text(&loaded, &format!("codemodel '{}'", forward(&file)));
            }
        }
        (None, None) => {}
    }
    run_text(&loaded, "set noaskquit");
    run_text(&loaded, "set nomoremode");
    let mut empty: Vec<CString> = vec![CString::new("*").expect("no nul"), CString::new(".end").expect("no nul")];
    let mut lines: Vec<*mut c_char> = empty.iter_mut().map(|line| line.as_ptr().cast_mut()).chain([std::ptr::null_mut()]).collect();
    unsafe { (loaded.circ)(lines.as_mut_ptr()) };
    Ok(loaded)
}

impl Loaded {
    fn ask(&self, command: &str) -> String {
        let before = output().len();
        run_text(self, command);
        let mut log = output();
        let asked = log[before.min(log.len())..].trim().to_string();
        log.truncate(before);
        asked
    }

    fn vector(&self, plot: &str, name: &str) -> Option<Vector> {
        let wanted = CString::new(format!("{plot}.{name}")).ok()?;
        let info = unsafe { (self.vec_info)(wanted.as_ptr().cast_mut()).as_ref() }?;
        let length = usize::try_from(info.length).unwrap_or(0);
        let data = if !info.real.is_null() {
            Data::Real(unsafe { std::slice::from_raw_parts(info.real, length) }.to_vec())
        } else if !info.complex.is_null() {
            Data::Complex(unsafe { std::slice::from_raw_parts(info.complex, length) }.iter().map(|value| (value.real, value.imag)).collect())
        } else {
            Data::Real(Vec::new())
        };
        let kind = match info.kind {
            1 => "time",
            2 => "frequency",
            3 => "voltage",
            4 => "current",
            _ => "notype",
        };
        Some(Vector { name: name.to_string(), kind: kind.to_string(), data })
    }

    fn collect(&self, log: String) -> SimResults {
        let current = unsafe { (self.cur_plot)().as_ref().map(|first| CStr::from_ptr(first).to_string_lossy().into_owned()) }.unwrap_or_default();
        let mut plots = Vec::new();
        for name in text_array(unsafe { (self.all_plots)() }) {
            let Ok(plot) = CString::new(name.clone()) else { continue };
            let vectors = text_array(unsafe { (self.all_vecs)(plot.as_ptr().cast_mut()) }).iter().filter_map(|vector| self.vector(&name, vector)).collect();
            run_text(self, &format!("setplot {name}"));
            let title = self.ask("echo $curplottitle");
            let plot_name = self.ask("echo $curplotname");
            plots.push(Plot { name, raw: RawPlot { title, plot_name, vectors } });
        }
        run_text(self, &format!("setplot {current}"));
        SimResults { log, plots, current_plot: current }
    }

    fn snapshot(&self) -> SimResults {
        let current = unsafe { (self.cur_plot)().as_ref().map(|first| CStr::from_ptr(first).to_string_lossy().into_owned()) }.unwrap_or_default();
        let vectors = match CString::new(current.clone()) {
            Ok(plot) => text_array(unsafe { (self.all_vecs)(plot.as_ptr().cast_mut()) }).iter().filter_map(|vector| self.vector(&current, vector)).collect(),
            Err(_) => Vec::new(),
        };
        let plot = Plot { name: current.clone(), raw: RawPlot { title: String::new(), plot_name: String::new(), vectors } };
        SimResults { log: output().clone(), plots: vec![plot], current_plot: current }
    }

    fn run_ended(&self, launched: bool) -> bool {
        FINISHED.load(Ordering::SeqCst) || EXITED.load(Ordering::SeqCst) || ((!launched || STARTED.load(Ordering::SeqCst)) && !unsafe { (self.running)() })
    }

    fn halt(&self, launched: bool) {
        let since = Instant::now();
        while launched && !STARTED.load(Ordering::SeqCst) && !self.run_ended(launched) && since.elapsed() < THREAD_END_LIMIT {
            std::thread::sleep(Duration::from_millis(2));
        }
        self.halt_running();
        std::thread::sleep(HALT_SETTLE);
    }

    fn halt_running(&self) {
        let since = Instant::now();
        while unsafe { (self.running)() } && since.elapsed() < THREAD_END_LIMIT {
            run_text(self, "bg_halt");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn settle(&self) {
        let since = Instant::now();
        while unsafe { (self.running)() } && since.elapsed() < THREAD_END_LIMIT {
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn wait(&self, launched: bool, cancel: Option<&AtomicBool>, timeout: Option<Duration>, live: &Live<SimResults>) -> Result<(), SimError> {
        let started = Instant::now();
        let mut refreshed = started;
        let stop = |message: String| {
            self.halt(launched);
            Err(SimError(message))
        };
        loop {
            if self.run_ended(launched) {
                self.settle();
                return Ok(());
            }
            if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
                return stop(CANCELLED.to_string());
            }
            if let Some(limit) = timeout.filter(|limit| started.elapsed() > *limit) {
                return stop(format!("ngspice did not finish within {limit:?}"));
            }
            if let Some(show) = &live.0
                && refreshed.elapsed() >= REFRESH_INTERVAL
            {
                show(self.snapshot());
                refreshed = Instant::now();
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

impl Ngspice {
    pub fn library(&self) -> &Path {
        &self.library
    }

    pub fn locate() -> Result<Ngspice, SimError> {
        Ngspice::locate_with(None)
    }

    pub fn locate_with(named: Option<&str>) -> Result<Ngspice, SimError> {
        if let Some(path) = named.filter(|path| !path.trim().is_empty()) {
            let library = PathBuf::from(path.trim());
            return if library.is_file() { Ok(Ngspice { library }) } else { Err(SimError(format!("'{}' is not a file.", library.display()))) };
        }
        let from_env = std::env::var_os("KELVIN_NGSPICE").map(PathBuf::from).filter(|path| path.extension().is_some_and(|ext| !ext.eq_ignore_ascii_case("exe")));
        if let Some(library) = from_env {
            return if library.is_file() { Ok(Ngspice { library }) } else { Err(SimError(format!("KELVIN_NGSPICE names '{}', which is not a file", library.display()))) };
        }
        library_folders(None)
            .into_iter()
            .flat_map(|dir| LIBRARY_NAMES.iter().map(move |name| dir.join(name)))
            .find(|candidate| candidate.is_file())
            .map(|library| Ngspice { library })
            .ok_or_else(|| SimError(NOT_FOUND.to_string()))
    }

    pub fn run(&self, session: &Session) -> Result<SimResults, SimError> {
        self.run_with(session, None)
    }

    pub fn run_with(&self, session: &Session, cancel: Option<&AtomicBool>) -> Result<SimResults, SimError> {
        let mut guard = INSTANCE.lock().unwrap_or_else(PoisonError::into_inner);
        if EXITED.swap(false, Ordering::SeqCst) {
            unload(guard.take());
        }
        if guard.is_none() {
            *guard = Some(load(&self.library)?);
        }
        let loaded = guard.as_ref().expect("loaded above");
        loaded.halt_running();
        output().clear();
        STARTED.store(false, Ordering::SeqCst);
        FINISHED.store(false, Ordering::SeqCst);
        run_text(loaded, "destroy all");
        run_text(loaded, "remcirc");
        if let (Some(set), Some(dir)) = (loaded.input_path, session.input_dir.as_deref()) {
            if let Ok(dir) = CString::new(dir.to_string_lossy().as_bytes()) {
                unsafe { set(dir.as_ptr()) };
            }
        }
        let stopped = || EXITED.load(Ordering::SeqCst);
        let ended = |log: String| SimResults { log, plots: Vec::new(), current_plot: String::new() };
        for command in &session.before {
            run_text(loaded, command);
        }
        if stopped() {
            return Ok(ended(std::mem::take(&mut *output())));
        }
        let mut owned: Vec<CString> = session.netlist.lines().map(|line| CString::new(line.replace('\0', "")).expect("no nul")).collect();
        let mut lines: Vec<*mut c_char> = owned.iter_mut().map(|line| line.as_ptr().cast_mut()).chain([std::ptr::null_mut()]).collect();
        unsafe { (loaded.circ)(lines.as_mut_ptr()) };
        if stopped() {
            return Ok(ended(std::mem::take(&mut *output())));
        }
        for command in &session.after_load {
            run_text(loaded, command);
        }
        if stopped() {
            return Ok(ended(std::mem::take(&mut *output())));
        }
        let launched = run_text(loaded, "bg_run");
        loaded.wait(launched, cancel, session.timeout, &session.live)?;
        for command in &session.after_run {
            run_text(loaded, command);
        }
        if stopped() {
            return Ok(ended(std::mem::take(&mut *output())));
        }
        let log = std::mem::take(&mut *output());
        Ok(loaded.collect(log))
    }
}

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

    pub fn current_plot_name(&self) -> &str {
        &self.current_plot
    }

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

    pub fn get_complex_vector(&self, name: &str, max_len: Option<usize>) -> Vec<(f64, f64)> {
        self.values(name, max_len, |v| (v, 0.0), |re, im| Some((re, im)))
    }

    pub fn get_real_vector(&self, name: &str, max_len: Option<usize>) -> Vec<f64> {
        self.values(name, max_len, |v| v, |re, _| Some(re))
    }

    pub fn get_imaginary_vector(&self, name: &str, max_len: Option<usize>) -> Vec<f64> {
        self.values(name, max_len, |_| None, |_, im| Some(Some(im))).into_iter().flatten().collect()
    }

    pub fn get_gain_vector(&self, name: &str, max_len: Option<usize>) -> Vec<f64> {
        self.values(name, max_len, |v| v, |re, im| Some(re.hypot(im)))
    }

    pub fn get_phase_vector(&self, name: &str, max_len: Option<usize>) -> Vec<f64> {
        self.values(name, max_len, |_| 0.0, |re, im| Some(im.atan2(re)))
    }

    pub fn get_x_axis(&self, sim_type: SimType) -> String {
        match sim_type {
            SimType::Ac | SimType::Sp | SimType::Noise | SimType::Fft => "frequency".to_string(),
            SimType::Dc => self.all_vectors().into_iter().find(|v| v.to_lowercase().ends_with("-sweep")).unwrap_or_else(|| "sweep".to_string()),
            SimType::Tran => "time".to_string(),
            _ => String::new(),
        }
    }
}
