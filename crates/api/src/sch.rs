// Port of KiCad 10.0.8 eeschema/api/api_handler_sch.cpp.

use kelvin_engine::core::Engine;

use crate::kiapi::common::commands as cmd;
use crate::kiapi::common::types as ct;
use crate::kiapi::common::{ApiRequest, ApiResponseStatus, ApiStatusCode};
use crate::server::{run, status, unhandled, ApiResult};

/// The requests that KiCad's schematic handler registers through `API_HANDLER_EDITOR` and that this port does not
/// answer yet.
const NOT_PORTED: &[&str] = &[
    "kiapi.common.commands.BeginCommit",
    "kiapi.common.commands.EndCommit",
    "kiapi.common.commands.CreateItems",
    "kiapi.common.commands.UpdateItems",
    "kiapi.common.commands.DeleteItems",
    "kiapi.common.commands.HitTest",
];

pub struct SchHandler;

impl SchHandler {
    pub fn new() -> SchHandler {
        SchHandler
    }

    /// `API_HANDLER::Handle` over the schematic handlers. `None` for a request type that it does not register.
    pub fn handle(&mut self, type_name: &str, request: &ApiRequest, engine: &mut Engine) -> Option<ApiResult> {
        Some(match type_name {
            "kiapi.common.commands.GetOpenDocuments" => run(request, |_, request| handle_get_open_documents(engine, &request)),
            name if NOT_PORTED.contains(&name) => Err(status(ApiStatusCode::AsUnimplemented, format!("Kelvin does not answer {name} yet"))),
            _ => return None,
        })
    }
}

/// `API_HANDLER_SCH::handleGetOpenDocuments`. KiCad puts the root sheet's file name in the board file name field.
fn handle_get_open_documents(engine: &Engine, request: &cmd::GetOpenDocuments) -> Result<cmd::GetOpenDocumentsResponse, ApiResponseStatus> {
    if request.r#type() != ct::DocumentType::DoctypeSchematic {
        return Err(unhandled());
    }
    let schematic = engine.design().schematic.as_ref().expect("the schematic handler serves a schematic");
    let root = schematic.top_levels.first().map(|top| &schematic.screens[top.screen].file);
    let name = root.and_then(|file| file.file_name()).map_or(String::new(), |name| name.to_string_lossy().into_owned());
    let document = ct::DocumentSpecifier {
        r#type: ct::DocumentType::DoctypeSchematic as i32,
        project: None,
        identifier: Some(ct::document_specifier::Identifier::BoardFilename(name)),
    };
    Ok(cmd::GetOpenDocumentsResponse { documents: vec![document] })
}
