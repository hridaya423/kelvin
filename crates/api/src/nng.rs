// Port of KiCad 10.0.8 libs/kinng/src/kinng.cpp (KINNG_REQUEST_SERVER), with the parts of NNG 1.x that it uses as
// they appear on the wire: the req0 and rep0 protocols over the ipc transport.

use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const NNG_PROTO_REQ0: u16 = 0x30;
const NNG_PROTO_REP0: u16 = 0x31;
const NNG_MAX_RECV_SIZE: u64 = 1024 * 1024;
const NNG_MAX_TTL: usize = 8;
const REQUEST_ID_FLAG: u32 = 0x8000_0000;
const MESSAGE_TYPE: u8 = 1;

/// Handles one request body and returns the reply body.
pub type Callback = dyn FnMut(&[u8]) -> Vec<u8> + Send;

/// A rep0 socket that listens on an ipc address. Each pipe gets a thread, and the callback runs for one request at a
/// time, as `KINNG_REQUEST_SERVER::listenThread` runs it.
pub struct RequestServer {
    listener: platform::Listener,
    path: PathBuf,
}

impl RequestServer {
    pub fn bind(path: &Path) -> io::Result<RequestServer> {
        Ok(RequestServer { listener: platform::Listener::bind(path)?, path: path.to_path_buf() })
    }

    /// The address as `KINNG_REQUEST_SERVER::SocketPath` gives it.
    pub fn socket_url(&self) -> String {
        format!("ipc://{}", self.path.display())
    }

    /// Serves pipes until accepting one fails.
    pub fn run(mut self, callback: Box<Callback>) -> io::Result<()> {
        let callback = Arc::new(Mutex::new(callback));
        loop {
            let stream = self.listener.accept()?;
            let callback = Arc::clone(&callback);
            std::thread::spawn(move || {
                let _ = serve_pipe(stream, &callback);
            });
        }
    }
}

fn serve_pipe<S: Read + Write>(mut stream: S, callback: &Mutex<Box<Callback>>) -> io::Result<()> {
    negotiate(&mut stream, NNG_PROTO_REP0, NNG_PROTO_REQ0)?;
    while let Some(message) = read_message(&mut stream, NNG_MAX_RECV_SIZE)? {
        let Some(split) = backtrace_len(&message) else { continue };
        let (header, body) = message.split_at(split);
        let reply = {
            let mut callback = callback.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            callback(body)
        };
        write_message(&mut stream, header, &reply)?;
    }
    Ok(())
}

/// The length of the backtrace that a rep0 socket keeps for the reply: hop words up to the request id, whose top bit
/// is set. A message without a request id within the hop limit is dropped.
fn backtrace_len(message: &[u8]) -> Option<usize> {
    for hop in 0..NNG_MAX_TTL {
        let word = message.get(hop * 4..hop * 4 + 4)?;
        if u32::from_be_bytes(word.try_into().unwrap()) & REQUEST_ID_FLAG != 0 {
            return Some(hop * 4 + 4);
        }
    }
    None
}

fn negotiate<S: Read + Write>(stream: &mut S, own: u16, peer: u16) -> io::Result<()> {
    let mut header = [0, b'S', b'P', 0, 0, 0, 0, 0];
    header[4..6].copy_from_slice(&own.to_be_bytes());
    stream.write_all(&header)?;
    stream.flush()?;
    let mut received = [0u8; 8];
    stream.read_exact(&mut received)?;
    let valid = received[..4] == [0, b'S', b'P', 0] && received[6..] == [0, 0];
    if !valid || u16::from_be_bytes([received[4], received[5]]) != peer {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "the peer does not speak the expected SP protocol"));
    }
    Ok(())
}

/// One message of the ipc transport: a type byte, a 64-bit big-endian length, the bytes. `None` at the end of the
/// stream. A `max_size` of 0 is no limit, as for `NNG_OPT_RECVMAXSZ`.
fn read_message<S: Read>(stream: &mut S, max_size: u64) -> io::Result<Option<Vec<u8>>> {
    let mut head = [0u8; 9];
    match stream.read_exact(&mut head) {
        Ok(()) => {}
        Err(error) if matches!(error.kind(), io::ErrorKind::UnexpectedEof | io::ErrorKind::BrokenPipe) => return Ok(None),
        Err(error) => return Err(error),
    }
    let len = u64::from_be_bytes(head[1..].try_into().unwrap());
    if head[0] != MESSAGE_TYPE || (max_size > 0 && len > max_size) {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "the message is malformed or too large"));
    }
    let mut message = vec![0u8; len as usize];
    stream.read_exact(&mut message)?;
    Ok(Some(message))
}

fn write_message<S: Write>(stream: &mut S, header: &[u8], body: &[u8]) -> io::Result<()> {
    let mut frame = Vec::with_capacity(9 + header.len() + body.len());
    frame.push(MESSAGE_TYPE);
    frame.extend_from_slice(&((header.len() + body.len()) as u64).to_be_bytes());
    frame.extend_from_slice(header);
    frame.extend_from_slice(body);
    stream.write_all(&frame)?;
    stream.flush()
}

/// A req0 socket dialed to an ipc address, as an API client opens it.
pub struct RequestClient {
    stream: platform::Stream,
    next_id: u32,
    pub recv_max_size: u64,
}

impl RequestClient {
    pub fn dial(path: &Path) -> io::Result<RequestClient> {
        let mut stream = platform::dial(path)?;
        negotiate(&mut stream, NNG_PROTO_REQ0, NNG_PROTO_REP0)?;
        Ok(RequestClient { stream, next_id: 1, recv_max_size: NNG_MAX_RECV_SIZE })
    }

    pub fn request(&mut self, body: &[u8]) -> io::Result<Vec<u8>> {
        let id = self.next_id | REQUEST_ID_FLAG;
        self.next_id = (self.next_id + 1) & !REQUEST_ID_FLAG;
        write_message(&mut self.stream, &id.to_be_bytes(), body)?;
        loop {
            let message = read_message(&mut self.stream, self.recv_max_size)?.ok_or_else(|| io::Error::from(io::ErrorKind::UnexpectedEof))?;
            if message.len() >= 4 && message[..4] == id.to_be_bytes() {
                return Ok(message[4..].to_vec());
            }
        }
    }
}

/// `KICAD_API_SERVER::Start`: the socket `api.sock` in the directory `kicad` of the temporary directory (`/tmp` on
/// macOS), or `api-<pid>.sock` when that file exists and no other server holds it.
pub fn default_socket_path() -> io::Result<PathBuf> {
    let base = if cfg!(target_os = "macos") { PathBuf::from("/tmp") } else { std::env::temp_dir() };
    let dir = base.join("kicad");
    std::fs::create_dir_all(&dir)?;
    let socket = dir.join("api.sock");
    platform::clean_stale_socket(&dir, &socket);
    if socket.exists() {
        let socket = dir.join(format!("api-{}.sock", std::process::id()));
        if socket.exists() {
            return Err(io::Error::new(io::ErrorKind::AlreadyExists, format!("{} already exists", socket.display())));
        }
        return Ok(socket);
    }
    Ok(socket)
}

#[cfg(unix)]
mod platform {
    use std::fs::File;
    use std::io;
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::Path;

    pub type Stream = UnixStream;

    pub struct Listener(UnixListener);

    impl Listener {
        pub fn bind(path: &Path) -> io::Result<Listener> {
            UnixListener::bind(path).map(Listener)
        }

        pub fn accept(&mut self) -> io::Result<UnixStream> {
            self.0.accept().map(|(stream, _)| stream)
        }
    }

    pub fn dial(path: &Path) -> io::Result<UnixStream> {
        UnixStream::connect(path)
    }

    /// The lock file `api.lock` stays locked while its server runs; a socket beside a free lock is stale.
    pub fn clean_stale_socket(dir: &Path, socket: &Path) {
        let Ok(lock) = File::options().read(true).write(true).create(true).truncate(false).open(dir.join("api.lock")) else { return };
        if lock.try_lock().is_ok() && socket.exists() {
            let _ = std::fs::remove_file(socket);
        }
        std::mem::forget(lock);
    }
}

#[cfg(windows)]
mod platform {
    use std::fs::File;
    use std::io;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::{FromRawHandle, RawHandle};
    use std::path::Path;

    use windows_sys::Win32::Foundation::{ERROR_PIPE_CONNECTED, GetLastError, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX};
    use windows_sys::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE,
        PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
    };

    const PIPE_PREFIX: &str = r"\\.\pipe\";
    const BUFFER_SIZE: u32 = 4096;

    pub type Stream = File;

    /// A named pipe `\\.\pipe\<path>`, as NNG names an ipc address on Windows. One instance waits for the next client.
    pub struct Listener {
        name: Vec<u16>,
        waiting: File,
    }

    impl Listener {
        pub fn bind(path: &Path) -> io::Result<Listener> {
            let name = pipe_name(path);
            let waiting = create_instance(&name, true)?;
            Ok(Listener { name, waiting })
        }

        pub fn accept(&mut self) -> io::Result<File> {
            let handle = std::os::windows::io::AsRawHandle::as_raw_handle(&self.waiting) as HANDLE;
            if unsafe { ConnectNamedPipe(handle, std::ptr::null_mut()) } == 0 && unsafe { GetLastError() } != ERROR_PIPE_CONNECTED {
                return Err(io::Error::last_os_error());
            }
            let next = create_instance(&self.name, false)?;
            Ok(std::mem::replace(&mut self.waiting, next))
        }
    }

    fn pipe_name(path: &Path) -> Vec<u16> {
        let mut name: Vec<u16> = PIPE_PREFIX.encode_utf16().collect();
        name.extend(path.as_os_str().encode_wide());
        name.push(0);
        name
    }

    fn create_instance(name: &[u16], first: bool) -> io::Result<File> {
        let open_mode = PIPE_ACCESS_DUPLEX | if first { FILE_FLAG_FIRST_PIPE_INSTANCE } else { 0 };
        let pipe_mode = PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS;
        let handle = unsafe {
            CreateNamedPipeW(name.as_ptr(), open_mode, pipe_mode, PIPE_UNLIMITED_INSTANCES, BUFFER_SIZE, BUFFER_SIZE, 0, std::ptr::null())
        };
        if handle == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        Ok(unsafe { File::from_raw_handle(handle as RawHandle) })
    }

    pub fn dial(path: &Path) -> io::Result<File> {
        let mut name = std::ffi::OsString::from(PIPE_PREFIX);
        name.push(path.as_os_str());
        File::options().read(true).write(true).open(name)
    }

    /// A named pipe is no file, so the socket path never exists and nothing is stale.
    pub fn clean_stale_socket(_dir: &Path, _socket: &Path) {}
}
