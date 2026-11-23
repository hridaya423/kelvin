// Port of KiCad 10.0.8 pcbnew/api/api_handler_pcb.cpp (handleInjectDrcError) and the DrcSeverity conversion of pcbnew/api/api_pcb_enums.cpp.

use kelvin_engine::core::Engine;
use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::drc::code::DrcCode;
use kelvin_engine::pcb::drc::report::{MarkerLayer, Violation};
use kelvin_engine::pcb::layer::PcbLayerId;
use kelvin_engine::settings::layer_ids::{LAYER_DRC_ERROR, LAYER_DRC_WARNING};

use super::info::validate_document;
use super::PcbHandler;
use crate::kiapi::board::commands as bc;
use crate::kiapi::common::types as ct;
use crate::kiapi::common::ApiResponseStatus;

const DRS_WARNING: i32 = bc::DrcSeverity::DrsWarning as i32;

impl PcbHandler {
    pub(super) fn handle_inject_drc_error(&mut self, engine: &mut Engine, request: &bc::InjectDrcError) -> Result<bc::InjectDrcErrorResponse, ApiResponseStatus> {
        validate_document(engine, request.board.as_ref())?;
        let (code, layer) = if request.severity == DRS_WARNING { (DrcCode::GenericWarning, LAYER_DRC_WARNING) } else { (DrcCode::GenericError, LAYER_DRC_ERROR) };
        let items = request.items.iter().map(|id| Kiid::parse(&id.value).unwrap_or_else(Kiid::random)).collect();
        let position = request.position.as_ref().map_or(V2::default(), |position| V2::new(position.x_nm as i32, position.y_nm as i32));
        let mut marker = Violation::new(code, items, position, MarkerLayer::Board(PcbLayerId(layer)));
        marker.message = request.message.clone();
        let uuid = engine.inject_drc_marker(marker);
        Ok(bc::InjectDrcErrorResponse { marker: Some(ct::Kiid { value: uuid.to_string() }) })
    }
}
