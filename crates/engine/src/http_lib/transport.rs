// Port of KiCad 10.0.8 common/http_lib/http_lib_connection.cpp (makeDefaultRetriever) over common/kicad_curl/kicad_curl_easy.cpp.
// Forced by libcurl: a GET with the Accept and Authorization headers that follows redirects. Kelvin has no libcurl; the request is HTTP/1.1 over the standard library, with the platform TLS library for https.

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use super::settings::HttpLibSource;

pub type Retriever = Box<dyn Fn(&str) -> Result<(u16, String), String> + Send + Sync>;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
const IO_TIMEOUT: Duration = Duration::from_secs(60);
const MAX_REDIRECTS: usize = 30;
const STOP_TICK: Duration = Duration::from_millis(100);

trait Connected: Read + Write {}

impl<T: Read + Write> Connected for T {}

struct Stoppable<'a> {
    inner: Box<dyn Connected>,
    stop: &'a AtomicBool,
    idle: Duration,
}

impl Read for Stoppable<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        loop {
            if self.stop.load(Ordering::Relaxed) {
                return Err(std::io::Error::other("the download was stopped"));
            }
            match self.inner.read(buffer) {
                Err(error) if matches!(error.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {
                    self.idle += STOP_TICK;
                    if self.idle >= IO_TIMEOUT {
                        return Err(error);
                    }
                }
                read => {
                    self.idle = Duration::ZERO;
                    return read;
                }
            }
        }
    }
}

impl Write for Stoppable<'_> {
    fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
        self.inner.write(buffer)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

#[derive(Clone)]
struct Url {
    https: bool,
    host: String,
    port: u16,
    target: String,
}

impl Url {
    fn parse(url: &str) -> Result<Url, String> {
        let (https, rest) = if let Some(rest) = url.strip_prefix("http://") {
            (false, rest)
        } else if let Some(rest) = url.strip_prefix("https://") {
            (true, rest)
        } else {
            return Err(format!("Protocol of {url:?} is not supported"));
        };
        let (authority, target) = match rest.find(['/', '?']) {
            Some(at) if rest[at..].starts_with('?') => (&rest[..at], format!("/{}", &rest[at..])),
            Some(at) => (&rest[..at], rest[at..].to_string()),
            None => (rest, "/".to_string()),
        };
        let authority = authority.rsplit_once('@').map_or(authority, |(_, host)| host);
        let default_port = if https { 443 } else { 80 };
        let (host, port) = match authority.strip_prefix('[') {
            Some(bracketed) => {
                let (host, after) = bracketed.split_once(']').ok_or_else(|| format!("URL {url:?} is malformed"))?;
                (host.to_string(), after.strip_prefix(':').map_or(Ok(default_port), str::parse).map_err(|_| format!("URL {url:?} has a bad port"))?)
            }
            None => match authority.rsplit_once(':') {
                Some((host, port)) => (host.to_string(), port.parse().map_err(|_| format!("URL {url:?} has a bad port"))?),
                None => (authority.to_string(), default_port),
            },
        };
        if host.is_empty() {
            return Err(format!("URL {url:?} has no host"));
        }
        Ok(Url { https, host, port, target })
    }

    fn host_header(&self) -> String {
        let default_port = if self.https { 443 } else { 80 };
        let host = if self.host.contains(':') { format!("[{}]", self.host) } else { self.host.clone() };
        if self.port == default_port { host } else { format!("{host}:{}", self.port) }
    }

    fn resolve(&self, location: &str) -> String {
        if location.starts_with("http://") || location.starts_with("https://") {
            return location.to_string();
        }
        let scheme = if self.https { "https" } else { "http" };
        let base = format!("{scheme}://{}", self.host_header());
        if location.starts_with('/') {
            format!("{base}{location}")
        } else {
            let directory = self.target.split('?').next().unwrap_or("/");
            let directory = &directory[..directory.rfind('/').map_or(0, |at| at + 1)];
            format!("{base}{directory}{location}")
        }
    }
}

fn open(url: &Url) -> Result<(Box<dyn Connected + Send>, TcpStream), String> {
    if crate::offline::network_is_forbidden() && !matches!(url.host.as_str(), "127.0.0.1" | "localhost" | "::1") {
        crate::offline::record_refusal(&url.host);
        return Err(format!("Network access is off in tests and snapshot runs: {}", url.host));
    }
    let addresses = (url.host.as_str(), url.port).to_socket_addrs().map_err(|_| format!("Could not resolve host: {}", url.host))?;
    let mut last_error = None;
    for address in addresses {
        match TcpStream::connect_timeout(&address, CONNECT_TIMEOUT) {
            Ok(stream) => {
                stream.set_read_timeout(Some(IO_TIMEOUT)).map_err(|error| error.to_string())?;
                stream.set_write_timeout(Some(IO_TIMEOUT)).map_err(|error| error.to_string())?;
                let control = stream.try_clone().map_err(|error| error.to_string())?;
                if url.https {
                    #[cfg(test)]
                    let built = native_tls::TlsConnector::builder().danger_accept_invalid_certs(true).build();
                    #[cfg(not(test))]
                    let built = native_tls::TlsConnector::builder().build();
                    let connector = built.map_err(|error| format!("TLS failure: {error}"))?;
                    let tls = connector.connect(&url.host, stream).map_err(|error| format!("SSL connect error: {error}"))?;
                    return Ok((Box::new(tls), control));
                }
                return Ok((Box::new(stream), control));
            }
            Err(error) => last_error = Some(error),
        }
    }
    Err(last_error.map_or_else(|| format!("Could not resolve host: {}", url.host), |_| "Couldn't connect to server".to_string()))
}

fn open_unless_stopped(url: &Url, stop: &AtomicBool) -> Result<(Box<dyn Connected + Send>, TcpStream), String> {
    let (sender, receiver) = std::sync::mpsc::channel();
    let url = url.clone();
    std::thread::spawn(move || {
        let _ = sender.send(open(&url));
    });
    loop {
        if stop.load(Ordering::Relaxed) {
            return Err("the download was stopped".to_string());
        }
        match receiver.recv_timeout(STOP_TICK) {
            Ok(opened) => return opened,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return Err("Couldn't connect to server".to_string()),
        }
    }
}

fn read_line(stream: &mut dyn Connected, pending: &mut Vec<u8>) -> Result<Option<String>, String> {
    loop {
        if let Some(at) = pending.windows(2).position(|pair| pair == b"\r\n") {
            let line = String::from_utf8_lossy(&pending[..at]).into_owned();
            pending.drain(..at + 2);
            return Ok(Some(line));
        }
        let mut chunk = [0u8; 4096];
        let count = stream.read(&mut chunk).map_err(|error| format!("Failure when receiving data from the peer: {error}"))?;
        if count == 0 {
            return Ok(None);
        }
        pending.extend_from_slice(&chunk[..count]);
    }
}

fn read_exact_into(stream: &mut dyn Connected, pending: &mut Vec<u8>, length: usize, on_bytes: &mut dyn FnMut(usize) -> Result<(), String>) -> Result<Vec<u8>, String> {
    while pending.len() < length {
        let mut chunk = [0u8; 8192];
        let count = stream.read(&mut chunk).map_err(|error| format!("Failure when receiving data from the peer: {error}"))?;
        if count == 0 {
            return Err("Transferred a partial file".to_string());
        }
        on_bytes(count)?;
        pending.extend_from_slice(&chunk[..count]);
    }
    Ok(pending.drain(..length).collect())
}

fn read_to_end(stream: &mut dyn Connected, pending: &mut Vec<u8>, on_bytes: &mut dyn FnMut(usize) -> Result<(), String>) -> Result<Vec<u8>, String> {
    loop {
        let mut chunk = [0u8; 8192];
        match stream.read(&mut chunk) {
            Ok(0) => return Ok(std::mem::take(pending)),
            Ok(count) => {
                on_bytes(count)?;
                pending.extend_from_slice(&chunk[..count]);
            }
            Err(error) if error.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(std::mem::take(pending)),
            Err(error) => return Err(format!("Failure when receiving data from the peer: {error}")),
        }
    }
}

fn read_chunked(stream: &mut dyn Connected, pending: &mut Vec<u8>, on_bytes: &mut dyn FnMut(usize) -> Result<(), String>) -> Result<Vec<u8>, String> {
    let mut body = Vec::new();
    loop {
        let line = read_line(stream, pending)?.ok_or_else(|| "Transferred a partial file".to_string())?;
        let size = usize::from_str_radix(line.split(';').next().unwrap_or("").trim(), 16).map_err(|_| "Illegally formatted chunked transfer".to_string())?;
        if size == 0 {
            while let Some(trailer) = read_line(stream, pending)? {
                if trailer.is_empty() {
                    break;
                }
            }
            return Ok(body);
        }
        body.extend(read_exact_into(stream, pending, size, on_bytes)?);
        read_exact_into(stream, pending, 2, &mut |_| Ok(()))?;
    }
}

pub type Progress<'a> = &'a mut dyn FnMut(u64, Option<u64>);

fn fetch(url: &Url, headers: &[(String, String)], post: Option<&[u8]>, limit: u64, stop: Option<&AtomicBool>, progress: Progress) -> Result<(u16, Vec<(String, String)>, Vec<u8>), String> {
    let (stream, control) = match stop {
        Some(stop) => open_unless_stopped(url, stop)?,
        None => open(url)?,
    };
    let mut stream: Box<dyn Connected> = stream;
    let extra: String = headers.iter().map(|(name, value)| format!("{name}: {value}\r\n")).collect();
    let agent = if headers.iter().any(|(name, _)| name.eq_ignore_ascii_case("user-agent")) { "" } else { "User-Agent: Kelvin\r\n" };
    let (method, length) = match post {
        Some(body) => ("POST", format!("Content-Length: {}\r\n", body.len())),
        None => ("GET", String::new()),
    };
    let request = format!("{method} {} HTTP/1.1\r\nHost: {}\r\n{extra}{agent}{length}Connection: close\r\n\r\n", url.target, url.host_header());
    stream.write_all(request.as_bytes()).map_err(|error| format!("Failed sending data to the peer: {error}"))?;
    if let Some(body) = post {
        stream.write_all(body).map_err(|error| format!("Failed sending data to the peer: {error}"))?;
    }
    stream.flush().map_err(|error| format!("Failed sending data to the peer: {error}"))?;
    let mut stream: Box<dyn Connected + '_> = match stop {
        Some(stop) => {
            control.set_read_timeout(Some(STOP_TICK)).map_err(|error| error.to_string())?;
            Box::new(Stoppable { inner: stream, stop, idle: Duration::ZERO })
        }
        None => stream,
    };

    let mut pending = Vec::new();
    let status_line = read_line(stream.as_mut(), &mut pending)?.ok_or_else(|| "Server returned nothing (no headers, no data)".to_string())?;
    let status: u16 = status_line.split_whitespace().nth(1).and_then(|code| code.parse().ok()).ok_or_else(|| "Weird server reply".to_string())?;
    let mut received = Vec::new();
    while let Some(line) = read_line(stream.as_mut(), &mut pending)? {
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            received.push((name.trim().to_ascii_lowercase(), value.trim().to_string()));
        }
    }
    let header = |name: &str| received.iter().find(|(key, _)| key == name).map(|(_, value)| value.as_str());
    let chunked = header("transfer-encoding").is_some_and(|value| value.to_ascii_lowercase().contains("chunked"));
    let length = header("content-length").and_then(|value| value.parse::<usize>().ok());
    let total = if chunked { None } else { length.map(|value| value as u64) };
    let too_large = || format!("the server sent more than {limit} bytes");
    if total.is_some_and(|total| total > limit) {
        return Err(too_large());
    }
    let mut done = pending.len() as u64;
    let mut on_bytes = |count: usize| {
        done += count as u64;
        if done > limit {
            return Err(too_large());
        }
        progress(done, total);
        Ok(())
    };
    let body = if chunked {
        read_chunked(stream.as_mut(), &mut pending, &mut on_bytes)?
    } else if let Some(length) = length {
        read_exact_into(stream.as_mut(), &mut pending, length, &mut on_bytes)?
    } else {
        read_to_end(stream.as_mut(), &mut pending, &mut on_bytes)?
    };
    Ok((status, received, body))
}

pub fn get(url: &str, token: &str) -> Result<(u16, String), String> {
    let headers = [("Accept".to_string(), "application/json".to_string()), ("Authorization".to_string(), format!("Token {token}"))];
    let (status, body) = get_bytes(url, &headers)?;
    Ok((status, String::from_utf8_lossy(&body).into_owned()))
}

pub fn get_bytes(url: &str, request_headers: &[(String, String)]) -> Result<(u16, Vec<u8>), String> {
    get_bytes_with_progress(url, request_headers, &mut |_, _| {})
}

pub fn get_bytes_with_progress(url: &str, request_headers: &[(String, String)], progress: Progress) -> Result<(u16, Vec<u8>), String> {
    request(url, request_headers, None, true, progress).map(|(status, _, body)| (status, body))
}

pub fn post_bytes(url: &str, request_headers: &[(String, String)], body: &[u8]) -> Result<(u16, Vec<u8>), String> {
    request(url, request_headers, Some(body), true, &mut |_, _| {}).map(|(status, _, body)| (status, body))
}

pub fn get_with_headers(url: &str, request_headers: &[(String, String)], follow_redirects: bool) -> Result<(u16, Vec<(String, String)>, Vec<u8>), String> {
    request(url, request_headers, None, follow_redirects, &mut |_, _| {})
}

pub fn get_from_one_host(url: &str, limit: u64, stop: &AtomicBool) -> Result<(u16, Vec<(String, String)>, Vec<u8>), String> {
    let mut current = Url::parse(url)?;
    let origin = (current.https, current.host.clone(), current.port);
    for _ in 0..=MAX_REDIRECTS {
        if stop.load(Ordering::Relaxed) {
            return Err("the download was stopped".to_string());
        }
        let (status, headers, body) = fetch(&current, &[], None, limit, Some(stop), &mut |_, _| {})?;
        let Some((_, location)) = headers.iter().find(|(name, _)| name == "location").filter(|_| matches!(status, 301 | 302 | 303 | 307 | 308)) else {
            return Ok((status, headers, body));
        };
        let next = Url::parse(&current.resolve(location))?;
        if (next.https, &next.host, next.port) != (origin.0, &origin.1, origin.2) {
            return Err(format!("the server sent the download on to {}://{}", if next.https { "https" } else { "http" }, next.host_header()));
        }
        current = next;
    }
    Err("Maximum (30) redirects followed".to_string())
}

fn request(url: &str, request_headers: &[(String, String)], mut post: Option<&[u8]>, follow_redirects: bool, progress: Progress) -> Result<(u16, Vec<(String, String)>, Vec<u8>), String> {
    let mut current = url.to_string();
    for _ in 0..=MAX_REDIRECTS {
        let parsed = Url::parse(&current)?;
        let (status, headers, body) = fetch(&parsed, request_headers, post, u64::MAX, None, progress)?;
        if follow_redirects && matches!(status, 301 | 302 | 303 | 307 | 308) {
            if let Some((_, location)) = headers.iter().find(|(name, _)| name == "location") {
                current = parsed.resolve(location);
                if matches!(status, 301 | 302 | 303) {
                    post = None;
                }
                continue;
            }
        }
        return Ok((status, headers, body));
    }
    Err("Maximum (30) redirects followed".to_string())
}

pub fn default_retriever(source: &HttpLibSource) -> Retriever {
    let token = source.token.clone();
    Box::new(move |url| get(url, &token))
}
