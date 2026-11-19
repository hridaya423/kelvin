// Port of KiCad 10.0.8 KICAD_API_SERVER::Start of common/api/api_server.cpp, as `kelvin api serve`: the API server of
// one open project, without the GUI that hosts it in KiCad.

use std::path::PathBuf;

use kelvin_api::nng::{default_socket_path, RequestServer};
use kelvin_api::server::ApiServer;
use kelvin_engine::core::Engine;

use super::common::{ERR_ARGS, ERR_INVALID_INPUT_FILE, ERR_UNKNOWN, EXIT_OK};

const USAGE: &str = "usage: kelvin api serve <file.kicad_pro|.kicad_pcb|.kicad_sch> [--socket <path>]";

/// `kelvin api serve <file> [--socket <path>]`: opens the file and answers API requests until the process ends. The
/// socket defaults to KiCad's: `api.sock` in the directory `kicad` of the temporary directory.
pub fn run(args: &[String]) -> i32 {
    let mut file: Option<PathBuf> = None;
    let mut socket: Option<PathBuf> = None;
    let mut rest = args.iter();
    match rest.next().map(String::as_str) {
        Some("serve") => {}
        _ => {
            eprintln!("{USAGE}");
            return ERR_ARGS;
        }
    }
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--socket" => match rest.next() {
                Some(path) => socket = Some(PathBuf::from(path)),
                None => {
                    eprintln!("{USAGE}");
                    return ERR_ARGS;
                }
            },
            path if file.is_none() && !path.starts_with("--") => file = Some(PathBuf::from(path)),
            _ => {
                eprintln!("{USAGE}");
                return ERR_ARGS;
            }
        }
    }
    let Some(file) = file else {
        eprintln!("{USAGE}");
        return ERR_ARGS;
    };
    let engine = match Engine::open(&file) {
        Ok(engine) => engine,
        Err(error) => {
            eprintln!("{error}");
            return ERR_INVALID_INPUT_FILE;
        }
    };
    for error in engine.load_errors() {
        eprintln!("{error}");
    }
    let socket = match socket.map_or_else(default_socket_path, Ok) {
        Ok(socket) => socket,
        Err(error) => {
            eprintln!("{error}");
            return ERR_UNKNOWN;
        }
    };
    let server = match RequestServer::bind(&socket) {
        Ok(server) => server,
        Err(error) => {
            eprintln!("{}: {error}", socket.display());
            return ERR_UNKNOWN;
        }
    };
    let mut api = ApiServer::new(engine);
    println!("KICAD_API_SOCKET={}", server.socket_url());
    println!("KICAD_API_TOKEN={}", api.token());
    match server.run(Box::new(move |request| api.handle(request))) {
        Ok(()) => EXIT_OK,
        Err(error) => {
            eprintln!("{error}");
            ERR_UNKNOWN
        }
    }
}
