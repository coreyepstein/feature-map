pub mod commands;
pub mod graph;
pub mod hook;
pub mod ignore;
pub mod index;
pub mod mcp;
pub mod records;
pub mod workspace;

use anyhow::Result;
use clap::{Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(
    name = "feature-map",
    version,
    about = "Plain-markdown feature map, in-process AI agent hooks, MCP server, and local graph viewer"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Initialize .feature-map/ (or multi-repo feature-map.yaml) and configure agent harnesses
    Init(commands::init::InitArgs),

    /// Fast in-memory keyword, id, surface, and path search over feature records
    Search(commands::search::SearchArgs),

    /// Resolve a file path (and optional repo) to its owning feature and shared consumers
    Which(commands::which::WhichArgs),

    /// Validate all feature records and write state/fill-report.json
    Validate(commands::validate::ValidateArgs),

    /// Print check-health counts straight from feature records
    Health(commands::health::HealthArgs),

    /// Report identical or nested path prefix claims across feature records
    Overlaps(commands::overlaps::OverlapsArgs),

    /// Build deterministic index.json from feature records
    Index(index::IndexArgs),

    /// Atomically update a feature record's paths, projects, status, owner, verified stamp, or Notes
    Annotate(commands::annotate::AnnotateArgs),

    /// Atomically record a pass/fail check outcome on a feature record
    RecordCheck(commands::record_check::RecordCheckArgs),

    /// Mechanically sync exact git renames/deletes from a local diff into feature records
    SyncDiff(commands::sync_diff::SyncDiffArgs),

    /// Sync check outcomes from GitHub Actions runs into feature-map last_check
    SyncChecks(commands::sync_checks::SyncChecksArgs),

    /// Propose or backfill verified feature owners from local git history or CODEOWNERS
    SyncOwners(commands::sync_owners::SyncOwnersArgs),

    /// Audit feature records against code: missing paths, PR deletions, untouched records
    Audit(commands::audit::AuditArgs),

    /// Serve the local interactive Sigma/Graphology feature-map viewer on 127.0.0.1
    View(commands::view::ViewArgs),

    /// Run an in-process AI harness hook (reads hook JSON on stdin, always fails open by default)
    Hook(hook::HookArgs),

    /// Run the stdio JSON-RPC 2.0 MCP server
    Mcp(mcp::McpArgs),
}

pub fn run(cli: Cli) -> Result<i32> {
    match cli.command {
        Command::Init(a) => commands::init::run(a),
        Command::Search(a) => commands::search::run(a),
        Command::Which(a) => commands::which::run(a),
        Command::Validate(a) => commands::validate::run(a),
        Command::Health(a) => commands::health::run(a),
        Command::Overlaps(a) => commands::overlaps::run(a),
        Command::Index(a) => index::run(a),
        Command::Annotate(a) => commands::annotate::run(a),
        Command::RecordCheck(a) => commands::record_check::run(a),
        Command::SyncDiff(a) => commands::sync_diff::run(a),
        Command::SyncChecks(a) => commands::sync_checks::run(a),
        Command::SyncOwners(a) => commands::sync_owners::run(a),
        Command::Audit(a) => commands::audit::run(a),
        Command::View(a) => commands::view::run(a),
        Command::Hook(a) => hook::run(a),
        Command::Mcp(a) => mcp::run(a),
    }
}
