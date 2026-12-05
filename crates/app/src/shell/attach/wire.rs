use std::fs::OpenOptions;
use std::io::{self, BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use kelvin_cli::attach::{MAX_LINE_BYTES, token_file};
use rune::Waker;
use serde_json::{Value, json};

pub const DEFAULT_PORT: u16 = 47913;
pub const PORT_VAR: &str = "KELVIN_ATTACH_PORT";
const MAX_CONNECTIONS: usize = 16;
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

pub fn listen(port: u16, folder: Option<&Path>, waker: Waker) -> io::Result<Listening> {
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    let port = listener.local_addr()?.port();
    let text = new_token()?;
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
        for (n, stream) in listener.incoming().flatten().enumerate() {
            let Some(slot) = Slot::take(&open) else { continue };
            let (send, waker, expected) = (send.clone(), waker.clone(), expected.clone());
            let _ = std::thread::Builder::new().name("kelvin-agent".into()).spawn(move || {
                serve(n as u64 + 1, stream, &expected, &send, &waker);
                drop(slot);
            });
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

fn greeting(line: &[u8], expected: &str) -> Option<(String, Option<String>)> {
    let hello: Value = serde_json::from_slice(line).ok()?;
    if !same(hello["token"].as_str()?.as_bytes(), expected.as_bytes()) {
        return None;
    }
    Some((hello["hello"].as_str()?.to_owned(), hello["run"].as_str().map(str::to_owned)))
}

fn serve(session: u64, stream: TcpStream, expected: &str, send: &Sender<Event>, waker: &Waker) {
    let Ok(mut writer) = stream.try_clone() else { return };
    let mut reader = BufReader::new(stream);
    let Some((name, run)) = read_line(&mut reader, Some(Instant::now() + HANDSHAKE_TIME)).and_then(|line| greeting(&line, expected)) else { return };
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
