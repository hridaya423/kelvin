use kelvin_cli::ax;
use kelvin_cli::codemode::{self, EXECUTE, PLUGIN};
use kelvin_engine::ax::Doc;
use serde_json::Value;

use crate::mcp::{Tool, ToolOutput};
use crate::session::Session;

pub fn tools() -> Vec<Tool<Session>> {
    vec![
        Tool { name: "execute".to_string(), description: EXECUTE.to_string(), input_schema: codemode::execute_schema(), call: execute },
        Tool { name: "plugin".to_string(), description: PLUGIN.to_string(), input_schema: codemode::plugin_schema(), call: plugin },
    ]
}

pub fn docs() -> Vec<Doc> {
    codemode::docs()
}

fn output(reply: ax::Reply) -> ToolOutput {
    ToolOutput { text: reply.text, png_base64: reply.images.iter().map(|png| ax::base64(png)).collect() }
}

fn execute(session: &mut Session, _: &str, args: Value) -> Result<ToolOutput, String> {
    codemode::execute(&mut session.plugins, session.engine.as_mut(), args).map(output)
}

fn plugin(session: &mut Session, _: &str, args: Value) -> Result<ToolOutput, String> {
    codemode::plugin(&mut session.plugins, session.engine.as_mut(), args).map(output)
}
