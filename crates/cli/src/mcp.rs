use std::io::{BufRead, Write};

use serde_json::{Value, json};

const PROTOCOL_VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

pub struct Tool<S> {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
    pub call: fn(&mut S, &str, Value) -> Result<ToolOutput, String>,
}

#[derive(Default)]
pub struct ToolOutput {
    pub text: String,
    pub png_base64: Vec<String>,
}

impl ToolOutput {
    pub fn json(value: Value) -> ToolOutput {
        ToolOutput { text: value.to_string(), png_base64: Vec::new() }
    }
}

pub trait Recover {
    fn recover(&mut self);
}

fn called<S: Recover>(session: &mut S, tool: &Tool<S>, arguments: Value) -> Result<ToolOutput, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (tool.call)(session, &tool.name, arguments))).unwrap_or_else(|panic| {
        session.recover();
        let cause = panic.downcast_ref::<String>().map(String::as_str).or_else(|| panic.downcast_ref::<&str>().copied()).unwrap_or("no message");
        Err(format!("Kelvin failed inside {}: {cause}. The design that this server held was closed without a save; open it again", tool.name))
    })
}

pub fn serve<S: Recover>(session: &mut S, tools: &[Tool<S>], instructions: &str, input: impl BufRead, mut output: impl Write) -> std::io::Result<()> {
    for line in input.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let response = match serde_json::from_str::<Value>(&line) {
            Ok(request) => handle(session, tools, instructions, &request),
            Err(error) => Some(error_response(Value::Null, -32700, &error.to_string())),
        };
        if let Some(response) = response {
            writeln!(output, "{response}")?;
            output.flush()?;
        }
    }
    Ok(())
}

fn handle<S: Recover>(session: &mut S, tools: &[Tool<S>], instructions: &str, request: &Value) -> Option<Value> {
    let method = request["method"].as_str().unwrap_or_default();
    let params = &request["params"];
    let id = request.get("id").cloned()?;
    let result = match method {
        "initialize" => {
            let requested = params["protocolVersion"].as_str().unwrap_or_default();
            let version = PROTOCOL_VERSIONS.iter().find(|v| **v == requested).unwrap_or(&PROTOCOL_VERSIONS[0]);
            let mut reply = json!({
                "protocolVersion": version,
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "kelvin", "version": env!("CARGO_PKG_VERSION") },
            });
            if !instructions.is_empty() {
                reply["instructions"] = json!(instructions);
            }
            reply
        }
        "ping" => json!({}),
        "tools/list" => {
            let listed: Vec<Value> = tools
                .iter()
                .map(|tool| json!({ "name": tool.name, "description": tool.description, "inputSchema": tool.input_schema }))
                .collect();
            json!({ "tools": listed })
        }
        "tools/call" => {
            let name = params["name"].as_str().unwrap_or_default();
            let Some(tool) = tools.iter().find(|tool| tool.name == name) else {
                return Some(error_response(id, -32602, &format!("unknown tool: {name}")));
            };
            let arguments = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
            match called(session, tool, arguments) {
                Ok(out) => tool_result(out),
                Err(message) => json!({ "content": [{ "type": "text", "text": message }], "isError": true }),
            }
        }
        _ => return Some(error_response(id, -32601, &format!("method not found: {method}"))),
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

fn tool_result(out: ToolOutput) -> Value {
    let mut content: Vec<Value> = Vec::new();
    if !out.text.is_empty() {
        content.push(json!({ "type": "text", "text": out.text }));
    }
    for png in out.png_base64 {
        content.push(json!({ "type": "image", "data": png, "mimeType": "image/png" }));
    }
    json!({ "content": content, "isError": false })
}

fn error_response(id: Value, code: i32, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn add_schema() -> Value {
        json!({ "type": "object", "properties": { "by": { "type": "integer" } }, "required": ["by"] })
    }

    fn add(total: &mut i64, _: &str, arguments: Value) -> Result<ToolOutput, String> {
        let by = arguments["by"].as_i64().ok_or("`by` must be an integer")?;
        *total += by;
        Ok(ToolOutput { text: format!("total: {total}"), png_base64: vec![kelvin_ax::ax::base64(&[1, 2, 3, 4])] })
    }

    impl Recover for i64 {
        fn recover(&mut self) {
            *self = 0;
        }
    }

    fn fails(_: &mut i64, _: &str, _: Value) -> Result<ToolOutput, String> {
        panic!("a broken invariant")
    }

    #[test]
    fn a_tool_that_panics_is_an_error_reply_and_the_server_goes_on() {
        let tool = |name: &str, call| Tool { name: name.to_string(), description: String::new(), input_schema: add_schema(), call };
        let tools = [tool("fails", fails), tool("add", add)];
        let input = [r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"fails"}}"#, r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"add","arguments":{"by":5}}}"#].join("\n");
        let (mut total, mut output) = (7, Vec::new());
        serve(&mut total, &tools, "", input.as_bytes(), &mut output).unwrap();
        let replies: Vec<Value> = String::from_utf8(output).unwrap().lines().map(|line| serde_json::from_str(line).unwrap()).collect();
        assert_eq!(replies[0]["result"]["isError"], true);
        assert!(replies[0]["result"]["content"][0]["text"].as_str().unwrap().contains("a broken invariant"));
        assert_eq!(replies[1]["result"]["content"][0]["text"], "total: 5");
    }

    #[test]
    fn a_client_session_lists_and_calls_tools() {
        let tools = [Tool { name: "add".to_string(), description: "Adds to the total.".to_string(), input_schema: add_schema(), call: add }];
        let input = [
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26"}}"#,
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"add","arguments":{"by":5}}}"#,
            r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"add","arguments":{}}}"#,
            r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"missing"}}"#,
            "not json",
        ]
        .join("\n");
        let mut total = 0;
        let mut output = Vec::new();
        serve(&mut total, &tools, "Adds numbers.", input.as_bytes(), &mut output).unwrap();
        let replies: Vec<Value> = String::from_utf8(output).unwrap().lines().map(|line| serde_json::from_str(line).unwrap()).collect();

        assert_eq!(replies.len(), 6);
        assert_eq!(replies[0]["result"]["protocolVersion"], "2025-03-26");
        assert_eq!(replies[0]["result"]["instructions"], "Adds numbers.");
        assert_eq!(replies[1]["result"]["tools"][0]["inputSchema"]["required"][0], "by");
        assert_eq!(replies[2]["result"]["content"][0]["text"], "total: 5");
        assert_eq!(replies[2]["result"]["content"][1]["data"], "AQIDBA==");
        assert!(replies[2]["result"].get("structuredContent").is_none());
        assert_eq!(replies[3]["result"]["isError"], true);
        assert_eq!(replies[4]["error"]["code"], -32602);
        assert_eq!(replies[5]["error"]["code"], -32700);
        assert_eq!(total, 5);
    }
}
