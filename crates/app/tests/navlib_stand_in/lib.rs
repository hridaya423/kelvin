#![allow(clippy::missing_safety_doc, dead_code)]

#[path = "../../src/navlib/abi.rs"]
mod abi;

use std::ffi::{CStr, c_char, c_long};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use abi::{Accessor, CreateOptions, Handle, Property, Value};

struct Registered {
    name: String,
    get: Option<abi::Get>,
    set: Option<abi::Set>,
    param: u64,
}

static REGISTERED: Mutex<Vec<Registered>> = Mutex::new(Vec::new());
static LOG: Mutex<Vec<String>> = Mutex::new(Vec::new());
static DONE: AtomicBool = AtomicBool::new(true);

fn log(line: String) {
    LOG.lock().unwrap().push(line);
}

fn text(at: *const c_char) -> String {
    if at.is_null() { String::new() } else { unsafe { CStr::from_ptr(at) }.to_string_lossy().into_owned() }
}

fn numbers(values: &[f64]) -> String {
    values.iter().map(|value| format!("{value:.6}")).collect::<Vec<_>>().join(" ")
}

unsafe fn tree(node: *const abi::ActionNode, depth: usize, out: &mut Vec<String>) {
    let mut at = node;
    while !at.is_null() {
        let n = unsafe { &*at };
        out.push(format!("{}{}:{}:{}", " ".repeat(depth), n.kind, text(n.id), text(n.label)));
        unsafe { tree(n.children, depth + 1, out) };
        at = n.next;
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn NlCreate(handle: *mut Handle, name: *const c_char, accessors: *const Accessor, count: usize, options: *const CreateOptions) -> c_long {
    let list = unsafe { std::slice::from_raw_parts(accessors, count) };
    let mut registered = REGISTERED.lock().unwrap();
    registered.clear();
    for accessor in list {
        registered.push(Registered { name: text(accessor.name), get: accessor.get, set: accessor.set, param: accessor.param });
    }
    let options = unsafe { &*options };
    log(format!("create {} accessors={} multi_threaded={} options={}", text(name), count, options.multi_threaded, options.options));
    unsafe { *handle = 1 };
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn NlClose(_handle: Handle) -> c_long {
    log("close".to_owned());
    REGISTERED.lock().unwrap().clear();
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn NlWriteValue(_handle: Handle, name: Property, value: *const Value) -> c_long {
    let value = unsafe { &*value };
    let shown = unsafe {
        match value.kind {
            abi::BOOL => (value.data.b != 0).to_string(),
            abi::LONG => value.data.l.to_string(),
            abi::STRING => {
                let string = value.data.string;
                String::from_utf8_lossy(std::slice::from_raw_parts(string.p.cast::<u8>(), string.length)).into_owned()
            }
            abi::ACTIONNODEEXPTR => {
                let mut lines = Vec::new();
                tree(value.data.node, 0, &mut lines);
                format!("{} nodes [{}]", lines.len(), lines.join("|"))
            }
            kind => format!("type {kind}"),
        }
    };
    log(format!("write {} {}", text(name), shown));
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn StandInLog(buffer: *mut u8, capacity: usize) -> usize {
    let joined = LOG.lock().unwrap().join("\n");
    let length = joined.len().min(capacity);
    unsafe { std::ptr::copy_nonoverlapping(joined.as_ptr(), buffer, length) };
    joined.len()
}

#[unsafe(no_mangle)]
pub extern "C" fn StandInReset() {
    LOG.lock().unwrap().clear();
    REGISTERED.lock().unwrap().clear();
    SPNAV_EVENTS.lock().unwrap().clear();
}

#[unsafe(no_mangle)]
pub extern "C" fn StandInDone() -> i32 {
    i32::from(DONE.load(Ordering::SeqCst))
}

fn read(name: &str) -> Result<Value, c_long> {
    let (get, param) = {
        let registered = REGISTERED.lock().unwrap();
        let entry = registered.iter().find(|entry| entry.name == name).ok_or(-1)?;
        (entry.get.ok_or(-2)?, entry.param)
    };
    let cname = std::ffi::CString::new(name).unwrap();
    let mut value = Value::empty(0);
    let code = unsafe { get(param, cname.as_ptr(), &mut value) };
    if code == 0 { Ok(value) } else { Err(code) }
}

fn write(name: &str, value: &Value) -> c_long {
    let (set, param) = {
        let registered = REGISTERED.lock().unwrap();
        let Some(entry) = registered.iter().find(|entry| entry.name == name) else { return -1 };
        let Some(set) = entry.set else { return -2 };
        (set, entry.param)
    };
    let cname = std::ffi::CString::new(name).unwrap();
    unsafe { set(param, cname.as_ptr(), value) }
}

fn shown(value: &Value) -> String {
    unsafe {
        match value.kind {
            abi::BOOL => (value.data.b != 0).to_string(),
            abi::LONG => value.data.l.to_string(),
            abi::DOUBLE => format!("{:.6}", value.data.d),
            abi::POINT | abi::VECTOR => numbers(&value.data.point),
            abi::PLANE => numbers(&value.data.plane),
            abi::BOX | abi::FRUSTUM => numbers(&value.data.bounds),
            abi::MATRIX => numbers(&value.data.matrix),
            kind => format!("type {kind}"),
        }
    }
}

fn run_line(line: &str) {
    let words: Vec<&str> = line.split_whitespace().collect();
    match words.as_slice() {
        ["get", name] => match read(name) {
            Ok(value) => log(format!("got {name} {}", shown(&value))),
            Err(code) => log(format!("got {name} code={code:#x}")),
        },
        ["set", name, kind, rest @ ..] => {
            let values: Vec<f64> = rest.iter().filter_map(|word| word.parse().ok()).collect();
            let mut value = Value::empty(0);
            match *kind {
                "bool" => {
                    value.kind = abi::BOOL;
                    value.data.b = values[0] as u32;
                }
                "long" => {
                    value.kind = abi::LONG;
                    value.data.l = values[0] as c_long;
                }
                "point" => {
                    value.kind = abi::POINT;
                    unsafe { value.data.point.copy_from_slice(&values[..3]) };
                }
                "matrix" => {
                    value.kind = abi::MATRIX;
                    unsafe { value.data.matrix.copy_from_slice(&values[..16]) };
                }
                "string" => {
                    value.kind = abi::STRING;
                    let command = rest.join(" ");
                    let code = {
                        value.data.string = abi::Str { p: command.as_ptr().cast(), length: command.len() };
                        write(name, &value)
                    };
                    log(format!("set {name} code={code:#x}"));
                    return;
                }
                other => panic!("unknown kind {other}"),
            }
            log(format!("set {name} code={:#x}", write(name, &value)));
        }
        ["pan", name, dx, dy, dz] => {
            let (dx, dy, dz): (f64, f64, f64) = (dx.parse().unwrap(), dy.parse().unwrap(), dz.parse().unwrap());
            match read(name) {
                Ok(mut value) => unsafe {
                    value.data.matrix[12] += dx;
                    value.data.matrix[13] += dy;
                    value.data.matrix[14] += dz;
                    log(format!("pan {name} code={:#x}", write(name, &value)));
                },
                Err(code) => log(format!("pan {name} read code={code:#x}")),
            }
        }
        ["zoom", name, factor] => {
            let factor: f64 = factor.parse().unwrap();
            match read(name) {
                Ok(mut value) => unsafe {
                    for at in value.data.bounds.iter_mut().take(2) {
                        *at *= factor;
                    }
                    value.data.bounds[3] *= factor;
                    value.data.bounds[4] *= factor;
                    log(format!("zoom {name} code={:#x}", write(name, &value)));
                },
                Err(code) => log(format!("zoom {name} read code={code:#x}")),
            }
        }
        other => panic!("unknown script line {other:?}"),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn StandInDrive(script: *const c_char) {
    let script = text(script);
    DONE.store(false, Ordering::SeqCst);
    std::thread::spawn(move || {
        for line in script.split(';').map(str::trim).filter(|line| !line.is_empty()) {
            run_line(line);
        }
        DONE.store(true, Ordering::SeqCst);
    });
}

static SPNAV_EVENTS: Mutex<Vec<[i32; 8]>> = Mutex::new(Vec::new());
static SPNAV_OPEN: AtomicBool = AtomicBool::new(false);

#[unsafe(no_mangle)]
pub extern "C" fn spnav_open() -> i32 {
    SPNAV_OPEN.store(true, Ordering::SeqCst);
    log("spnav_open".to_owned());
    0
}

#[unsafe(no_mangle)]
pub extern "C" fn spnav_close() -> i32 {
    SPNAV_OPEN.store(false, Ordering::SeqCst);
    log("spnav_close".to_owned());
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn spnav_poll_event(event: *mut i32) -> i32 {
    let mut events = SPNAV_EVENTS.lock().unwrap();
    if events.is_empty() {
        return 0;
    }
    let next = events.remove(0);
    unsafe { std::ptr::copy_nonoverlapping(next.as_ptr(), event, 8) };
    1
}

#[unsafe(no_mangle)]
pub extern "C" fn StandInQueueMotion(x: i32, y: i32, z: i32, rx: i32, ry: i32, rz: i32) {
    SPNAV_EVENTS.lock().unwrap().push([1, x, y, z, rx, ry, rz, 0]);
}

#[unsafe(no_mangle)]
pub extern "C" fn StandInQueueButton(button: i32, press: i32) {
    SPNAV_EVENTS.lock().unwrap().push([2, press, button, 0, 0, 0, 0, 0]);
}

#[unsafe(no_mangle)]
pub extern "C" fn StandInSpnavIsOpen() -> i32 {
    i32::from(SPNAV_OPEN.load(Ordering::SeqCst))
}
