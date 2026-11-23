// Port of KiCad 10.0.8 common/api/api_server.cpp (KICAD_API_SERVER: Start, Running, SocketPath) and
// common/dialogs/panel_plugin_settings.cpp (updateApiStatusText).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::Arc;

use kelvin_api::nng::{RequestServer, default_socket_path};
use kelvin_api::server::ApiServer;
use kelvin_engine::core::Engine;

use rune::Waker;

use super::State;

type Request = (Vec<u8>, Sender<Vec<u8>>);

pub struct ApiHost {
    requests: Receiver<Request>,
    enabled: Arc<AtomicBool>,
    socket: String,
    server: Option<ApiServer>,
    session: Option<PathBuf>,
}

impl ApiHost {
    fn start(waker: Waker) -> Option<ApiHost> {
        let path = default_socket_path().ok()?;
        let listener = RequestServer::bind(&path).ok()?;
        let socket = listener.socket_url();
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
        Some(ApiHost { requests, enabled, socket, server: None, session: None })
    }

    pub fn running(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    pub fn socket(&self) -> &str {
        &self.socket
    }
}

impl State {
    pub fn sync_api_server(&mut self) {
        let want = self.ui.common.api_enable_server;
        match (&self.api, want, self.waker.clone()) {
            (Some(host), _, _) => host.enabled.store(want, Ordering::Relaxed),
            (None, true, Some(waker)) => self.api = ApiHost::start(waker),
            _ => {}
        }
    }

    pub fn api_socket(&self) -> Option<String> {
        self.api.as_ref().filter(|host| host.running()).map(|host| host.socket().to_owned())
    }

    pub fn take_api(&mut self) -> bool {
        let Some(host) = self.api.as_mut() else { return false };
        let requests: Vec<Request> = host.requests.try_iter().collect();
        if requests.is_empty() {
            return false;
        }
        let mut idle = Engine::empty();
        let engine = self.engine.as_mut().unwrap_or(&mut idle);
        let session = engine.design().board.as_ref().map(|(path, _)| path.clone());
        if host.server.is_none() || host.session != session {
            host.server = Some(ApiServer::for_session(engine));
            host.session = session;
        }
        let before = engine.revision();
        let server = host.server.as_mut().expect("the server was made above");
        for (bytes, reply) in requests {
            let _ = reply.send(server.handle_with(engine, &bytes));
        }
        let changed = engine.revision() != before;
        let injected = engine.take_injected_drc_markers();
        if changed {
            self.show_layers();
            self.rebuild_sheet();
        }
        if !injected.is_empty() {
            self.list_injected_markers(injected);
        }
        true
    }
}
