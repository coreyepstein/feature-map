//! Pure stdio newline-delimited JSON-RPC 2.0 MCP server (`feature-map mcp`).
//!
//! Exposes 8 tools (`feature_map_search`, `feature_map_which`, `feature_map_get`,
//! `feature_map_health`, `feature_map_validate`, `feature_map_annotate`,
//! `feature_map_record_check`, `feature_map_audit`) and 2 resource URI schemes
//! (`feature-map://index`, `feature-map://feature/<id>`).

use crate::commands::annotate::{annotate_record, parse_repo_prefix, EditSpec};
use crate::commands::audit::{execute_audit, AuditOpts};
use crate::commands::health::compute_health;
use crate::commands::record_check::record_check_in_process;
use crate::commands::search::execute_search;
use crate::commands::validate::validate_workspace;
use crate::commands::which::query_which;
use crate::index::load_or_build_index;
use crate::records::{find_record, get_str, load_record, record_paths};
use crate::workspace::{Workspace, WorkspaceArgs};
use anyhow::Result;
use clap::Args;
use serde_json::{json, Value};
use std::fs;
use std::io::{BufRead, Write};

const PROTOCOL_VERSION: &str = "2024-11-05";

#[derive(Debug, Args)]
pub struct McpArgs {
    #[command(flatten)]
    pub workspace: WorkspaceArgs,
}

fn tool_definitions() -> Value {
    json!([
        {
            "name": "feature_map_search",
            "description": "Search feature records by keyword, feature id, surface, or file path.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Search query" },
                    "area": { "type": "string", "description": "Optional area filter" },
                    "status": { "type": "string", "description": "Optional status filter" },
                    "limit": { "type": "integer", "description": "Max results (default 10)" },
                    "exclude_retired": { "type": "boolean", "description": "Hide retired features" }
                },
                "required": ["query"]
            }
        },
        {
            "name": "feature_map_which",
            "description": "Resolve a file path (and optional repo) to its owning feature and shared consumers.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "File path inside the repo or absolute path" },
                    "repo": { "type": "string", "description": "Optional repository slug (inferred in single-repo mode)" }
                },
                "required": ["path"]
            }
        },
        {
            "name": "feature_map_get",
            "description": "Read the full markdown contents of one feature record by id.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "Feature id (e.g. auth.login)" }
                },
                "required": ["id"]
            }
        },
        {
            "name": "feature_map_health",
            "description": "Return check-health counts across all feature records (pass, fail, never, none, planned, retired).",
            "inputSchema": {
                "type": "object",
                "properties": {}
            }
        },
        {
            "name": "feature_map_validate",
            "description": "Validate feature records and optionally rebuild index.json.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "file": { "type": "string", "description": "Optional single record path to validate" },
                    "reindex": { "type": "boolean", "description": "Rebuild index.json if validation passes" }
                }
            }
        },
        {
            "name": "feature_map_annotate",
            "description": "Atomically update a feature record's paths, shared_paths, projects, status, owner, verified stamp, or Notes.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "Feature id" },
                    "add_paths": { "type": "array", "items": { "type": "string" } },
                    "remove_paths": { "type": "array", "items": { "type": "string" } },
                    "add_shared_paths": { "type": "array", "items": { "type": "string" } },
                    "remove_shared_paths": { "type": "array", "items": { "type": "string" } },
                    "add_projects": { "type": "array", "items": { "type": "string" } },
                    "status": { "type": "string" },
                    "owner": { "type": "string" },
                    "verified_at": { "type": "string" },
                    "verified_commit": { "type": "string" },
                    "notes": { "type": "array", "items": { "type": "string" } },
                    "reindex": { "type": "boolean" },
                    "dry_run": { "type": "boolean" }
                },
                "required": ["id"]
            }
        },
        {
            "name": "feature_map_record_check",
            "description": "Atomically record a real pass/fail check outcome on a feature record.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "Feature id" },
                    "check_name": { "type": "string", "description": "Check name listed in record's checks field" },
                    "result": { "type": "string", "enum": ["pass", "fail"] },
                    "evidence": { "type": "string", "description": "Optional https URL to CI run or report" },
                    "by": { "type": "string", "description": "Actor recording the check" },
                    "reindex": { "type": "boolean" }
                },
                "required": ["id", "check_name", "result"]
            }
        },
        {
            "name": "feature_map_audit",
            "description": "Audit feature records against the codebase (--paths) or specific pull requests (owner/repo#N).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "paths": { "type": "boolean", "description": "Verify claimed paths exist on default branch" },
                    "prs": { "type": "array", "items": { "type": "string" }, "description": "List of owner/repo#N specs" },
                    "since": { "type": "string", "description": "Audit PRs merged on or after YYYY-MM-DD" },
                    "strict": { "type": "boolean" }
                }
            }
        }
    ])
}

fn str_list(args: &Value, key: &str) -> Vec<String> {
    args.get(key)
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn call_tool(ws: &Workspace, name: &str, args: &Value) -> std::result::Result<String, String> {
    match name {
        "feature_map_search" => {
            let query = args
                .get("query")
                .and_then(Value::as_str)
                .ok_or_else(|| "missing required string argument: query".to_string())?;
            let area = args.get("area").and_then(Value::as_str);
            let status = args.get("status").and_then(Value::as_str);
            let limit = args
                .get("limit")
                .and_then(Value::as_u64)
                .map(|n| n as usize)
                .unwrap_or(10);
            let exclude_retired = args
                .get("exclude_retired")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let out = execute_search(ws, query, area, status, limit, exclude_retired)
                .map_err(|e| e.to_string())?;
            serde_json::to_string_pretty(&out).map_err(|e| e.to_string())
        }
        "feature_map_which" => {
            let path = args
                .get("path")
                .and_then(Value::as_str)
                .ok_or_else(|| "missing required string argument: path".to_string())?;
            let repo = args.get("repo").and_then(Value::as_str);
            let out = query_which(ws, repo, path, None).map_err(|e| e.to_string())?;
            serde_json::to_string_pretty(&out).map_err(|e| e.to_string())
        }
        "feature_map_get" => {
            let id = args
                .get("id")
                .and_then(Value::as_str)
                .ok_or_else(|| "missing required string argument: id".to_string())?;
            let rec_path =
                find_record(&ws.map_dir, &ws.features_dir, true, id).map_err(|e| e.to_string())?;
            fs::read_to_string(&rec_path).map_err(|e| e.to_string())
        }
        "feature_map_health" => {
            let out = compute_health(ws, None).map_err(|e| e.to_string())?;
            serde_json::to_string_pretty(&out).map_err(|e| e.to_string())
        }
        "feature_map_validate" => {
            let file = args
                .get("file")
                .and_then(Value::as_str)
                .map(std::path::PathBuf::from);
            let reindex = args
                .get("reindex")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let out = validate_workspace(ws, None, file.as_deref(), reindex)
                .map_err(|e| e.to_string())?;
            serde_json::to_string_pretty(&out).map_err(|e| e.to_string())
        }
        "feature_map_annotate" => {
            let id = args
                .get("id")
                .and_then(Value::as_str)
                .ok_or_else(|| "missing required string argument: id".to_string())?;
            let def_repo = ws.default_repo.as_deref();
            let mut spec = EditSpec {
                add_projects: str_list(args, "add_projects"),
                status: args
                    .get("status")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                owner: args
                    .get("owner")
                    .and_then(Value::as_str)
                    .map(|s| s.trim().to_ascii_lowercase()),
                verified_at: args
                    .get("verified_at")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                verified_commit: args
                    .get("verified_commit")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                notes: str_list(args, "notes"),
                ..Default::default()
            };
            for raw in str_list(args, "add_paths") {
                spec.add_paths
                    .push(parse_repo_prefix(&raw, def_repo).map_err(|e| e.to_string())?);
            }
            for raw in str_list(args, "remove_paths") {
                spec.remove_paths
                    .push(parse_repo_prefix(&raw, def_repo).map_err(|e| e.to_string())?);
            }
            for raw in str_list(args, "add_shared_paths") {
                spec.add_shared_paths
                    .push(parse_repo_prefix(&raw, def_repo).map_err(|e| e.to_string())?);
            }
            for raw in str_list(args, "remove_shared_paths") {
                spec.remove_shared_paths
                    .push(parse_repo_prefix(&raw, def_repo).map_err(|e| e.to_string())?);
            }
            let dry_run = args
                .get("dry_run")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let reindex = args
                .get("reindex")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let out = annotate_record(ws, id, &spec, None, dry_run, reindex)
                .map_err(|e| e.to_string())?;
            serde_json::to_string_pretty(&out).map_err(|e| e.to_string())
        }
        "feature_map_record_check" => {
            let id = args
                .get("id")
                .and_then(Value::as_str)
                .ok_or_else(|| "missing required string argument: id".to_string())?;
            let check_name = args
                .get("check_name")
                .and_then(Value::as_str)
                .ok_or_else(|| "missing required string argument: check_name".to_string())?;
            let result = args
                .get("result")
                .and_then(Value::as_str)
                .ok_or_else(|| "missing required string argument: result".to_string())?;
            let evidence = args.get("evidence").and_then(Value::as_str);
            let by = args
                .get("by")
                .and_then(Value::as_str)
                .unwrap_or("mcp-agent");
            let reindex = args
                .get("reindex")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let out =
                record_check_in_process(ws, id, check_name, result, evidence, by, None, reindex)
                    .map_err(|e| e.to_string())?;
            serde_json::to_string_pretty(&out).map_err(|e| e.to_string())
        }
        "feature_map_audit" => {
            let opts = AuditOpts {
                paths: args.get("paths").and_then(Value::as_bool).unwrap_or(false),
                prs: str_list(args, "prs"),
                since: args
                    .get("since")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                max_prs: 50,
                remote: false,
                fetch: false,
                org: None,
                gh_timeout: 15,
            };
            let (doc, _) = execute_audit(ws, &opts).map_err(|e| e.to_string())?;
            serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())
        }
        _ => Err(format!("unknown tool: {name}")),
    }
}

fn list_resources(ws: &Workspace) -> Value {
    let mut resources = vec![json!({
        "uri": "feature-map://index",
        "name": "Feature Map Index",
        "description": "Compiled JSON index of all features, paths, and shared consumers.",
        "mimeType": "application/json",
    })];
    for path in record_paths(&ws.features_dir) {
        let Ok((fm, _)) = load_record(&path) else {
            continue;
        };
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let id = get_str(&fm, "id").unwrap_or(&stem);
        let name = get_str(&fm, "name").unwrap_or(id);
        let status = get_str(&fm, "status").unwrap_or("");
        resources.push(json!({
            "uri": format!("feature-map://feature/{id}"),
            "name": name,
            "description": format!("{id} ({status})"),
            "mimeType": "text/markdown",
        }));
    }
    json!({ "resources": resources })
}

fn read_resource(ws: &Workspace, uri: &str) -> std::result::Result<Value, (i64, String)> {
    if uri == "feature-map://index" {
        let doc = load_or_build_index(ws).map_err(|e| (-32603, e.to_string()))?;
        let text = serde_json::to_string_pretty(&doc).map_err(|e| (-32603, e.to_string()))?;
        return Ok(json!({
            "contents": [{
                "uri": uri,
                "mimeType": "application/json",
                "text": text,
            }]
        }));
    }
    if let Some(id) = uri.strip_prefix("feature-map://feature/") {
        let path = find_record(&ws.map_dir, &ws.features_dir, true, id)
            .map_err(|e| (-32602, e.to_string()))?;
        let text = fs::read_to_string(&path).map_err(|e| (-32603, e.to_string()))?;
        return Ok(json!({
            "contents": [{
                "uri": uri,
                "mimeType": "text/markdown",
                "text": text,
            }]
        }));
    }
    Err((-32602, format!("unknown resource URI: {uri}")))
}

pub fn handle_rpc_message(ws: &Workspace, req: &Value) -> Option<Value> {
    let method = req.get("method").and_then(Value::as_str)?;
    let id = req.get("id").cloned();

    // JSON-RPC notifications have no id and receive no response.
    if id.is_none() && method.starts_with("notifications/") {
        return None;
    }

    let ok_resp = |result: Value| -> Option<Value> {
        Some(json!({
            "jsonrpc": "2.0",
            "id": id.clone().unwrap_or(Value::Null),
            "result": result,
        }))
    };
    let err_resp = |code: i64, message: String| -> Option<Value> {
        Some(json!({
            "jsonrpc": "2.0",
            "id": id.clone().unwrap_or(Value::Null),
            "error": {
                "code": code,
                "message": message,
            }
        }))
    };

    match method {
        "initialize" => ok_resp(json!({
            "protocolVersion": PROTOCOL_VERSION,
            "capabilities": {
                "tools": {},
                "resources": {},
            },
            "serverInfo": {
                "name": "feature-map",
                "version": env!("CARGO_PKG_VERSION"),
            }
        })),
        "ping" => ok_resp(json!({})),
        "tools/list" => ok_resp(json!({ "tools": tool_definitions() })),
        "tools/call" => {
            let params = req.get("params").unwrap_or(&Value::Null);
            let Some(name) = params.get("name").and_then(Value::as_str) else {
                return err_resp(-32602, "missing params.name".to_string());
            };
            let arguments = params.get("arguments").unwrap_or(&Value::Null);
            match call_tool(ws, name, arguments) {
                Ok(text) => ok_resp(json!({
                    "content": [{ "type": "text", "text": text }],
                    "isError": false,
                })),
                Err(msg) => ok_resp(json!({
                    "content": [{ "type": "text", "text": msg }],
                    "isError": true,
                })),
            }
        }
        "resources/list" => ok_resp(list_resources(ws)),
        "resources/read" => {
            let Some(uri) = req
                .get("params")
                .and_then(|p| p.get("uri"))
                .and_then(Value::as_str)
            else {
                return err_resp(-32602, "missing params.uri".to_string());
            };
            match read_resource(ws, uri) {
                Ok(res) => ok_resp(res),
                Err((code, msg)) => err_resp(code, msg),
            }
        }
        _ => {
            if id.is_none() {
                None
            } else {
                err_resp(-32601, format!("method not found: {method}"))
            }
        }
    }
}

pub fn run(args: McpArgs) -> Result<i32> {
    let ws = args.workspace.resolve()?;
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut out = stdout.lock();

    for line_res in stdin.lock().lines() {
        let line = match line_res {
            Ok(l) => l,
            Err(_) => break,
        };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let req: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(e) => {
                let err = json!({
                    "jsonrpc": "2.0",
                    "id": Value::Null,
                    "error": { "code": -32700, "message": format!("parse error: {e}") }
                });
                writeln!(out, "{}", err)?;
                out.flush()?;
                continue;
            }
        };
        if let Some(resp) = handle_rpc_message(&ws, &req) {
            writeln!(out, "{}", resp)?;
            out.flush()?;
        }
    }
    Ok(0)
}
