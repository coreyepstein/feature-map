//! Cross-platform per-session hook state under
//! `${XDG_CACHE_HOME:-~/.cache}/feature-map/sessions/<workspace-hash>/<session-id>/`
//! with atomic writes and `0700`/`0600` permissions on Unix.

use crate::workspace::read_bounded;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use tempfile::NamedTempFile;

pub const STATE_FILE: &str = "feature-map-touched.json";
pub const SHOWN_FILE: &str = "shown.txt";
const MAX_STATE_BYTES: u64 = 256 * 1024;
const MAX_TRACKED: usize = 200;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    pub id: String,
    pub record_path: String,
    pub code_edited: bool,
    pub record_edited: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Touched {
    pub session: String,
    pub features: Vec<Entry>,
    pub stop_warning_pending: bool,
    pub last_stop_warned_ids: Vec<String>,
}

impl Touched {
    fn entry(&mut self, id: &str, record_path: &str) -> Option<&mut Entry> {
        if let Some(at) = self.features.iter().position(|e| e.id == id) {
            return self.features.get_mut(at);
        }
        if self.features.len() >= MAX_TRACKED {
            return None;
        }
        self.features.push(Entry {
            id: id.to_owned(),
            record_path: record_path.to_owned(),
            ..Entry::default()
        });
        self.features.last_mut()
    }

    pub fn code_edited(&mut self, id: &str, record_path: &str) {
        let Some(entry) = self.entry(id, record_path) else {
            return;
        };
        entry.code_edited = true;
        if !entry.record_edited {
            self.stop_warning_pending = true;
        }
    }

    pub fn record_edited(&mut self, id: &str, record_path: &str) {
        if let Some(entry) = self.entry(id, record_path) {
            entry.record_edited = true;
        }
    }

    pub fn unrecorded(&self) -> Vec<&Entry> {
        self.features
            .iter()
            .filter(|e| e.code_edited && !e.record_edited)
            .collect()
    }

    pub fn record_edited_ids(&self) -> BTreeSet<String> {
        self.features
            .iter()
            .filter(|e| e.record_edited)
            .map(|e| e.id.clone())
            .collect()
    }

    fn to_json(&self) -> String {
        let features: Vec<Value> = self
            .features
            .iter()
            .map(|e| {
                json!({
                    "id": e.id,
                    "record_path": e.record_path,
                    "code_edited": e.code_edited,
                    "record_edited": e.record_edited,
                })
            })
            .collect();
        let mut text = json!({
            "session": self.session,
            "features": features,
            "stop_warning_pending": self.stop_warning_pending,
            "last_stop_warned_ids": self.last_stop_warned_ids,
        })
        .to_string();
        text.push('\n');
        text
    }

    fn from_json(text: &str) -> Option<Self> {
        let doc = serde_json::from_str::<Value>(text).ok()?;
        let features = doc
            .get("features")?
            .as_array()?
            .iter()
            .take(MAX_TRACKED)
            .filter_map(|e| {
                Some(Entry {
                    id: e.get("id")?.as_str()?.to_owned(),
                    record_path: e.get("record_path")?.as_str()?.to_owned(),
                    code_edited: e.get("code_edited").and_then(Value::as_bool) == Some(true),
                    record_edited: e.get("record_edited").and_then(Value::as_bool) == Some(true),
                })
            })
            .collect();
        let last_stop_warned_ids = doc
            .get("last_stop_warned_ids")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        Some(Self {
            session: doc
                .get("session")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
            features,
            stop_warning_pending: doc.get("stop_warning_pending").and_then(Value::as_bool)
                == Some(true),
            last_stop_warned_ids,
        })
    }
}

pub fn valid_session(session: &str) -> bool {
    !session.is_empty()
        && session.len() <= 128
        && !session.starts_with('.')
        && session
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

pub fn sanitize_session(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .take(128)
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim_start_matches('.');
    if valid_session(trimmed) {
        trimmed.to_string()
    } else {
        "default".to_string()
    }
}

pub fn cache_root() -> Option<PathBuf> {
    if let Ok(xdg) = std::env::var("XDG_CACHE_HOME") {
        let t = xdg.trim();
        if !t.is_empty() {
            return Some(PathBuf::from(t).join("feature-map"));
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        let t = home.trim();
        if !t.is_empty() {
            return Some(PathBuf::from(t).join(".cache").join("feature-map"));
        }
    }
    if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
        let t = local_app.trim();
        if !t.is_empty() {
            return Some(PathBuf::from(t).join("feature-map"));
        }
    }
    if let Ok(profile) = std::env::var("USERPROFILE") {
        let t = profile.trim();
        if !t.is_empty() {
            return Some(PathBuf::from(t).join(".cache").join("feature-map"));
        }
    }
    None
}

pub fn session_dir(workspace_hash: &str, session_id: &str) -> Option<PathBuf> {
    if !valid_session(session_id) || workspace_hash.is_empty() {
        return None;
    }
    Some(
        cache_root()?
            .join("sessions")
            .join(workspace_hash)
            .join(session_id),
    )
}

fn ensure_private_dir(dir: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o700));
    }
    Ok(())
}

fn atomic_write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| std::io::Error::other("missing parent dir"))?;
    ensure_private_dir(parent)?;
    let mut tmp = NamedTempFile::new_in(parent)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = tmp
            .as_file()
            .set_permissions(fs::Permissions::from_mode(0o600));
    }
    tmp.write_all(bytes)?;
    tmp.persist(path).map_err(|e| e.error)?;
    Ok(())
}

pub fn load_touched(dir: &Path, session: &str) -> Touched {
    let path = dir.join(STATE_FILE);
    let mut touched = read_bounded(&path, MAX_STATE_BYTES)
        .and_then(|b| String::from_utf8(b).ok())
        .and_then(|s| Touched::from_json(&s))
        .unwrap_or_default();
    touched.session = session.to_owned();
    touched
}

pub fn save_touched(dir: &Path, touched: &Touched) -> std::io::Result<()> {
    atomic_write_private(&dir.join(STATE_FILE), touched.to_json().as_bytes())
}

pub fn load_shown(dir: &Path) -> BTreeSet<String> {
    let path = dir.join(SHOWN_FILE);
    let Some(bytes) = read_bounded(&path, MAX_STATE_BYTES) else {
        return BTreeSet::new();
    };
    let text = String::from_utf8_lossy(&bytes);
    text.lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

pub fn save_shown(dir: &Path, shown: &BTreeSet<String>) -> std::io::Result<()> {
    let mut out = String::new();
    for marker in shown {
        out.push_str(marker);
        out.push('\n');
    }
    atomic_write_private(&dir.join(SHOWN_FILE), out.as_bytes())
}
