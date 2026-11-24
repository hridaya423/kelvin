// Port of KiCad 10.0.8 common/api/api_server.cpp (KICAD_API_SERVER: Start, Running, SocketPath) and
// common/dialogs/panel_plugin_settings.cpp (updateApiStatusText).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::Arc;

use kelvin_api::nng::{RequestServer, StopHandle, default_socket_path};
use kelvin_api::server::ApiServer;
use kelvin_engine::core::{AppRequest, Engine};

use rune::Waker;

use super::keymap::{Action, pcb_action_named};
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

impl State {
    fn run_app_request(&mut self, request: AppRequest) {
        match request {
            AppRequest::RunAction(name) => {
                if let Some(action) = pcb_action_named(&name) {
                    self.set_view(View::Board);
                    self.run(action);
                }
            }
            AppRequest::MoveItems(ids) => {
                self.set_view(View::Board);
                self.set_selection(ids.into_iter().collect());
                if self.ui.pointer.is_none()
                    && let Some((low, high)) = self.selection_bounds()
                {
                    self.ui.pointer = Some(super::tools::screen(self, kelvin_engine::geom::V2::new((low.x + high.x) / 2, (low.y + high.y) / 2)));
                }
                self.run(Action::Move);
            }
        }
    }

    pub fn sync_api_server(&mut self) {
        let want = self.ui.common.api_enable_server;
        match (&self.api, want, self.waker.clone()) {
            (Some(host), false, _) => {
                host.enabled.store(false, Ordering::Relaxed);
                host.stop.stop();
                self.api = None;
            }
            (None, true, Some(waker)) => self.api = ApiHost::start(waker).map(Box::new),
            _ => {}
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

    pub fn take_api(&mut self) -> bool {
        let Some(host) = self.api.as_mut() else { return false };
        let requests: Vec<Request> = host.requests.try_iter().collect();
        if requests.is_empty() {
            return false;
        }
        let mut idle = Engine::empty();
        let engine = self.engine.as_mut().unwrap_or(&mut idle);
        engine.host_app(|name| pcb_action_named(name).is_some());
        let server = host.server_for(engine);
        let before = engine.revision();
        let known_markers: std::collections::HashSet<_> = engine.design().board.as_ref().map(|(_, board)| board.markers.iter().map(|marker| marker.uuid).collect()).unwrap_or_default();
        for (bytes, reply) in requests {
            let _ = reply.send(server.handle_with(engine, &bytes));
        }
        let changed = engine.revision() != before;
        let injected: Vec<_> = engine.design().board.as_ref().map(|(_, board)| board.markers.iter().filter(|marker| !known_markers.contains(&marker.uuid)).cloned().collect()).unwrap_or_default();
        let requests = engine.take_app_requests();
        if changed {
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
        let Some((directory, mut s)) = board_copy("api-actions") else { return };
        let grid = crate::shell::tools::grid_shown(&s);
        s.run_app_request(AppRequest::RunAction("common.Control.toggleGrid".to_owned()));
        assert_eq!(crate::shell::tools::grid_shown(&s), !grid, "the action of the name ran");
        let footprint = s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.footprints[0].uuid;
        assert!(s.tools.active.is_none());
        s.run_app_request(AppRequest::MoveItems(vec![footprint]));
        assert!(s.selected.contains(&footprint), "the item is selected, with the symbol that belongs to it");
        assert!(s.tools.active.is_some(), "the move tool runs on the selection");
        let _ = std::fs::remove_dir_all(&directory);
    }
    #[test]
    fn a_client_on_the_socket_runs_an_action_and_starts_the_move_tool_in_the_app() {
        use kelvin_api::kiapi::board::commands as bc;
        use kelvin_api::kiapi::common::ApiStatusCode;
        use kelvin_api::kiapi::common::commands as cmd;
        use kelvin_api::kiapi::common::types as ct;
        use kelvin_api::nng::RequestClient;
        use kelvin_api::server::{request_bytes, response_status_code};
        let Some((directory, mut s)) = board_copy("api-socket-actions") else { return };
        s.waker = Some(std::sync::Arc::new(|| {}));
        s.ui.common.api_enable_server = true;
        s.sync_api_server();
        let Some(socket) = s.api_socket() else {
            let _ = std::fs::remove_dir_all(&directory);
            return;
        };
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
}
