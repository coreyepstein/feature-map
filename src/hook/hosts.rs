//! Host adapters for Claude Code (including Cursor-via-Claude), Codex CLI,
//! Cursor native hooks, Google Antigravity, and OpenCode plugins.

use crate::hook::shell::patch_paths;
use crate::hook::state::sanitize_session;
use clap::ValueEnum;
use serde_json::{json, Map, Value};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum HostArg {
    Auto,
    Claude,
    Codex,
    Cursor,
    Antigravity,
    Opencode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Host {
    Claude,
    Codex,
    Cursor,
    Antigravity,
    Opencode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    UserPromptSubmit,
    PreToolUse,
    PostToolUse,
    Stop,
    SessionStart,
}

impl EventKind {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw
            .trim()
            .to_ascii_lowercase()
            .replace(['-', '_'], "")
            .as_str()
        {
            "userpromptsubmit" | "beforesubmitprompt" | "prompt" => Some(Self::UserPromptSubmit),
            "pretooluse" | "beforereadfile" | "beforeshellexecution" | "beforemcpexecution" => {
                Some(Self::PreToolUse)
            }
            "posttooluse" | "afterfileedit" | "aftershellexecution" | "aftermcpexecution" => {
                Some(Self::PostToolUse)
            }
            "stop" => Some(Self::Stop),
            "sessionstart" => Some(Self::SessionStart),
            _ => None,
        }
    }

    pub fn pascal_name(self) -> &'static str {
        match self {
            Self::UserPromptSubmit => "UserPromptSubmit",
            Self::PreToolUse => "PreToolUse",
            Self::PostToolUse => "PostToolUse",
            Self::Stop => "Stop",
            Self::SessionStart => "SessionStart",
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct HookEvent {
    pub host: Option<Host>,
    pub cursor_via_claude: bool,
    pub event: Option<EventKind>,
    pub raw_event_name: String,
    pub session_id: String,
    pub cwd: String,
    pub prompt: String,
    /// Canonical tool name: `"Read"`, `"Edit"`, `"Write"`, `"MultiEdit"`, `"NotebookEdit"`, `"Bash"`, etc.
    pub tool: String,
    pub paths: Vec<String>,
    pub command: String,
    pub response_text: String,
    pub tool_failed: bool,
    pub file_created: bool,
}

#[derive(Debug, Default)]
pub struct HookResponse {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

fn str_field<'a>(map: &'a Map<String, Value>, keys: &[&str]) -> &'a str {
    for k in keys {
        if let Some(s) = map.get(*k).and_then(Value::as_str) {
            if !s.is_empty() {
                return s;
            }
        }
    }
    ""
}

fn non_empty_error(value: &Value) -> bool {
    match value {
        Value::Bool(b) => *b,
        Value::String(s) => !s.trim().is_empty(),
        Value::Object(m) => !m.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Null | Value::Number(_) => false,
    }
}

fn detect_tool_failed(map: &Map<String, Value>) -> bool {
    if map.get("error").is_some_and(non_empty_error)
        || map.get("is_error").and_then(Value::as_bool) == Some(true)
        || map.get("isError").and_then(Value::as_bool) == Some(true)
    {
        return true;
    }
    if let Some(resp) = map.get("tool_response") {
        if resp.get("is_error").and_then(Value::as_bool) == Some(true)
            || resp.get("isError").and_then(Value::as_bool) == Some(true)
            || resp.get("success").and_then(Value::as_bool) == Some(false)
            || resp.get("error").is_some_and(non_empty_error)
        {
            return true;
        }
        if let Some(text) = resp.as_str() {
            let low = text.trim_start().to_ascii_lowercase();
            if low.starts_with("error:")
                || low.starts_with("file does not exist")
                || low.starts_with("<tool_use_error>")
            {
                return true;
            }
        }
    }
    false
}

fn detect_file_created(map: &Map<String, Value>) -> bool {
    if let Some(resp) = map.get("tool_response") {
        if let Some(kind) = resp.get("type").and_then(Value::as_str) {
            return kind == "create";
        }
        if resp.get("originalFile").is_some_and(Value::is_null) {
            return true;
        }
    }
    map.get("created").and_then(Value::as_bool) == Some(true)
}

pub fn detect_host(requested: HostArg, map: &Map<String, Value>) -> (Host, bool) {
    let is_cursor_payload = map.get("cursor_version").is_some_and(Value::is_string);
    match requested {
        HostArg::Claude => (Host::Claude, is_cursor_payload),
        HostArg::Codex => (Host::Codex, false),
        HostArg::Cursor => (Host::Cursor, false),
        HostArg::Antigravity => (Host::Antigravity, false),
        HostArg::Opencode => (Host::Opencode, false),
        HostArg::Auto => {
            if map.get("host").and_then(Value::as_str) == Some("opencode")
                || (map.contains_key("tool")
                    && map.contains_key("args")
                    && !map.contains_key("toolCall")
                    && !map.contains_key("hook_event_name"))
            {
                return (Host::Opencode, false);
            }
            if map.contains_key("toolCall")
                || map.contains_key("workspacePaths")
                || map.contains_key("conversationId")
                || map.contains_key("lastUserInput")
            {
                return (Host::Antigravity, false);
            }
            if is_cursor_payload {
                let raw_ev = str_field(map, &["hook_event_name", "hookEventName"]);
                // Cursor-via-.claude/settings.json sends PascalCase or camelCase with tool_name/tool_input
                if matches!(
                    raw_ev,
                    "PreToolUse" | "PostToolUse" | "UserPromptSubmit" | "Stop" | "SessionStart"
                ) {
                    return (Host::Claude, true);
                }
                return (Host::Cursor, false);
            }
            if map.contains_key("workspace_roots") {
                return (Host::Cursor, false);
            }
            let tool = str_field(map, &["tool_name"]);
            if tool.eq_ignore_ascii_case("apply_patch")
                || tool.eq_ignore_ascii_case("view_image")
                || map.contains_key("thread_id")
                || std::env::var("CODEX_SESSION_ID")
                    .ok()
                    .is_some_and(|s| !s.is_empty())
                || std::env::var("CODEX_THREAD_ID")
                    .ok()
                    .is_some_and(|s| !s.is_empty())
            {
                return (Host::Codex, false);
            }
            (Host::Claude, false)
        }
    }
}

fn canonical_tool(host: Host, raw: &str, raw_event: &str) -> String {
    let low = raw.trim().to_ascii_lowercase();
    match host {
        Host::Antigravity => match low.as_str() {
            "run_command" | "bash" | "shell" => "Bash".to_string(),
            "view_file" | "read_file" | "read" => "Read".to_string(),
            "write_to_file" | "write_file" | "write" => "Write".to_string(),
            "replace_file_content" | "multi_replace_file_content" | "edit_file" | "edit" => {
                "Edit".to_string()
            }
            "list_dir" | "find_by_name" | "glob" => "Glob".to_string(),
            "grep_search" | "grep" => "Grep".to_string(),
            _ => raw.to_string(),
        },
        Host::Codex => match low.as_str() {
            "bash" | "shell" | "exec_command" => "Bash".to_string(),
            "apply_patch" | "edit" => "Edit".to_string(),
            "write" => "Write".to_string(),
            "view_image" | "viewimage" | "read" => "Read".to_string(),
            "multiedit" => "MultiEdit".to_string(),
            "notebookedit" => "NotebookEdit".to_string(),
            _ => raw.to_string(),
        },
        Host::Cursor => {
            if low.is_empty() {
                match raw_event {
                    "beforeShellExecution" | "afterShellExecution" => return "Bash".to_string(),
                    "beforeReadFile" => return "Read".to_string(),
                    "afterFileEdit" => return "Edit".to_string(),
                    _ => {}
                }
            }
            match low.as_str() {
                "shell" | "bash" | "run_terminal_cmd" => "Bash".to_string(),
                "read" | "read_file" => "Read".to_string(),
                "write" | "write_file" => "Write".to_string(),
                "edit" | "strreplace" | "edit_file" => "Edit".to_string(),
                "multiedit" => "MultiEdit".to_string(),
                "notebookedit" => "NotebookEdit".to_string(),
                _ => raw.to_string(),
            }
        }
        Host::Opencode => match low.as_str() {
            "bash" | "shell" => "Bash".to_string(),
            "read" | "read_file" => "Read".to_string(),
            "write" | "write_file" => "Write".to_string(),
            "edit" | "patch" | "apply_patch" | "multiedit" => "Edit".to_string(),
            _ => raw.to_string(),
        },
        Host::Claude => match low.as_str() {
            "bash" | "shell" => "Bash".to_string(),
            "read" => "Read".to_string(),
            "write" => "Write".to_string(),
            "edit" | "strreplace" => "Edit".to_string(),
            "multiedit" => "MultiEdit".to_string(),
            "notebookedit" => "NotebookEdit".to_string(),
            _ => raw.to_string(),
        },
    }
}

fn collect_paths_from_obj(obj: &Map<String, Value>, keys: &[&str], out: &mut Vec<String>) {
    for key in keys {
        if let Some(s) = obj.get(*key).and_then(Value::as_str) {
            let t = s.trim();
            if !t.is_empty() && !out.iter().any(|x| x == t) {
                out.push(t.to_string());
            }
        }
    }
}

fn resolve_relative_paths(cwd: &str, paths: Vec<String>) -> Vec<String> {
    if cwd.is_empty() {
        return paths;
    }
    let base = Path::new(cwd);
    paths
        .into_iter()
        .map(|p| {
            let pp = Path::new(&p);
            if pp.is_absolute() {
                p
            } else {
                base.join(pp).to_string_lossy().into_owned()
            }
        })
        .collect()
}

pub fn decode_event(
    host: Host,
    cursor_via_claude: bool,
    event: EventKind,
    map: &Map<String, Value>,
) -> HookEvent {
    let raw_event_name = str_field(map, &["hook_event_name", "hookEventName", "event"]).to_string();
    let mut cwd = str_field(map, &["cwd"]).to_string();

    if cwd.is_empty() {
        if let Some(arr) = map
            .get("workspacePaths")
            .or_else(|| map.get("workspace_roots"))
            .and_then(Value::as_array)
        {
            if let Some(first) = arr.iter().find_map(Value::as_str) {
                cwd = first.to_string();
            }
        }
    }

    let raw_session = match host {
        Host::Antigravity => {
            let s = str_field(map, &["conversationId", "conversation_id", "session_id"]);
            if !s.is_empty() {
                s.to_string()
            } else {
                std::env::var("ANTIGRAVITY_CONVERSATION_ID")
                    .ok()
                    .filter(|v| !v.is_empty())
                    .unwrap_or_else(|| "antigravity-default".to_string())
            }
        }
        Host::Codex => {
            let s = str_field(
                map,
                &[
                    "session_id",
                    "sessionId",
                    "conversation_id",
                    "conversationId",
                    "thread_id",
                    "threadId",
                ],
            );
            if !s.is_empty() {
                s.to_string()
            } else {
                [
                    "CODEX_SESSION_ID",
                    "CODEX_THREAD_ID",
                    "CODEX_CONVERSATION_ID",
                ]
                .iter()
                .find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty()))
                .unwrap_or_else(|| "codex-default".to_string())
            }
        }
        Host::Cursor => {
            let s = str_field(map, &["conversation_id", "conversationId", "session_id"]);
            if !s.is_empty() {
                s.to_string()
            } else {
                "cursor-default".to_string()
            }
        }
        Host::Opencode => {
            let s = str_field(map, &["sessionId", "session_id", "conversationId"]);
            if !s.is_empty() {
                s.to_string()
            } else {
                "opencode-default".to_string()
            }
        }
        Host::Claude => {
            let s = str_field(map, &["session_id", "conversation_id", "conversationId"]);
            if !s.is_empty() {
                s.to_string()
            } else {
                "claude-default".to_string()
            }
        }
    };

    let prompt = str_field(map, &["prompt", "user_prompt", "lastUserInput", "message"]).to_string();

    let (raw_tool, tool_obj): (String, Option<&Map<String, Value>>) = match host {
        Host::Antigravity => {
            let tc = map.get("toolCall").and_then(Value::as_object);
            let name = tc
                .and_then(|o| o.get("name"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let args = tc.and_then(|o| o.get("args")).and_then(Value::as_object);
            (name, args)
        }
        Host::Opencode => {
            let name = str_field(map, &["tool", "tool_name"]).to_string();
            let args = map
                .get("args")
                .or_else(|| map.get("tool_input"))
                .and_then(Value::as_object);
            (name, args)
        }
        _ => {
            let name = str_field(map, &["tool_name", "toolName"]).to_string();
            let args = map
                .get("tool_input")
                .or_else(|| map.get("toolInput"))
                .or_else(|| map.get("arguments"))
                .and_then(Value::as_object);
            (name, args)
        }
    };

    let tool = canonical_tool(host, &raw_tool, &raw_event_name);

    // Command cwd override (Codex workdir/cwd, Antigravity Cwd)
    if let Some(args) = tool_obj {
        let sub_cwd = str_field(args, &["workdir", "cwd", "Cwd"]);
        if !sub_cwd.is_empty() {
            cwd = if Path::new(sub_cwd).is_absolute() || cwd.is_empty() {
                sub_cwd.to_string()
            } else {
                Path::new(&cwd).join(sub_cwd).to_string_lossy().into_owned()
            };
        }
    }

    let mut command = String::new();
    if tool == "Bash" {
        if let Some(args) = tool_obj {
            command = str_field(args, &["command", "CommandLine", "cmd"]).to_string();
        }
        if command.is_empty() {
            command = str_field(map, &["command", "CommandLine"]).to_string();
        }
    }

    let mut paths = Vec::new();
    let path_keys: &[&str] = match host {
        Host::Antigravity => &[
            "AbsolutePath",
            "TargetFile",
            "Path",
            "DirectoryPath",
            "SearchDirectory",
            "SearchPath",
        ],
        _ => &[
            "file_path",
            "filePath",
            "notebook_path",
            "notebookPath",
            "path",
            "image_path",
            "target_file",
            "targetFile",
            "relative_workspace_path",
            "relativeWorkspacePath",
        ],
    };
    if raw_tool.eq_ignore_ascii_case("apply_patch") {
        if let Some(args) = tool_obj {
            let patch_body = str_field(args, &["command", "input", "patch"]);
            paths.extend(patch_paths(patch_body));
        }
    }
    if let Some(args) = tool_obj {
        collect_paths_from_obj(args, path_keys, &mut paths);
    }
    collect_paths_from_obj(map, path_keys, &mut paths);
    let paths = resolve_relative_paths(&cwd, paths);

    let response_text = match map
        .get("tool_response")
        .or_else(|| map.get("output"))
        .or_else(|| map.get("result"))
    {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    };

    HookEvent {
        host: Some(host),
        cursor_via_claude,
        event: Some(event),
        raw_event_name,
        session_id: sanitize_session(&raw_session),
        cwd,
        prompt,
        tool,
        paths,
        command,
        response_text,
        tool_failed: detect_tool_failed(map),
        file_created: detect_file_created(map),
    }
}

pub fn encode_response(
    host: Host,
    event: EventKind,
    context: &str,
    block_reason: Option<&str>,
) -> HookResponse {
    let mut resp = HookResponse::default();
    let ev_name = event.pascal_name();

    match host {
        Host::Claude => {
            if let Some(reason) = block_reason {
                resp.code = 2;
                resp.stderr = format!("{reason}\n");
                return resp;
            }
            if !context.is_empty() {
                match event {
                    EventKind::Stop => {
                        resp.stdout = format!("{}\n", context.trim_end());
                    }
                    _ => {
                        resp.stdout = format!(
                            "{}\n",
                            json!({
                                "hookSpecificOutput": {
                                    "hookEventName": ev_name,
                                    "additionalContext": context,
                                }
                            })
                        );
                    }
                }
            }
        }
        Host::Codex => {
            if let Some(reason) = block_reason {
                resp.code = 2;
                resp.stderr = format!("{reason}\n");
                return resp;
            }
            if !context.is_empty() {
                match event {
                    EventKind::Stop => {
                        resp.stdout = format!("{}\n", json!({"systemMessage": context.trim_end()}));
                    }
                    _ => {
                        resp.stdout = format!(
                            "{}\n",
                            json!({
                                "hookSpecificOutput": {
                                    "hookEventName": ev_name,
                                    "additionalContext": context,
                                }
                            })
                        );
                    }
                }
            }
        }
        Host::Cursor => {
            if let Some(reason) = block_reason {
                resp.code = 2;
                resp.stdout = format!(
                    "{}\n",
                    json!({
                        "permission": "deny",
                        "userMessage": reason,
                        "agentMessage": reason,
                    })
                );
                resp.stderr = format!("{reason}\n");
                return resp;
            }
            if !context.is_empty() {
                match event {
                    EventKind::PreToolUse => {
                        resp.stdout = format!(
                            "{}\n",
                            json!({
                                "permission": "allow",
                                "agentMessage": context,
                            })
                        );
                    }
                    EventKind::Stop => {
                        resp.stdout = format!("{}\n", json!({}));
                    }
                    _ => {
                        resp.stdout = format!(
                            "{}\n",
                            json!({
                                "continue": true,
                                "additional_context": context,
                            })
                        );
                    }
                }
            }
        }
        Host::Antigravity => {
            if let Some(reason) = block_reason {
                resp.code = 2;
                resp.stdout = format!(
                    "{}\n",
                    json!({
                        "decision": "deny",
                        "reason": reason,
                    })
                );
                resp.stderr = format!("{reason}\n");
                return resp;
            }
            match event {
                EventKind::SessionStart if !context.is_empty() => {
                    resp.stdout = format!(
                        "{}\n",
                        json!({
                            "injectSteps": [
                                {
                                    "systemMessage": {
                                        "systemMessage": context
                                    }
                                }
                            ]
                        })
                    );
                }
                EventKind::PreToolUse | EventKind::Stop => {
                    resp.stdout = format!("{}\n", json!({"decision": "allow"}));
                }
                _ => {
                    resp.stdout = "{}\n".to_string();
                }
            }
        }
        Host::Opencode => {
            if let Some(reason) = block_reason {
                resp.code = 2;
                resp.stdout = format!(
                    "{}\n",
                    json!({
                        "block": true,
                        "reason": reason,
                    })
                );
                resp.stderr = format!("{reason}\n");
                return resp;
            }
            if !context.is_empty() {
                resp.stdout = format!("{}\n", json!({"context": context}));
            } else {
                resp.stdout = "{}\n".to_string();
            }
        }
    }
    resp
}
