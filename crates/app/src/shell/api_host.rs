// Port of KiCad 10.0.8 common/api/api_server.cpp (KICAD_API_SERVER: Start, Running, SocketPath) and
// common/dialogs/panel_plugin_settings.cpp (updateApiStatusText).

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::Arc;

use kelvin_api::nng::{RequestServer, StopHandle, default_socket_path};
use kelvin_api::server::ApiServer;
use kelvin_engine::core::{AppRequest, Engine};
use kelvin_engine::kiid::Kiid;

use rune::Waker;

use super::api_actions::knows_action;
use super::keymap::Action;
use super::{State, View};

type Request = (Vec<u8>, Sender<Vec<u8>>);

pub struct ApiHost {
    requests: Receiver<Request>,
    enabled: Arc<AtomicBool>,
    stop: StopHandle,
    socket: String,
    server: Option<ApiServer>,
    session: Option<PathBuf>,
}

impl ApiHost {
    fn start(waker: Waker) -> Option<ApiHost> {
        let path = default_socket_path().ok()?;
        let listener = RequestServer::bind(&path).ok()?;
        let socket = listener.socket_url();
        let stop = listener.stop_handle();
        let (send, requests) = channel::<Request>();
        let enabled = Arc::new(AtomicBool::new(true));
        let on = enabled.clone();
        let callback = Box::new(move |bytes: &[u8]| {
            if !on.load(Ordering::Relaxed) {
                return Vec::new();
            }
            let (reply, answer) = channel();
            if send.send((bytes.to_vec(), reply)).is_err() {
                return Vec::new();
            }
            waker();
            answer.recv().unwrap_or_default()
        });
        std::thread::Builder::new().name("kelvin-api".into()).spawn(move || drop(listener.run(callback))).ok()?;
        Some(ApiHost { requests, enabled, stop, socket, server: None, session: None })
    }

    pub fn running(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    pub fn socket(&self) -> &str {
        &self.socket
    }

    fn server_for(&mut self, engine: &Engine) -> &mut ApiServer {
        let session = engine.design().board.as_ref().map(|(path, _)| path.clone());
        if self.server.is_none() || self.session != session {
            self.server = Some(ApiServer::for_session(engine));
            self.session = session;
        }
        self.server.as_mut().expect("the server was made above")
    }
}

#[cfg(test)]
pub(crate) static ONE_API_SERVER_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

impl Drop for ApiHost {
    fn drop(&mut self) {
        self.enabled.store(false, Ordering::Relaxed);
        self.stop.stop();
    }
}

impl State {
    fn run_app_request(&mut self, request: AppRequest) {
        match request {
            AppRequest::RunAction(name) => self.run_pcb_action(&name),
            AppRequest::MoveItems { ids, client } => {
                self.set_view(View::Board);
                self.set_selection(ids.into_iter().collect());
                if self.ui.pointer.is_none()
                    && let Some((low, high)) = self.selection_bounds()
                {
                    self.ui.pointer = Some(super::tools::screen(self, kelvin_engine::geom::V2::new((low.x + high.x) / 2, (low.y + high.y) / 2)));
                }
                self.run(Action::Move);
                super::tools::edit::set_api_client(self, client);
            }
        }
    }

    pub(super) fn stage_api_call(&mut self, client: &str, call: kelvin_engine::core::Call) {
        let staged = self.api.as_mut().and_then(|host| host.server.as_mut()).is_some_and(|server| server.stage_call(client, call.clone()));
        if staged {
            self.api_staged_shown = true;
        } else {
            self.engine_call(call);
        }
    }

    pub fn sync_api_server(&mut self) {
        let want = self.ui.common.api_enable_server;
        match (&self.api, want, self.waker.clone()) {
            (Some(_), false, _) => self.api = None,
            (None, true, Some(waker)) => self.api = ApiHost::start(waker).map(Box::new),
            _ => {}
        }
    }

    pub fn start_api_for_plugin(&mut self) {
        if let (None, Some(waker)) = (&self.api, self.waker.clone()) {
            self.api = ApiHost::start(waker).map(Box::new);
        }
    }

    pub fn api_socket(&self) -> Option<String> {
        self.api.as_ref().filter(|host| host.running()).map(|host| host.socket().to_owned())
    }

    pub fn api_token(&mut self) -> Option<String> {
        let host = self.api.as_mut()?;
        let engine = self.engine.as_ref()?;
        Some(host.server_for(engine).token().to_owned())
    }

    fn take_selection_of_api(&mut self, before: &[Kiid], after: Vec<Kiid>) {
        let kept: HashSet<Kiid> = after.into_iter().collect();
        if kept == before.iter().copied().collect() {
            return;
        }
        let removed: HashSet<Kiid> = before.iter().filter(|id| !kept.contains(id)).copied().collect();
        let mut ids = kept;
        for component in &self.doc.components {
            if component.footprint_id.is_some_and(|footprint| removed.contains(&footprint)) || component.symbols.iter().any(|symbol| removed.contains(&symbol.id)) {
                for linked in component.footprint_id.into_iter().chain(component.symbols.iter().map(|symbol| symbol.id)) {
                    ids.remove(&linked);
                }
            }
        }
        self.set_selection(ids);
    }

    pub fn take_api(&mut self) -> bool {
        let selected: Vec<_> = self.selection_order.iter().filter(|id| self.selected.contains(id)).copied().collect();
        let Some(host) = self.api.as_mut() else { return false };
        let requests: Vec<Request> = host.requests.try_iter().collect();
        if requests.is_empty() {
            return false;
        }
        let mut idle = Engine::empty();
        let engine = self.engine.as_mut().unwrap_or(&mut idle);
        engine.host_app(knows_action);
        let server = host.server_for(engine);
        server.set_selection(selected.clone());
        let before = engine.revision();
        let known_markers: std::collections::HashSet<_> = engine.design().board.as_ref().map(|(_, board)| board.markers.iter().map(|marker| marker.uuid).collect()).unwrap_or_default();
        for (bytes, reply) in requests {
            let _ = reply.send(server.handle_with(engine, &bytes));
        }
        let staged_left = server.staged_calls();
        let selection_after = server.selection();
        let changed = engine.revision() != before;
        let injected: Vec<_> = engine.design().board.as_ref().map(|(_, board)| board.markers.iter().filter(|marker| !known_markers.contains(&marker.uuid)).cloned().collect()).unwrap_or_default();
        let requests = engine.take_app_requests();
        let discarded = self.api_staged_shown && staged_left == 0;
        if discarded {
            self.api_staged_shown = false;
        }
        self.take_selection_of_api(&selected, selection_after);
        if changed || discarded {
            self.show_layers();
            self.rebuild_sheet();
        }
        if !injected.is_empty() {
            self.list_injected_markers(injected);
        }
        for request in requests {
            self.run_app_request(request);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use kelvin_engine::core::AppRequest;

    use crate::shell::plot_board_tests::board_copy;

    #[test]
    fn run_action_runs_the_action_of_the_name_and_interactive_move_starts_the_move_tool_on_the_items() {
        let (directory, mut s) = board_copy("api-actions");
        let grid = crate::shell::tools::grid_shown(&s);
        s.run_app_request(AppRequest::RunAction("common.Control.toggleGrid".to_owned()));
        assert_eq!(crate::shell::tools::grid_shown(&s), !grid, "the action of the name ran");
        let footprint = s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.footprints[0].uuid;
        assert!(s.tools.active.is_none());
        s.run_app_request(AppRequest::MoveItems { ids: vec![footprint], client: "test".to_owned() });
        assert!(s.selected.contains(&footprint), "the item is selected, with the symbol that belongs to it");
        assert!(s.tools.active.is_some(), "the move tool runs on the selection");
        let _ = std::fs::remove_dir_all(&directory);
    }
    #[test]
    fn kux_a_client_that_runs_the_save_action_writes_the_board_through_the_save_queue() {
        let (directory, mut s) = board_copy("kux-api-save");
        assert!(crate::shell::api_actions::knows_action("common.Control.save"), "RunAction refuses the save action");
        let engine = s.engine.as_mut().unwrap();
        let file = engine.design().board.as_ref().unwrap().0.clone();
        engine.mark_unsaved(kelvin_engine::core::DocId::Board);
        let before = std::fs::metadata(&file).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(50));
        s.run_app_request(AppRequest::RunAction("common.Control.save".to_owned()));
        assert!(!s.engine.as_ref().unwrap().modified().contains(&kelvin_engine::core::DocId::Board), "the board is still unsaved");
        assert_ne!(std::fs::metadata(&file).unwrap().modified().unwrap(), before, "the board file was not written");
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn a_client_on_the_socket_runs_an_action_and_starts_the_move_tool_in_the_app() {
        let _one_server = super::ONE_API_SERVER_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        use kelvin_api::kiapi::board::commands as bc;
        use kelvin_api::kiapi::common::ApiStatusCode;
        use kelvin_api::kiapi::common::commands as cmd;
        use kelvin_api::kiapi::common::types as ct;
        use kelvin_api::nng::RequestClient;
        use kelvin_api::server::{request_bytes, response_status_code};
        let (directory, mut s) = board_copy("api-socket-actions");
        s.waker = Some(std::sync::Arc::new(|| {}));
        s.ui.common.api_enable_server = true;
        s.sync_api_server();
        let socket = s.api_socket().expect("the API server of the app starts");
        let token = s.api_token().expect("the session has a token");
        let path = std::path::PathBuf::from(socket.strip_prefix("ipc://").expect("an ipc url"));
        let ask = |s: &mut crate::shell::State, bytes: Vec<u8>| {
            let path = path.clone();
            let client = std::thread::spawn(move || RequestClient::dial(&path).expect("the client connects").request(&bytes).expect("the server answers"));
            while !client.is_finished() {
                s.take_api();
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            client.join().expect("the client ends")
        };
        let grid = crate::shell::tools::grid_shown(&s);
        let reply = ask(&mut s, request_bytes(&token, "test", &cmd::RunAction { action: "common.Control.toggleGrid".to_owned() }));
        assert_eq!(response_status_code(&reply), Some(ApiStatusCode::AsOk as i32));
        assert_eq!(crate::shell::tools::grid_shown(&s), !grid, "the action of the request ran in the app");
        let footprint = s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.footprints[0].uuid;
        let board = ct::DocumentSpecifier { r#type: ct::DocumentType::DoctypePcb as i32, project: None, identifier: Some(ct::document_specifier::Identifier::BoardFilename("pic_programmer.kicad_pcb".to_owned())) };
        let reply = ask(&mut s, request_bytes(&token, "test", &bc::InteractiveMoveItems { board: Some(board), items: vec![ct::Kiid { value: footprint.to_string() }] }));
        assert_eq!(response_status_code(&reply), Some(ApiStatusCode::AsOk as i32));
        assert!(s.selected.contains(&footprint), "the item of the request is selected");
        assert!(s.tools.active.is_some(), "the move tool runs on it");
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn a_move_that_a_client_starts_is_staged_in_its_commit_and_becomes_one_undo_entry_when_the_commit_ends() {
        let _one_server = super::ONE_API_SERVER_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        use kelvin_api::kiapi::board::commands as bc;
        use kelvin_api::kiapi::common::ApiStatusCode;
        use kelvin_api::kiapi::common::commands as cmd;
        use kelvin_api::kiapi::common::types as ct;
        use kelvin_api::nng::RequestClient;
        use kelvin_api::server::{request_bytes, response_status_code};
        let (directory, mut s) = board_copy("api-staged-move");
        s.waker = Some(std::sync::Arc::new(|| {}));
        s.ui.common.api_enable_server = true;
        s.sync_api_server();
        let socket = s.api_socket().expect("the API server of the app starts");
        let token = s.api_token().expect("the session has a token");
        let path = std::path::PathBuf::from(socket.strip_prefix("ipc://").expect("an ipc url"));
        let ask = |s: &mut crate::shell::State, bytes: Vec<u8>| {
            let path = path.clone();
            let client = std::thread::spawn(move || RequestClient::dial(&path).expect("the client connects").request(&bytes).expect("the server answers"));
            while !client.is_finished() {
                s.take_api();
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            client.join().expect("the client ends")
        };
        let board = ct::DocumentSpecifier { r#type: ct::DocumentType::DoctypePcb as i32, project: None, identifier: Some(ct::document_specifier::Identifier::BoardFilename("pic_programmer.kicad_pcb".to_owned())) };
        let header = || Some(ct::ItemHeader { document: Some(board.clone()), container: None, field_mask: None });
        let footprint = s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.footprints[0].uuid;
        let state = |s: &crate::shell::State| {
            let engine = s.engine.as_ref().unwrap();
            (engine.undo_depth(), engine.design().board.as_ref().unwrap().1.footprints[0].pos)
        };
        let (depth, start) = state(&s);
        let reply = ask(&mut s, request_bytes(&token, "script", &cmd::BeginCommit { header: header() }));
        assert_eq!(response_status_code(&reply), Some(ApiStatusCode::AsOk as i32));
        let id = kelvin_api::server::response_message::<cmd::BeginCommitResponse>(&reply).expect("the response unpacks").id.expect("a commit id");
        let reply = ask(&mut s, request_bytes(&token, "script", &bc::InteractiveMoveItems { board: Some(board.clone()), items: vec![ct::Kiid { value: footprint.to_string() }] }));
        assert_eq!(response_status_code(&reply), Some(ApiStatusCode::AsOk as i32));
        assert!(s.tools.active.is_some(), "the move tool runs on the item");
        let at = s.ui.pointer.expect("the tool has a pointer");
        crate::shell::tools::edit::moved(&mut s, [at[0] + 80.0, at[1] + 40.0], rune::Mods::default());
        crate::shell::tools::edit::commit(&mut s);
        assert!(s.tools.active.is_none(), "the click ends the tool");
        assert_eq!(state(&s), (depth, start), "the move waits in the commit of the client, and the history has no entry for it");
        let reply = ask(&mut s, request_bytes(&token, "script", &cmd::EndCommit { header: header(), id: Some(id), action: cmd::CommitAction::CmaCommit as i32, message: "Moved by script".to_owned() }));
        assert_eq!(response_status_code(&reply), Some(ApiStatusCode::AsOk as i32));
        let (after, moved) = state(&s);
        assert_eq!(after, depth + 1, "the end of the commit writes one entry");
        assert_ne!(moved, start, "the footprint is where the user dropped it");
        assert_eq!(s.engine.as_mut().unwrap().undo().expect("the entry").description, "Undo Moved by script");
        let _ = std::fs::remove_dir_all(&directory);
    }
}
