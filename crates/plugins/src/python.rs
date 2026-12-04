use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use kelvin_engine::core::Engine;
use serde_json::{Value, json};

use crate::clock::{Clock, Limits};
use crate::error::Failure;
use crate::guest::{Event, Guest};
use crate::logs::LogSink;
use crate::registry::Plugin;
use crate::run::{Mode, Outcome, Script, finish};

const WORKER: &str = include_str!("worker.py");
const FRAME_LIMIT: usize = 64 << 20;
const STDERR_LINES: usize = 12;
const EXIT_GRACE: Duration = Duration::from_millis(200);

pub fn limits() -> Limits {
    Limits { cpu: Duration::from_secs(60), wall: Duration::from_secs(300), ..Limits::default() }
}

fn program() -> PathBuf {
    std::env::var_os("KELVIN_PYTHON").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(if cfg!(windows) { "python" } else { "python3" }))
}

struct Worker {
    child: Child,
    input: ChildStdin,
    frames: Receiver<Vec<u8>>,
    errors: Arc<Mutex<VecDeque<String>>>,
}

impl Worker {
    fn spawn(dir: &Path) -> Result<Worker, Failure> {
        let program = program();
        let failed = |error: std::io::Error| {
            Failure::new("Python does not start", program.display().to_string(), error.to_string(), "install Python 3, or set KELVIN_PYTHON to its program")
        };
        let mut child = Command::new(&program)
            .args(["-u", "-c", WORKER])
            .arg(dir)
            .current_dir(dir)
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
                    if output.read_exact(&mut frame).is_err() || send.send(frame).is_err() {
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
        Ok(Worker { child, input, frames, errors })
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

struct PythonGuest<'w> {
    worker: &'w mut Worker,
    logs: LogSink,
}

impl Guest for PythonGuest<'_> {
    fn wait(&mut self, timeout: Duration) -> Event {
        let deadline = Instant::now() + timeout;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Event::Quiet;
            }
            let frame = match self.worker.frames.recv_timeout(left) {
                Ok(frame) => frame,
                Err(RecvTimeoutError::Timeout) => return Event::Quiet,
                Err(RecvTimeoutError::Disconnected) => return Event::Lost(self.worker.last_words()),
            };
            let Ok(mut message) = serde_json::from_slice::<Value>(&frame) else {
                return Event::Lost("the Python process sent a message that is not JSON".to_string());
            };
            if let Some(line) = message["log"].as_str() {
                self.logs.push(line.to_string());
            } else if let Some(op) = message["call"].as_str() {
                let op = op.to_string();
                return Event::Call { op, args: message["args"].take().to_string() };
            } else if message.get("error").is_some() {
                let failure = &message["error"];
                let text = |key: &str| failure[key].as_str().unwrap_or_default().to_string();
                return Event::Done(Err(Failure::new(&text("error"), text("target"), text("cause"), text("hint"))));
            } else {
                let value = message["done"].take();
                return Event::Done(Ok(if value.is_null() { String::new() } else { value.to_string() }));
            }
        }
    }

    fn reply(&mut self, reply: String) {
        let _ = self.worker.send(&reply);
    }

    fn abandon(&mut self) {
        let _ = self.worker.child.kill();
        let _ = self.worker.child.wait();
    }
}

#[derive(Default)]
pub struct Python {
    workers: HashMap<PathBuf, Worker>,
}

impl Python {
    fn warm(&mut self, dir: &Path) -> bool {
        self.workers.get_mut(dir).is_some_and(Worker::alive)
    }

    pub fn stop(&mut self, dir: &Path) {
        self.workers.remove(dir);
    }

    pub(crate) fn run(&mut self, engine: &mut Engine, plugin: &Plugin, script: Script, mode: Mode) -> Outcome {
        let clock = Clock::start(script.limits);
        let logs = LogSink::new(script.limits.log_bytes);
        let request = json!({ "run": { "entry": plugin.manifest.entry, "params": script.params, "stamp": format!("{:?}", plugin.stamp) } }).to_string();
        if !self.warm(&plugin.dir) {
            self.workers.remove(&plugin.dir);
        }
        let worker = match self.workers.entry(plugin.dir.clone()) {
            std::collections::hash_map::Entry::Occupied(entry) => Ok(entry.into_mut()),
            std::collections::hash_map::Entry::Vacant(entry) => Worker::spawn(&plugin.dir).map(|worker| entry.insert(worker)),
        };
        let guest = worker.and_then(|worker| match worker.send(&request) {
            Ok(()) => Ok(PythonGuest { worker, logs: logs.clone() }),
            Err(_) => Err(Failure::new("Python does not answer", plugin.manifest.id.clone(), worker.last_words(), "")),
        });
        let outcome = finish(engine, script, mode, &clock, &logs, guest);
        if !self.warm(&plugin.dir) {
            self.workers.remove(&plugin.dir);
        }
        outcome
    }
}
