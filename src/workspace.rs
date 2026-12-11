use anyhow::{bail, Context, Result};
use clap::Args;
use serde_yaml::Value as YamlValue;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

const MAX_GIT_FILE_BYTES: u64 = 4096;
const MAX_GIT_CONFIG_BYTES: u64 = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkspaceMode {
    SingleRepo,
    MultiRepo,
}

impl WorkspaceMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SingleRepo => "single-repo",
            Self::MultiRepo => "multi-repo",
        }
    }
}

#[derive(Debug, Clone)]
pub struct RepoConfig {
    pub name: String,
    pub path: Option<PathBuf>,
    pub github: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Clone)]
pub struct AreaConfig {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Workspace {
    pub mode: WorkspaceMode,
    pub title: String,
    pub root: PathBuf,
    pub map_dir: PathBuf,
    pub features_dir: PathBuf,
    pub resources_dir: PathBuf,
    pub index_path: PathBuf,
    pub state_dir: PathBuf,
    pub view_dir: PathBuf,
    pub ignore_file: PathBuf,
    pub default_repo: Option<String>,
    pub github_org: Option<String>,
    pub repos: BTreeMap<String, RepoConfig>,
    pub areas: BTreeMap<String, AreaConfig>,
    pub authors: BTreeMap<String, String>,
    pub config_ignore: Vec<String>,
}

#[derive(Debug, Clone, Default, Args)]
pub struct WorkspaceArgs {
    /// Workspace root directory (defaults to walking upward from current directory)
    #[arg(long, env = "FEATURE_MAP_ROOT", global = true)]
    pub root: Option<PathBuf>,

    /// Explicit feature-map directory (e.g. .feature-map)
    #[arg(long, env = "FEATURE_MAP_DIR", global = true)]
    pub map_dir: Option<PathBuf>,

    /// Explicit multi-repo feature-map.yaml config path
    #[arg(long, env = "FEATURE_MAP_CONFIG", global = true)]
    pub config: Option<PathBuf>,
}

impl WorkspaceArgs {
    pub fn resolve(&self) -> Result<Workspace> {
        let start = match &self.root {
            Some(r) => normalize_path(r),
            None => std::env::current_dir().context("failed to read current directory")?,
        };
        Workspace::discover(&start, self.config.as_deref(), self.map_dir.as_deref())
    }
}

pub fn normalize_path(path: &Path) -> PathBuf {
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(path)
    };
    lexical_normalize(&abs)
}

pub fn lexical_normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::Prefix(p) => out.push(p.as_os_str()),
            Component::RootDir => out.push(comp.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                if matches!(out.components().next_back(), Some(Component::Normal(_))) {
                    out.pop();
                }
            }
            Component::Normal(p) => out.push(p),
        }
    }
    out
}

pub fn rel_slash(path: &Path, base: &Path) -> String {
    if let Ok(rel) = path.strip_prefix(base) {
        return rel.to_string_lossy().replace('\\', "/");
    }
    if let (Ok(cp), Ok(cb)) = (fs::canonicalize(path), fs::canonicalize(base)) {
        if let Ok(rel) = cp.strip_prefix(&cb) {
            return rel.to_string_lossy().replace('\\', "/");
        }
    }
    path.to_string_lossy().replace('\\', "/")
}

pub fn read_bounded(path: &Path, limit: u64) -> Option<Vec<u8>> {
    let meta = fs::symlink_metadata(path).ok()?;
    if !meta.file_type().is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .ok()?
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() as u64 <= limit).then_some(bytes)
}

pub fn parse_github_slug(repo_url: &str) -> Option<String> {
    let trimmed = repo_url
        .trim()
        .trim_end_matches('/')
        .trim_end_matches(".git");
    let rest = trimmed
        .strip_prefix("https://github.com/")
        .or_else(|| trimmed.strip_prefix("http://github.com/"))
        .or_else(|| trimmed.strip_prefix("git@github.com:"))
        .or_else(|| trimmed.strip_prefix("ssh://git@github.com/"))?;
    let parts: Vec<&str> = rest.split('/').collect();
    if parts.len() >= 2 && !parts[0].is_empty() && !parts[1].is_empty() {
        Some(format!("{}/{}", parts[0], parts[1]))
    } else {
        None
    }
}

pub fn repo_slug_from_url(url: &str) -> Option<String> {
    let u = url.trim().trim_end_matches('/');
    let last = u.rsplit(['/', ':']).next()?.trim_end_matches(".git").trim();
    if last.is_empty() {
        None
    } else {
        Some(last.to_ascii_lowercase())
    }
}

/// Resolve the `.git` directory for a checkout (following a worktree's `.git`
/// `gitdir:` regular file pointer, never following a `.git` symlink).
/// Returns `(worktree_git_dir, common_git_dir)`.
pub fn resolve_git_dirs(checkout: &Path) -> Option<(PathBuf, PathBuf)> {
    let dot_git = checkout.join(".git");
    let meta = fs::symlink_metadata(&dot_git).ok()?;
    if meta.file_type().is_dir() {
        return Some((dot_git.clone(), dot_git));
    }
    if !meta.file_type().is_file() {
        // Refuse symlinks, FIFOs, sockets, etc.
        return None;
    }
    let bytes = read_bounded(&dot_git, MAX_GIT_FILE_BYTES)?;
    let text = String::from_utf8_lossy(&bytes);
    let raw_gitdir = text
        .lines()
        .next()
        .and_then(|l| l.strip_prefix("gitdir:"))?
        .trim();
    if raw_gitdir.is_empty() {
        return None;
    }
    let wt_git = lexical_normalize(&if Path::new(raw_gitdir).is_absolute() {
        PathBuf::from(raw_gitdir)
    } else {
        checkout.join(raw_gitdir)
    });
    if !wt_git.is_dir() {
        return None;
    }
    let common = if let Some(cd_bytes) = read_bounded(&wt_git.join("commondir"), MAX_GIT_FILE_BYTES)
    {
        let rel = String::from_utf8_lossy(&cd_bytes).trim().to_string();
        if !rel.is_empty() {
            lexical_normalize(&if Path::new(&rel).is_absolute() {
                PathBuf::from(rel)
            } else {
                wt_git.join(rel)
            })
        } else {
            wt_git.clone()
        }
    } else if wt_git
        .parent()
        .and_then(|p| p.file_name())
        .and_then(|s| s.to_str())
        == Some("worktrees")
    {
        wt_git
            .parent()
            .and_then(|p| p.parent())
            .map(Path::to_path_buf)
            .unwrap_or_else(|| wt_git.clone())
    } else {
        wt_git.clone()
    };
    Some((wt_git, common))
}

/// Resolve the main repository root for a checkout or worktree.
pub fn resolve_git_main_root(dir: &Path) -> Option<PathBuf> {
    let checkout = find_git_checkout_ancestor(dir)?;
    let (_, common) = resolve_git_dirs(&checkout)?;
    if common.file_name().and_then(|s| s.to_str()) == Some(".git") {
        common.parent().map(Path::to_path_buf)
    } else {
        Some(checkout)
    }
}

/// Walk upward from `path` (which may be a not-yet-created file) to find the
/// nearest existing directory containing a `.git` file or folder.
pub fn find_git_checkout_ancestor(path: &Path) -> Option<PathBuf> {
    let mut cur = if path.is_dir() {
        path.to_path_buf()
    } else {
        path.parent()?.to_path_buf()
    };
    loop {
        if cur.join(".git").symlink_metadata().is_ok() {
            return Some(cur);
        }
        if !cur.pop() {
            return None;
        }
    }
}

/// Extract `[remote "origin"] url = ...` directly from `.git/config` without
/// spawning a git subprocess.
pub fn git_origin_url(checkout: &Path) -> Option<String> {
    let (_, common) = resolve_git_dirs(checkout)?;
    let bytes = read_bounded(&common.join("config"), MAX_GIT_CONFIG_BYTES)?;
    let text = String::from_utf8_lossy(&bytes);
    let mut in_origin = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_origin = trimmed.eq_ignore_ascii_case("[remote \"origin\"]");
            continue;
        }
        if in_origin {
            if let Some((k, v)) = trimmed.split_once('=') {
                if k.trim().eq_ignore_ascii_case("url") {
                    let val = v.trim();
                    if !val.is_empty() {
                        return Some(val.to_string());
                    }
                }
            }
        }
    }
    None
}

pub fn infer_repo_slug(dir: &Path) -> String {
    if let Some(url) = git_origin_url(dir) {
        if let Some(slug) = repo_slug_from_url(&url) {
            return slug;
        }
    }
    if let Some(main_root) = resolve_git_main_root(dir) {
        if let Some(name) = main_root.file_name().and_then(|s| s.to_str()) {
            let clean = name.trim().to_ascii_lowercase();
            if !clean.is_empty() {
                return clean;
            }
        }
    }
    dir.file_name()
        .and_then(|s| s.to_str())
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "repo".to_string())
}

fn yaml_str<'a>(map: &'a serde_yaml::Mapping, key: &str) -> Option<&'a str> {
    map.get(YamlValue::String(key.to_string()))
        .and_then(YamlValue::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn load_from_config(config_path: &Path, explicit_map_dir: Option<&Path>) -> Result<Workspace> {
    let config_abs = normalize_path(config_path);
    let root = config_abs
        .parent()
        .ok_or_else(|| anyhow::anyhow!("config has no parent directory"))?
        .to_path_buf();
    let raw = fs::read_to_string(&config_abs)
        .with_context(|| format!("failed to read {}", config_abs.display()))?;
    let doc: YamlValue = serde_yaml::from_str(&raw)
        .with_context(|| format!("invalid YAML in {}", config_abs.display()))?;
    let map = doc
        .as_mapping()
        .ok_or_else(|| anyhow::anyhow!("{} must be a YAML mapping", config_abs.display()))?;

    let map_dir = if let Some(explicit) = explicit_map_dir {
        normalize_path(explicit)
    } else if let Some(md) = yaml_str(map, "map_dir") {
        let p = Path::new(md);
        lexical_normalize(&if p.is_absolute() {
            p.to_path_buf()
        } else {
            root.join(p)
        })
    } else if root.join(".feature-map").is_dir() {
        root.join(".feature-map")
    } else if root.join("features").is_dir() {
        root.clone()
    } else {
        root.join(".feature-map")
    };

    let github_org = yaml_str(map, "github_org").map(str::to_string);
    let mut repos: BTreeMap<String, RepoConfig> = BTreeMap::new();

    match map.get(YamlValue::String("repos".into())) {
        Some(YamlValue::Mapping(rmap)) => {
            for (k, v) in rmap {
                let Some(raw_name) = k.as_str() else {
                    continue;
                };
                let name = raw_name.trim().to_ascii_lowercase();
                if name.is_empty() {
                    continue;
                }
                let (path_opt, gh_opt, desc_opt) = match v {
                    YamlValue::String(s) => {
                        let p = Path::new(s.trim());
                        let resolved = lexical_normalize(&if p.is_absolute() {
                            p.to_path_buf()
                        } else {
                            root.join(p)
                        });
                        (Some(resolved), None, None)
                    }
                    YamlValue::Mapping(entry) => {
                        let path_opt = yaml_str(entry, "path").map(|s| {
                            let p = Path::new(s);
                            lexical_normalize(&if p.is_absolute() {
                                p.to_path_buf()
                            } else {
                                root.join(p)
                            })
                        });
                        let gh_opt = yaml_str(entry, "github")
                            .map(str::to_string)
                            .or_else(|| yaml_str(entry, "repo_url").and_then(parse_github_slug));
                        let desc_opt = yaml_str(entry, "description")
                            .or_else(|| yaml_str(entry, "desc"))
                            .map(str::to_string);
                        (path_opt, gh_opt, desc_opt)
                    }
                    _ => (None, None, None),
                };
                let github = gh_opt.or_else(|| {
                    path_opt
                        .as_deref()
                        .and_then(git_origin_url)
                        .and_then(|u| parse_github_slug(&u))
                });
                repos.insert(
                    name.clone(),
                    RepoConfig {
                        name,
                        path: path_opt,
                        github,
                        description: desc_opt,
                    },
                );
            }
        }
        Some(YamlValue::Sequence(rseq)) => {
            for item in rseq {
                match item {
                    YamlValue::String(s) => {
                        let name = s.trim().to_ascii_lowercase();
                        if !name.is_empty() {
                            repos.insert(
                                name.clone(),
                                RepoConfig {
                                    name,
                                    path: None,
                                    github: None,
                                    description: None,
                                },
                            );
                        }
                    }
                    YamlValue::Mapping(entry) => {
                        let Some(raw_name) = yaml_str(entry, "name") else {
                            continue;
                        };
                        let name = raw_name.to_ascii_lowercase();
                        let path_opt = yaml_str(entry, "path").map(|s| {
                            let p = Path::new(s);
                            lexical_normalize(&if p.is_absolute() {
                                p.to_path_buf()
                            } else {
                                root.join(p)
                            })
                        });
                        let gh_opt = yaml_str(entry, "github")
                            .map(str::to_string)
                            .or_else(|| yaml_str(entry, "repo_url").and_then(parse_github_slug));
                        let desc_opt = yaml_str(entry, "description")
                            .or_else(|| yaml_str(entry, "desc"))
                            .map(str::to_string);
                        let github = gh_opt.or_else(|| {
                            path_opt
                                .as_deref()
                                .and_then(git_origin_url)
                                .and_then(|u| parse_github_slug(&u))
                        });
                        repos.insert(
                            name.clone(),
                            RepoConfig {
                                name,
                                path: path_opt,
                                github,
                                description: desc_opt,
                            },
                        );
                    }
                    _ => {}
                }
            }
        }
        _ => {}
    }

    let mut areas: BTreeMap<String, AreaConfig> = BTreeMap::new();
    if let Some(YamlValue::Sequence(aseq)) = map.get(YamlValue::String("areas".into())) {
        for item in aseq {
            if let YamlValue::Mapping(entry) = item {
                let Some(id) = yaml_str(entry, "id").map(str::to_string) else {
                    continue;
                };
                let name = yaml_str(entry, "name")
                    .map(str::to_string)
                    .unwrap_or_else(|| id.clone());
                let description = yaml_str(entry, "description")
                    .or_else(|| yaml_str(entry, "desc"))
                    .map(str::to_string);
                areas.insert(
                    id.clone(),
                    AreaConfig {
                        id,
                        name,
                        description,
                    },
                );
            }
        }
    }

    let mut authors: BTreeMap<String, String> = BTreeMap::new();
    if let Some(YamlValue::Mapping(amap)) = map.get(YamlValue::String("authors".into())) {
        for (k, v) in amap {
            if let (Some(ks), Some(vs)) = (k.as_str(), v.as_str()) {
                let ck = ks.trim().to_ascii_lowercase();
                let cv = vs.trim().to_ascii_lowercase();
                if !ck.is_empty() && !cv.is_empty() {
                    authors.insert(ck, cv);
                }
            }
        }
    }

    let mut config_ignore = Vec::new();
    if let Some(YamlValue::Sequence(seq)) = map.get(YamlValue::String("ignore".into())) {
        for item in seq {
            if let Some(s) = item.as_str() {
                let t = s.trim();
                if !t.is_empty() {
                    config_ignore.push(t.to_string());
                }
            }
        }
    }

    let default_repo = yaml_str(map, "default_repo")
        .map(|s| s.to_ascii_lowercase())
        .or_else(|| {
            if repos.len() == 1 {
                repos.keys().next().cloned()
            } else {
                None
            }
        });

    let workspace_name = map
        .get(YamlValue::String("workspace".into()))
        .and_then(YamlValue::as_mapping)
        .and_then(|wm| yaml_str(wm, "name"))
        .map(str::to_string);

    let title = yaml_str(map, "title")
        .map(str::to_string)
        .or(workspace_name)
        .unwrap_or_else(|| {
            root.file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("Feature Map")
                .to_string()
        });

    let resolve_cfg_path = |raw: &str| -> PathBuf {
        let p = Path::new(raw);
        lexical_normalize(&if p.is_absolute() {
            p.to_path_buf()
        } else {
            root.join(p)
        })
    };
    let paths_map = map
        .get(YamlValue::String("paths".into()))
        .and_then(YamlValue::as_mapping);
    let features_dir = paths_map
        .and_then(|pm| yaml_str(pm, "features"))
        .map(resolve_cfg_path)
        .unwrap_or_else(|| map_dir.join("features"));
    let resources_dir = paths_map
        .and_then(|pm| yaml_str(pm, "resources"))
        .map(resolve_cfg_path)
        .unwrap_or_else(|| map_dir.join("resources"));
    let ignore_file = paths_map
        .and_then(|pm| yaml_str(pm, "ignore"))
        .map(resolve_cfg_path)
        .unwrap_or_else(|| map_dir.join("ignore.yaml"));

    let mode = if repos.len() > 1 || map.contains_key(YamlValue::String("repos".into())) {
        WorkspaceMode::MultiRepo
    } else {
        WorkspaceMode::SingleRepo
    };

    Ok(Workspace {
        mode,
        title,
        features_dir,
        resources_dir,
        index_path: map_dir.join("index.json"),
        state_dir: map_dir.join("state"),
        view_dir: map_dir.join("view"),
        ignore_file,
        root,
        map_dir,
        default_repo,
        github_org,
        repos,
        areas,
        authors,
        config_ignore,
    })
}

fn load_single_repo(root: PathBuf, map_dir: PathBuf) -> Workspace {
    let repo_slug = infer_repo_slug(&root);
    let github = git_origin_url(&root).and_then(|u| parse_github_slug(&u));
    let github_org = github
        .as_deref()
        .and_then(|s| s.split('/').next())
        .map(str::to_string);
    let mut repos = BTreeMap::new();
    repos.insert(
        repo_slug.clone(),
        RepoConfig {
            name: repo_slug.clone(),
            path: Some(root.clone()),
            github,
            description: None,
        },
    );
    let title = root
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(&repo_slug)
        .to_string();

    Workspace {
        mode: WorkspaceMode::SingleRepo,
        title,
        features_dir: map_dir.join("features"),
        resources_dir: map_dir.join("resources"),
        index_path: map_dir.join("index.json"),
        state_dir: map_dir.join("state"),
        view_dir: map_dir.join("view"),
        ignore_file: map_dir.join("ignore.yaml"),
        root,
        map_dir,
        default_repo: Some(repo_slug),
        github_org,
        repos,
        areas: BTreeMap::new(),
        authors: BTreeMap::new(),
        config_ignore: Vec::new(),
    }
}

enum DiscoveredMap {
    Config(PathBuf),
    SingleRepo { root: PathBuf, map_dir: PathBuf },
}

fn walk_up_find(start: &Path) -> Option<DiscoveredMap> {
    let mut cur = if start.is_dir() {
        start.to_path_buf()
    } else {
        start.parent()?.to_path_buf()
    };
    loop {
        let cfg = cur.join("feature-map.yaml");
        if cfg.is_file() {
            return Some(DiscoveredMap::Config(cfg));
        }
        let dot = cur.join(".feature-map");
        if dot.is_dir() {
            return Some(DiscoveredMap::SingleRepo {
                root: cur,
                map_dir: dot,
            });
        }
        if !cur.pop() {
            return None;
        }
    }
}

impl Workspace {
    pub fn discover(
        start: &Path,
        explicit_config: Option<&Path>,
        explicit_map_dir: Option<&Path>,
    ) -> Result<Self> {
        if let Some(cfg) = explicit_config {
            return load_from_config(cfg, explicit_map_dir);
        }
        if let Some(md) = explicit_map_dir {
            let map_abs = normalize_path(md);
            let root = map_abs
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| map_abs.clone());
            let sibling_cfg = root.join("feature-map.yaml");
            if sibling_cfg.is_file() {
                return load_from_config(&sibling_cfg, Some(&map_abs));
            }
            return Ok(load_single_repo(root, map_abs));
        }

        let start_norm = normalize_path(start);
        if let Some(found) = walk_up_find(&start_norm) {
            return match found {
                DiscoveredMap::Config(cfg) => load_from_config(&cfg, None),
                DiscoveredMap::SingleRepo { root, map_dir } => Ok(load_single_repo(root, map_dir)),
            };
        }

        // If started inside a git worktree outside the main repo tree, check
        // the main repo root and its ancestors.
        if let Some(main_root) = resolve_git_main_root(&start_norm) {
            if main_root != start_norm {
                if let Some(found) = walk_up_find(&main_root) {
                    return match found {
                        DiscoveredMap::Config(cfg) => load_from_config(&cfg, None),
                        DiscoveredMap::SingleRepo { root, map_dir } => {
                            Ok(load_single_repo(root, map_dir))
                        }
                    };
                }
            }
        }

        bail!(
            "no feature map found from {} (run `feature-map init`, or pass --root / --map-dir / --config)",
            start_norm.display()
        )
    }

    pub fn workspace_hash(&self) -> String {
        let canonical = fs::canonicalize(&self.map_dir).unwrap_or_else(|_| self.map_dir.clone());
        let mut h = Sha256::new();
        h.update(canonical.to_string_lossy().as_bytes());
        let hex = format!("{:x}", h.finalize());
        hex[..16].to_string()
    }

    pub fn default_repo_or(&self, fallback: &str) -> String {
        self.default_repo
            .clone()
            .unwrap_or_else(|| fallback.to_ascii_lowercase())
    }

    pub fn repo_checkout(&self, repo: &str) -> Option<PathBuf> {
        let want = repo.trim().to_ascii_lowercase();
        if let Some(cfg) = self.repos.get(&want) {
            if let Some(p) = &cfg.path {
                if p.exists() {
                    return Some(p.clone());
                }
            }
        }
        if self.mode == WorkspaceMode::SingleRepo {
            if let Some(def) = &self.default_repo {
                if def == &want && self.root.exists() {
                    return Some(self.root.clone());
                }
            }
        }
        None
    }

    pub fn github_slugs(
        &self,
        org_override: Option<&str>,
    ) -> (BTreeMap<String, String>, Option<String>) {
        let mut slugs = BTreeMap::new();
        let mut inferred_org = org_override
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .or_else(|| self.github_org.clone());

        for (name, cfg) in &self.repos {
            let slug = cfg.github.clone().or_else(|| {
                cfg.path
                    .as_deref()
                    .and_then(git_origin_url)
                    .and_then(|u| parse_github_slug(&u))
            });
            if let Some(s) = slug {
                if inferred_org.is_none() {
                    inferred_org = s.split('/').next().map(str::to_string);
                }
                slugs.insert(name.clone(), s);
            }
        }
        (slugs, inferred_org)
    }

    pub fn slug_for(
        &self,
        repo: &str,
        slugs: &BTreeMap<String, String>,
        org: Option<&str>,
    ) -> Option<String> {
        let key = repo.trim().to_ascii_lowercase();
        if let Some(s) = slugs.get(&key) {
            return Some(s.clone());
        }
        org.map(str::trim)
            .filter(|o| !o.is_empty())
            .map(|o| format!("{o}/{key}"))
    }

    /// Resolve a filesystem path (including paths inside git worktrees or
    /// not-yet-created files) to `(repo_slug, path_relative_to_repo_root)`.
    pub fn resolve_file_to_repo(&self, raw_path: &Path) -> Option<(String, String)> {
        let norm = normalize_path(raw_path);
        let canon_or_norm = canonicalize_existing_prefix(&norm);

        // 1. Direct match against configured repo checkouts (longest root wins).
        let mut best: Option<(usize, String, String)> = None;
        for (name, cfg) in &self.repos {
            let Some(rp) = &cfg.path else { continue };
            let r_norm = lexical_normalize(rp);
            let r_canon = canonicalize_existing_prefix(&r_norm);
            for (cand_file, cand_root) in [(&norm, &r_norm), (&canon_or_norm, &r_canon)] {
                if let Ok(rel) = cand_file.strip_prefix(cand_root) {
                    let rel_s = rel.to_string_lossy().replace('\\', "/");
                    if rel_s.is_empty() {
                        continue;
                    }
                    let root_len = cand_root.as_os_str().len();
                    if best.as_ref().is_none_or(|b| root_len > b.0) {
                        best = Some((root_len, name.clone(), rel_s));
                    }
                }
            }
        }
        if let Some((_, repo, rel)) = best {
            return Some((repo, rel));
        }

        // 2. Git worktree or standalone checkout ancestor lookup (follows
        //    `.git` `gitdir:` pointer safely without following symlinks).
        let checkout = find_git_checkout_ancestor(&norm)
            .or_else(|| find_git_checkout_ancestor(&canon_or_norm))?;
        let checkout_canon = canonicalize_existing_prefix(&checkout);
        let rel = norm
            .strip_prefix(&checkout)
            .or_else(|_| canon_or_norm.strip_prefix(&checkout_canon))
            .ok()?;
        let rel_s = rel.to_string_lossy().replace('\\', "/");
        if rel_s.is_empty() {
            return None;
        }

        if let Some(main_root) = resolve_git_main_root(&checkout) {
            let main_canon = canonicalize_existing_prefix(&main_root);
            for (name, cfg) in &self.repos {
                if let Some(rp) = &cfg.path {
                    let r_canon = canonicalize_existing_prefix(&lexical_normalize(rp));
                    if r_canon == main_canon {
                        return Some((name.clone(), rel_s));
                    }
                }
            }
        }

        let slug = infer_repo_slug(&checkout);
        Some((slug, rel_s))
    }

    /// Resolve a path pointing to a feature record `<features_dir>/<area>/<id>.md`
    /// and return its feature id (`<id>`).
    pub fn feature_id_from_record_path(&self, raw_path: &Path) -> Option<String> {
        let norm = normalize_path(raw_path);
        let canon_file = canonicalize_existing_prefix(&norm);
        let feat_canon = canonicalize_existing_prefix(&self.features_dir);
        let rel = canon_file.strip_prefix(&feat_canon).ok()?;
        let parts: Vec<&str> = rel
            .components()
            .filter_map(|c| match c {
                Component::Normal(s) => s.to_str(),
                _ => None,
            })
            .collect();
        if parts.len() == 2 && parts[1].ends_with(".md") {
            let stem = parts[1].strip_suffix(".md")?;
            if stem.contains('.') {
                return Some(stem.to_string());
            }
        }
        None
    }
}

/// Canonicalize the longest existing ancestor of `path`, then re-attach the
/// remaining non-existent tail components. Works cleanly on macOS `/var` ->
/// `/private/var` even for files that do not exist yet.
pub fn canonicalize_existing_prefix(path: &Path) -> PathBuf {
    let mut existing = path.to_path_buf();
    let mut tail = Vec::new();
    while !existing.exists() {
        let Some(name) = existing.file_name().map(|s| s.to_os_string()) else {
            return path.to_path_buf();
        };
        tail.push(name);
        if !existing.pop() {
            return path.to_path_buf();
        }
    }
    let mut out = fs::canonicalize(&existing).unwrap_or(existing);
    for part in tail.into_iter().rev() {
        out.push(part);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_github_urls() {
        assert_eq!(
            parse_github_slug("https://github.com/acme/web-app.git"),
            Some("acme/web-app".to_string())
        );
        assert_eq!(
            parse_github_slug("git@github.com:acme/billing-api.git"),
            Some("acme/billing-api".to_string())
        );
        assert_eq!(
            parse_github_slug("ssh://git@github.com/acme/core/"),
            Some("acme/core".to_string())
        );
        assert_eq!(parse_github_slug("https://gitlab.com/acme/foo"), None);
    }

    #[test]
    fn discovers_single_repo_walking_upward() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("my-app");
        let nested = root.join("src/features/auth");
        fs::create_dir_all(&nested).unwrap();
        fs::create_dir_all(root.join(".feature-map/features")).unwrap();
        let ws = Workspace::discover(&nested, None, None).unwrap();
        assert_eq!(ws.mode, WorkspaceMode::SingleRepo);
        assert_eq!(ws.default_repo.as_deref(), Some("my-app"));
        assert_eq!(ws.map_dir, root.join(".feature-map"));
    }

    #[test]
    fn discovers_multi_repo_and_resolves_git_worktree() {
        let tmp = tempfile::tempdir().unwrap();
        let ws_root = tmp.path().join("platform");
        let web_repo = ws_root.join("repos/web");
        fs::create_dir_all(web_repo.join(".git/worktrees/feat-wt")).unwrap();
        fs::create_dir_all(ws_root.join(".feature-map/features")).unwrap();
        fs::write(
            ws_root.join("feature-map.yaml"),
            "title: Platform\ngithub_org: acme\nrepos:\n  web: ./repos/web\n  api:\n    path: ./repos/api\n    github: acme/api-srv\n",
        )
        .unwrap();

        let wt_dir = tmp.path().join("ext-worktrees/my-wt");
        fs::create_dir_all(wt_dir.join("src/auth")).unwrap();
        let gitdir_target = web_repo.join(".git/worktrees/feat-wt");
        fs::write(
            wt_dir.join(".git"),
            format!("gitdir: {}\n", gitdir_target.display()),
        )
        .unwrap();
        fs::write(gitdir_target.join("commondir"), "../..\n").unwrap();

        let ws = Workspace::discover(&ws_root, None, None).unwrap();
        assert_eq!(ws.mode, WorkspaceMode::MultiRepo);
        let resolved = ws
            .resolve_file_to_repo(&wt_dir.join("src/auth/login.ts"))
            .expect("worktree resolves to web repo");
        assert_eq!(
            resolved,
            ("web".to_string(), "src/auth/login.ts".to_string())
        );
    }
}
