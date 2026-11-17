// Port of KiCad 10.0.8 eeschema/api/api_handler_sch.cpp, with the editor requests of common/api/api_handler_editor.cpp.

use std::collections::BTreeMap;

use kelvin_engine::core::Engine;
use kelvin_engine::kiid::Kiid;

use crate::editor::{reject_if_multiple_editors, Commits};
use crate::enums::KicadT;
use crate::kiapi::common::commands as cmd;
use crate::kiapi::common::types as ct;
use crate::kiapi::common::{ApiRequest, ApiResponseStatus};
use crate::pcb::type_name_from_any;
use crate::server::{bad_request, run, unhandled, ApiResult};

pub struct SchHandler {
    commits: Commits,
}

impl SchHandler {
    pub fn new() -> SchHandler {
        SchHandler { commits: Commits::default() }
    }

    /// `API_HANDLER::Handle` over the schematic handlers. `None` for a request type that it does not register.
    pub fn handle(&mut self, type_name: &str, request: &ApiRequest, engine: &mut Engine) -> Option<ApiResult> {
        Some(match type_name {
            "kiapi.common.commands.GetOpenDocuments" => run(request, |_, request| handle_get_open_documents(engine, &request)),
            "kiapi.common.commands.BeginCommit" => run(request, |client, request| self.handle_begin_commit(engine, client, &request)),
            "kiapi.common.commands.EndCommit" => run(request, |client, request| self.handle_end_commit(engine, client, &request)),
            "kiapi.common.commands.CreateItems" => run(request, |client, request: cmd::CreateItems| {
                let results = self.handle_create_update_items_internal(engine, client, request.header.as_ref(), &request.items)?;
                let created_items =
                    results.into_iter().map(|(status, item)| cmd::ItemCreationResult { status: Some(status), item: Some(item) }).collect();
                Ok(cmd::CreateItemsResponse { header: None, status: ct::ItemRequestStatus::IrsOk as i32, created_items })
            }),
            "kiapi.common.commands.UpdateItems" => run(request, |client, request: cmd::UpdateItems| {
                let results = self.handle_create_update_items_internal(engine, client, request.header.as_ref(), &request.items)?;
                let updated_items =
                    results.into_iter().map(|(status, item)| cmd::ItemUpdateResult { status: Some(status), item: Some(item) }).collect();
                Ok(cmd::UpdateItemsResponse { header: None, status: ct::ItemRequestStatus::IrsOk as i32, updated_items })
            }),
            "kiapi.common.commands.DeleteItems" => run(request, |_, request| handle_delete_items(&request)),
            "kiapi.common.commands.HitTest" => run(request, |_, request| handle_hit_test(&request)),
            _ => return None,
        })
    }

    fn handle_begin_commit(&mut self, engine: &Engine, client: &str, request: &cmd::BeginCommit) -> Result<cmd::BeginCommitResponse, ApiResponseStatus> {
        if request.header.is_none()
            && let Some(error) = reject_if_multiple_editors(engine, "BeginCommit")
        {
            return Err(error);
        }
        if let Some(header) = &request.header {
            validate_item_header_document(header)?;
        }
        self.commits.begin(client)
    }

    fn handle_end_commit(&mut self, engine: &mut Engine, client: &str, request: &cmd::EndCommit) -> Result<cmd::EndCommitResponse, ApiResponseStatus> {
        if request.header.is_none()
            && let Some(error) = reject_if_multiple_editors(engine, "EndCommit")
        {
            return Err(error);
        }
        if let Some(header) = &request.header {
            validate_item_header_document(header)?;
        }
        self.commits.end(engine, client, request)
    }

    /// `API_HANDLER_SCH::handleCreateUpdateItemsInternal`. `TypeNameFromAny` knows only board types, and the
    /// schematic's `CreateItemForType` makes none of them, so every item fails; the client's commit is opened and
    /// left open, as KiCad leaves it.
    fn handle_create_update_items_internal(
        &mut self,
        engine: &Engine,
        client: &str,
        header: Option<&ct::ItemHeader>,
        items: &[prost_types::Any],
    ) -> Result<Vec<(cmd::ItemStatus, prost_types::Any)>, ApiResponseStatus> {
        let container = validate_item_header_document(&header.cloned().unwrap_or_default())?;
        if let Some(id) = container {
            let schematic = engine.design().schematic.as_ref().expect("the schematic handler serves a schematic");
            let screen = schematic.top_levels.first().map(|top| &schematic.screens[top.screen].screen);
            if !screen.is_some_and(|screen| screen.items.iter().any(|item| item.uuid() == id)) {
                return Err(bad_request(format!("The requested container {id} does not exist in this document")));
            }
        }
        self.commits.current(client);
        let results = items
            .iter()
            .map(|any| {
                let message = match type_name_from_any(any) {
                    None => format!("Could not decode a valid type from {}", any.type_url),
                    Some(_) if container.is_none() => "Tried to create an item in a null container".to_string(),
                    Some(kind) => format!("Tried to create an item of type {}, which is unhandled", board_type_name(kind)),
                };
                (cmd::ItemStatus { code: cmd::ItemStatusCode::IscInvalidType as i32, error_message: message }, any.clone())
            })
            .collect();
        Ok(results)
    }
}

/// `magic_enum::enum_name` of the types that `TypeNameFromAny` gives.
fn board_type_name(kind: KicadT) -> &'static str {
    match kind {
        KicadT::PcbTrace => "PCB_TRACE_T",
        KicadT::PcbArc => "PCB_ARC_T",
        KicadT::PcbVia => "PCB_VIA_T",
        KicadT::PcbText => "PCB_TEXT_T",
        KicadT::PcbTextbox => "PCB_TEXTBOX_T",
        KicadT::PcbTable => "PCB_TABLE_T",
        KicadT::PcbTablecell => "PCB_TABLECELL_T",
        KicadT::PcbShape => "PCB_SHAPE_T",
        KicadT::PcbBarcode => "PCB_BARCODE_T",
        KicadT::PcbPad => "PCB_PAD_T",
        KicadT::PcbZone => "PCB_ZONE_T",
        KicadT::PcbDimension => "PCB_DIMENSION_T",
        KicadT::PcbReferenceImage => "PCB_REFERENCE_IMAGE_T",
        KicadT::PcbPoint => "PCB_POINT_T",
        KicadT::PcbGroup => "PCB_GROUP_T",
        KicadT::PcbField => "PCB_FIELD_T",
        KicadT::PcbFootprint => "PCB_FOOTPRINT_T",
        _ => unreachable!("TypeNameFromAny gives only these types"),
    }
}

/// `API_HANDLER_EDITOR::validateItemHeaderDocument` with `API_HANDLER_SCH::validateDocumentInternal`, which takes
/// every schematic document.
fn validate_item_header_document(header: &ct::ItemHeader) -> Result<Option<Kiid>, ApiResponseStatus> {
    if !header.document.as_ref().is_some_and(|document| document.r#type() == ct::DocumentType::DoctypeSchematic) {
        return Err(unhandled());
    }
    Ok(header.container.as_ref().map(|container| Kiid::parse(&container.value).unwrap_or_else(Kiid::random)))
}

/// `API_HANDLER_EDITOR::handleDeleteItems`. `API_HANDLER_SCH::deleteItemsInternal` is empty, so no item is found.
fn handle_delete_items(request: &cmd::DeleteItems) -> Result<cmd::DeleteItemsResponse, ApiResponseStatus> {
    if validate_item_header_document(&request.header.clone().unwrap_or_default()).is_err() {
        return Err(unhandled());
    }
    let items: BTreeMap<Kiid, cmd::ItemDeletionStatus> = request
        .item_ids
        .iter()
        .filter(|id| !id.value.is_empty())
        .map(|id| (Kiid::parse(&id.value).unwrap_or_else(Kiid::random), cmd::ItemDeletionStatus::IdsNonexistent))
        .collect();
    if items.is_empty() {
        return Err(bad_request("no valid items to delete were given"));
    }
    let deleted_items = items
        .into_iter()
        .map(|(id, status)| cmd::ItemDeletionResult { id: Some(ct::Kiid { value: id.to_string() }), status: status as i32 })
        .collect();
    Ok(cmd::DeleteItemsResponse { header: None, status: ct::ItemRequestStatus::IrsOk as i32, deleted_items })
}

/// `API_HANDLER_EDITOR::handleHitTest`. `API_HANDLER_SCH::getItemFromDocument` finds no item.
fn handle_hit_test(request: &cmd::HitTest) -> Result<cmd::HitTestResponse, ApiResponseStatus> {
    if validate_item_header_document(&request.header.clone().unwrap_or_default()).is_err() {
        return Err(unhandled());
    }
    Err(bad_request("the requested item ID is not present in the given document"))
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
