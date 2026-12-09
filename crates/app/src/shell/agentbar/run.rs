use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

use rune::Waker;
use serde_json::Value;

use super::agents::{Launch, session_id_ok};

const KEPT_ERRORS: usize = 6;

#[derive(Debug, Clone, PartialEq)]
pub enum Said {
    Session(String),
    Reply(String),
    Note(String),
}

pub fn read_line(line: &str) -> Vec<Said> {
    let line = line.trim();
    if line.is_empty() {
        return Vec::new();
    }
    let Some(event) = serde_json::from_str::<Value>(line).ok().filter(Value::is_object) else { return vec![Said::Note(line.to_owned())] };
    let mut said = Vec::new();
    for key in ["session_id", "sessionId", "thread_id"] {
        if let Some(id) = event.get(key).and_then(Value::as_str).filter(|id| session_id_ok(id)) {
            said.push(Said::Session(id.to_owned()));
            break;
        }
    }
    let kind = event.get("type").and_then(Value::as_str).unwrap_or_default();
    let item = event.get("item").unwrap_or(&Value::Null);
    match kind {
        "result" => {
            if let Some(text) = event.get("result").and_then(Value::as_str) {
                said.push(Said::Reply(text.to_owned()));
            }
        }
        "assistant" => {
            let blocks = event.pointer("/message/content").and_then(Value::as_array).into_iter().flatten();
            said.extend(blocks.filter(|block| block["type"] == "text").filter_map(|block| block["text"].as_str()).map(|text| Said::Note(text.to_owned())));
        }
        "item.completed" if item["type"] == "agent_message" => {
            if let Some(text) = item["text"].as_str() {
                said.push(Said::Reply(text.to_owned()));
            }
        }
        "error" | "turn.failed" => {
            let message = event.get("message").or_else(|| event.pointer("/error/message")).and_then(Value::as_str).unwrap_or("the agent reported an error");
            said.push(Said::Note(message.to_owned()));
        }
        _ => {
            if let Some(text) = event.get("finalText").and_then(Value::as_str) {
                said.push(Said::Reply(text.to_owned()));
            }
        }
    }
    said
}

pub struct Process {
    child: Child,
    #[cfg(windows)]
    job: Option<Job>,
    pub said: Receiver<Said>,
    errors: Arc<Mutex<VecDeque<String>>>,
}

pub enum Ended {
    Running,
    Finished { ok: bool, last_error: Option<String> },
}

fn spawn_reader(stream: impl std::io::Read + Send + 'static, send: Option<Sender<Said>>, errors: Arc<Mutex<VecDeque<String>>>, waker: Option<Waker>) -> std::io::Result<()> {
    std::thread::Builder::new().name("kelvin-agent-output".into()).spawn(move || {
        for line in BufReader::new(stream).lines() {
            let Ok(line) = line else { break };
            match &send {
                Some(send) => {
                    for said in read_line(&line) {
                        if send.send(said).is_err() {
                            return;
                        }
                    }
                }
                None => {
                    let mut kept = errors.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                    if !line.trim().is_empty() {
                        kept.push_back(line.trim().to_owned());
                    }
                    while kept.len() > KEPT_ERRORS {
                        kept.pop_front();
                    }
                }
            }
            if let Some(wake) = &waker {
                wake();
            }
        }
    })?;
    Ok(())
}

impl Process {
    pub fn start(launch: &Launch, work: &Path, waker: Option<Waker>) -> std::io::Result<Process> {
        std::fs::create_dir_all(work)?;
        for (file, text) in &launch.files {
            if let Some(dir) = file.parent() {
                std::fs::create_dir_all(dir)?;
            }
            std::fs::write(file, text)?;
        }
        let mut command = Command::new(&launch.program);
        command.args(&launch.args).current_dir(work).env_clear().envs(launch.env.iter().cloned()).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        let mut child = command.spawn()?;
        #[cfg(windows)]
        let job = Job::holding(&child);
        let mut stdin = child.stdin.take().expect("stdin is piped");
        let prompt = launch.stdin.clone();
        if let Err(error) = std::thread::Builder::new().name("kelvin-agent-prompt".into()).spawn(move || {
            let _ = stdin.write_all(prompt.as_bytes());
        }) {
            let _ = child.kill();
            return Err(error);
        }
        let (send, said) = channel();
        let errors = Arc::new(Mutex::new(VecDeque::new()));
        if let Err(error) = spawn_reader(child.stdout.take().expect("stdout is piped"), Some(send), errors.clone(), waker.clone()) {
            let _ = child.kill();
            return Err(error);
        }
        if let Err(error) = spawn_reader(child.stderr.take().expect("stderr is piped"), None, errors.clone(), waker) {
            let _ = child.kill();
            return Err(error);
        }
        Ok(Process {
            child,
            #[cfg(windows)]
            job,
            said,
            errors,
        })
    }

    pub fn ended(&mut self) -> Ended {
        match self.child.try_wait() {
            Ok(None) => Ended::Running,
            Ok(Some(status)) => Ended::Finished { ok: status.success(), last_error: self.last_error() },
            Err(error) => Ended::Finished { ok: false, last_error: Some(error.to_string()) },
        }
    }

    fn last_error(&self) -> Option<String> {
        self.errors.lock().unwrap_or_else(std::sync::PoisonError::into_inner).back().cloned()
    }

    pub fn stop(&mut self) {
        #[cfg(unix)]
        if let Ok(group) = libc::pid_t::try_from(self.child.id()) {
            unsafe { libc::killpg(group, libc::SIGKILL) };
        }
        #[cfg(windows)]
        if let Some(job) = &self.job {
            job.terminate();
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(windows)]
struct Job(usize);

#[cfg(windows)]
impl Job {
    fn holding(child: &Child) -> Option<Job> {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::JobObjects::{AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation, SetInformationJobObject};
        let handle = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if handle.is_null() {
            return None;
        }
        let job = Job(handle as usize);
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let set = unsafe { SetInformationJobObject(job.handle(), JobObjectExtendedLimitInformation, (&raw const limits).cast(), std::mem::size_of_val(&limits) as u32) };
        let held = unsafe { AssignProcessToJobObject(job.handle(), child.as_raw_handle()) };
        (set != 0 && held != 0).then_some(job)
    }

    fn handle(&self) -> windows_sys::Win32::Foundation::HANDLE {
        self.0 as windows_sys::Win32::Foundation::HANDLE
    }

    fn terminate(&self) {
        unsafe { windows_sys::Win32::System::JobObjects::TerminateJobObject(self.handle(), 1) };
    }
}

#[cfg(windows)]
impl Drop for Job {
    fn drop(&mut self) {
        unsafe { windows_sys::Win32::Foundation::CloseHandle(self.handle()) };
    }
}
