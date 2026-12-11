use crate::graph::load_graph;
use crate::records::atomic_write;
use crate::workspace::{normalize_path, Workspace, WorkspaceArgs};
use anyhow::{bail, Result};
use clap::Args;
use serde_json::{json, Value as JsonValue};
use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use tiny_http::{Header, Method, Request, Response, Server, StatusCode};

const ASSET_INDEX_HTML: &[u8] = include_bytes!("../../assets/view/index.html");
const ASSET_APP_JS: &[u8] = include_bytes!("../../assets/view/app.js");
const ASSET_APP_CSS: &[u8] = include_bytes!("../../assets/view/app.css");
const ASSET_SIGMA_JS: &[u8] = include_bytes!("../../assets/view/vendor/sigma-3.0.0.min.js");
const ASSET_GRAPHOLOGY_JS: &[u8] =
    include_bytes!("../../assets/view/vendor/graphology-0.25.4.umd.min.js");
const ASSET_GRAPHOLOGY_LIB_JS: &[u8] =
    include_bytes!("../../assets/view/vendor/graphology-library-0.8.0.min.js");
const ASSET_FONT_GEIST: &[u8] = include_bytes!("../../assets/view/fonts/geist-variable.woff2");
const ASSET_FONT_FRAUNCES_NORM: &[u8] =
    include_bytes!("../../assets/view/fonts/fraunces-normal-100-900.woff2");
const ASSET_FONT_FRAUNCES_ITAL: &[u8] =
    include_bytes!("../../assets/view/fonts/fraunces-italic-100-900.woff2");

#[derive(Debug, Args)]
pub struct ViewArgs {
    #[command(flatten)]
    pub workspace: WorkspaceArgs,

    /// TCP port on 127.0.0.1 (0 picks an OS ephemeral port; non-zero tries port..port+20)
    #[arg(long, default_value_t = 8790)]
    pub port: u16,

    /// Open the viewer in the default browser after binding
    #[arg(long)]
    pub open: bool,

    /// Preview an alternate features directory (disables writing positions.json)
    #[arg(long)]
    pub features_dir: Option<PathBuf>,

    /// Optional custom page title
    #[arg(long)]
    pub title: Option<String>,
}

pub fn build_graph_payload(
    ws: &Workspace,
    features_dir: Option<&Path>,
    title_override: Option<&str>,
) -> Result<JsonValue> {
    let loaded = load_graph(ws, features_dir);

    let out_nodes: Vec<JsonValue> = loaded
        .nodes
        .values()
        .map(serde_json::to_value)
        .collect::<std::result::Result<Vec<_>, _>>()?;

    let (positions, neighborhoods) = match fs::read_to_string(ws.view_dir.join("positions.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<JsonValue>(&s).ok())
    {
        Some(saved) => (
            saved.get("positions").cloned().unwrap_or_else(|| json!({})),
            saved
                .get("neighborhoods")
                .cloned()
                .unwrap_or_else(|| json!({})),
        ),
        None => (json!({}), json!({})),
    };

    let title = title_override
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(ws.title.as_str());

    Ok(json!({
        "meta": {
            "title": title,
            "mode": ws.mode.as_str(),
            "version": env!("CARGO_PKG_VERSION"),
        },
        "nodes": out_nodes,
        "edges": loaded.edges,
        "areas": loaded.areas,
        "stats": loaded.stats,
        "positions": positions,
        "neighborhoods": neighborhoods,
        "problems": loaded.problems,
        "dangling": loaded.dangling.len(),
    }))
}

pub fn save_positions(view_dir: &Path, body: &[u8], read_only: bool) -> Result<usize> {
    let data: JsonValue = serde_json::from_slice(body)?;
    if read_only {
        return Ok(0);
    }
    let Some(pos) = data.get("positions").and_then(|v| v.as_object()) else {
        bail!("positions must be a map of id to [x, y]");
    };
    if pos.is_empty() || pos.len() > 20_000 {
        bail!("positions must be a map of id to [x, y]");
    }
    let mut clean: BTreeMap<String, [f64; 2]> = BTreeMap::new();
    for (k, v) in pos {
        let Some(arr) = v.as_array() else {
            bail!("bad position for {}", &k[..k.len().min(80)]);
        };
        if arr.len() != 2 {
            bail!("bad position for {}", &k[..k.len().min(80)]);
        }
        let (Some(x), Some(y)) = (arr[0].as_f64(), arr[1].as_f64()) else {
            bail!("bad position for {}", &k[..k.len().min(80)]);
        };
        if !x.is_finite() || !y.is_finite() {
            bail!("bad position for {}", &k[..k.len().min(80)]);
        }
        clean.insert(
            k.clone(),
            [(x * 1000.0).round() / 1000.0, (y * 1000.0).round() / 1000.0],
        );
    }
    let mut hoods: BTreeMap<String, String> = BTreeMap::new();
    if let Some(hobj) = data.get("neighborhoods").and_then(|v| v.as_object()) {
        if hobj.len() < 20_000 {
            for (k, v) in hobj {
                let s = v.as_str().unwrap_or("").chars().take(120).collect();
                hoods.insert(k.clone(), s);
            }
        }
    }
    let payload = json!({
        "note": "Layout cache only: node coordinates and groupings. Safe to delete; the viewer will re-layout automatically.",
        "positions": clean,
        "neighborhoods": hoods,
    });
    fs::create_dir_all(view_dir)?;
    atomic_write(
        &view_dir.join("positions.json"),
        serde_json::to_string(&payload)?.as_bytes(),
    )?;
    Ok(clean.len())
}

fn header_value<'a>(req: &'a Request, name: &str) -> Option<&'a str> {
    req.headers()
        .iter()
        .find(|h| h.field.as_str().as_str().eq_ignore_ascii_case(name))
        .map(|h| h.value.as_str())
}

fn is_local_host(req: &Request) -> bool {
    let host = header_value(req, "Host")
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("");
    matches!(host, "127.0.0.1" | "localhost")
}

fn respond(req: Request, status: u16, body: Vec<u8>, content_type: &str) {
    let ct = Header::from_bytes(&b"Content-Type"[..], content_type.as_bytes()).unwrap();
    let cc = Header::from_bytes(&b"Cache-Control"[..], &b"no-store"[..]).unwrap();
    let resp = Response::from_data(body)
        .with_status_code(StatusCode(status))
        .with_header(ct)
        .with_header(cc);
    let _ = req.respond(resp);
}

fn content_type_for(name: &str) -> &'static str {
    if name.ends_with(".html") {
        "text/html; charset=utf-8"
    } else if name.ends_with(".js") {
        "text/javascript; charset=utf-8"
    } else if name.ends_with(".css") {
        "text/css; charset=utf-8"
    } else if name.ends_with(".json") {
        "application/json"
    } else if name.ends_with(".woff2") {
        "font/woff2"
    } else if name.ends_with(".woff") {
        "font/woff"
    } else if name.ends_with(".ttf") {
        "font/ttf"
    } else if name.ends_with(".txt") {
        "text/plain; charset=utf-8"
    } else {
        "application/octet-stream"
    }
}

fn embedded_asset(path: &str) -> Option<(&'static [u8], &'static str)> {
    match path {
        "/" => Some((ASSET_INDEX_HTML, "text/html; charset=utf-8")),
        "/app.js" => Some((ASSET_APP_JS, "text/javascript; charset=utf-8")),
        "/app.css" => Some((ASSET_APP_CSS, "text/css; charset=utf-8")),
        "/vendor/sigma-3.0.0.min.js" => Some((ASSET_SIGMA_JS, "text/javascript; charset=utf-8")),
        "/vendor/graphology-0.25.4.umd.min.js" => {
            Some((ASSET_GRAPHOLOGY_JS, "text/javascript; charset=utf-8"))
        }
        "/vendor/graphology-library-0.8.0.min.js" => {
            Some((ASSET_GRAPHOLOGY_LIB_JS, "text/javascript; charset=utf-8"))
        }
        "/fonts/geist-variable.woff2" => Some((ASSET_FONT_GEIST, "font/woff2")),
        "/fonts/fraunces-normal-100-900.woff2" => Some((ASSET_FONT_FRAUNCES_NORM, "font/woff2")),
        "/fonts/fraunces-italic-100-900.woff2" => Some((ASSET_FONT_FRAUNCES_ITAL, "font/woff2")),
        _ => None,
    }
}

fn inject_title(bytes: Vec<u8>, title: Option<&str>) -> Vec<u8> {
    let Some(t) = title.map(str::trim).filter(|s| !s.is_empty()) else {
        return bytes;
    };
    let Ok(html) = String::from_utf8(bytes.clone()) else {
        return bytes;
    };
    if let (Some(a), Some(b)) = (html.find("<title>"), html.find("</title>")) {
        let escaped = t
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        return format!("{}{}{}", &html[..a + 7], escaped, &html[b..]).into_bytes();
    }
    bytes
}

pub fn bind_local_server(port: u16) -> Result<(Server, u16)> {
    if port == 0 {
        let srv = Server::http(("127.0.0.1", 0))
            .map_err(|e| anyhow::anyhow!("failed to bind 127.0.0.1:0: {e}"))?;
        let bound = srv
            .server_addr()
            .to_ip()
            .map(|a| a.port())
            .ok_or_else(|| anyhow::anyhow!("could not determine bound port"))?;
        return Ok((srv, bound));
    }
    for p in port..port.saturating_add(20) {
        if let Ok(srv) = Server::http(("127.0.0.1", p)) {
            return Ok((srv, p));
        }
    }
    bail!("no free port from {} to {}", port, port.saturating_add(19))
}

pub fn handle_request(
    mut req: Request,
    ws: &Workspace,
    features_dir: Option<&Path>,
    title: Option<&str>,
) {
    if !is_local_host(&req) {
        respond(req, 403, b"local only".to_vec(), "text/plain");
        return;
    }
    let url_path = req.url().split('?').next().unwrap_or("/").to_string();

    match req.method() {
        Method::Get => {
            if url_path == "/api/graph" {
                match build_graph_payload(ws, features_dir, title) {
                    Ok(payload) => {
                        let body = serde_json::to_vec(&payload).unwrap_or_default();
                        respond(req, 200, body, "application/json");
                    }
                    Err(e) => {
                        let body = serde_json::to_vec(&json!({"error": e.to_string()}))
                            .unwrap_or_default();
                        respond(req, 500, body, "application/json");
                    }
                }
                return;
            }

            let disk_candidate: Option<PathBuf> = match url_path.as_str() {
                "/" => Some(ws.view_dir.join("index.html")),
                "/app.js" => Some(ws.view_dir.join("app.js")),
                "/app.css" => Some(ws.view_dir.join("app.css")),
                p if p.starts_with("/vendor/") => {
                    let name = Path::new(p)
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("");
                    if !name.is_empty() && !name.starts_with('.') {
                        Some(ws.view_dir.join("vendor").join(name))
                    } else {
                        None
                    }
                }
                p if p.starts_with("/fonts/") => {
                    let name = Path::new(p)
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("");
                    if !name.is_empty() && !name.starts_with('.') {
                        Some(ws.view_dir.join("fonts").join(name))
                    } else {
                        None
                    }
                }
                _ => None,
            };

            if let Some(dp) = disk_candidate {
                if let Ok(mut bytes) = fs::read(&dp) {
                    let ct = content_type_for(&dp.to_string_lossy());
                    if url_path == "/" {
                        bytes = inject_title(bytes, title);
                    }
                    respond(req, 200, bytes, ct);
                    return;
                }
            }

            if let Some((bytes, ct)) = embedded_asset(&url_path) {
                let mut data = bytes.to_vec();
                if url_path == "/" {
                    data = inject_title(data, title);
                }
                respond(req, 200, data, ct);
            } else {
                respond(req, 404, b"not found".to_vec(), "text/plain");
            }
        }
        Method::Post => {
            if let Some(origin) = header_value(&req, "Origin") {
                let ohost = origin
                    .split("//")
                    .last()
                    .unwrap_or("")
                    .split(':')
                    .next()
                    .unwrap_or("");
                if !matches!(ohost, "127.0.0.1" | "localhost") {
                    respond(req, 403, b"local only".to_vec(), "text/plain");
                    return;
                }
            }
            if url_path != "/api/positions" {
                respond(req, 404, b"not found".to_vec(), "text/plain");
                return;
            }
            let mut body = Vec::new();
            let mut reader = req.as_reader().take(4_000_001);
            if reader.read_to_end(&mut body).is_err() || body.is_empty() || body.len() > 4_000_000 {
                respond(
                    req,
                    400,
                    serde_json::to_vec(&json!({"error": "bad length"})).unwrap_or_default(),
                    "application/json",
                );
                return;
            }
            match save_positions(&ws.view_dir, &body, features_dir.is_some()) {
                Ok(saved) => {
                    respond(
                        req,
                        200,
                        serde_json::to_vec(&json!({"saved": saved})).unwrap_or_default(),
                        "application/json",
                    );
                }
                Err(e) => {
                    respond(
                        req,
                        400,
                        serde_json::to_vec(&json!({"error": e.to_string()})).unwrap_or_default(),
                        "application/json",
                    );
                }
            }
        }
        _ => {
            respond(req, 405, b"method not allowed".to_vec(), "text/plain");
        }
    }
}

fn open_browser(url: &str) {
    #[cfg(target_os = "macos")]
    let _ = Command::new("open")
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    #[cfg(target_os = "linux")]
    let _ = Command::new("xdg-open")
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    #[cfg(target_os = "windows")]
    let _ = Command::new("cmd")
        .args(["/C", "start", "", url])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

pub fn run(args: ViewArgs) -> Result<i32> {
    let ws = args.workspace.resolve()?;
    let features_dir = args.features_dir.as_ref().map(|p| normalize_path(p));
    if let Some(fd) = &features_dir {
        if !fd.is_dir() {
            bail!("--features-dir is not a folder: {}", fd.display());
        }
    }

    let (server, bound_port) = bind_local_server(args.port)?;
    let url = format!("http://127.0.0.1:{}/", bound_port);
    println!("feature-map view: {}", url);
    let _ = std::io::stdout().flush();

    if args.open {
        open_browser(&url);
    }

    for req in server.incoming_requests() {
        handle_request(req, &ws, features_dir.as_deref(), args.title.as_deref());
    }
    Ok(0)
}
