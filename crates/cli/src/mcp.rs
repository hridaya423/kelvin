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
    pub structured: Option<Value>,
    pub images: Vec<Vec<u8>>,
}

impl ToolOutput {
    pub fn json(value: Value) -> ToolOutput {
        ToolOutput { structured: Some(value), images: Vec::new() }
    }
}

/// Serves the Model Context Protocol over newline-delimited JSON-RPC until the input ends.
pub fn serve<S>(session: &mut S, tools: &[Tool<S>], input: impl BufRead, mut output: impl Write) -> std::io::Result<()> {
    for line in input.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let response = match serde_json::from_str::<Value>(&line) {
            Ok(request) => handle(session, tools, &request),
            Err(error) => Some(error_response(Value::Null, -32700, &error.to_string())),
        };
        if let Some(response) = response {
            writeln!(output, "{response}")?;
            output.flush()?;
        }
    }
    Ok(())
}

fn handle<S>(session: &mut S, tools: &[Tool<S>], request: &Value) -> Option<Value> {
    let method = request["method"].as_str().unwrap_or_default();
    let params = &request["params"];
    let id = request.get("id").cloned()?;
    let result = match method {
        "initialize" => {
            let requested = params["protocolVersion"].as_str().unwrap_or_default();
            let version = PROTOCOL_VERSIONS.iter().find(|v| **v == requested).unwrap_or(&PROTOCOL_VERSIONS[0]);
            json!({
                "protocolVersion": version,
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "kelvin", "version": env!("CARGO_PKG_VERSION") },
            })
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
            match (tool.call)(session, &tool.name, arguments) {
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
    if let Some(structured) = &out.structured {
        content.push(json!({ "type": "text", "text": structured.to_string() }));
    }
    for png in &out.images {
        content.push(json!({ "type": "image", "data": base64(png), "mimeType": "image/png" }));
    }
    let mut result = json!({ "content": content, "isError": false });
    if let Some(structured) = out.structured.filter(Value::is_object) {
        result["structuredContent"] = structured;
    }
    result
}

fn error_response(id: Value, code: i32, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let group = (u32::from(chunk[0]) << 16) | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8) | u32::from(*chunk.get(2).unwrap_or(&0));
        for (index, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            if index <= chunk.len() {
                text.push(ALPHABET[(group >> shift) as usize & 63] as char);
            } else {
                text.push('=');
            }
        }
    }
    text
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
        Ok(ToolOutput { structured: Some(json!({ "total": *total })), images: vec![vec![1, 2, 3, 4]] })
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
        serve(&mut total, &tools, input.as_bytes(), &mut output).unwrap();
        let replies: Vec<Value> = String::from_utf8(output).unwrap().lines().map(|line| serde_json::from_str(line).unwrap()).collect();

        assert_eq!(replies.len(), 6);
        assert_eq!(replies[0]["result"]["protocolVersion"], "2025-03-26");
        assert_eq!(replies[1]["result"]["tools"][0]["inputSchema"]["required"][0], "by");
        assert_eq!(replies[2]["result"]["structuredContent"]["total"], 5);
        assert_eq!(replies[2]["result"]["content"][1]["data"], "AQIDBA==");
        assert_eq!(replies[3]["result"]["isError"], true);
        assert_eq!(replies[4]["error"]["code"], -32602);
        assert_eq!(replies[5]["error"]["code"], -32700);
        assert_eq!(total, 5);
    }
}
