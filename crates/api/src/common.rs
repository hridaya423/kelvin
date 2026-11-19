// Port of KiCad 10.0.8 common/api/api_handler_common.cpp, with FindKicadFile of common/gestfich.cpp.

use std::path::{Path, PathBuf};

use kelvin_engine::core::Engine;

use crate::kiapi::common::commands as cmd;
use crate::kiapi::common::types as ct;
use crate::kiapi::common::{ApiRequest, ApiStatusCode};
use crate::server::{run, status, ApiResult};

/// The KiCad release whose API Kelvin serves; clients compare it with the API version they speak.
pub const KICAD_VERSION: (u32, u32, u32) = (10, 0, 8);

/// The requests that KiCad's common handler registers and that this port does not answer yet.
const NOT_PORTED: &[&str] = &[
    "kiapi.common.commands.GetNetClasses",
    "kiapi.common.commands.SetNetClasses",
    "kiapi.common.commands.GetTextExtents",
    "kiapi.common.commands.GetTextAsShapes",
    "kiapi.common.commands.ExpandTextVariables",
    "kiapi.common.commands.GetPluginSettingsPath",
    "kiapi.common.commands.GetTextVariables",
    "kiapi.common.commands.SetTextVariables",
];

pub struct CommonHandler;

impl CommonHandler {
    pub fn new() -> CommonHandler {
        CommonHandler
    }

    /// `API_HANDLER::Handle` over the common handlers. `None` for a request type that it does not register.
    pub fn handle(&mut self, type_name: &str, request: &ApiRequest, _engine: &mut Engine) -> Option<ApiResult> {
        Some(match type_name {
            "kiapi.common.commands.GetVersion" => run(request, |_, _: cmd::GetVersion| Ok(handle_get_version())),
            "kiapi.common.commands.GetKiCadBinaryPath" => run(request, |_, request: cmd::GetKiCadBinaryPath| Ok(handle_get_kicad_binary_path(&request))),
            "kiapi.common.commands.Ping" => run(request, |_, _: cmd::Ping| Ok(())),
            name if NOT_PORTED.contains(&name) => Err(status(ApiStatusCode::AsUnimplemented, format!("Kelvin does not answer {name} yet"))),
            _ => return None,
        })
    }
}

fn handle_get_version() -> cmd::GetVersionResponse {
    let (major, minor, patch) = KICAD_VERSION;
    cmd::GetVersionResponse { version: Some(ct::KiCadVersion { major, minor, patch, full_version: format!("{major}.{minor}.{patch}") }) }
}

/// `FindKicadFile`: the file beside the running program, then in the directory that the `KICAD` variable names; on
/// Windows the bare name, as a portable install has its files beside the program.
fn find_kicad_file(short_name: &str) -> String {
    let beside_program = std::env::current_exe().ok().and_then(|exe| exe.parent().map(|dir| dir.join(short_name)));
    if let Some(path) = beside_program.filter(|path| path.is_file()) {
        return path.to_string_lossy().into_owned();
    }
    if let Some(dir) = std::env::var_os("KICAD") {
        let path = PathBuf::from(format!("{}{short_name}", dir.to_string_lossy()));
        if path.is_file() {
            return path.to_string_lossy().into_owned();
        }
    }
    if cfg!(windows) {
        return short_name.to_string();
    }
    for dir in ["/usr/bin/", "/usr/local/bin/", "/usr/local/kicad/bin/"] {
        let path = Path::new(dir).join(short_name);
        if path.is_file() {
            return path.to_string_lossy().into_owned();
        }
    }
    short_name.to_string()
}

fn handle_get_kicad_binary_path(request: &cmd::GetKiCadBinaryPath) -> cmd::PathResponse {
    let name = if cfg!(windows) {
        let stem = request.binary_name.rsplit_once('.').map_or(request.binary_name.as_str(), |(stem, _)| stem);
        format!("{stem}.exe")
    } else {
        request.binary_name.clone()
    };
    cmd::PathResponse { path: find_kicad_file(&name) }
}
