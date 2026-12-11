use crate::index::rebuild_index_if_changed;
use crate::records::{
    atomic_write, by_shape_re, check_names, evidence_link_problem, find_record, get_str,
    has_secret_shape, load_record, rewrite_record,
};
use crate::workspace::{normalize_path, Workspace, WorkspaceArgs};
use anyhow::{bail, Result};
use chrono::Utc;
use clap::Args;
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Args)]
pub struct RecordCheckArgs {
    /// Feature record id (e.g. billing.checkout)
    pub feature_id: String,

    /// Check name listed in the record's checks field
    pub check_name: String,

    /// Check outcome: pass or fail
    pub result: String,

    /// Optional http(s) evidence URL (rejects signed URLs and secrets)
    #[arg(long)]
    pub evidence: Option<String>,

    /// Actor or bot recording the check
    #[arg(long, default_value = "unknown")]
    pub by: String,

    /// Alternate features directory (for testing without touching real records)
    #[arg(long)]
    pub features_dir: Option<PathBuf>,

    /// Rebuild index.json after writing the check outcome
    #[arg(long)]
    pub reindex: bool,

    /// Print one JSON object
    #[arg(long)]
    pub json: bool,

    #[command(flatten)]
    pub workspace: WorkspaceArgs,
}

#[derive(Debug, Clone, Serialize)]
pub struct RecordCheckOutput {
    pub feature_id: String,
    pub check_name: String,
    pub result: String,
    pub at: String,
    pub by: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evidence: Option<String>,
    pub status_before: String,
    pub status_after: String,
    pub reindexed: bool,
}

#[allow(clippy::too_many_arguments)]
pub fn record_check_in_process(
    ws: &Workspace,
    feature_id: &str,
    check_name: &str,
    result: &str,
    evidence: Option<&str>,
    by: &str,
    features_dir_override: Option<&Path>,
    reindex: bool,
) -> Result<RecordCheckOutput> {
    if !matches!(result, "pass" | "fail") {
        bail!("refused: the result must be pass or fail");
    }
    if !by_shape_re().is_match(by) || has_secret_shape(by) {
        bail!("refused: --by must be a short name with no spaces");
    }
    if let Some(ev) = evidence {
        if let Some(problem) = evidence_link_problem(ev) {
            bail!("refused: {}", problem);
        }
    }

    let (features_dir, is_default) = match features_dir_override {
        Some(d) => (normalize_path(d), false),
        None => (ws.features_dir.clone(), true),
    };

    let record_path = find_record(&ws.map_dir, &features_dir, is_default, feature_id)?;
    let (fm, text) = load_record(&record_path)
        .map_err(|_| anyhow::anyhow!("refused: the record for {} does not parse", feature_id))?;

    if get_str(&fm, "id") != Some(feature_id) {
        bail!("refused: the record's id does not match its file name");
    }
    if get_str(&fm, "checks") == Some("none") {
        bail!(
            "refused: {} has checks: none, so there is no check to record",
            feature_id
        );
    }
    if !check_names(&fm).iter().any(|n| n == check_name) {
        bail!(
            "refused: {} does not list a check with that name",
            feature_id
        );
    }

    let at = Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
    let (out, before, after) = rewrite_record(&text, result, &at, by, evidence)?;
    atomic_write(&record_path, out.as_bytes())?;

    let reindexed = if reindex && is_default {
        rebuild_index_if_changed(ws)?
    } else {
        false
    };

    Ok(RecordCheckOutput {
        feature_id: feature_id.to_string(),
        check_name: check_name.to_string(),
        result: result.to_string(),
        at,
        by: by.to_string(),
        evidence: evidence.map(str::to_string),
        status_before: before,
        status_after: after,
        reindexed,
    })
}

pub fn run(args: RecordCheckArgs) -> Result<i32> {
    let ws = args.workspace.resolve()?;
    let res = match record_check_in_process(
        &ws,
        &args.feature_id,
        &args.check_name,
        &args.result,
        args.evidence.as_deref(),
        &args.by,
        args.features_dir.as_deref(),
        args.reindex,
    ) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{}", e);
            return Ok(1);
        }
    };

    if args.json {
        println!("{}", serde_json::to_string_pretty(&res)?);
    } else {
        let status_note = if res.status_before == res.status_after {
            res.status_before.clone()
        } else {
            format!("{} -> {}", res.status_before, res.status_after)
        };
        println!(
            "{}: last_check {} at {} by {}; status {}{}",
            res.feature_id,
            res.result,
            res.at,
            res.by,
            status_note,
            if res.reindexed { " [reindexed]" } else { "" }
        );
    }
    Ok(0)
}
