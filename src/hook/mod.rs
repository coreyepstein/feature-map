pub mod card;
pub mod engine;
pub mod hosts;
pub mod shell;
pub mod state;

use crate::hook::hosts::{decode_event, detect_host, encode_response, EventKind, Host, HostArg};
use crate::workspace::{Workspace, WorkspaceArgs};
use anyhow::Result;
use clap::Args;
use serde_json::Value;
use std::io::{Read, Write};
use std::path::Path;

const MAX_STDIN_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Debug, Args)]
pub struct HookArgs {
    /// Hook event name (user-prompt-submit, pre-tool-use, post-tool-use, stop, session-start)
    pub event: String,

    /// Host payload format (defaults to auto-detection from stdin JSON)
    #[arg(long, value_enum, default_value_t = HostArg::Auto)]
    pub host: HostArg,

    /// Block `gh pr merge` (exit 2) when audit finds deleted-but-claimed paths
    #[arg(long, env = "FEATURE_MAP_STRICT_PR_MERGE")]
    pub strict_pr_merge: bool,

    #[command(flatten)]
    pub workspace: WorkspaceArgs,
}

fn empty_fail_open_stdout(host: Host, event: EventKind) -> &'static str {
    match host {
        Host::Antigravity => match event {
            EventKind::PreToolUse | EventKind::Stop => "{\"decision\":\"allow\"}\n",
            _ => "{}\n",
        },
        Host::Opencode => "{}\n",
        _ => "",
    }
}

/// Pure testable hook entrypoint operating on raw stdin bytes.
/// Always fails open (exit 0) on bad JSON, missing map, or errors; ONLY exits 2
/// when `strict_pr_merge` explicitly blocks a PR merge with deleted-but-claimed paths.
pub fn run_hook_bytes(args: &HookArgs, stdin_bytes: &[u8]) -> hosts::HookResponse {
    let Some(event_kind) = EventKind::parse(&args.event) else {
        return hosts::HookResponse::default();
    };

    let parsed_map = serde_json::from_slice::<Value>(stdin_bytes)
        .ok()
        .and_then(|v| v.as_object().cloned());

    let Some(map) = parsed_map else {
        let fallback_host = match args.host {
            HostArg::Antigravity => Host::Antigravity,
            HostArg::Opencode => Host::Opencode,
            HostArg::Cursor => Host::Cursor,
            HostArg::Codex => Host::Codex,
            HostArg::Claude | HostArg::Auto => Host::Claude,
        };
        return hosts::HookResponse {
            code: 0,
            stdout: empty_fail_open_stdout(fallback_host, event_kind).to_string(),
            stderr: String::new(),
        };
    };

    let (host, cursor_via_claude) = detect_host(args.host, &map);
    let event = decode_event(host, cursor_via_claude, event_kind, &map);

    // Discover workspace from explicit args, event cwd, or edited/read file path.
    let ws = args
        .workspace
        .resolve()
        .ok()
        .or_else(|| {
            if !event.cwd.is_empty() {
                Workspace::discover(Path::new(&event.cwd), None, None).ok()
            } else {
                None
            }
        })
        .or_else(|| {
            event
                .paths
                .first()
                .and_then(|p| Workspace::discover(Path::new(p), None, None).ok())
        });

    let Some(ws) = ws else {
        return hosts::HookResponse {
            code: 0,
            stdout: empty_fail_open_stdout(host, event_kind).to_string(),
            stderr: String::new(),
        };
    };

    let outcome = engine::evaluate(&ws, &event, args.strict_pr_merge);
    encode_response(
        host,
        event_kind,
        &outcome.context,
        outcome.block_reason.as_deref(),
    )
}

pub fn run(args: HookArgs) -> Result<i32> {
    let mut bytes = Vec::new();
    let _ = std::io::stdin()
        .take(MAX_STDIN_BYTES)
        .read_to_end(&mut bytes);
    let resp = run_hook_bytes(&args, &bytes);
    if !resp.stdout.is_empty() {
        let _ = std::io::stdout().write_all(resp.stdout.as_bytes());
        let _ = std::io::stdout().flush();
    }
    if !resp.stderr.is_empty() {
        let _ = std::io::stderr().write_all(resp.stderr.as_bytes());
        let _ = std::io::stderr().flush();
    }
    Ok(resp.code)
}
