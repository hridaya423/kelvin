use std::path::PathBuf;

use kelvin_plugins::{Mode, Registry, Script, Session};

use super::super::{State, View};
use super::run::Origin;
use super::{Panel, watch};

fn examples() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../plugins/examples")
}

fn installed(s: &mut State) {
    let registry = Registry::at(Some(examples()), std::env::temp_dir().join("kelvin-no-user-plugins"));
    s.native.adopt(watch::Found::of(&registry, Vec::new(), Vec::new()));
    s.native.watch = None;
    s.set_view(View::Board);
}

fn opened(s: &mut State, id: &str, values: &[(&str, &str)]) {
    installed(s);
    let mut panel = Panel::of(&s.native, id, None);
    for (name, value) in values {
        if let Some(field) = panel.fields.iter_mut().find(|field| field.param.name == *name) {
            field.text = rune::TextEdit::new(*value);
        }
    }
    s.native.panel = Some(panel);
}

fn ran(s: &mut State) {
    s.run_panel_plugin();
    while s.native.running() {
        s.step_plugin();
    }
}

pub fn palette(s: &mut State) {
    installed(s);
    s.ui.palette_open = true;
    s.ui.palette_index = 0;
    s.ui.query = rune::TextEdit::new("plugin");
}

pub fn form(s: &mut State) {
    opened(s, "via-stitch", &[]);
}

pub fn suggestions(s: &mut State) {
    opened(s, "via-stitch", &[("net", "V")]);
    if let Some(panel) = s.native.panel.as_mut() {
        panel.listing = Some(0);
    }
}

pub fn proposal(s: &mut State) {
    opened(s, "via-stitch", &[("min_layers", "1")]);
    ran(s);
}

pub fn failed(s: &mut State) {
    opened(s, "align-to-grid", &[]);
    ran(s);
}

pub fn aligned(s: &mut State) {
    opened(s, "align-to-grid", &[("refs", "*"), ("grid_mm", "2.54")]);
    ran(s);
}

pub fn sheet(s: &mut State) {
    s.set_view(View::Schematic);
    s.agents.sessions.push((1, "Agent".into(), 0.0));
    let (reply, _) = std::sync::mpsc::channel();
    let code = "const parts = kelvin.symbols('R*').slice(0, 3); kelvin.apply(parts.map((p) => ({command: 'item.move', args: {ids: [p.id], dx: 508000}}))); return {moved: parts.map((p) => p.reference)}";
    s.plugin_agent_call(1, "execute", &serde_json::json!({ "code": code }), reply);
    while s.native.running() {
        s.step_plugin();
    }
    s.agent_status("execute".into());
}

pub fn running(s: &mut State) {
    opened(s, "via-stitch", &[]);
    let Some(engine) = s.engine.as_mut() else { return };
    let Ok(session) = Session::start(engine, Script::agent("for (;;) {}"), Mode::Park) else { return };
    s.run_session(session, Origin::User { id: "via-stitch".into() }, "Via stitching".into(), "Via stitching".into());
}
