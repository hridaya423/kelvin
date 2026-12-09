use std::collections::VecDeque;
use std::fs::OpenOptions;
use std::io::{self, BufRead, BufReader, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use kelvin_ax::attach::{DEFAULT_PORT, MAX_LINE_BYTES, TOKEN_VAR, token_file};
use rune::Waker;
use serde_json::{Value, json};

pub const PORT_VAR: &str = "KELVIN_ATTACH_PORT";
const MAX_CONNECTIONS: usize = 16;
const MAX_UNAUTHENTICATED: usize = 8;
const OUTDATED: &str = "this MCP client is older than the Kelvin app: it sent no attach token. Use the kelvin binary that ships with this app";
const HANDSHAKE_TIME: Duration = Duration::from_secs(5);

pub enum Event {
    Connected { session: u64, name: String, run: Option<String> },
    Call { session: u64, tool: String, args: Value, reply: Sender<Result<Value, String>> },
    Disconnected { session: u64 },
}

impl Event {
    pub(super) fn session(&self) -> Option<u64> {
        match self {
            Event::Connected { .. } => None,
            Event::Call { session, .. } | Event::Disconnected { session } => Some(*session),
        }
    }
}

pub struct Token {
    text: String,
    file: Option<PathBuf>,
}

impl Token {
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn remove(&self) {
        if let Some(file) = &self.file
            && std::fs::read_to_string(file).is_ok_and(|written| written == self.text)
        {
            let _ = std::fs::remove_file(file);
        }
    }
}

impl Drop for Token {
    fn drop(&mut self) {
        self.remove();
    }
}

pub struct Listening {
    pub port: u16,
    pub token: Arc<Token>,
    pub events: Receiver<Event>,
}

pub fn port() -> u16 {
    std::env::var(PORT_VAR).ok().and_then(|p| p.parse().ok()).unwrap_or(DEFAULT_PORT)
}

fn new_token() -> io::Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|error| io::Error::other(error.to_string()))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

fn save(file: &Path, text: &str) -> io::Result<()> {
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let temp = file.with_extension(format!("token-{}", std::process::id()));
    let _ = std::fs::remove_file(&temp);
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(&temp)?.write_all(text.as_bytes())?;
    std::fs::rename(&temp, file).inspect_err(|_| {
        let _ = std::fs::remove_file(&temp);
    })
}

struct Slot(Arc<AtomicUsize>);

impl Slot {
    fn take(open: &Arc<AtomicUsize>) -> Option<Slot> {
        (open.load(Ordering::SeqCst) < MAX_CONNECTIONS).then(|| {
            open.fetch_add(1, Ordering::SeqCst);
            Slot(open.clone())
        })
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

#[derive(Clone, Default)]
struct Waiting(Arc<Mutex<VecDeque<(u64, TcpStream)>>>);

impl Waiting {
    fn add(&self, session: u64, stream: TcpStream) {
        let mut waiting = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.push_back((session, stream));
        if waiting.len() > MAX_UNAUTHENTICATED
            && let Some((_, oldest)) = waiting.pop_front()
        {
            let _ = oldest.shutdown(Shutdown::Both);
        }
    }

    fn leave(&self, session: u64) -> bool {
        let mut waiting = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let found = waiting.iter().position(|(waits, _)| *waits == session);
        found.and_then(|at| waiting.remove(at)).is_some()
    }
}

pub fn listen(port: u16, folder: Option<&Path>, waker: Waker) -> io::Result<Listening> {
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    let port = listener.local_addr()?.port();
    let text = match std::env::var(TOKEN_VAR).ok().filter(|token| rune::is_headless() && !token.is_empty()) {
        Some(given) => given,
        None => new_token()?,
    };
    let file = folder.map(|folder| token_file(folder, port)).filter(|file| match save(file, &text) {
        Ok(()) => true,
        Err(error) => {
            eprintln!("kelvin: `kelvin mcp --attach` cannot attach, the token file {} was not written: {error}", file.display());
            false
        }
    });
    let token = Arc::new(Token { text, file });
    let expected: Arc<str> = token.text.as_str().into();
    let (send, events) = channel();
    std::thread::Builder::new().name("kelvin-attach".into()).spawn(move || {
        let open = Arc::new(AtomicUsize::new(0));
        let waiting = Waiting::default();
        for (n, stream) in listener.incoming().flatten().enumerate() {
            let session = n as u64 + 1;
            let Ok(held) = stream.try_clone() else { continue };
            waiting.add(session, held);
            let (send, waker, expected, open, waiting) = (send.clone(), waker.clone(), expected.clone(), open.clone(), waiting.clone());
            if let Err(error) = std::thread::Builder::new().name("kelvin-agent".into()).spawn(move || {
                serve(session, stream, &expected, (&waiting, &open), &send, &waker);
                waiting.leave(session);
            }) {
                eprintln!("kelvin: `kelvin mcp --attach` cannot serve a connection, its thread did not start: {error}");
            }
        }
    })?;
    Ok(Listening { port, token, events })
}

fn read_line(reader: &mut BufReader<TcpStream>, until: Option<Instant>) -> Option<Vec<u8>> {
    let mut line = Vec::new();
    loop {
        if let Some(until) = until {
            let left = until.checked_duration_since(Instant::now()).filter(|left| !left.is_zero())?;
            reader.get_ref().set_read_timeout(Some(left)).ok()?;
        }
        let chunk = match reader.fill_buf() {
            Ok(chunk) if !chunk.is_empty() => chunk,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            _ => return None,
        };
        let end = chunk.iter().position(|&byte| byte == b'\n');
        let taken = end.unwrap_or(chunk.len());
        if line.len() + taken > MAX_LINE_BYTES {
            return None;
        }
        line.extend_from_slice(&chunk[..taken]);
        reader.consume(end.map_or(taken, |at| at + 1));
        if end.is_some() {
            return Some(line);
        }
    }
}

fn same(given: &[u8], expected: &[u8]) -> bool {
    given.len() == expected.len() && given.iter().zip(expected).fold(0, |differences, (a, b)| differences | (a ^ b)) == 0
}

enum Greeting {
    Joined(String, Option<String>),
    Outdated,
    Refused,
}

fn greeting(line: &[u8], expected: &str) -> Greeting {
    let Ok(hello) = serde_json::from_slice::<Value>(line) else { return Greeting::Refused };
    let name = hello["hello"].as_str();
    match (hello.get("token"), name) {
        (Some(Value::String(token)), Some(name)) if same(token.as_bytes(), expected.as_bytes()) => Greeting::Joined(name.to_owned(), hello["run"].as_str().map(str::to_owned)),
        (None, Some(_)) => Greeting::Outdated,
        _ => Greeting::Refused,
    }
}

fn turn_away(writer: &mut TcpStream, reader: &mut BufReader<TcpStream>) {
    if writeln!(writer, "{}", json!({ "error": OUTDATED })).and_then(|()| writer.shutdown(Shutdown::Write)).is_ok() && reader.get_ref().set_read_timeout(None).is_ok() {
        let _ = io::copy(reader, &mut io::sink());
    }
}

fn serve(session: u64, stream: TcpStream, expected: &str, (waiting, open): (&Waiting, &Arc<AtomicUsize>), send: &Sender<Event>, waker: &Waker) {
    let Ok(mut writer) = stream.try_clone() else { return };
    let mut reader = BufReader::new(stream);
    let Some(line) = read_line(&mut reader, Some(Instant::now() + HANDSHAKE_TIME)) else { return };
    let (name, run) = match greeting(&line, expected) {
        Greeting::Joined(name, run) => (name, run),
        Greeting::Outdated => return turn_away(&mut writer, &mut reader),
        Greeting::Refused => return,
    };
    if !waiting.leave(session) {
        return;
    }
    let Some(_slot) = Slot::take(open) else { return };
    if reader.get_ref().set_read_timeout(None).is_err() || send.send(Event::Connected { session, name, run }).is_err() {
        return;
    }
    waker();
    while let Some(message) = read_line(&mut reader, None).and_then(|line| serde_json::from_slice::<Value>(&line).ok()) {
        let (reply, answer) = channel();
        let tool = message["tool"].as_str().unwrap_or_default().to_owned();
        if send.send(Event::Call { session, tool, args: message["args"].clone(), reply }).is_err() {
            break;
        }
        waker();
        let response = match answer.recv() {
            Ok(Ok(value)) => json!({ "ok": value }),
            Ok(Err(message)) => json!({ "error": message }),
            Err(_) => json!({ "error": "the app closed" }),
        };
        if writeln!(writer, "{response}").and_then(|()| writer.flush()).is_err() {
            break;
        }
    }
    let _ = send.send(Event::Disconnected { session });
    waker();
}

#[cfg(test)]
mod tests;
