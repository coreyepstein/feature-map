use feature_map::commands::view::{bind_local_server, build_graph_payload, handle_request};
use feature_map::workspace::Workspace;
use serde_json::{json, Value};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::process::{Command, Stdio};
use std::thread;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_feature-map")
}

fn make_workspace(base: &std::path::Path) -> std::path::PathBuf {
    let repo = base.join("mcp-view-app");
    fs::create_dir_all(repo.join("src/auth")).unwrap();
    fs::create_dir_all(repo.join("src/billing")).unwrap();
    fs::write(repo.join("src/auth/login.rs"), "pub fn login() {}\n").unwrap();
    fs::write(repo.join("src/billing/pay.rs"), "pub fn pay() {}\n").unwrap();
    fs::create_dir_all(repo.join(".feature-map/features/auth")).unwrap();
    fs::create_dir_all(repo.join(".feature-map/features/billing")).unwrap();
    fs::create_dir_all(repo.join(".feature-map/resources")).unwrap();

    fs::write(
        repo.join(".feature-map/resources/postgres-main.yaml"),
        "id: postgres-main\nname: Primary Postgres\nkind: database\nrepo: mcp-view-app\ndesc: Core relational store.\n",
    )
    .unwrap();
    fs::write(
        repo.join(".feature-map/features/auth/auth.login.md"),
        r#"---
id: auth.login
name: User login
area: auth
status: unverified
owner: alice
primary_repo: mcp-view-app
repos:
  - mcp-view-app
paths:
  - repo: mcp-view-app
    prefix: "src/auth/"
checks:
  - name: "auth e2e"
    run: "cargo test --test auth"
runs_on:
  - postgres-main
depends_on: []
---

# User login

Handles authentication.
"#,
    )
    .unwrap();
    fs::write(
        repo.join(".feature-map/features/billing/billing.pay.md"),
        r#"---
id: billing.pay
name: Checkout payments
area: billing
status: unverified
owner: bob
primary_repo: mcp-view-app
repos:
  - mcp-view-app
paths:
  - repo: mcp-view-app
    prefix: "src/billing/"
shared_paths:
  - repo: mcp-view-app
    prefix: "src/auth/"
checks: none
depends_on:
  - auth.login
---

# Checkout payments

Processes payments.
"#,
    )
    .unwrap();

    let st = Command::new("git")
        .arg("-C")
        .arg(&repo)
        .args(["init", "-b", "main"])
        .status()
        .unwrap();
    assert!(st.success());
    let st = Command::new("git")
        .arg("-C")
        .arg(&repo)
        .args(["add", "."])
        .status()
        .unwrap();
    assert!(st.success());
    let st = Command::new("git")
        .arg("-C")
        .arg(&repo)
        .args(["commit", "-m", "init"])
        .env("GIT_AUTHOR_NAME", "Alice")
        .env("GIT_AUTHOR_EMAIL", "alice@example.com")
        .env("GIT_COMMITTER_NAME", "Alice")
        .env("GIT_COMMITTER_EMAIL", "alice@example.com")
        .status()
        .unwrap();
    assert!(st.success());
    let st = Command::new(bin())
        .current_dir(&repo)
        .arg("index")
        .status()
        .unwrap();
    assert!(st.success());
    repo
}

#[test]
fn scenario_11_mcp_stdio_jsonrpc_end_to_end() {
    let tmp = tempfile::tempdir().unwrap();
    let repo = make_workspace(tmp.path());

    let mut child = Command::new(bin())
        .current_dir(&repo)
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn feature-map mcp");

    let mut stdin = child.stdin.take().unwrap();
    let mut reader = BufReader::new(child.stdout.take().unwrap());

    fn send_rpc<W: Write, R: BufRead>(w: &mut W, r: &mut R, req: Value) -> Value {
        writeln!(w, "{}", req).unwrap();
        w.flush().unwrap();
        let mut line = String::new();
        r.read_line(&mut line).unwrap();
        serde_json::from_str(&line).expect("valid JSON-RPC response")
    }

    // 1. initialize
    let init = send_rpc(
        &mut stdin,
        &mut reader,
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
    );
    assert_eq!(init["result"]["serverInfo"]["name"], "feature-map");

    // 2. notifications/initialized (no response expected)
    writeln!(
        stdin,
        "{}",
        json!({"jsonrpc":"2.0","method":"notifications/initialized"})
    )
    .unwrap();
    stdin.flush().unwrap();

    // 3. tools/list -> all 8 tools
    let tools = send_rpc(
        &mut stdin,
        &mut reader,
        json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
    );
    let names: Vec<&str> = tools["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    assert_eq!(names.len(), 8);
    for expected in [
        "feature_map_search",
        "feature_map_which",
        "feature_map_get",
        "feature_map_health",
        "feature_map_validate",
        "feature_map_annotate",
        "feature_map_record_check",
        "feature_map_audit",
    ] {
        assert!(names.contains(&expected), "missing tool {expected}");
    }

    // 4. feature_map_which
    let which = send_rpc(
        &mut stdin,
        &mut reader,
        json!({
            "jsonrpc":"2.0","id":3,"method":"tools/call",
            "params":{"name":"feature_map_which","arguments":{"path":"src/auth/login.rs"}}
        }),
    );
    assert_eq!(which["result"]["isError"], false);
    assert!(which["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("auth.login"));

    // 5. feature_map_search
    let search = send_rpc(
        &mut stdin,
        &mut reader,
        json!({
            "jsonrpc":"2.0","id":4,"method":"tools/call",
            "params":{"name":"feature_map_search","arguments":{"query":"payments"}}
        }),
    );
    assert!(search["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("billing.pay"));

    // 6. feature_map_record_check + feature_map_annotate
    let rc = send_rpc(
        &mut stdin,
        &mut reader,
        json!({
            "jsonrpc":"2.0","id":5,"method":"tools/call",
            "params":{"name":"feature_map_record_check","arguments":{
                "id":"auth.login","check_name":"auth e2e","result":"pass","by":"mcp-test","reindex":true
            }}
        }),
    );
    assert_eq!(rc["result"]["isError"], false);
    assert!(rc["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("\"status_after\": \"live\""));

    let ann = send_rpc(
        &mut stdin,
        &mut reader,
        json!({
            "jsonrpc":"2.0","id":6,"method":"tools/call",
            "params":{"name":"feature_map_annotate","arguments":{
                "id":"billing.pay","notes":["MCP annotated note."],"reindex":true
            }}
        }),
    );
    assert_eq!(ann["result"]["isError"], false);

    // 7. feature_map_health, feature_map_validate, feature_map_audit, feature_map_get
    let health = send_rpc(
        &mut stdin,
        &mut reader,
        json!({"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"feature_map_health","arguments":{}}}),
    );
    assert!(health["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("\"pass\": 1"));

    let val = send_rpc(
        &mut stdin,
        &mut reader,
        json!({"jsonrpc":"2.0","id":8,"method":"tools/call","params":{"name":"feature_map_validate","arguments":{}}}),
    );
    assert!(val["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("\"ok\": true"));

    let audit = send_rpc(
        &mut stdin,
        &mut reader,
        json!({"jsonrpc":"2.0","id":9,"method":"tools/call","params":{"name":"feature_map_audit","arguments":{"paths":true}}}),
    );
    assert!(audit["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("\"missing_paths\": 0"));

    let get = send_rpc(
        &mut stdin,
        &mut reader,
        json!({"jsonrpc":"2.0","id":10,"method":"tools/call","params":{"name":"feature_map_get","arguments":{"id":"billing.pay"}}}),
    );
    assert!(get["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("MCP annotated note."));

    // 8. resources/list & resources/read
    let rlist = send_rpc(
        &mut stdin,
        &mut reader,
        json!({"jsonrpc":"2.0","id":11,"method":"resources/list"}),
    );
    let uris: Vec<&str> = rlist["result"]["resources"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|r| r["uri"].as_str())
        .collect();
    assert!(uris.contains(&"feature-map://index"));
    assert!(uris.contains(&"feature-map://feature/auth.login"));

    let rread = send_rpc(
        &mut stdin,
        &mut reader,
        json!({"jsonrpc":"2.0","id":12,"method":"resources/read","params":{"uri":"feature-map://index"}}),
    );
    assert!(rread["result"]["contents"][0]["text"]
        .as_str()
        .unwrap()
        .contains("feature-map-index.v1"));

    drop(stdin);
    let status = child.wait().unwrap();
    assert!(status.success());
}

fn http_raw(port: u16, raw_request: &str) -> (u16, Vec<u8>) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    stream.write_all(raw_request.as_bytes()).unwrap();
    stream.flush().unwrap();
    let mut buf = Vec::new();
    stream.read_to_end(&mut buf).unwrap();
    let sep = buf
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .unwrap_or(buf.len());
    let head = String::from_utf8_lossy(&buf[..sep]);
    let status_line = head.lines().next().unwrap_or("");
    let code: u16 = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let raw_body = if sep + 4 <= buf.len() {
        &buf[sep + 4..]
    } else {
        &[]
    };
    let is_chunked = head
        .to_ascii_lowercase()
        .contains("transfer-encoding: chunked");
    let body = if is_chunked {
        let mut decoded = Vec::new();
        let mut cursor = raw_body;
        while let Some(pos) = cursor.windows(2).position(|w| w == b"\r\n") {
            let size_hex = String::from_utf8_lossy(&cursor[..pos]);
            let size = usize::from_str_radix(size_hex.trim(), 16).unwrap_or(0);
            cursor = &cursor[pos + 2..];
            if size == 0 || cursor.len() < size {
                break;
            }
            decoded.extend_from_slice(&cursor[..size]);
            cursor = &cursor[size.min(cursor.len())..];
            if cursor.starts_with(b"\r\n") {
                cursor = &cursor[2..];
            }
        }
        decoded
    } else {
        raw_body.to_vec()
    };
    (code, body)
}

#[test]
fn scenario_12_view_http_server_schema_and_host_origin_guards() {
    let tmp = tempfile::tempdir().unwrap();
    let repo = make_workspace(tmp.path());
    let ws = Workspace::discover(&repo, None, None).unwrap();

    let (server, port) = bind_local_server(0).unwrap();
    assert!(port > 0);

    let ws_bg = ws.clone();
    let handle = thread::spawn(move || {
        for _ in 0..8 {
            if let Ok(req) = server.recv() {
                handle_request(req, &ws_bg, None, Some("Custom Map Title"));
            }
        }
    });

    // 1. GET / returns HTML with custom title
    let (code, html_bytes) = http_raw(
        port,
        &format!("GET / HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"),
    );
    assert_eq!(code, 200);
    let html = String::from_utf8(html_bytes).unwrap();
    assert!(html.contains("<title>Custom Map Title</title>"));

    // 2. GET /vendor/sigma-3.0.0.min.js & /fonts/geist-variable.woff2
    let (code, sigma_bytes) = http_raw(
        port,
        &format!("GET /vendor/sigma-3.0.0.min.js HTTP/1.1\r\nHost: localhost:{port}\r\nConnection: close\r\n\r\n"),
    );
    assert_eq!(code, 200);
    assert!(sigma_bytes.len() > 10_000);
    let (code, font_bytes) = http_raw(
        port,
        &format!("GET /fonts/geist-variable.woff2 HTTP/1.1\r\nHost: localhost:{port}\r\nConnection: close\r\n\r\n"),
    );
    assert_eq!(code, 200);
    assert_eq!(&font_bytes[..4], b"wOF2");

    // 3. GET /api/graph verifies exact schema (nodes, edges, areas, stats, meta)
    let (code, body_bytes) = http_raw(
        port,
        &format!("GET /api/graph HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"),
    );
    assert_eq!(code, 200);
    let graph: Value = serde_json::from_slice(&body_bytes).unwrap();
    assert_eq!(graph["meta"]["title"], "Custom Map Title");
    assert_eq!(graph["meta"]["mode"], "single-repo");
    assert_eq!(graph["meta"]["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(graph["stats"]["features"], 2);
    assert_eq!(graph["stats"]["resources"], 1);
    assert_eq!(graph["stats"]["repos"], 1);

    let edge_kinds: Vec<&str> = graph["edges"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|e| e["kind"].as_str())
        .collect();
    assert!(edge_kinds.contains(&"depends_on"));
    assert!(edge_kinds.contains(&"runs_on"));
    assert!(edge_kinds.contains(&"in_repo"));
    assert!(edge_kinds.contains(&"shared_path"));
    assert_eq!(graph["areas"].as_array().unwrap().len(), 2);

    // 4. Host header guard returns 403 for non-localhost Host (DNS rebinding defense)
    let (code, _) = http_raw(
        port,
        "GET /api/graph HTTP/1.1\r\nHost: evil.example.com\r\nConnection: close\r\n\r\n",
    );
    assert_eq!(code, 403);

    // 5. POST /api/positions persists coordinates
    let pos_body =
        r#"{"positions":{"auth.login":[1.5,-2.25]},"neighborhoods":{"auth.login":"auth"}}"#;
    let (code, body_bytes) = http_raw(
        port,
        &format!(
            "POST /api/positions HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: http://127.0.0.1:{port}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            pos_body.len(),
            pos_body
        ),
    );
    assert_eq!(code, 200, "body={}", String::from_utf8_lossy(&body_bytes));
    assert!(ws.view_dir.join("positions.json").is_file());

    // 6. Cross-origin POST /api/positions returns 403
    let (code, _) = http_raw(
        port,
        &format!(
            "POST /api/positions HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: https://evil.example.com\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            pos_body.len(),
            pos_body
        ),
    );
    assert_eq!(code, 403);

    // 7. Unknown route returns 404
    let (code, _) = http_raw(
        port,
        &format!("GET /nope HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"),
    );
    assert_eq!(code, 404);

    handle.join().unwrap();
}

#[test]
fn scenario_13_showcase_fixture_validates_and_builds_graph() {
    let manifest_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let cfg = manifest_dir.join("examples/showcase/feature-map.yaml");
    assert!(
        cfg.is_file(),
        "showcase config missing at {}",
        cfg.display()
    );

    // 1. CLI validate passes with 0 errors
    let out = Command::new(bin())
        .args(["validate", "--config", cfg.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "showcase validate failed: stdout={} stderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );

    // 2. CLI index --check passes cleanly (committed index.json is up to date)
    let out = Command::new(bin())
        .args(["index", "--check", "--config", cfg.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "showcase index --check failed: stdout={} stderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );

    // 3. Graph payload matches expected Meridian Cloud topology with 0 dangling edges
    let ws = Workspace::discover(&manifest_dir, Some(&cfg), None).unwrap();
    let payload = build_graph_payload(&ws, None, None).unwrap();
    assert_eq!(payload["meta"]["title"], "Meridian Cloud");
    assert_eq!(payload["meta"]["mode"], "multi-repo");
    assert_eq!(payload["stats"]["features"], 142);
    assert_eq!(payload["stats"]["resources"], 18);
    assert_eq!(payload["stats"]["repos"], 6);
    assert_eq!(payload["dangling"], 0);
    assert_eq!(payload["areas"].as_array().unwrap().len(), 8);

    let edge_kinds: std::collections::HashSet<&str> = payload["edges"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|e| e["kind"].as_str())
        .collect();
    for expected in [
        "depends_on",
        "dependencies",
        "runs_on",
        "in_repo",
        "deploys_from",
        "shared_path",
    ] {
        assert!(
            edge_kinds.contains(expected),
            "missing edge kind {expected}"
        );
    }
}
