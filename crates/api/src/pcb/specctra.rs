use kelvin_engine::core::{Call, Engine};
use serde_json::json;

use super::PcbHandler;
use crate::kiapi::board::commands as bc;
use crate::kiapi::common::ApiResponseStatus;
use crate::server::{bad_request, unhandled};

impl PcbHandler {
    pub(super) fn handle_export_specctra_dsn(&self, engine: &Engine, request: &bc::KelvinExportSpecctraDsn) -> Result<bc::KelvinSpecctraDsnResponse, ApiResponseStatus> {
        Self::validate_item_header_document(engine, request.header.as_ref()).map_err(|_| unhandled())?;
        let output = engine.query("board.export_specctra_dsn", &json!({ "path": request.path })).map_err(|error| bad_request(error.to_string()))?;
        let text = output["text"].as_str().unwrap_or_default().to_string();
        Ok(bc::KelvinSpecctraDsnResponse { header: request.header.clone(), text })
    }

    pub(super) fn handle_import_specctra_session(&self, engine: &mut Engine, request: &bc::KelvinImportSpecctraSession) -> Result<(), ApiResponseStatus> {
        Self::validate_item_header_document(engine, request.header.as_ref()).map_err(|_| unhandled())?;
        engine
            .apply_batch(&[Call { command: "board.import_specctra_session".to_string(), args: json!({ "text": request.text }) }])
            .map(|_| ())
            .map_err(|error| bad_request(error.to_string()))
    }
}
