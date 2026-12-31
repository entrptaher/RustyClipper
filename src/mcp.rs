//! `rustyclipper mcp` — the same engine, spoken over MCP on stdio.
//!
//! Answers both the current revision (2026-07-28: no handshake, `server/discover`,
//! a protocol version on every request) and the legacy one (`initialize`, then
//! `tools/*`). Only JSON-RPC responses go to stdout; the workers it starts have
//! their own pipes.

use crate::cli::{self, Outcome};
use serde_json::{Map, Value, json};
use std::io::{BufRead, Write};

/// Newest first. A client that names any of these is served.
const SUPPORTED: &[&str] = &["2026-07-28", "2025-11-25", "2025-06-18"];
const NEWEST_LEGACY: &str = "2025-11-25";
const PROTOCOL: &str = "io.modelcontextprotocol/protocolVersion";
const INSTRUCTIONS: &str = "Compress images, videos and PDFs to a size cap. \
Results are written beside each original as `.small` copies, or into `out`; an original is never \
modified or overwritten. A combined `total` cap is all or nothing: if the batch cannot fit, \
nothing is written and the originals are left alone.";
const FIELDS: &[&str] = &[
    "files", "maxSize", "total", "quality", "format", "maxEdge", "strip", "resize", "out",
];

pub fn main() -> i32 {
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let response = match serde_json::from_str::<Value>(&line) {
            Ok(request) => handle(&request),
            Err(error) => Some(fault(
                Value::Null,
                json!({"code": -32700, "message": format!("Parse error: {error}")}),
            )),
        };
        if let Some(response) = response
            && writeln!(out, "{response}")
                .and_then(|()| out.flush())
                .is_err()
        {
            break;
        }
    }
    0
}

fn handle(request: &Value) -> Option<Value> {
    // A notification carries no id and gets no reply.
    let id = request.get("id").cloned().filter(|id| !id.is_null())?;
    let params = request.get("params").cloned().unwrap_or_else(|| json!({}));
    let method = request.get("method").and_then(Value::as_str).unwrap_or("");
    Some(match method {
        "server/discover" => reply(id, discover()),
        "initialize" => reply(id, initialize(&params)),
        "ping" => reply(id, json!({"resultType": "complete"})),
        "tools/list" => match guard(&params) {
            Ok(()) => reply(id, tools()),
            Err(error) => fault(id, error),
        },
        "tools/call" => match guard(&params) {
            Ok(()) => call(id, &params),
            Err(error) => fault(id, error),
        },
        _ => fault(
            id,
            json!({"code": -32601, "message": format!("Unknown method: {method}")}),
        ),
    })
}

fn reply(id: Value, result: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

fn fault(id: Value, error: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": error})
}

fn server_info() -> Value {
    json!({"name": "rustyclipper", "version": env!("CARGO_PKG_VERSION")})
}

fn discover() -> Value {
    json!({
        "resultType": "complete",
        "supportedVersions": SUPPORTED,
        "capabilities": {"tools": {}},
        "_meta": {"io.modelcontextprotocol/serverInfo": server_info()},
        "instructions": INSTRUCTIONS,
        "ttlMs": 3_600_000,
        "cacheScope": "public",
    })
}

fn initialize(params: &Value) -> Value {
    let asked = params
        .get("protocolVersion")
        .and_then(Value::as_str)
        .unwrap_or(NEWEST_LEGACY);
    json!({
        "protocolVersion": if SUPPORTED.contains(&asked) { asked } else { NEWEST_LEGACY },
        "capabilities": {"tools": {}},
        "serverInfo": server_info(),
        "instructions": INSTRUCTIONS,
    })
}

/// Refuses a request that names a revision this server cannot speak. A request
/// with no version is a legacy client, which the handshake already covered.
fn guard(params: &Value) -> Result<(), Value> {
    let Some(asked) = params
        .get("_meta")
        .and_then(|meta| meta.get(PROTOCOL))
        .and_then(Value::as_str)
    else {
        return Ok(());
    };
    if SUPPORTED.contains(&asked) {
        return Ok(());
    }
    Err(json!({
        "code": -32022,
        "message": format!("Unsupported protocol version {asked}"),
        "data": {"supported": SUPPORTED, "requested": asked},
    }))
}

fn tools() -> Value {
    json!({
        "resultType": "complete",
        "tools": [tool()],
        "ttlMs": 3_600_000,
        "cacheScope": "public",
    })
}

fn tool() -> Value {
    json!({
        "name": "compress",
        "title": "Compress files to a size cap",
        "description": "Compress images, videos and PDFs on this Mac with the same engine as the \
    menu bar app. Handles PNG, JPEG, HEIC, AVIF, WebP, GIF, SVG, TIFF, BMP, PDF, MP4, MOV and M4A. \
    Writes new files and never overwrites one.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "files": {
                    "type": "array",
                    "items": {"type": "string"},
                    "minItems": 1,
                    "description": "Paths to compress. Absolute paths are safest.",
                },
                "maxSize": {
                    "type": "string",
                    "description": "Cap every file: 2000000, 2MB, 500KB or 2MiB.",
                },
                "total": {
                    "type": "string",
                    "description": "Cap the whole run. Nothing is written unless all of it fits.",
                },
                "quality": {
                    "type": "string",
                    "enum": ["smart", "lossless", "aggressive", "high", "balanced", "small"],
                    "description": "Smart adapts to content. Lossless optimizes PNGs and keeps other originals. Aggressive prioritizes smaller files.",
                },
                "format": {
                    "type": "string",
                    "enum": ["jpg", "png", "heic", "avif", "webp", "gif"],
                    "description": "Convert still images to this format. Omit to keep each one.",
                },
                "maxEdge": {
                    "type": "integer",
                    "minimum": 0,
                    "description": "Longest side of a still image or video frame, in pixels.",
                },
                "strip": {
                    "type": "boolean",
                    "description": "Drop location and camera metadata, then verify it is gone.",
                },
                "resize": {
                    "type": "boolean",
                    "description": "Defaults to true. False never shrinks dimensions to reach a cap.",
                },
                "out": {
                    "type": "string",
                    "description": "Directory to write results into instead of beside each original.",
                },
            },
            "required": ["files"],
            "additionalProperties": false,
        },
        // Publishing is no-clobber, so this writes new files and can never
        // destroy one. It is not read-only and not repeatable byte for byte.
        "annotations": {
            "readOnlyHint": false,
            "destructiveHint": false,
            "idempotentHint": false,
        },
    })
}

fn call(id: Value, params: &Value) -> Value {
    let name = params.get("name").and_then(Value::as_str).unwrap_or("");
    if name != "compress" {
        return fault(
            id,
            json!({"code": -32602, "message": format!("Unknown tool: {name}")}),
        );
    }
    let arguments = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));
    match argv(&arguments).and_then(|args| cli::execute(&args)) {
        Ok(outcome) => {
            let failed = !outcome.report.ok;
            let text = summary(&outcome);
            reply(
                id,
                json!({
                    "resultType": "complete",
                    "content": [{"type": "text", "text": text}],
                    "structuredContent": outcome.report,
                    "isError": failed,
                }),
            )
        }
        Err(message) => reply(
            id,
            json!({
                "resultType": "complete",
                "content": [{"type": "text", "text": message}],
                "isError": true,
            }),
        ),
    }
}

fn summary(outcome: &Outcome) -> String {
    let mut text = String::new();
    let mut listed = false;
    for file in &outcome.report.files {
        match &file.error {
            Some(error) => {
                let line = format!("{}: {error}", file.input);
                listed |= outcome.failure.as_deref() == Some(line.as_str());
                text.push_str(&line);
                text.push('\n');
            }
            None => {
                let target = file.output.as_deref().unwrap_or(if file.published {
                    "original kept"
                } else {
                    "not written"
                });
                text.push_str(&format!(
                    "{}: {} -> {} bytes -> {target}\n",
                    file.input, file.before, file.after
                ));
            }
        }
    }
    let Some(failure) = &outcome.failure else {
        text.push_str(&format!(
            "{} -> {} bytes in total.\n",
            outcome.report.before, outcome.report.after
        ));
        return text;
    };
    if !listed {
        text.push_str(failure);
        text.push('\n');
    }
    text.push_str(if outcome.report.written {
        "Some files were written before this failed.\n"
    } else {
        "Nothing was written.\n"
    });
    text
}

fn text<'a>(object: &'a Map<String, Value>, key: &str) -> Result<Option<&'a str>, String> {
    match object.get(key) {
        None => Ok(None),
        Some(value) => value
            .as_str()
            .map(Some)
            .ok_or_else(|| format!("{key} must be a string")),
    }
}

fn flag(object: &Map<String, Value>, key: &str) -> Result<Option<bool>, String> {
    match object.get(key) {
        None => Ok(None),
        Some(value) => value
            .as_bool()
            .map(Some)
            .ok_or_else(|| format!("{key} must be true or false")),
    }
}

/// Translates tool arguments into the CLI's own flags, so both entry points
/// share one parser and one set of validation messages.
fn argv(arguments: &Value) -> Result<Vec<String>, String> {
    let object = arguments.as_object().ok_or("arguments must be an object")?;
    for key in object.keys() {
        if !FIELDS.contains(&key.as_str()) {
            return Err(format!("Unknown argument {key}"));
        }
    }
    let files = object
        .get("files")
        .ok_or("files is required")?
        .as_array()
        .ok_or("files must be an array of paths")?;
    if files.is_empty() {
        return Err("files must not be empty".into());
    }

    // Values go in `=` form so a value that starts with `--` cannot be mistaken
    // for the next flag.
    let mut argv = Vec::new();
    for (key, name) in [
        ("maxSize", "--max-size"),
        ("total", "--total"),
        ("quality", "--quality"),
        ("format", "--format"),
        ("out", "--out"),
    ] {
        if let Some(value) = text(object, key)? {
            argv.push(format!("{name}={value}"));
        }
    }
    if let Some(value) = object.get("maxEdge") {
        let edge = value
            .as_u64()
            .ok_or("maxEdge must be a whole number of pixels")?;
        argv.push(format!("--max-edge={edge}"));
    }
    if flag(object, "strip")? == Some(true) {
        argv.push("--strip".into());
    }
    if flag(object, "resize")? == Some(false) {
        argv.push("--no-resize".into());
    }
    // `--` keeps a file name that looks like a flag from being read as one.
    argv.push("--".into());
    for file in files {
        let path = file
            .as_str()
            .ok_or("every entry in files must be a string")?;
        if path.is_empty() {
            return Err("every entry in files must be a path".into());
        }
        argv.push(path.to_string());
    }
    Ok(argv)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(method: &str, params: Value) -> Value {
        json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params})
    }

    #[test]
    fn discover_lists_every_supported_version() {
        let response = handle(&request("server/discover", json!({}))).unwrap();
        assert_eq!(response["result"]["resultType"], "complete");
        assert_eq!(response["result"]["supportedVersions"][0], "2026-07-28");
        assert!(response["result"]["capabilities"]["tools"].is_object());
        assert_eq!(
            response["result"]["_meta"]["io.modelcontextprotocol/serverInfo"]["name"],
            "rustyclipper"
        );
    }

    #[test]
    fn a_listed_tool_has_a_usable_schema() {
        let response = handle(&request("tools/list", json!({}))).unwrap();
        let tool = &response["result"]["tools"][0];
        assert_eq!(tool["name"], "compress");
        assert_eq!(tool["inputSchema"]["required"][0], "files");
        assert_eq!(tool["inputSchema"]["additionalProperties"], false);
        assert_eq!(tool["annotations"]["destructiveHint"], false);
    }

    #[test]
    fn initialize_echoes_a_version_it_supports() {
        let params = json!({"protocolVersion": "2025-06-18"});
        let response = handle(&request("initialize", params)).unwrap();
        assert_eq!(response["result"]["protocolVersion"], "2025-06-18");
        assert_eq!(response["result"]["serverInfo"]["name"], "rustyclipper");
    }

    #[test]
    fn initialize_falls_back_for_an_unknown_version() {
        let params = json!({"protocolVersion": "1999-01-01"});
        let response = handle(&request("initialize", params)).unwrap();
        assert_eq!(response["result"]["protocolVersion"], NEWEST_LEGACY);
    }

    #[test]
    fn an_unsupported_version_names_both_sides() {
        let params = json!({"_meta": {"io.modelcontextprotocol/protocolVersion": "2030-01-01"}});
        let response = handle(&request("tools/list", params)).unwrap();
        assert_eq!(response["error"]["code"], -32022);
        assert_eq!(response["error"]["data"]["requested"], "2030-01-01");
        assert_eq!(response["error"]["data"]["supported"][0], "2026-07-28");
    }

    #[test]
    fn a_supported_version_is_not_refused() {
        let params = json!({"_meta": {"io.modelcontextprotocol/protocolVersion": "2025-11-25"}});
        let response = handle(&request("tools/list", params)).unwrap();
        assert!(response["result"]["tools"].is_array());
    }

    #[test]
    fn a_notification_gets_no_reply() {
        let notification = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
        assert!(handle(&notification).is_none());
    }

    #[test]
    fn an_unknown_method_is_a_protocol_error() {
        let response = handle(&request("nope", json!({}))).unwrap();
        assert_eq!(response["error"]["code"], -32601);
    }

    #[test]
    fn an_unknown_tool_is_a_protocol_error() {
        let response = handle(&request("tools/call", json!({"name": "nope"}))).unwrap();
        assert_eq!(response["error"]["code"], -32602);
    }

    #[test]
    fn arguments_become_cli_flags() {
        let built = argv(&json!({
            "files": ["/tmp/a.jpg", "--total"],
            "maxSize": "2MB",
            "maxEdge": 640,
            "strip": true,
            "resize": false,
        }))
        .unwrap();
        let args: Vec<&str> = built.iter().map(String::as_str).collect();
        assert_eq!(
            args,
            [
                "--max-size=2MB",
                "--max-edge=640",
                "--strip",
                "--no-resize",
                "--",
                "/tmp/a.jpg",
                "--total",
            ]
        );
    }

    #[test]
    fn a_value_that_looks_like_a_flag_stays_a_value() {
        let built = argv(&json!({"files": ["/tmp/a.jpg"], "out": "--weird=dir"})).unwrap();
        assert_eq!(built[0], "--out=--weird=dir");
    }

    #[test]
    fn bad_arguments_are_refused_before_any_work() {
        assert!(argv(&json!({})).is_err());
        assert!(argv(&json!({"files": []})).is_err());
        assert!(argv(&json!({"files": ["/tmp/a.jpg"], "nope": 1})).is_err());
        assert!(argv(&json!({"files": ["/tmp/a.jpg"], "strip": "yes"})).is_err());
        assert!(argv(&json!({"files": ["/tmp/a.jpg"], "maxEdge": -1})).is_err());
        assert!(argv(&json!({"files": [""]})).is_err());
    }
}
