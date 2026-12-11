/* Feature Map — Monochrome Swiss Star-Chart UI
   Zero-CDN, DPR-scaled 60fps Canvas 2D renderer powered by Graphology for
   community clustering, ForceAtlas2 layout, and multi-hop blast-radius BFS.
   Compatible with /api/graph (./api/graph), ./graph.json fallback,
   and POST ./api/positions layout persistence. */

(async function () {
  "use strict";

  const $ = (id) => document.getElementById(id);
  const clamp = (v, lo, hi) => Math.max(lo, Math.min(hi, v));
  const lerp = (a, b, t) => a + (b - a) * t;
  const smoothstep = (e0, e1, x) => {
    const t = clamp((x - e0) / (e1 - e0), 0, 1);
    return t * t * (3 - 2 * t);
  };
  const easeOutExpo = (t) => (t <= 0 ? 0 : t >= 1 ? 1 : 1 - Math.pow(2, -10 * t));
  const easeOutCubic = (t) => 1 - Math.pow(1 - clamp(t, 0, 1), 3);
  const fmt = (n) => Number(n || 0).toLocaleString("en-US");
  const plural = (n, one, many) => `${fmt(n)} ${n === 1 ? one : many}`;

  function h(tag, attrs, ...kids) {
    const el = document.createElement(tag);
    if (attrs) {
      for (const k in attrs) {
        const v = attrs[k];
        if (v === false || v == null) continue;
        if (k === "class") el.className = v;
        else if (k === "style") el.style.cssText = v;
        else if (k.startsWith("on")) el.addEventListener(k.slice(2), v);
        else el.setAttribute(k, v);
      }
    }
    for (const c of kids.flat(3)) {
      if (c != null && c !== false) el.append(c);
    }
    return el;
  }

  function svgEl(tag, attrs, ...kids) {
    const el = document.createElementNS("http://www.w3.org/2000/svg", tag);
    if (attrs) {
      for (const k in attrs) {
        if (attrs[k] != null) el.setAttribute(k, String(attrs[k]));
      }
    }
    for (const c of kids.flat(2)) {
      if (c != null) el.append(c);
    }
    return el;
  }

  function hashStr(s) {
    let hval = 2166136261;
    for (let i = 0; i < s.length; i++) {
      hval ^= s.charCodeAt(i);
      hval = Math.imul(hval, 16777619);
    }
    return (hval >>> 0) / 4294967296;
  }

  function mulberry32(seed) {
    let a = seed >>> 0;
    return () => {
      a = (a + 0x6d2b79f5) >>> 0;
      let t = a;
      t = Math.imul(t ^ (t >>> 15), t | 1);
      t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
      return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
  }

  function hexToRgb(hex) {
    const clean = hex.replace("#", "");
    const num = parseInt(clean.length === 3
      ? clean.split("").map((c) => c + c).join("")
      : clean, 16);
    return [(num >> 16) & 255, (num >> 8) & 255, num & 255];
  }

  function rgba(hex, alpha) {
    const [r, g, b] = hexToRgb(hex);
    return `rgba(${r},${g},${b},${clamp(alpha, 0, 1)})`;
  }

  function relTime(iso) {
    if (!iso) return "";
    const ms = Date.parse(iso);
    if (!Number.isFinite(ms)) return iso;
    const diff = Math.max(0, Math.round((Date.now() - ms) / 1000));
    if (diff < 60) return `${diff}s ago`;
    if (diff < 3600) return `${Math.round(diff / 60)}m ago`;
    if (diff < 86400) return `${Math.round(diff / 3600)}h ago`;
    return `${Math.round(diff / 86400)}d ago`;
  }

  /* ---------- Strict Monochrome Swiss + Surgical 2-Color Palette ---------- */
  const THEME_PALETTE = {
    obsidian: {
      bg: "#000000",
      panel: "#060606",
      ink: "#ffffff",
      pass: "#63d693",
      fail: "#f2665f",
      failSoft: "#f7a49f",
      never: "rgba(255,255,255,0.42)",
      nocheck: "rgba(255,255,255,0.78)",
      retired: "rgba(255,255,255,0.28)",
      serviceStroke: "rgba(255,255,255,0.52)",
      repoStroke: "rgba(255,255,255,0.38)",
      haloRgb: "255,255,255",
      edgeRgb: "255,255,255",
      labelInk: "255,255,255",
      shadowBg: "rgba(0,0,0,0.92)",
    },
    paper: {
      bg: "#f7f6f2",
      panel: "#fcfbf8",
      ink: "#09090b",
      pass: "#158f5a",
      fail: "#d63638",
      failSoft: "#df7e80",
      never: "rgba(9,9,11,0.42)",
      nocheck: "rgba(9,9,11,0.76)",
      retired: "rgba(9,9,11,0.30)",
      serviceStroke: "rgba(9,9,11,0.56)",
      repoStroke: "rgba(9,9,11,0.42)",
      haloRgb: "9,9,11",
      edgeRgb: "9,9,11",
      labelInk: "9,9,11",
      shadowBg: "rgba(247,246,242,0.92)",
    },
  };

  function pal() {
    return THEME_PALETTE[STATE.theme] || THEME_PALETTE.obsidian;
  }

  /* ---------- Status Overlay & Toast ---------- */
  const overlayEl = $("status-overlay");
  function showOverlay(text) {
    if (!text) { overlayEl.hidden = true; return; }
    overlayEl.textContent = text;
    overlayEl.hidden = false;
  }

  let toastTimer = 0;
  function toast(text) {
    const el = $("toast");
    el.textContent = text;
    el.hidden = false;
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => { el.hidden = true; }, 1900);
  }

  function copyText(text, label) {
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(text).then(() => toast(`Copied ${label}`)).catch(() => toast(text));
    } else {
      toast(text);
    }
  }

  /* ---------- 1. Load Graph Data (./api/graph -> ./graph.json fallback) ---------- */
  showOverlay("Loading star chart…");

  let loadedFromApi = false;
  async function loadRawPayload() {
    const params = new URLSearchParams(location.search);
    const customUrl = params.get("data");
    const isStaticPages = location.hostname.endsWith(".github.io");
    const candidates = customUrl ? [customUrl] : (isStaticPages ? ["./graph.json"] : ["./api/graph", "./graph.json"]);
    let lastErr = null;
    for (const url of candidates) {
      try {
        const res = await fetch(url, { cache: "no-store" });
        if (!res.ok) throw new Error(`${url} -> HTTP ${res.status}`);
        const json = await res.json();
        if (json && Array.isArray(json.nodes)) {
          loadedFromApi = url === "./api/graph";
          return json;
        }
      } catch (err) {
        lastErr = err;
      }
    }
    throw lastErr || new Error("No graph payload available at ./api/graph or ./graph.json");
  }

  let raw;
  try {
    raw = await loadRawPayload();
  } catch (err) {
    showOverlay(`Unable to load graph data: ${err.message}`);
    return;
  }
  showOverlay("");

  const isLiveServer = loadedFromApi && Boolean(raw.meta && raw.meta.version);

  /* ---------- 2. Normalize Legacy & Clean Nodes/Edges Schemas ---------- */
  const AREA_META = new Map();
  for (const a of raw.areas || raw.area_summary || []) {
    if (a && a.id) AREA_META.set(a.id, a);
  }

  const NODES = [];
  const NODE_BY_ID = new Map();
  const OWNER_SET = new Map();

  for (const r of raw.nodes || []) {
    const rawK = (r.k || r.kind || "").toLowerCase();
    const rawT = (r.t || r.type || "").toLowerCase();
    if (rawK === "owner" || rawT === "owner" || rawK === "rule") continue;

    let k = rawK;
    if (!k) {
      if (rawT === "repo") k = "repo";
      else if (rawT && rawT !== "feature") k = "resource";
      else k = "feature";
    }
    const t = rawT || (k === "feature" ? "feature" : k === "repo" ? "repo" : "service");

    const surfWords = [];
    const surfNamed = [];
    for (const s of r.surfaces || []) {
      if (typeof s === "string") surfWords.push(s);
      else if (s && typeof s === "object" && s.name) surfNamed.push({ kind: s.kind || "other", name: s.name });
    }
    for (const sn of r.surface_names || []) {
      if (sn && sn.name && !surfNamed.some((x) => x.kind === (sn.kind || "other") && x.name === sn.name)) {
        surfNamed.push({ kind: sn.kind || "other", name: sn.name });
      }
    }

    let checkRuns = [];
    if (Array.isArray(r.check_runs)) checkRuns = r.check_runs;
    else if (Array.isArray(r.checks)) checkRuns = r.checks;
    const checksNone = r.checks_none === true || r.checks === "none" || checkRuns.length === 0;
    const lastCheck = r.last_check && r.last_check.result ? r.last_check : null;

    const primaryRepo = r.primary_repo || "";
    const reposSet = new Set();
    if (primaryRepo) reposSet.add(primaryRepo);
    for (const rp of r.repos || []) if (rp) reposSet.add(rp);
    for (const p of r.paths || []) if (p && p.repo) reposSet.add(p.repo);

    const id = String(r.id);
    const seed = hashStr(id);

    const node = {
      id,
      k,
      t,
      name: String(r.name || r.title || id),
      desc: String(r.desc || r.description || r.purpose || ""),
      area: r.area ? String(r.area) : "",
      status: String(r.status || "unverified"),
      owner: r.owner ? String(r.owner) : "unknown",
      primary_repo: primaryRepo,
      repos: [...reposSet],
      repo_name: r.repo_name || (k === "repo" ? String(r.name || id).replace(/^repo[-:]/, "") : ""),
      paths: Array.isArray(r.paths) ? r.paths : [],
      shared_paths: Array.isArray(r.shared_paths) ? r.shared_paths : [],
      surfaces: surfWords,
      surface_names: surfNamed,
      check_runs: checkRuns,
      checks_none: checksNone,
      last_check: lastCheck,
      merged_into: r.merged_into || "",
      runtime: r.runtime || "",
      health_check: r.health_check || "",
      deploys_from: r.deploys_from || null,
      public_hosts: Array.isArray(r.public_hosts) ? r.public_hosts : [],
      verified_at: r.verified_at || "",
      verified_commit: r.verified_commit || "",
      aliases: Array.isArray(r.aliases) ? r.aliases : [],
      rawX: typeof r.x === "number" ? r.x : null,
      rawY: typeof r.y === "number" ? r.y : null,
      x: 0,
      y: 0,
      deg: 0,
      degNorm: 0,
      clusterId: "",
      seed,
      twinkle: seed < 0.30,
      twinklePhase: hashStr(`${id}:tw`) * Math.PI * 2,
      baseAlpha: 0.56 + hashStr(`${id}:op`) * 0.40,
      haystack: "",
    };

    NODES.push(node);
    NODE_BY_ID.set(node.id, node);
    if (node.k === "feature" && node.owner && node.owner !== "unknown") {
      OWNER_SET.set(node.owner, (OWNER_SET.get(node.owner) || 0) + 1);
    }
  }

  const FEATURES = NODES.filter((n) => n.k === "feature");
  const RESOURCES = NODES.filter((n) => n.k === "resource");
  const REPOS = NODES.filter((n) => n.k === "repo");
  const REPO_BY_NAME = new Map(REPOS.map((r) => [r.repo_name || r.name, r.id]));

  const EDGES = [];
  const EDGE_KEYS = new Set();
  const OUT = new Map();
  const INN = new Map();
  const ADJ = new Map();

  function addEdge(rawType, a, b) {
    if (!a || !b || a === b) return;
    if (!NODE_BY_ID.has(a) || !NODE_BY_ID.has(b)) return;
    let t = String(rawType || "depends_on");
    if (t === "owner" || t === "governs") return;
    if (t === "primary_repo") t = "in_repo";
    if (t === "depends_on" && NODE_BY_ID.get(a)?.k === "resource" && NODE_BY_ID.get(b)?.k === "resource") {
      t = "dependencies";
    }
    const key = `${t}|${a}|${b}`;
    if (EDGE_KEYS.has(key)) return;
    EDGE_KEYS.add(key);
    const edge = {
      t,
      a,
      b,
      phase: hashStr(key),
      curveSign: hashStr(`${a}:${b}`) > 0.5 ? 1 : -1,
    };
    EDGES.push(edge);
    if (!OUT.has(a)) OUT.set(a, []);
    if (!INN.has(b)) INN.set(b, []);
    if (!ADJ.has(a)) ADJ.set(a, []);
    if (!ADJ.has(b)) ADJ.set(b, []);
    OUT.get(a).push({ t, other: b, edge });
    INN.get(b).push({ t, other: a, edge });
    ADJ.get(a).push({ t, other: b, dir: "out", edge });
    ADJ.get(b).push({ t, other: a, dir: "in", edge });
  }

  for (const e of raw.edges || []) {
    if (Array.isArray(e) && e.length >= 3) {
      addEdge(e[0], String(e[1]), String(e[2]));
    } else if (e && typeof e === "object") {
      addEdge(e.type || e.kind || e.rel || "depends_on", String(e.source || e.from || ""), String(e.target || e.to || ""));
    }
  }

  // Derive shared_path edges if records declare shared_paths
  const pathOwner = new Map();
  for (const f of FEATURES) {
    for (const p of f.paths) {
      if (p.repo && p.prefix) pathOwner.set(`${p.repo}:${p.prefix}`, f.id);
    }
  }
  for (const f of FEATURES) {
    for (const sp of f.shared_paths) {
      const ownerId = pathOwner.get(`${sp.repo}:${sp.prefix}`);
      if (ownerId && ownerId !== f.id) addEdge("shared_path", f.id, ownerId);
    }
  }

  const outs = (id, t) => (OUT.get(id) || []).filter((x) => !t || x.t === t).map((x) => x.other);
  const inns = (id, t) => (INN.get(id) || []).filter((x) => !t || x.t === t).map((x) => x.other);
  const adj = (id) => ADJ.get(id) || [];

  const REPO_FEATURES = new Map();
  for (const f of FEATURES) {
    for (const r of f.repos) {
      if (!REPO_FEATURES.has(r)) REPO_FEATURES.set(r, []);
      REPO_FEATURES.get(r).push(f.id);
    }
  }

  let maxDeg = 1;
  for (const n of NODES) {
    n.deg = adj(n.id).length;
    if (n.deg > maxDeg) maxDeg = n.deg;
    const parts = [
      n.id, n.name, n.desc, n.area, n.owner, n.status, n.t, n.primary_repo,
      ...n.repos, ...n.aliases, ...n.surfaces,
      ...n.surface_names.flatMap((s) => [s.kind, s.name]),
      ...n.paths.flatMap((p) => [p.repo, p.prefix]),
      ...n.check_runs.flatMap((c) => [c.name, c.run]),
      ...n.public_hosts,
    ];
    n.haystack = parts.filter(Boolean).join("\n").toLowerCase();
  }
  for (const n of NODES) {
    n.degNorm = Math.sqrt(n.deg / maxDeg);
  }

  /* ---------- 3. Health & Coverage Classification ---------- */
  function healthBucket(n) {
    if (!n || n.k !== "feature") return "other";
    if (n.status === "retired" || n.status === "deprecated" || n.status === "stale") return "retired";
    if (n.status === "in-build" || n.status === "idea" || n.status === "partial") return "planned";
    if (n.last_check && n.last_check.result === "fail") return "fail";
    if (n.last_check && n.last_check.result === "pass") return "live";
    return n.check_runs.length > 0 ? "never" : "none";
  }

  function statusInfo(n) {
    const p = pal();
    const hb = healthBucket(n);
    if (hb === "fail") return { bucket: "fail", cls: "is-fail", color: p.fail, dotKind: "solid", label: "failing" };
    if (hb === "live") return { bucket: "live", cls: "is-live", color: p.pass, dotKind: "solid", label: "live" };
    if (hb === "never") return { bucket: "never", cls: "is-never", color: p.never, dotKind: "solid", label: "never run" };
    if (n.status === "in-build") return { bucket: "planned", cls: "is-planned", color: p.nocheck, dotKind: "dashed", label: "in build" };
    if (n.status === "idea") return { bucket: "planned", cls: "is-planned", color: p.nocheck, dotKind: "dashed", label: "idea" };
    if (hb === "planned") return { bucket: "planned", cls: "is-planned", color: p.nocheck, dotKind: "dashed", label: "planned" };
    if (hb === "retired") return { bucket: "retired", cls: "is-retired", color: p.retired, dotKind: "cross", label: "retired" };
    return { bucket: "none", cls: "is-none", color: p.nocheck, dotKind: "hollow", label: "unverified" };
  }

  function gapSeverity(n) {
    if (!n || n.k !== "feature") return 0;
    const hb = healthBucket(n);
    if (hb === "retired" || hb === "planned") return 0;
    if (hb === "fail") return 3;
    if (hb === "none") return 2;
    if (hb === "never") return 1;
    return 0;
  }

  const COUNTS = { total: FEATURES.length, live: 0, fail: 0, never: 0, none: 0, planned: 0, retired: 0 };
  const FAILING_FEATURES = [];
  for (const f of FEATURES) {
    const b = healthBucket(f);
    if (COUNTS[b] !== undefined) COUNTS[b]++;
    if (b === "fail") FAILING_FEATURES.push(f);
  }

  /* ---------- 4. Multi-Hop Blast-Radius BFS Engine ---------- */
  const BLAST_CACHE = new Map();
  function computeBlast(id) {
    if (BLAST_CACHE.has(id)) return BLAST_CACHE.get(id);
    const n = NODE_BY_ID.get(id);
    if (!n) return null;

    const hopMap = new Map();
    hopMap.set(id, { hop: 0, role: "epicenter" });

    if (n.k === "resource") {
      const resVisited = new Map([[id, 0]]);
      const rq = [id];
      while (rq.length) {
        const cur = rq.shift();
        const curHop = resVisited.get(cur);
        for (const up of inns(cur, "dependencies")) {
          if (!resVisited.has(up)) {
            resVisited.set(up, curHop + 1);
            hopMap.set(up, { hop: curHop + 1, role: "service" });
            rq.push(up);
          }
        }
      }

      const directFeatures = new Set();
      const viaServiceFeatures = new Set();
      const transitiveFeatures = new Set();
      const allFeatures = new Set();

      for (const f of inns(id, "runs_on")) {
        directFeatures.add(f);
        allFeatures.add(f);
        hopMap.set(f, { hop: 1, role: "direct" });
      }
      for (const [rid, rHop] of resVisited.entries()) {
        if (rid === id) continue;
        for (const f of inns(rid, "runs_on")) {
          if (!allFeatures.has(f)) {
            viaServiceFeatures.add(f);
            allFeatures.add(f);
            hopMap.set(f, { hop: Math.max(2, rHop + 1), role: "service" });
          }
        }
      }
      const fq = [...allFeatures];
      while (fq.length) {
        const cur = fq.shift();
        const curHop = hopMap.get(cur).hop;
        for (const depF of inns(cur, "depends_on")) {
          if (!allFeatures.has(depF)) {
            transitiveFeatures.add(depF);
            allFeatures.add(depF);
            hopMap.set(depF, { hop: curHop + 1, role: "transitive" });
            fq.push(depF);
          }
        }
      }

      const areaSet = new Set();
      for (const fid of allFeatures) {
        const fn = NODE_BY_ID.get(fid);
        if (fn && fn.area) areaSet.add(fn.area);
      }

      const res = {
        epicenter: id,
        kind: "resource",
        hopMap,
        nodeSet: new Set(hopMap.keys()),
        featureIds: [...allFeatures].sort(),
        direct: directFeatures,
        viaService: viaServiceFeatures,
        transitive: transitiveFeatures,
        services: new Set([...resVisited.keys()].filter((x) => x !== id)),
        areas: [...areaSet].sort(),
        headline: `${fmt(allFeatures.size)} ${allFeatures.size === 1 ? "feature stops" : "features stop"} if down`,
        subline: `${directFeatures.size} direct · ${viaServiceFeatures.size} via services · ${transitiveFeatures.size} transitive · ${plural(areaSet.size, "area", "areas")}`,
      };
      BLAST_CACHE.set(id, res);
      return res;
    }

    if (n.k === "repo") {
      const directFeatures = new Set(REPO_FEATURES.get(n.repo_name || n.name) || []);
      const deployedRes = new Set(inns(id, "deploys_from"));
      for (const f of directFeatures) hopMap.set(f, { hop: 1, role: "direct" });
      for (const r of deployedRes) hopMap.set(r, { hop: 1, role: "service" });
      const transitiveFeatures = new Set();
      const allFeatures = new Set(directFeatures);
      for (const r of deployedRes) {
        for (const f of inns(r, "runs_on")) {
          if (!allFeatures.has(f)) {
            allFeatures.add(f);
            transitiveFeatures.add(f);
            hopMap.set(f, { hop: 2, role: "transitive" });
          }
        }
      }
      const areaSet = new Set([...allFeatures].map((fid) => NODE_BY_ID.get(fid)?.area).filter(Boolean));
      const res = {
        epicenter: id,
        kind: "repo",
        hopMap,
        nodeSet: new Set(hopMap.keys()),
        featureIds: [...allFeatures].sort(),
        direct: directFeatures,
        viaService: new Set(),
        transitive: transitiveFeatures,
        services: deployedRes,
        areas: [...areaSet].sort(),
        headline: `${plural(allFeatures.size, "feature", "features")} touched by ${n.repo_name || n.name}`,
        subline: `${directFeatures.size} owned · ${deployedRes.size} deployed services · ${plural(areaSet.size, "area", "areas")}`,
      };
      BLAST_CACHE.set(id, res);
      return res;
    }

    const directDown = new Set();
    const transitiveDown = new Set();
    for (const e of adj(id)) {
      if (!hopMap.has(e.other)) {
        hopMap.set(e.other, { hop: 1, role: e.dir === "in" && e.t === "depends_on" ? "direct" : "dependency" });
      }
      if (e.dir === "in" && e.t === "depends_on") directDown.add(e.other);
    }
    const fq = [...directDown];
    const visitedDown = new Set(directDown);
    while (fq.length) {
      const cur = fq.shift();
      const curHop = hopMap.get(cur).hop;
      for (const up of inns(cur, "depends_on")) {
        if (up !== id && !visitedDown.has(up)) {
          visitedDown.add(up);
          transitiveDown.add(up);
          hopMap.set(up, { hop: curHop + 1, role: "transitive" });
          fq.push(up);
        }
      }
    }
    const areaSet = new Set([...visitedDown].map((fid) => NODE_BY_ID.get(fid)?.area).filter(Boolean));
    const res = {
      epicenter: id,
      kind: "feature",
      hopMap,
      nodeSet: new Set(hopMap.keys()),
      featureIds: [...visitedDown].sort(),
      direct: directDown,
      viaService: new Set(),
      transitive: transitiveDown,
      services: new Set(outs(id, "runs_on")),
      areas: [...areaSet].sort(),
      headline: visitedDown.size > 0
        ? `${plural(visitedDown.size, "downstream feature", "downstream features")} depend on ${n.name}`
        : `${n.name} · ${plural(hopMap.size - 1, "direct connection", "direct connections")}`,
      subline: `${outs(id, "depends_on").length} depends on · ${outs(id, "runs_on").length} services · ${visitedDown.size} downstream`,
    };
    BLAST_CACHE.set(id, res);
    return res;
  }

  let maxResBlast = 1;
  for (const r of RESOURCES) {
    const b = computeBlast(r.id);
    r.blastCount = b ? b.featureIds.length : 0;
    if (r.blastCount > maxResBlast) maxResBlast = r.blastCount;
  }

  /* ---------- 5. Graphology Clustering + Deterministic Star-Chart Layout ---------- */
  const GraphCtor = window.graphology && (window.graphology.Graph || window.graphology);
  const GLIB = window.graphologyLibrary || null;
  const SEED = 20261211;

  function buildConstellationLayout() {
    const rng = mulberry32(SEED);

    const pairWeights = new Map();
    const addW = (a, b, w) => {
      if (a === b) return;
      const k = a < b ? `${a}\0${b}` : `${b}\0${a}`;
      pairWeights.set(k, (pairWeights.get(k) || 0) + w);
    };
    for (const f of FEATURES) {
      for (const d of outs(f.id, "depends_on")) addW(f.id, d, 2.4);
      for (const s of outs(f.id, "shared_path")) addW(f.id, s, 1.4);
    }
    for (const r of RESOURCES) {
      const users = [...new Set(inns(r.id, "runs_on"))];
      if (users.length >= 2 && users.length <= 36) {
        const w = 1.2 / (users.length - 1);
        for (let i = 0; i < users.length; i++) {
          for (let j = i + 1; j < users.length; j++) addW(users[i], users[j], w);
        }
      }
    }

    let fg = null;
    if (GraphCtor) {
      fg = new GraphCtor({ type: "undirected" });
      for (const f of FEATURES) fg.addNode(f.id);
      for (const [k, weight] of pairWeights.entries()) {
        const [a, b] = k.split("\0");
        if (fg.hasNode(a) && fg.hasNode(b) && !fg.hasEdge(a, b)) {
          fg.addEdge(a, b, { weight });
        }
      }
    }

    const byArea = new Map();
    for (const f of FEATURES) {
      const a = f.area || "";
      if (!byArea.has(a)) byArea.set(a, []);
      byArea.get(a).push(f.id);
    }
    const namedAreaCount = [...byArea.keys()].filter(Boolean).length;
    let rawGroups = [];

    if (namedAreaCount >= 2 && namedAreaCount <= 18) {
      for (const [areaId, ids] of byArea.entries()) {
        const meta = AREA_META.get(areaId);
        const label = meta ? (meta.short || meta.name) : (areaId ? areaId.charAt(0).toUpperCase() + areaId.slice(1) : "General");
        rawGroups.push({ id: areaId || "general", label, ids: ids.sort() });
      }
    } else if (fg && GLIB && GLIB.communitiesLouvain) {
      const comm = GLIB.communitiesLouvain(fg, { getEdgeWeight: "weight", rng: mulberry32(SEED + 7), resolution: 1.0 });
      const map = new Map();
      for (const f of FEATURES) {
        const cid = String(comm[f.id] ?? 0);
        if (!map.has(cid)) map.set(cid, []);
        map.get(cid).push(f.id);
      }
      let idx = 1;
      for (const ids of [...map.values()].sort((a, b) => b.length - a.length)) {
        const areaVotes = new Map();
        for (const id of ids) {
          const a = NODE_BY_ID.get(id)?.area;
          if (a) areaVotes.set(a, (areaVotes.get(a) || 0) + 1);
        }
        const topArea = [...areaVotes.entries()].sort((a, b) => b[1] - a[1])[0]?.[0];
        const label = topArea ? (AREA_META.get(topArea)?.name || topArea) : `Cluster ${idx}`;
        rawGroups.push({ id: topArea || `cluster-${idx}`, label, ids: ids.sort() });
        idx++;
      }
    } else {
      rawGroups.push({ id: "all", label: "Features", ids: FEATURES.map((f) => f.id).sort() });
    }

    const RING_HINT = ["auth", "billing", "webhooks", "deploy", "observability", "cli", "agents", "sync"];
    rawGroups.sort((a, b) => {
      const ia = RING_HINT.indexOf(a.id);
      const ib = RING_HINT.indexOf(b.id);
      if (ia !== -1 && ib !== -1) return ia - ib;
      if (ia !== -1) return -1;
      if (ib !== -1) return 1;
      return b.ids.length - a.ids.length || a.id.localeCompare(b.id);
    });

    const clusters = rawGroups.map((g, i) => {
      const radius = 29 * Math.sqrt(g.ids.length) + 46;
      return {
        i,
        id: g.id,
        label: g.label,
        ids: g.ids,
        cx: 0,
        cy: 0,
        radius,
        haloR: radius + 54,
      };
    });

    // Step 1: Intra-cluster ForceAtlas2 -> smooth breathing disc
    const localPos = new Map();
    const goldenAngle = Math.PI * (3 - Math.sqrt(5));
    for (const c of clusters) {
      const n = c.ids.length;
      const R = c.radius;
      if (GraphCtor && GLIB && GLIB.layoutForceAtlas2 && n > 3) {
        const sub = new GraphCtor({ type: "undirected" });
        const idSet = new Set(c.ids);
        c.ids.forEach((id, idx) => {
          const ang = idx * goldenAngle;
          const rad = Math.sqrt((idx + 0.5) / n) * R;
          sub.addNode(id, { x: Math.cos(ang) * rad, y: Math.sin(ang) * rad });
        });
        for (const [k, weight] of pairWeights.entries()) {
          const [a, b] = k.split("\0");
          if (idSet.has(a) && idSet.has(b) && !sub.hasEdge(a, b)) {
            sub.addEdge(a, b, { weight });
          }
        }
        const pos = GLIB.layoutForceAtlas2(sub, {
          iterations: 220,
          getEdgeWeight: "weight",
          settings: {
            linLogMode: true,
            gravity: 1.2,
            scalingRatio: 8,
            slowDown: 6,
            barnesHutOptimize: false,
          },
        });
        let mx = 0, my = 0;
        for (const id of c.ids) { mx += pos[id].x; my += pos[id].y; }
        mx /= n; my /= n;

        const ordered = c.ids.map((id) => {
          const dx = pos[id].x - mx;
          const dy = pos[id].y - my;
          return { id, ang: Math.atan2(dy, dx), dist: Math.hypot(dx, dy) };
        }).sort((a, b) => a.dist - b.dist || a.id.localeCompare(b.id));

        const pts = ordered.map((o, idx) => {
          const rr = n === 1 ? 0 : R * 0.88 * Math.sqrt((idx + 0.65) / (n + 0.35));
          return { id: o.id, x: Math.cos(o.ang) * rr, y: Math.sin(o.ang) * rr };
        });

        for (let iter = 0; iter < 70; iter++) {
          for (let i = 0; i < pts.length; i++) {
            for (let j = i + 1; j < pts.length; j++) {
              let dx = pts[j].x - pts[i].x;
              let dy = pts[j].y - pts[i].y;
              let d = Math.hypot(dx, dy);
              const need = 42;
              if (d < need) {
                if (d < 0.01) { dx = Math.cos(i + j); dy = Math.sin(j + 1); d = 1; }
                const push = (need - d) * 0.38 / d;
                pts[i].x -= dx * push; pts[i].y -= dy * push;
                pts[j].x += dx * push; pts[j].y += dy * push;
              }
            }
            const rcur = Math.hypot(pts[i].x, pts[i].y);
            if (rcur > R * 0.94) {
              pts[i].x *= (R * 0.94) / rcur;
              pts[i].y *= (R * 0.94) / rcur;
            }
          }
        }
        for (const p of pts) localPos.set(p.id, [p.x, p.y]);
      } else {
        c.ids.forEach((id, idx) => {
          const ang = idx * goldenAngle;
          const rr = n === 1 ? 0 : R * 0.85 * Math.sqrt((idx + 0.5) / n);
          localPos.set(id, [Math.cos(ang) * rr, Math.sin(ang) * rr]);
        });
      }
    }

    // Step 2: Open 16:9 orbital ring around a clean central service sanctuary
    const K = clusters.length;
    const rx = K <= 4 ? 360 : 630;
    const ry = K <= 4 ? 240 : 365;
    clusters.forEach((c, i) => {
      const ang = -Math.PI * 0.75 + (2 * Math.PI * i) / Math.max(1, K);
      c.cx = Math.cos(ang) * rx;
      c.cy = Math.sin(ang) * ry;
    });

    const GAP = 82;
    const sanctuaryRx = K >= 5 ? 365 : 220;
    const sanctuaryRy = K >= 5 ? 215 : 150;
    for (let iter = 0; iter < 180; iter++) {
      for (let i = 0; i < K; i++) {
        for (let j = i + 1; j < K; j++) {
          const a = clusters[i], b = clusters[j];
          let dx = b.cx - a.cx;
          let dy = b.cy - a.cy;
          let d = Math.hypot(dx, dy);
          const need = a.radius + b.radius + GAP;
          if (d < need) {
            if (d < 0.01) { dx = Math.cos(i + 1); dy = Math.sin(j + 1); d = 1; }
            const k = (need - d) / d / 2;
            a.cx -= dx * k; a.cy -= dy * k;
            b.cx += dx * k; b.cy += dy * k;
          }
        }
      }
      for (const c of clusters) {
        const minRx = sanctuaryRx + c.radius * 0.58;
        const minRy = sanctuaryRy + c.radius * 0.58;
        const ell = Math.hypot(c.cx / minRx, c.cy / minRy);
        if (ell < 1.0 && ell > 1e-4) {
          c.cx /= ell;
          c.cy /= ell;
        }
      }
    }

    if (K > 0) {
      const mx = clusters.reduce((s, c) => s + c.cx, 0) / K;
      const my = clusters.reduce((s, c) => s + c.cy, 0) / K;
      for (const c of clusters) { c.cx -= mx; c.cy -= my; }
    }

    for (const c of clusters) {
      for (const id of c.ids) {
        const fn = NODE_BY_ID.get(id);
        const [lx, ly] = localPos.get(id) || [0, 0];
        fn.x = c.cx + lx;
        fn.y = c.cy + ly;
        fn.clusterId = c.id;
      }
    }

    // Step 3: Services / DBs / Infra (□) inside the central orbital sanctuary
    for (const r of RESOURCES) {
      const direct = inns(r.id, "runs_on").map((id) => NODE_BY_ID.get(id)).filter(Boolean);
      const blast = computeBlast(r.id);
      const refNodes = direct.length ? direct : (blast ? blast.featureIds.map((id) => NODE_BY_ID.get(id)).filter(Boolean) : []);
      if (r.id === "db-postgres-primary") {
        r.x = 0;
        r.y = -4;
      } else if (refNodes.length) {
        let sx = 0, sy = 0;
        for (const fn of refNodes) { sx += fn.x; sy += fn.y; }
        sx /= refNodes.length;
        sy /= refNodes.length;
        const ang = Math.atan2(sy, sx);
        const radialScale = r.blastCount >= 30 ? 0.36 : 0.62;
        r.x = Math.cos(ang) * sanctuaryRx * radialScale + (rng() - 0.5) * 24;
        r.y = Math.sin(ang) * sanctuaryRy * radialScale + (rng() - 0.5) * 18;
      } else {
        const ang = hashStr(r.id) * Math.PI * 2;
        r.x = Math.cos(ang) * 180;
        r.y = Math.sin(ang) * 110;
      }
    }

    for (let iter = 0; iter < 160; iter++) {
      for (let i = 0; i < RESOURCES.length; i++) {
        const a = RESOURCES[i];
        const aPinned = a.id === "db-postgres-primary";
        for (let j = i + 1; j < RESOURCES.length; j++) {
          const b = RESOURCES[j];
          const bPinned = b.id === "db-postgres-primary";
          let dx = b.x - a.x, dy = b.y - a.y, d = Math.hypot(dx, dy);
          const need = (aPinned || bPinned) ? 84 : 72;
          if (d < need) {
            if (d < 0.01) { dx = Math.cos(i + 2); dy = Math.sin(j + 2); d = 1; }
            const p = (need - d) * 0.45 / d;
            if (!aPinned) { a.x -= dx * p; a.y -= dy * p; }
            if (!bPinned) { b.x += dx * p; b.y += dy * p; }
          }
        }
        if (!aPinned) {
          for (const f of FEATURES) {
            let dx = a.x - f.x, dy = a.y - f.y, d = Math.hypot(dx, dy);
            const need = 48;
            if (d < need) {
              if (d < 0.01) { dx = 1; dy = 0; d = 1; }
              const p = (need - d) * 0.55 / d;
              a.x += dx * p; a.y += dy * p;
            }
          }
        }
      }
    }

    // Step 4: Repos (◇) along a quiet outer orbital rim aligned with their features
    let maxFeatureR = 320;
    for (const f of FEATURES) {
      const rr = Math.hypot(f.x / 1.45, f.y);
      if (rr > maxFeatureR) maxFeatureR = rr;
    }
    const repoRx = maxFeatureR * 1.45 + 110;
    const repoRy = maxFeatureR + 88;

    const repoAngles = REPOS.map((rp, idx) => {
      const fids = REPO_FEATURES.get(rp.repo_name || rp.name) || [];
      let ang = (2 * Math.PI * idx) / Math.max(1, REPOS.length);
      if (fids.length) {
        let sx = 0, sy = 0;
        for (const fid of fids) {
          const fn = NODE_BY_ID.get(fid);
          if (fn) { sx += fn.x; sy += fn.y; }
        }
        ang = Math.atan2(sy, sx);
      }
      return { rp, ang };
    }).sort((a, b) => a.ang - b.ang);

    const minAngGap = (Math.PI * 2) / Math.max(6, REPOS.length * 1.35);
    for (let pass = 0; pass < 16; pass++) {
      for (let i = 0; i < repoAngles.length; i++) {
        const cur = repoAngles[i];
        const nxt = repoAngles[(i + 1) % repoAngles.length];
        let diff = nxt.ang - cur.ang;
        if (i === repoAngles.length - 1) diff += Math.PI * 2;
        if (diff < minAngGap) {
          const push = (minAngGap - diff) * 0.5;
          cur.ang -= push;
          nxt.ang += push;
        }
      }
    }
    for (const item of repoAngles) {
      item.rp.x = Math.cos(item.ang) * repoRx;
      item.rp.y = Math.sin(item.ang) * repoRy;
    }

    // Hydrate persisted positions from /api/graph only if complete and spanning canvas space
    const savedPos = raw.positions && typeof raw.positions === "object" ? raw.positions : null;
    if (savedPos && NODES.length > 0 && NODES.every((n) => Array.isArray(savedPos[n.id]) && savedPos[n.id].length === 2 && Number.isFinite(savedPos[n.id][0]) && Number.isFinite(savedPos[n.id][1]))) {
      let minX = Infinity, maxX = -Infinity, minY = Infinity, maxY = -Infinity;
      for (const n of NODES) {
        const [px, py] = savedPos[n.id];
        if (px < minX) minX = px;
        if (px > maxX) maxX = px;
        if (py < minY) minY = py;
        if (py > maxY) maxY = py;
      }
      if (maxX - minX >= 240 && maxY - minY >= 160) {
        for (const n of NODES) {
          n.x = savedPos[n.id][0];
          n.y = savedPos[n.id][1];
        }
      }
    }

    // Finalize exact cluster centroids & radial mist halo radii from placed features
    for (const c of clusters) {
      let sx = 0, sy = 0;
      for (const id of c.ids) {
        const fn = NODE_BY_ID.get(id);
        sx += fn.x; sy += fn.y;
      }
      c.cx = sx / Math.max(1, c.ids.length);
      c.cy = sy / Math.max(1, c.ids.length);
      let maxD = 42;
      for (const id of c.ids) {
        const fn = NODE_BY_ID.get(id);
        maxD = Math.max(maxD, Math.hypot(fn.x - c.cx, fn.y - c.cy));
      }
      c.radius = maxD + 24;
      c.haloR = maxD + 84;
    }

    return clusters;
  }

  const CLUSTERS = buildConstellationLayout();
  const CLUSTER_BY_ID = new Map(CLUSTERS.map((c) => [c.id, c]));

  async function savePositions() {
    if (!loadedFromApi || !NODES.length) return false;
    const positions = {};
    const neighborhoods = {};
    for (const n of NODES) {
      positions[n.id] = [Math.round(n.x * 1000) / 1000, Math.round(n.y * 1000) / 1000];
      if (n.clusterId) neighborhoods[n.id] = n.clusterId;
    }
    try {
      const res = await fetch("./api/positions", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ positions, neighborhoods }),
      });
      return res.ok;
    } catch {
      return false;
    }
  }

  // Persist initial layout cache to live feature-map view server when none cached yet
  if (isLiveServer && Object.keys(raw.positions || {}).length === 0) {
    savePositions();
  }

  const payloadTitle = raw.meta?.title || raw.workspace?.name || "";
  const wsName = payloadTitle || (document.title && document.title !== "Feature Map" ? document.title : "Feature Map");
  $("workspace-title").textContent = wsName;
  if (payloadTitle) document.title = `${payloadTitle} · Feature Map`;

  /* ---------- 6. Interactive Application State & Camera Physics ---------- */
  const prefersReducedMotion = window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches;

  const STATE = {
    theme: "obsidian",    // "obsidian" (Swiss Black) | "paper"
    lens: "starchart",    // "starchart" | "health" | "blast" | "gaps"
    healthFilter: "",     // "" | "live" | "fail" | "never" | "none"
    ownerFilter: "",
    layers: { features: true, resources: true, repos: true, edges: true },
    selectedId: "",
    hoverId: "",
    isolated: false,
    drawerHistory: [],
    paletteOpen: false,
    paletteQuery: "",
    paletteIdx: 0,
    fxTime: 0,
    shockStartTime: -999,
    shockProgress: 1,
    tourActive: false,
    tourPlaying: false,
    tourTime: 0,
    tourSeeking: false,
  };

  const CAM = {
    x: 0,
    y: 0,
    scale: 1,
    offsetX: 0,
    anim: null,
  };

  const canvas = $("constellation");
  const ctx = canvas.getContext("2d", { alpha: false });
  let viewW = window.innerWidth;
  let viewH = window.innerHeight;
  let dpr = Math.min(window.devicePixelRatio || 1, 2);

  function drawerOffsetFor(open) {
    if (!open || viewW <= 760) return 0;
    return -Math.min(474, viewW * 0.42) / 2;
  }

  function worldToScreen(wx, wy) {
    const cx = viewW / 2 + CAM.offsetX;
    const cy = viewH / 2 + 16;
    return [cx + (wx - CAM.x) * CAM.scale, cy + (wy - CAM.y) * CAM.scale];
  }

  function screenToWorld(sx, sy) {
    const cx = viewW / 2 + CAM.offsetX;
    const cy = viewH / 2 + 16;
    return [CAM.x + (sx - cx) / CAM.scale, CAM.y + (sy - cy) / CAM.scale];
  }

  function computeFitCamera(nodeList, padFactor = 1.0, assumeDrawerOpen = null) {
    const list = nodeList && nodeList.length ? nodeList : NODES;
    let minX = Infinity, maxX = -Infinity, minY = Infinity, maxY = -Infinity;
    for (const n of list) {
      if (n.x < minX) minX = n.x;
      if (n.x > maxX) maxX = n.x;
      if (n.y < minY) minY = n.y;
      if (n.y > maxY) maxY = n.y;
    }
    if (!Number.isFinite(minX)) return { x: 0, y: 0, scale: 1 };
    const drawerOpen = assumeDrawerOpen != null ? assumeDrawerOpen : Boolean(STATE.selectedId);
    const availW = Math.max(320, viewW - (drawerOpen && viewW > 760 ? 488 : 0) - 120);
    const availH = Math.max(260, viewH - 168);
    const spanX = Math.max(120, maxX - minX + 120);
    const spanY = Math.max(120, maxY - minY + 130);
    const scale = clamp(Math.min(availW / spanX, availH / spanY) * padFactor, 0.25, 3.2);
    return { x: (minX + maxX) / 2, y: (minY + maxY) / 2, scale };
  }

  function animateCameraTo(toX, toY, toScale, dur = 680, toOffX = null) {
    const targetOff = toOffX != null ? toOffX : drawerOffsetFor(Boolean(STATE.selectedId));
    if (prefersReducedMotion || dur <= 0) {
      CAM.x = toX; CAM.y = toY; CAM.scale = toScale; CAM.offsetX = targetOff;
      CAM.anim = null;
      return;
    }
    CAM.anim = {
      fromX: CAM.x, fromY: CAM.y, fromScale: CAM.scale, fromOffX: CAM.offsetX,
      toX, toY, toScale, toOffX: targetOff,
      start: performance.now(), dur,
    };
  }

  function fitConstellation(animate = true, padFactor = 0.95) {
    const fit = computeFitCamera(visibleNodes(), padFactor);
    if (animate) animateCameraTo(fit.x, fit.y, fit.scale, 650);
    else {
      CAM.x = fit.x; CAM.y = fit.y; CAM.scale = fit.scale;
      CAM.offsetX = drawerOffsetFor(Boolean(STATE.selectedId));
      CAM.anim = null;
    }
  }

  function visibleNodes() {
    return NODES.filter((n) => {
      if (n.k === "feature" && !STATE.layers.features) return false;
      if (n.k === "resource" && !STATE.layers.resources) return false;
      if (n.k === "repo" && !STATE.layers.repos) return false;
      return true;
    });
  }

  function matchesHealthOrOwnerFilter(n) {
    if (STATE.ownerFilter) return n.owner === STATE.ownerFilter;
    if (!STATE.healthFilter) return true;
    if (n.k !== "feature") {
      return adj(n.id).some((e) => {
        const other = NODE_BY_ID.get(e.other);
        return other && other.k === "feature" && healthBucket(other) === STATE.healthFilter;
      });
    }
    return healthBucket(n) === STATE.healthFilter;
  }

  /* ---------- 7. Monochrome Node Geometry, Sizing & Focus ---------- */
  function nodeSignalAccent(n) {
    const p = pal();
    if (n.k === "feature") {
      const hb = healthBucket(n);
      if (hb === "fail") return p.fail;
      if (hb === "live") return p.pass;
      return p.ink;
    }
    if (n.k === "resource" && (STATE.isolated || (STATE.lens === "blast" && n.blastCount >= 25))) {
      return p.fail;
    }
    return p.ink;
  }

  function nodeRadius(n) {
    if (n.k === "resource") {
      const bBoost = STATE.lens === "blast"
        ? Math.sqrt(n.blastCount || 0) * 1.15
        : Math.sqrt(n.blastCount || 0) * 0.42;
      return clamp(4.8 + bBoost, 4.8, 13.5);
    }
    if (n.k === "repo") {
      const fCount = (REPO_FEATURES.get(n.repo_name || n.name) || []).length;
      return clamp(5.0 + Math.sqrt(fCount) * 0.36, 5.0, 8.6);
    }
    if (STATE.lens === "health") {
      const hb = healthBucket(n);
      if (hb === "fail") return 6.2;
      return 4.8 + n.degNorm * 1.2;
    }
    if (STATE.lens === "gaps") {
      const sev = gapSeverity(n);
      if (sev >= 3) return 6.0;
      if (sev === 2) return 5.2;
      return 3.4 + n.degNorm * 1.2;
    }
    // Star Chart default: pinpoint astronomical stars varying subtly by degree
    return 2.3 + n.degNorm * 2.5;
  }

  function computeActiveFocus() {
    const activeId = STATE.isolated && STATE.selectedId
      ? STATE.selectedId
      : (STATE.hoverId || STATE.selectedId);
    if (!activeId || !NODE_BY_ID.has(activeId)) return null;

    if (STATE.isolated && STATE.selectedId) {
      const blast = computeBlast(STATE.selectedId);
      return { activeId: STATE.selectedId, mode: "blast", blast, set: blast.nodeSet };
    }

    const set = new Set([activeId]);
    for (const e of adj(activeId)) set.add(e.other);
    const n = NODE_BY_ID.get(activeId);
    const blast = n.k === "resource" ? computeBlast(activeId) : null;
    if (blast) {
      for (const fid of blast.featureIds) set.add(fid);
      for (const sid of blast.services) set.add(sid);
    }
    return { activeId, mode: "hover-select", blast, set };
  }

  /* ---------- 8. 60fps Monochrome Swiss Star-Chart Renderer ---------- */
  function drawSharpSquare(c, x, y, r) {
    c.beginPath();
    c.rect(x - r, y - r, r * 2, r * 2);
  }

  function drawDiamond(c, x, y, r) {
    const rr = r * 1.22;
    c.beginPath();
    c.moveTo(x, y - rr);
    c.lineTo(x + rr, y);
    c.lineTo(x, y + rr);
    c.lineTo(x - rr, y);
    c.closePath();
  }

  function drawCross(c, x, y, r) {
    const s = r * 0.78;
    c.beginPath();
    c.moveTo(x - s, y - s);
    c.lineTo(x + s, y + s);
    c.moveTo(x + s, y - s);
    c.lineTo(x - s, y + s);
  }

  function drawSonarRings(c, x, y, baseR, colorHex, fxTime, fxEnabled, maxScale = 2.8, seedOffset = 0) {
    // Expanding sonar rings (.lit-ring + .lit-ring2, 3.6s cubic-bezier(.16,1,.3,1) cycle, 1.8s stagger)
    const ringBase = Math.max(baseR * 1.9, 13.5);
    if (!fxEnabled) {
      c.save();
      c.strokeStyle = rgba(colorHex, 0.56);
      c.lineWidth = 1.15;
      c.beginPath();
      c.arc(x, y, ringBase * 1.35, 0, Math.PI * 2);
      c.stroke();
      c.restore();
      return;
    }
    c.save();
    c.lineWidth = 1.2;
    for (let k = 0; k < 2; k++) {
      const phase = (fxTime / 3.6 + k * 0.5 + seedOffset + 0.18) % 1;
      const radEase = 1 - Math.pow(1 - phase, 2.35);
      const rr = ringBase * lerp(0.55, maxScale, radEase);
      const op = Math.pow(1 - phase, 1.25) * 0.90;
      if (op > 0.02) {
        c.strokeStyle = rgba(colorHex, op);
        c.beginPath();
        c.arc(x, y, rr, 0, Math.PI * 2);
        c.stroke();
      }
    }
    c.restore();
  }

  function measureTrackedText(c, text, tracking) {
    if (!text.length) return 0;
    let w = 0;
    for (let i = 0; i < text.length; i++) {
      w += c.measureText(text[i]).width;
      if (i < text.length - 1) w += tracking;
    }
    return w;
  }

  function drawTrackedTextCentered(c, text, cx, cy, tracking) {
    const totalW = measureTrackedText(c, text, tracking);
    let x = cx - totalW / 2;
    const prevAlign = c.textAlign;
    c.textAlign = "left";
    for (let i = 0; i < text.length; i++) {
      const ch = text[i];
      c.fillText(ch, x, cy);
      x += c.measureText(ch).width + tracking;
    }
    c.textAlign = prevAlign;
    return totalW;
  }

  function quadPoint(x1, y1, cx, cy, x2, y2, t) {
    const u = 1 - t;
    return [
      u * u * x1 + 2 * u * t * cx + t * t * x2,
      u * u * y1 + 2 * u * t * cy + t * t * y2,
    ];
  }

  function edgeControlPoint(x1, y1, x2, y2, sign) {
    const dx = x2 - x1;
    const dy = y2 - y1;
    const dist = Math.hypot(dx, dy) || 1;
    const bend = clamp(dist * 0.10, 8, 42) * sign;
    return [
      (x1 + x2) / 2 - (dy / dist) * bend,
      (y1 + y2) / 2 + (dx / dist) * bend,
    ];
  }

  function renderFrame() {
    if (!viewW || !viewH) return;
    const p = pal();
    const isPaper = STATE.theme === "paper";
    const fxTime = STATE.fxTime;
    const fxEnabled = !prefersReducedMotion || STATE.tourSeeking;

    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

    /* ---- Layer 0: Pure Pitch-Black #000000 / Archival Paper Ground ---- */
    ctx.fillStyle = p.bg;
    ctx.fillRect(0, 0, viewW, viewH);

    const focus = computeActiveFocus();
    const activeNode = focus ? NODE_BY_ID.get(focus.activeId) : null;
    const isFiltering = Boolean(STATE.healthFilter || STATE.ownerFilter);
    const visNodes = visibleNodes();
    const visSet = new Set(visNodes.map((n) => n.id));

    // Blast shockwave distance computation (world space)
    let shockWorldR = Infinity;
    let shockCenter = null;
    let shockMaxR = 400;
    if (focus && focus.mode === "blast" && activeNode) {
      shockCenter = activeNode;
      let maxD = 260;
      for (const nid of focus.set) {
        const nd = NODE_BY_ID.get(nid);
        if (nd) maxD = Math.max(maxD, Math.hypot(nd.x - activeNode.x, nd.y - activeNode.y));
      }
      shockMaxR = maxD + 75;
      shockWorldR = fxEnabled ? easeOutCubic(STATE.shockProgress) * shockMaxR : shockMaxR;
    }

    /* ---- Layer 1: Pure-White Subtle Radial Cluster Mist Halos ---- */
    if (STATE.layers.features) {
      const globalHaloMult = focus ? (focus.mode === "blast" ? 0.32 : 0.42) : (STATE.lens === "gaps" ? 0.45 : 1);
      for (const c of CLUSTERS) {
        const [sx, sy] = worldToScreen(c.cx, c.cy);
        const sr = c.haloR * CAM.scale;
        if (sx + sr < -40 || sx - sr > viewW + 40 || sy + sr < -40 || sy - sr > viewH + 40) continue;

        const isClusterActive = activeNode && activeNode.clusterId === c.id;
        const mult = isClusterActive ? 1.25 : globalHaloMult;
        const peak = (isPaper ? 0.048 : 0.072) * mult;
        const mid = (isPaper ? 0.016 : 0.024) * mult;

        const grad = ctx.createRadialGradient(sx, sy, 0, sx, sy, sr);
        grad.addColorStop(0, `rgba(${p.haloRgb},${peak})`);
        grad.addColorStop(0.55, `rgba(${p.haloRgb},${mid})`);
        grad.addColorStop(1, `rgba(${p.haloRgb},0)`);
        ctx.fillStyle = grad;
        ctx.beginPath();
        ctx.arc(sx, sy, sr, 0, Math.PI * 2);
        ctx.fill();
      }
    }

    /* ---- Layer 2: Whisper-Fine Monochrome Hairline Bezier Edges + Active Illuminated Paths ---- */
    const activeEdges = [];
    if (STATE.layers.edges) {
      for (const e of EDGES) {
        const a = NODE_BY_ID.get(e.a);
        const b = NODE_BY_ID.get(e.b);
        if (!a || !b) continue;
        const bothVisible = visSet.has(e.a) && visSet.has(e.b);

        let isActive = false;
        let blastWaveReached = true;
        if (focus) {
          if (focus.mode === "blast") {
            isActive = focus.set.has(e.a) && focus.set.has(e.b) && e.t !== "in_repo";
            if (isActive && shockCenter) {
              const dA = Math.hypot(a.x - shockCenter.x, a.y - shockCenter.y);
              const dB = Math.hypot(b.x - shockCenter.x, b.y - shockCenter.y);
              blastWaveReached = Math.max(dA, dB) <= shockWorldR + 30;
            }
          } else {
            isActive = (e.a === focus.activeId || e.b === focus.activeId) ||
              (focus.blast && focus.set.has(e.a) && focus.set.has(e.b) && (e.t === "runs_on" || e.t === "dependencies"));
          }
        }

        if (!bothVisible && !isActive) continue;

        const [x1, y1] = worldToScreen(a.x, a.y);
        const [x2, y2] = worldToScreen(b.x, b.y);
        if (Math.max(x1, x2) < -60 || Math.min(x1, x2) > viewW + 60 || Math.max(y1, y2) < -60 || Math.min(y1, y2) > viewH + 60) {
          continue;
        }

        const [cx, cy] = edgeControlPoint(x1, y1, x2, y2, e.curveSign);

        if (isActive && blastWaveReached) {
          activeEdges.push({ e, x1, y1, cx, cy, x2, y2, a, b });
          continue;
        }

        // Rest hairline edge: intra-cluster / local at ~0.11, cross-cluster / repo quieter at ~0.055
        const isIntra = a.clusterId && b.clusterId && a.clusterId === b.clusterId;
        const isLongCross = e.t === "in_repo" || e.t === "deploys_from" || (a.k === "feature" && b.k === "feature" && !isIntra);
        let alpha = isLongCross ? (isPaper ? 0.055 : 0.052) : (isPaper ? 0.115 : 0.11);

        if (focus) {
          alpha = focus.mode === "blast" ? 0.022 : 0.030;
        } else if (isFiltering) {
          const hit = matchesHealthOrOwnerFilter(a) || matchesHealthOrOwnerFilter(b);
          alpha = hit ? 0.18 : 0.022;
        } else if (STATE.lens === "gaps") {
          alpha = 0.042;
        } else if (STATE.lens === "health") {
          alpha = isIntra ? 0.10 : 0.042;
        }

        ctx.strokeStyle = `rgba(${p.edgeRgb},${alpha})`;
        ctx.lineWidth = isLongCross ? 0.55 : 0.72;
        ctx.beginPath();
        ctx.moveTo(x1, y1);
        ctx.quadraticCurveTo(cx, cy, x2, y2);
        ctx.stroke();
      }

      // Active illuminated edges + delicate minimal traveling photon dots
      const activeIsFailFeature = activeNode && activeNode.k === "feature" && healthBucket(activeNode) === "fail";
      const activeIsFeature = activeNode && activeNode.k === "feature";

      for (const item of activeEdges) {
        const { e, x1, y1, cx, cy, x2, y2 } = item;
        const isBlast = focus && focus.mode === "blast";
        const directTouch = focus && (e.a === focus.activeId || e.b === focus.activeId);

        let col = p.ink;
        let lineAlpha = directTouch ? 0.72 : 0.36;
        let lineW = directTouch ? 1.15 : 0.85;

        if (isBlast) {
          const hopA = focus.blast.hopMap.get(e.a)?.hop ?? 0;
          const hopB = focus.blast.hopMap.get(e.b)?.hop ?? 0;
          const maxHop = Math.max(hopA, hopB);
          if (maxHop <= 1) {
            col = p.fail;
            lineAlpha = 0.82;
            lineW = 1.25;
          } else if (maxHop === 2) {
            col = p.failSoft;
            lineAlpha = 0.56;
            lineW = 0.95;
          } else {
            col = p.ink;
            lineAlpha = 0.42;
            lineW = 0.8;
          }
        } else if (activeIsFailFeature) {
          col = p.fail;
          lineAlpha = directTouch ? 0.78 : 0.42;
        } else if (activeIsFeature && directTouch) {
          col = p.pass;
          lineAlpha = 0.70;
        }

        ctx.strokeStyle = rgba(col, lineAlpha);
        ctx.lineWidth = lineW;
        ctx.beginPath();
        ctx.moveTo(x1, y1);
        ctx.quadraticCurveTo(cx, cy, x2, y2);
        ctx.stroke();

        // Delicate minimal traveling photon dots (surgical Swiss precision, zero fuzzy neon clouds)
        if (fxEnabled) {
          const packetCount = directTouch ? 2 : 1;
          const speed = isBlast ? 0.42 : 0.34;
          for (let pk = 0; pk < packetCount; pk++) {
            const u = (fxTime * speed + e.phase + pk * 0.5) % 1;
            const tPos = isBlast ? (1 - u) : u;
            const [px, py] = quadPoint(x1, y1, cx, cy, x2, y2, tPos);

            const tailStep = isBlast ? 0.055 : -0.055;
            const tTail = clamp(tPos + tailStep, 0, 1);
            const [tx, ty] = quadPoint(x1, y1, cx, cy, x2, y2, tTail);

            const tailGrad = ctx.createLinearGradient(tx, ty, px, py);
            tailGrad.addColorStop(0, rgba(col, 0));
            tailGrad.addColorStop(1, rgba(col, 0.85));
            ctx.strokeStyle = tailGrad;
            ctx.lineWidth = directTouch ? 1.5 : 1.15;
            ctx.beginPath();
            ctx.moveTo(tx, ty);
            ctx.lineTo(px, py);
            ctx.stroke();

            ctx.fillStyle = col;
            ctx.beginPath();
            ctx.arc(px, py, directTouch ? 2.1 : 1.6, 0, Math.PI * 2);
            ctx.fill();
          }
        }
      }
    }

    /* ---- Layer 3: Expanding Surgical #f2665f Coral Blast Shockwave Rings ---- */
    if (focus && focus.mode === "blast" && shockCenter) {
      const [ex, ey] = worldToScreen(shockCenter.x, shockCenter.y);
      const waveScreenR = shockWorldR * CAM.scale;
      const prog = STATE.shockProgress;

      // Delicate concentric coral radar distance rings
      ctx.save();
      ctx.strokeStyle = rgba(p.fail, isPaper ? 0.16 : 0.15);
      ctx.lineWidth = 0.85;
      ctx.setLineDash([3, 7]);
      for (const mult of [0.38, 0.72, 1.0]) {
        const rr = shockMaxR * mult * CAM.scale;
        ctx.beginPath();
        ctx.arc(ex, ey, rr, 0, Math.PI * 2);
        ctx.stroke();
      }
      ctx.restore();

      // Primary expanding coral shockwave crest
      if (prog < 0.995 && waveScreenR > 4) {
        const fade = Math.sin(clamp(prog, 0, 1) * Math.PI);
        const band = clamp(waveScreenR * 0.10, 14, 38);
        const swGrad = ctx.createRadialGradient(ex, ey, Math.max(1, waveScreenR - band), ex, ey, waveScreenR + 2);
        swGrad.addColorStop(0, rgba(p.fail, 0));
        swGrad.addColorStop(0.75, rgba(p.fail, 0.16 * fade));
        swGrad.addColorStop(1, rgba(p.fail, 0));
        ctx.fillStyle = swGrad;
        ctx.beginPath();
        ctx.arc(ex, ey, waveScreenR + 2, 0, Math.PI * 2);
        ctx.fill();

        ctx.strokeStyle = rgba(p.fail, 0.86 * fade);
        ctx.lineWidth = 1.5;
        ctx.beginPath();
        ctx.arc(ex, ey, waveScreenR, 0, Math.PI * 2);
        ctx.stroke();
      }

      // Continuous coral sonar heartbeat rings radiating from blast epicenter
      if (fxEnabled) {
        for (let k = 0; k < 2; k++) {
          const rp = (fxTime / 3.4 + k * 0.5) % 1;
          const eased = easeOutExpo(rp);
          const rr = 14 + eased * (shockMaxR * 0.42 * CAM.scale);
          ctx.strokeStyle = rgba(p.fail, (1 - eased) * 0.42);
          ctx.lineWidth = 1.15;
          ctx.beginPath();
          ctx.arc(ex, ey, rr, 0, Math.PI * 2);
          ctx.stroke();
        }
      }
    }

    /* ---- Layer 4: Swiss Monochrome Star-Chart Nodes + Surgical 2-Color Signals ---- */
    const scaleFactor = clamp(Math.pow(CAM.scale, 0.52), 0.74, 1.80);
    const drawOrder = [];

    for (const n of visNodes) {
      const [sx, sy] = worldToScreen(n.x, n.y);
      if (sx < -48 || sx > viewW + 48 || sy < -48 || sy > viewH + 48) continue;

      let lit = true;
      let alpha = 1.0;
      let blastHop = -1;
      let flashBoost = 0;

      if (focus) {
        if (focus.mode === "blast") {
          const hopInfo = focus.blast.hopMap.get(n.id);
          if (hopInfo) {
            const distFromEpi = shockCenter ? Math.hypot(n.x - shockCenter.x, n.y - shockCenter.y) : 0;
            const reached = distFromEpi <= shockWorldR + 14;
            if (reached) {
              lit = true;
              alpha = 1.0;
              blastHop = hopInfo.hop;
              const waveDelta = shockWorldR - distFromEpi;
              if (waveDelta >= -12 && waveDelta < 80 && STATE.shockProgress < 0.99) {
                flashBoost = clamp(1 - Math.abs(waveDelta - 18) / 64, 0, 1);
              }
            } else {
              lit = false;
              alpha = 0.10;
            }
          } else {
            lit = false;
            alpha = 0.10;
          }
        } else {
          lit = focus.set.has(n.id);
          alpha = lit ? 1.0 : 0.14;
        }
      } else if (isFiltering) {
        lit = matchesHealthOrOwnerFilter(n);
        alpha = lit ? 1.0 : 0.11;
      } else if (STATE.lens === "gaps") {
        if (n.k !== "feature") {
          lit = false;
          alpha = 0.18;
        } else {
          const sev = gapSeverity(n);
          lit = sev >= 2;
          alpha = sev >= 2 ? 1.0 : sev === 1 ? 0.52 : 0.24;
        }
      } else if (STATE.lens === "blast") {
        if (n.k === "resource" && n.blastCount >= 8) { lit = true; alpha = 1.0; }
        else if (n.k === "repo") { lit = true; alpha = 0.58; }
        else { lit = false; alpha = 0.24; }
      }

      const isSelected = n.id === STATE.selectedId;
      const isHover = n.id === STATE.hoverId;
      const hb = healthBucket(n);
      const isFail = n.k === "feature" && hb === "fail";
      const zRank = isSelected ? 5 : isHover ? 4 : (isFail && (STATE.lens === "health" || STATE.lens === "gaps")) ? 3 : lit ? (n.k === "resource" ? 2 : 1) : 0;

      drawOrder.push({ n, sx, sy, lit, alpha, blastHop, flashBoost, isSelected, isHover, hb, isFail, zRank });
    }

    drawOrder.sort((a, b) => a.zRank - b.zRank);

    const labelCandidates = [];

    for (const item of drawOrder) {
      const { n, sx, sy, lit, alpha, blastHop, flashBoost, isSelected, isHover, hb, isFail } = item;
      const baseR = nodeRadius(n) * scaleFactor;
      const r = baseR * (isSelected ? 1.32 : isHover ? 1.18 : 1) + flashBoost * 2.8;

      // 1) Expanding sonar rings
      if (isSelected) {
        const ringCol = (focus && focus.mode === "blast") || isFail ? p.fail : (n.k === "feature" ? p.pass : p.ink);
        drawSonarRings(ctx, sx, sy, r, ringCol, fxTime, fxEnabled, 3.0, 0);
      } else if (isFail && (STATE.lens === "health" || STATE.lens === "gaps") && (lit || !focus)) {
        drawSonarRings(ctx, sx, sy, r, p.fail, fxTime, fxEnabled, 2.75, n.seed);
      } else if (STATE.lens === "blast" && !focus && n.k === "resource" && n.blastCount >= 25) {
        drawSonarRings(ctx, sx, sy, r, p.fail, fxTime, fxEnabled, 2.4, n.seed);
      }

      // 2) Subtle whisper glow ONLY for active/selected node or pulsing failing canary (never rainbow glow soup!)
      if (!isPaper && (isSelected || (isFail && (STATE.lens === "health" || STATE.lens === "gaps") && lit))) {
        const glowCol = (focus && focus.mode === "blast") || isFail ? p.fail : (n.k === "feature" ? p.pass : p.ink);
        const glowR = r * 3.4 + flashBoost * 10;
        const glow = ctx.createRadialGradient(sx, sy, r * 0.2, sx, sy, glowR);
        glow.addColorStop(0, rgba(glowCol, isSelected ? 0.30 : 0.22));
        glow.addColorStop(1, rgba(glowCol, 0));
        ctx.fillStyle = glow;
        ctx.beginPath();
        ctx.arc(sx, sy, glowR, 0, Math.PI * 2);
        ctx.fill();
      }

      // 3) Draw crisp node silhouette
      ctx.save();
      ctx.globalAlpha = alpha;

      if (n.k === "resource") {
        // Hollow square □ (stroke rgba(255,255,255,0.52), fill #000000)
        let strokeCol = p.serviceStroke;
        let lineW = 1.15;
        let coreCol = null;

        if (blastHop === 0) {
          strokeCol = p.fail;
          lineW = 1.9;
          coreCol = p.fail;
        } else if (blastHop === 1) {
          strokeCol = p.fail;
          lineW = 1.6;
          coreCol = p.fail;
        } else if (blastHop >= 2) {
          strokeCol = p.failSoft;
          lineW = 1.4;
        } else if (isSelected || isHover) {
          strokeCol = p.ink;
          lineW = 1.75;
          coreCol = p.ink;
        } else if (STATE.lens === "blast" && !focus) {
          if (n.blastCount >= 25) { strokeCol = p.fail; lineW = 1.65; coreCol = p.fail; }
          else if (n.blastCount >= 10) { strokeCol = p.ink; lineW = 1.35; }
        } else if (STATE.lens === "health") {
          strokeCol = isPaper ? "rgba(9,9,11,0.22)" : "rgba(255,255,255,0.22)";
          lineW = 0.9;
        }

        drawSharpSquare(ctx, sx, sy, r);
        ctx.fillStyle = p.bg;
        ctx.fill();
        ctx.strokeStyle = flashBoost > 0.45 ? p.ink : strokeCol;
        ctx.lineWidth = lineW;
        ctx.stroke();

        // Subtle inner pinpoint or DB lines when active or in blast focus
        if (coreCol || (CAM.scale > 1.35 && lit)) {
          ctx.fillStyle = coreCol || strokeCol;
          if (n.t === "database") {
            const bw = r * 0.9;
            ctx.fillRect(sx - bw / 2, sy - r * 0.34, bw, 1.15);
            ctx.fillRect(sx - bw / 2, sy - 0.55, bw, 1.15);
            ctx.fillRect(sx - bw / 2, sy + r * 0.34 - 1.1, bw, 1.15);
          } else {
            ctx.beginPath();
            ctx.arc(sx, sy, Math.max(1.5, r * 0.22), 0, Math.PI * 2);
            ctx.fill();
          }
        }
      } else if (n.k === "repo") {
        // Hollow diamond ◇ (stroke rgba(255,255,255,0.38), fill #000000)
        let strokeCol = p.repoStroke;
        let lineW = 1.05;
        if (blastHop === 0) { strokeCol = p.fail; lineW = 1.8; }
        else if (blastHop >= 1) { strokeCol = p.failSoft; lineW = 1.4; }
        else if (isSelected || isHover) { strokeCol = p.ink; lineW = 1.65; }
        else if (STATE.lens === "health") {
          strokeCol = isPaper ? "rgba(9,9,11,0.20)" : "rgba(255,255,255,0.20)";
          lineW = 0.85;
        }

        drawDiamond(ctx, sx, sy, r);
        ctx.fillStyle = p.bg;
        ctx.fill();
        ctx.strokeStyle = strokeCol;
        ctx.lineWidth = lineW;
        ctx.stroke();
      } else {
        // Feature ●
        if (blastHop >= 0) {
          // Blast isolation hop hierarchy: 0/1 = #f2665f, 2 = soft coral, 3+ = white w/ coral hairline
          ctx.beginPath();
          ctx.arc(sx, sy, r + (blastHop <= 1 ? 1.2 : 0.4), 0, Math.PI * 2);
          if (blastHop <= 1) {
            ctx.fillStyle = flashBoost > 0.5 ? p.ink : p.fail;
            ctx.fill();
          } else if (blastHop === 2) {
            ctx.fillStyle = flashBoost > 0.5 ? p.ink : p.failSoft;
            ctx.fill();
          } else {
            ctx.fillStyle = p.ink;
            ctx.fill();
            ctx.strokeStyle = rgba(p.fail, 0.7);
            ctx.lineWidth = 1.0;
            ctx.stroke();
          }
        } else if (isSelected) {
          // Selected / active feature: vivid #63d693 emerald (or #f2665f if failing)
          ctx.beginPath();
          ctx.arc(sx, sy, Math.max(r, 5.2), 0, Math.PI * 2);
          ctx.fillStyle = isFail ? p.fail : p.pass;
          ctx.fill();
        } else if (STATE.lens === "health") {
          // Swiss star-chart health dot grammar
          if (hb === "live") {
            ctx.beginPath();
            ctx.arc(sx, sy, r, 0, Math.PI * 2);
            ctx.fillStyle = p.pass;
            ctx.fill();
          } else if (hb === "fail") {
            ctx.beginPath();
            ctx.arc(sx, sy, r + 0.5, 0, Math.PI * 2);
            ctx.fillStyle = p.fail;
            ctx.fill();
          } else if (hb === "never") {
            ctx.beginPath();
            ctx.arc(sx, sy, r, 0, Math.PI * 2);
            ctx.fillStyle = p.never;
            ctx.fill();
          } else if (hb === "none") {
            ctx.beginPath();
            ctx.arc(sx, sy, r, 0, Math.PI * 2);
            ctx.fillStyle = p.bg;
            ctx.fill();
            ctx.strokeStyle = p.nocheck;
            ctx.lineWidth = 1.3;
            ctx.stroke();
          } else if (hb === "planned") {
            ctx.beginPath();
            ctx.arc(sx, sy, r, 0, Math.PI * 2);
            ctx.fillStyle = p.bg;
            ctx.fill();
            ctx.strokeStyle = p.nocheck;
            ctx.lineWidth = 1.25;
            ctx.setLineDash([2.4, 2.4]);
            ctx.stroke();
            ctx.setLineDash([]);
          } else {
            // Retired: subtle muted cross
            drawCross(ctx, sx, sy, r);
            ctx.strokeStyle = p.retired;
            ctx.lineWidth = 1.25;
            ctx.stroke();
          }
        } else if (STATE.lens === "gaps") {
          if (hb === "fail") {
            ctx.beginPath();
            ctx.arc(sx, sy, r, 0, Math.PI * 2);
            ctx.fillStyle = p.fail;
            ctx.fill();
          } else if (hb === "none") {
            ctx.beginPath();
            ctx.arc(sx, sy, r, 0, Math.PI * 2);
            ctx.fillStyle = p.bg;
            ctx.fill();
            ctx.strokeStyle = p.ink;
            ctx.lineWidth = 1.55;
            ctx.stroke();
          } else if (hb === "never") {
            ctx.beginPath();
            ctx.arc(sx, sy, r, 0, Math.PI * 2);
            ctx.fillStyle = p.never;
            ctx.fill();
          } else if (hb === "live") {
            ctx.beginPath();
            ctx.arc(sx, sy, r, 0, Math.PI * 2);
            ctx.fillStyle = rgba(p.pass, 0.34);
            ctx.fill();
          } else {
            ctx.beginPath();
            ctx.arc(sx, sy, r * 0.85, 0, Math.PI * 2);
            ctx.fillStyle = p.retired;
            ctx.fill();
          }
        } else {
          // Default Star Chart (and Blast resting): pure monochrome pinpoint white stars with subtle twinkle
          let starAlpha = n.baseAlpha;
          if (lit && !focus && n.twinkle && fxEnabled) {
            const tw = 0.5 + 0.5 * Math.sin(fxTime * ((Math.PI * 2) / 6.0) + n.twinklePhase);
            starAlpha = lerp(0.32, 0.96, tw);
          } else if (focus && lit) {
            starAlpha = 1.0;
          }
          ctx.globalAlpha = alpha * starAlpha;
          ctx.beginPath();
          ctx.arc(sx, sy, r, 0, Math.PI * 2);
          ctx.fillStyle = isHover ? (isFail ? p.fail : p.pass) : p.ink;
          ctx.fill();
        }
      }

      // Crisp hover outer hairline ring
      if (isHover && !isSelected) {
        ctx.globalAlpha = 0.85;
        ctx.strokeStyle = n.k === "feature" ? (isFail ? p.fail : p.pass) : p.ink;
        ctx.lineWidth = 1.15;
        if (n.k === "resource") {
          drawSharpSquare(ctx, sx, sy, r + 3.5);
          ctx.stroke();
        } else if (n.k === "repo") {
          drawDiamond(ctx, sx, sy, r + 3.5);
          ctx.stroke();
        } else {
          ctx.beginPath();
          ctx.arc(sx, sy, r + 3.5, 0, Math.PI * 2);
          ctx.stroke();
        }
      }

      ctx.restore();

      // Queue node label candidates cleanly
      const zoomNodeAlpha = smoothstep(1.28, 2.25, CAM.scale);
      const isDirectActive = isSelected || isHover;
      const isFocusNeighbor = focus && lit && (focus.mode === "hover-select" || focus.blast?.hopMap.get(n.id)?.hop <= 1);
      const isBlastTopHub = !focus && STATE.lens === "blast" && n.k === "resource" && n.blastCount >= 12;
      const isHealthFail = isFail && (STATE.lens === "health" || STATE.lens === "gaps") && !focus;
      const isCoreAnchor = !focus && n.k === "resource" && n.id === "db-postgres-primary";
      const isRepoVisible = n.k === "repo" && !focus && CAM.scale >= 0.48 && STATE.lens !== "health" && STATE.lens !== "gaps";

      let labelAlpha = 0;
      let priority = 0;
      let labelStyle = "quiet"; // "active" | "fail" | "neighbor" | "quiet"

      if (isDirectActive) {
        labelAlpha = 1.0;
        priority = 100;
        labelStyle = (focus && focus.mode === "blast") || isFail ? "fail" : (n.k === "feature" ? "active" : "neighbor");
      } else if (isHealthFail) {
        labelAlpha = 0.96;
        priority = 90;
        labelStyle = "fail";
      } else if (isBlastTopHub) {
        labelAlpha = 0.94;
        priority = 84;
        labelStyle = n.blastCount >= 25 ? "fail" : "neighbor";
      } else if (isFocusNeighbor) {
        labelAlpha = 0.90;
        priority = 72 + (n.k === "resource" ? 12 : n.degNorm * 10);
        labelStyle = focus.mode === "blast" && blastHop <= 1 ? "fail" : "neighbor";
      } else if (isFiltering && lit) {
        labelAlpha = 0.88;
        priority = 66 + n.degNorm * 10;
        labelStyle = isFail ? "fail" : "neighbor";
      } else if (isCoreAnchor && STATE.lens === "starchart") {
        labelAlpha = 0.62;
        priority = 55;
        labelStyle = "quiet";
      } else if (isRepoVisible) {
        labelAlpha = smoothstep(0.42, 0.85, CAM.scale) * (isPaper ? 0.56 : 0.50);
        priority = 42;
        labelStyle = "quiet";
      } else if (zoomNodeAlpha > 0.04 && lit && !focus) {
        labelAlpha = zoomNodeAlpha * 0.82;
        priority = 20 + n.degNorm * 24;
        labelStyle = "neighbor";
      }

      if (labelAlpha > 0.03) {
        labelCandidates.push({
          n, sx, sy, r, labelAlpha, priority, labelStyle,
          mustDraw: isDirectActive || isHealthFail,
        });
      }
    }

    /* ---- Layer 5: Quiet Uppercase Tracked Area Labels + 4-Way Collision-Free Hairline Node Tags ---- */
    const placedBoxes = [];
    const safeRight = STATE.selectedId && viewW > 760 ? viewW - 486 : viewW - 18;
    const boxesOverlap = (a, b) => !(a.x2 < b.x1 || a.x1 > b.x2 || a.y2 < b.y1 || a.y1 > b.y2);
    const overlapsAny = (box) => placedBoxes.some((b) => boxesOverlap(box, b));

    // Pre-collect visible lit/resource node hitboxes so labels never sit on top of sibling nodes
    const nodeObstacles = [];
    for (const item of drawOrder) {
      if (item.lit || item.n.k === "resource") {
        const pad = item.n.k === "resource" ? 9 : 6;
        nodeObstacles.push({
          id: item.n.id,
          x1: item.sx - pad,
          y1: item.sy - pad,
          x2: item.sx + pad,
          y2: item.sy + pad,
        });
      }
    }
    const hitsOtherNode = (box, selfId) => nodeObstacles.some((ob) => ob.id !== selfId && boxesOverlap(box, ob));

    // Step 5A: Quiet uppercase tracked Swiss area labels (GEIST 11px, letter-spacing: 0.14em, rgba(255,255,255,0.38))
    const areaBaseFade = (1 - smoothstep(1.55, 2.45, CAM.scale));
    if (STATE.layers.features && areaBaseFade > 0.03) {
      ctx.save();
      ctx.font = "400 11px 'Geist', 'Helvetica Neue', Arial, sans-serif";
      ctx.textBaseline = "middle";
      const tracking = 1.54; // 0.14em at 11px

      for (const c of CLUSTERS) {
        const [sx, sy] = worldToScreen(c.cx, c.cy - c.radius - 13);
        const txt = `${c.label.toUpperCase()}  ${c.ids.length}`;
        const tw = measureTrackedText(ctx, txt, tracking);
        if (sx - tw / 2 < 18 || sx + tw / 2 > safeRight - 14 || sy < 66 || sy > viewH - 54) continue;

        const isClusterActive = activeNode && activeNode.clusterId === c.id;
        const zoomBright = smoothstep(0.75, 1.35, CAM.scale) * 0.24;
        let alpha = (isPaper ? 0.48 : 0.40) + zoomBright;
        if (isClusterActive) alpha = 0.88;
        else if (focus) alpha *= focus.mode === "blast" ? 0.62 : 0.34;
        alpha *= areaBaseFade;
        if (alpha < 0.04) continue;

        const box = { x1: sx - tw / 2 - 8, y1: sy - 11, x2: sx + tw / 2 + 8, y2: sy + 11 };
        if (overlapsAny(box)) continue;
        placedBoxes.push(box);

        ctx.shadowColor = p.shadowBg;
        ctx.shadowBlur = 8;
        ctx.fillStyle = `rgba(${p.labelInk},${clamp(alpha, 0, 0.92)})`;
        drawTrackedTextCentered(ctx, txt, sx, sy, tracking);
        ctx.shadowBlur = 0;
      }
      ctx.restore();
    }

    // Step 5B: 4-way collision-free Swiss hairline node labels (dodging area labels, sibling labels & sibling nodes!)
    labelCandidates.sort((a, b) => b.priority - a.priority);
    const maxLabels = focus ? 20 : 22;
    let shown = 0;

    ctx.save();
    ctx.textAlign = "left";
    ctx.textBaseline = "middle";
    for (const item of labelCandidates) {
      if (shown >= maxLabels && !item.mustDraw) break;
      const { n, sx, sy, r, labelAlpha, labelStyle, mustDraw } = item;
      const isPrimary = labelStyle === "active" || labelStyle === "fail";
      const isQuiet = labelStyle === "quiet";

      ctx.font = isQuiet
        ? "400 10px 'Geist Mono', ui-monospace, Menlo, monospace"
        : isPrimary
          ? "500 11.5px 'Geist', 'Helvetica Neue', sans-serif"
          : "400 10.5px 'Geist', 'Helvetica Neue', sans-serif";

      let labelText = n.k === "resource" && STATE.lens === "blast" && !focus && n.blastCount >= 12
        ? `${n.id} · ${n.blastCount}`
        : (n.k === "repo" ? (n.repo_name || n.name) : (isPrimary ? n.name : n.id));
      if (labelText.length > 32) labelText = `${labelText.slice(0, 30)}…`;

      const tw = ctx.measureText(labelText).width;
      const padX = isQuiet ? 4 : 7;
      const bw = tw + padX * 2;
      const bh = isQuiet ? 16 : 20;

      const offsets = [
        { x1: sx + r + 8, y1: sy - bh / 2 },
        { x1: sx - r - 8 - bw, y1: sy - bh / 2 },
        { x1: sx - bw / 2, y1: sy + r + 8 },
        { x1: sx - bw / 2, y1: sy - r - 8 - bh },
      ];

      let chosen = null;
      // Pass 1: find placement dodging both labels AND other visible nodes
      for (const cand of offsets) {
        const box = { x1: cand.x1, y1: cand.y1, x2: cand.x1 + bw, y2: cand.y1 + bh };
        if (box.x1 < 14 || box.x2 > safeRight || box.y1 < 62 || box.y2 > viewH - 54) continue;
        const padBox = { x1: box.x1 - 3, y1: box.y1 - 3, x2: box.x2 + 3, y2: box.y2 + 3 };
        if (!overlapsAny(padBox) && !hitsOtherNode(box, n.id)) { chosen = { box, padBox }; break; }
      }
      // Pass 2: fallback for high-priority labels avoiding label overlaps only
      if (!chosen && !isQuiet) {
        for (const cand of offsets) {
          const box = { x1: cand.x1, y1: cand.y1, x2: cand.x1 + bw, y2: cand.y1 + bh };
          if (box.x1 < 14 || box.x2 > safeRight || box.y1 < 62 || box.y2 > viewH - 54) continue;
          const padBox = { x1: box.x1 - 3, y1: box.y1 - 3, x2: box.x2 + 3, y2: box.y2 + 3 };
          if (!overlapsAny(padBox)) { chosen = { box, padBox }; break; }
        }
      }
      if (!chosen && mustDraw) {
        const x1 = clamp(sx + r + 8, 14, Math.max(14, safeRight - bw));
        const y1 = clamp(sy - bh / 2, 64, viewH - 56 - bh);
        const box = { x1, y1, x2: x1 + bw, y2: y1 + bh };
        chosen = { box, padBox: box };
      }
      if (!chosen) continue;

      placedBoxes.push(chosen.padBox);
      shown++;

      const box = chosen.box;
      ctx.globalAlpha = labelAlpha;

      if (isQuiet) {
        ctx.shadowColor = p.shadowBg;
        ctx.shadowBlur = 6;
        ctx.fillStyle = `rgba(${p.labelInk},0.9)`;
        ctx.fillText(labelText, box.x1 + padX, (box.y1 + box.y2) / 2 + 0.5);
        ctx.shadowBlur = 0;
      } else {
        const rr = 4;
        ctx.beginPath();
        ctx.moveTo(box.x1 + rr, box.y1);
        ctx.lineTo(box.x2 - rr, box.y1);
        ctx.quadraticCurveTo(box.x2, box.y1, box.x2, box.y1 + rr);
        ctx.lineTo(box.x2, box.y2 - rr);
        ctx.quadraticCurveTo(box.x2, box.y2, box.x2 - rr, box.y2);
        ctx.lineTo(box.x1 + rr, box.y2);
        ctx.quadraticCurveTo(box.x1, box.y2, box.x1, box.y2 - rr);
        ctx.lineTo(box.x1, box.y1 + rr);
        ctx.quadraticCurveTo(box.x1, box.y1, box.x1 + rr, box.y1);
        ctx.closePath();

        ctx.fillStyle = isPaper ? "rgba(252,251,248,0.95)" : "rgba(6,6,6,0.94)";
        ctx.fill();

        const borderCol = labelStyle === "active"
          ? rgba(p.pass, 0.72)
          : labelStyle === "fail"
            ? rgba(p.fail, 0.76)
            : (isPaper ? "rgba(9,9,11,0.18)" : "rgba(255,255,255,0.20)");
        ctx.strokeStyle = borderCol;
        ctx.lineWidth = isPrimary ? 1.05 : 0.8;
        ctx.stroke();

        ctx.fillStyle = labelStyle === "active"
          ? p.pass
          : labelStyle === "fail"
            ? (isPaper ? p.fail : "#ffffff")
            : p.ink;
        ctx.fillText(labelText, box.x1 + padX, (box.y1 + box.y2) / 2 + 0.5);
      }
    }
    ctx.restore();
  }

  /* ---------- 9. UI Rendering: Ribbon, .hero-key Legend, Blast Pill, #060606 Drawer, Palette ---------- */
  function statusDotEl(n) {
    const st = statusInfo(n);
    if (st.dotKind === "cross") {
      return svgEl("svg", { width: 9, height: 9, viewBox: "0 0 10 10", "aria-hidden": "true" },
        svgEl("path", { d: "M2 2l6 6M8 2l-6 6", stroke: st.color, "stroke-width": 1.3, fill: "none" })
      );
    }
    if (st.dotKind === "hollow") return h("span", { class: "fm-pill-dot is-hollow" });
    if (st.dotKind === "dashed") return h("span", { class: "fm-pill-dot is-dashed" });
    return h("span", { class: "fm-pill-dot", style: `--c:${st.color}` });
  }

  function nodeKindDotEl(n) {
    if (n.k === "resource") return h("span", { class: "fm-pill-dot is-sq" });
    if (n.k === "repo") return h("span", { class: "fm-pill-dot is-dia" });
    return statusDotEl(n);
  }

  function checkBadgeEl(n) {
    const st = statusInfo(n);
    return h("span", { class: `fm-pill ${st.cls}` }, statusDotEl(n), st.label);
  }

  function renderHealthRibbon() {
    const el = $("health-ribbon");
    el.textContent = "";
    const pills = [
      { key: "", count: COUNTS.total, label: "All", color: "var(--ink-0)" },
      { key: "live", count: COUNTS.live, label: "Passed", color: "var(--pass)" },
      { key: "fail", count: COUNTS.fail, label: "Failing", color: "var(--fail)", alert: COUNTS.fail > 0 },
      { key: "never", count: COUNTS.never, label: "Never run", color: "var(--never)" },
      { key: "none", count: COUNTS.none, label: "No check", color: "var(--nocheck)", hollow: true },
    ];
    for (const p of pills) {
      const pressed = STATE.healthFilter === p.key && !STATE.ownerFilter;
      el.append(h("button", {
        type: "button",
        class: `fm-kpi${!p.key ? " is-all" : ""}${p.alert ? " is-alert" : ""}`,
        "aria-pressed": String(pressed),
        onclick: () => {
          stopTourIfInteractive();
          STATE.ownerFilter = "";
          STATE.healthFilter = STATE.healthFilter === p.key ? "" : p.key;
          if (STATE.healthFilter === "fail" && STATE.lens !== "health") {
            setLens("health", false);
          }
          renderHealthRibbon();
          renderBlastBanner();
        },
      },
        p.key ? h("span", { class: `dot${p.hollow ? " is-hollow" : ""}`, style: `--c:${p.color}` }) : null,
        h("b", null, fmt(p.count)),
        p.label
      ));
    }
  }

  function legendSvgIcon(kind) {
    const p = pal();
    if (kind === "pass") {
      return svgEl("svg", { width: 11, height: 11, viewBox: "0 0 12 12", "aria-hidden": "true" },
        svgEl("circle", { cx: 6, cy: 6, r: 4.4, fill: p.pass })
      );
    }
    if (kind === "fail") {
      return svgEl("svg", { width: 11, height: 11, viewBox: "0 0 12 12", "aria-hidden": "true" },
        svgEl("circle", { cx: 6, cy: 6, r: 4.4, fill: p.fail })
      );
    }
    if (kind === "fail-soft") {
      return svgEl("svg", { width: 11, height: 11, viewBox: "0 0 12 12", "aria-hidden": "true" },
        svgEl("circle", { cx: 6, cy: 6, r: 4.4, fill: p.failSoft })
      );
    }
    if (kind === "fail-sq") {
      return svgEl("svg", { width: 11, height: 11, viewBox: "0 0 12 12", "aria-hidden": "true" },
        svgEl("rect", { x: 2, y: 2, width: 8, height: 8, fill: p.bg, stroke: p.fail, "stroke-width": 1.4 })
      );
    }
    if (kind === "never") {
      return svgEl("svg", { width: 11, height: 11, viewBox: "0 0 12 12", "aria-hidden": "true" },
        svgEl("circle", { cx: 6, cy: 6, r: 4.4, fill: p.never })
      );
    }
    if (kind === "nocheck") {
      return svgEl("svg", { width: 11, height: 11, viewBox: "0 0 12 12", "aria-hidden": "true" },
        svgEl("circle", { cx: 6, cy: 6, r: 4.2, fill: p.bg, stroke: p.nocheck, "stroke-width": 1.25 })
      );
    }
    if (kind === "idea") {
      return svgEl("svg", { width: 11, height: 11, viewBox: "0 0 12 12", "aria-hidden": "true" },
        svgEl("circle", { cx: 6, cy: 6, r: 4.2, fill: p.bg, stroke: p.nocheck, "stroke-width": 1.25, "stroke-dasharray": "2.4 2.4" })
      );
    }
    if (kind === "retired") {
      return svgEl("svg", { width: 11, height: 11, viewBox: "0 0 12 12", "aria-hidden": "true" },
        svgEl("path", { d: "M2.6 2.6l6.8 6.8M9.4 2.6l-6.8 6.8", stroke: p.retired, "stroke-width": 1.3, fill: "none" })
      );
    }
    if (kind === "covered") {
      return svgEl("svg", { width: 11, height: 11, viewBox: "0 0 12 12", "aria-hidden": "true" },
        svgEl("circle", { cx: 6, cy: 6, r: 4.2, fill: rgba(p.pass, 0.35) })
      );
    }
    return svgEl("svg", { width: 11, height: 11, viewBox: "0 0 12 12", "aria-hidden": "true" },
      svgEl("circle", { cx: 6, cy: 6, r: 4.2, fill: p.ink })
    );
  }

  function renderLegend() {
    const el = $("legend-items");
    el.textContent = "";
    const items = [];

    if (STATE.lens === "starchart") {
      items.push({ kind: "pass", label: "active" });
    } else if (STATE.lens === "health") {
      items.push(
        { kind: "pass", label: "Passed" },
        { kind: "fail", label: "Failed" },
        { kind: "never", label: "Never run" },
        { kind: "nocheck", label: "No check" },
        { kind: "idea", label: "Idea" }
      );
      if (COUNTS.retired > 0) items.push({ kind: "retired", label: "Retired" });
    } else if (STATE.lens === "blast") {
      items.push(
        { kind: "fail-sq", label: "Critical hub (25+)" },
        { kind: "fail", label: "Direct hop" },
        { kind: "fail-soft", label: "Via services" },
        { kind: "white", label: "Transitive" }
      );
    } else {
      items.push(
        { kind: "fail", label: "Failing" },
        { kind: "nocheck", label: "No check" },
        { kind: "never", label: "Never run" },
        { kind: "covered", label: "Passed" }
      );
    }

    for (const it of items) {
      el.append(h("span", { class: "fm-legend-item" }, legendSvgIcon(it.kind), it.label));
    }
  }

  function renderBlastBanner() {
    const el = $("blast-banner");
    el.textContent = "";
    if (STATE.isolated && STATE.selectedId) {
      const b = computeBlast(STATE.selectedId);
      if (b) {
        el.className = "fm-blast-banner";
        el.hidden = false;
        el.append(
          h("span", { class: "fm-blast-pulse" }),
          h("span", { class: "fm-blast-headline" }, b.headline),
          h("span", { class: "fm-blast-sub" }, `· ${b.subline}`),
          h("button", {
            type: "button",
            class: "fm-blast-exit",
            onclick: () => {
              stopTourIfInteractive();
              setIsolated(false);
            },
          }, "Exit ×")
        );
        return;
      }
    }
    if (STATE.ownerFilter) {
      const cnt = FEATURES.filter((f) => f.owner === STATE.ownerFilter).length;
      el.className = "fm-blast-banner is-filter";
      el.hidden = false;
      el.append(
        h("span", { class: "fm-blast-headline" }, `Filtered by @${STATE.ownerFilter}`),
        h("span", { class: "fm-blast-sub" }, `· ${plural(cnt, "feature", "features")}`),
        h("button", {
          type: "button",
          class: "fm-blast-exit",
          onclick: () => {
            STATE.ownerFilter = "";
            renderHealthRibbon();
            renderBlastBanner();
          },
        }, "Clear ×")
      );
      return;
    }
    el.hidden = true;
  }

  function renderEgoDiagram(n) {
    const p = pal();
    let leftTitle = "Depends on", leftIds = [];
    let rightTitle = "Runs on", rightIds = [];

    if (n.k === "feature") {
      leftIds = outs(n.id, "depends_on");
      rightIds = outs(n.id, "runs_on");
      if (!rightIds.length) {
        rightTitle = "Depended on by";
        rightIds = inns(n.id, "depends_on");
      }
    } else if (n.k === "resource") {
      leftTitle = "Depends on";
      leftIds = outs(n.id, "dependencies");
      const b = computeBlast(n.id);
      rightTitle = "Direct features";
      rightIds = [...b.direct].sort();
    } else if (n.k === "repo") {
      leftTitle = "Deploys";
      leftIds = inns(n.id, "deploys_from");
      rightTitle = "Features";
      rightIds = (REPO_FEATURES.get(n.repo_name || n.name) || []).slice().sort();
    }

    const mkBtn = (id) => {
      const target = NODE_BY_ID.get(id);
      if (!target) return null;
      const ec = target.k === "feature"
        ? (healthBucket(target) === "fail" ? p.fail : healthBucket(target) === "live" ? p.pass : "var(--rule-strong)")
        : "var(--rule-strong)";
      return h("button", {
        type: "button",
        class: "fm-ego-node",
        style: `--ec:${ec}`,
        title: `${target.name} (${target.id})`,
        onclick: () => selectNode(id, { pushHistory: true, fly: true }),
      }, target.name);
    };

    const leftCol = h("div", { class: "fm-ego-col" },
      h("span", { class: "fm-ego-head" }, `${leftTitle} (${leftIds.length})`),
      leftIds.length ? leftIds.slice(0, 4).map(mkBtn) : h("span", { class: "fm-ego-empty" }, "None"),
      leftIds.length > 4 ? h("span", { class: "fm-ego-empty" }, `+${leftIds.length - 4} more`) : null
    );
    const rightCol = h("div", { class: "fm-ego-col" },
      h("span", { class: "fm-ego-head" }, `${rightTitle} (${rightIds.length})`),
      rightIds.length ? rightIds.slice(0, 4).map(mkBtn) : h("span", { class: "fm-ego-empty" }, "None"),
      rightIds.length > 4 ? h("span", { class: "fm-ego-empty" }, `+${rightIds.length - 4} more`) : null
    );

    const accent = nodeSignalAccent(n);
    return h("div", { class: "fm-ego-box" },
      h("div", { class: "fm-ego-grid" },
        leftCol,
        h("div", { class: "fm-ego-center", style: `--accent:${accent}` }, n.name),
        rightCol
      )
    );
  }

  function renderDrawer() {
    const drawer = $("drawer");
    if (!STATE.selectedId || !NODE_BY_ID.has(STATE.selectedId)) {
      drawer.classList.remove("is-open");
      drawer.setAttribute("aria-hidden", "true");
      document.body.classList.remove("has-drawer");
      return;
    }

    const n = NODE_BY_ID.get(STATE.selectedId);
    drawer.classList.add("is-open");
    drawer.setAttribute("aria-hidden", "false");
    document.body.classList.add("has-drawer");
    drawer.textContent = "";

    const blast = computeBlast(n.id);
    const isoLabel = STATE.isolated ? "Isolated · Show all" : "Isolate Blast Radius";
    const recordLabel = `${n.t} record`;

    // Iconic .term-bar (○ ○ ○) micro header accent
    const termBar = h("div", { class: "fm-term-bar" },
      h("div", { class: "fm-term-left" },
        h("span", { class: "fm-term-dots", "aria-hidden": "true" }, h("i"), h("i"), h("i")),
        h("span", { class: "fm-term-title" }, recordLabel)
      ),
      h("div", { class: "fm-term-nav" },
        STATE.drawerHistory.length ? h("button", {
          type: "button",
          class: "fm-btn-sm fm-btn-icon",
          title: "Back",
          onclick: () => {
            const prev = STATE.drawerHistory.pop();
            if (prev) selectNode(prev, { pushHistory: false, fly: true });
          },
        }, "←") : null,
        h("button", {
          type: "button",
          class: "fm-btn-sm fm-btn-icon",
          title: "Previous node (↑)",
          onclick: () => stepSelection(-1),
        }, "↑"),
        h("button", {
          type: "button",
          class: "fm-btn-sm fm-btn-icon",
          title: "Next node (↓)",
          onclick: () => stepSelection(1),
        }, "↓"),
        h("button", {
          type: "button",
          class: "fm-btn-sm fm-btn-icon",
          title: "Close inspector (Esc)",
          onclick: () => {
            stopTourIfInteractive();
            closeInspector();
          },
        }, "✕")
      )
    );

    const actionBar = h("div", { class: "fm-dr-actions" },
      h("div", { class: "fm-dr-actions-left" },
        h("button", {
          type: "button",
          class: "fm-btn-sm is-blast",
          "aria-pressed": String(STATE.isolated),
          onclick: () => {
            stopTourIfInteractive();
            setIsolated(!STATE.isolated);
          },
        }, isoLabel),
        h("button", {
          type: "button",
          class: "fm-btn-sm",
          onclick: () => copyText(n.id, "ID"),
        }, "Copy ID")
      ),
      h("span", { class: "mono", style: "font-size:10.5px;color:var(--faint)" }, n.id)
    );

    const body = h("div", { class: "fm-dr-body" });

    // Header: status pill + Geist 400 title + description
    const badges = [
      h("span", { class: "fm-pill" }, nodeKindDotEl(n), n.t),
      n.k === "feature"
        ? checkBadgeEl(n)
        : h("span", { class: `fm-pill${n.k === "resource" && blast && blast.featureIds.length >= 20 ? " is-blast-high" : ""}` },
            n.k === "resource" && blast ? blast.headline : (n.status || "active")
          ),
    ];

    body.append(h("div", { class: "fm-dr-head" },
      h("div", { class: "fm-dr-badges" }, badges),
      h("h2", null, n.name),
      n.desc ? h("p", { class: "fm-dr-desc" }, n.desc) : null
    ));

    // Crisp Monochrome 3-Column Ego Diagram
    body.append(renderEgoDiagram(n));

    // Metadata KV hairline table
    const kv = [];
    const addKv = (label, value) => {
      if (value != null && value !== "" && (!Array.isArray(value) || value.length)) kv.push([label, value]);
    };
    if (n.k === "feature") {
      const areaMeta = AREA_META.get(n.area);
      addKv("Area", areaMeta ? areaMeta.name : n.area);
      addKv("Status", n.status);
      addKv("Owner", n.owner && n.owner !== "unknown"
        ? h("button", {
            type: "button",
            class: "fm-link mono",
            onclick: () => {
              STATE.ownerFilter = n.owner;
              STATE.healthFilter = "";
              renderHealthRibbon();
              renderBlastBanner();
            },
          }, `@${n.owner}`)
        : "unknown");
      if (n.primary_repo) {
        const rid = REPO_BY_NAME.get(n.primary_repo);
        addKv("Primary repo", rid
          ? h("button", { type: "button", class: "fm-link mono", onclick: () => selectNode(rid, { pushHistory: true, fly: true }) }, n.primary_repo)
          : h("span", { class: "mono" }, n.primary_repo));
      }
      if (n.repos.length > 1) {
        addKv("Repos", h("span", { class: "mono" }, n.repos.join(", ")));
      }
      if (n.merged_into) {
        addKv("Merged into", h("button", {
          type: "button",
          class: "fm-link mono",
          onclick: () => selectNode(n.merged_into, { pushHistory: true, fly: true }),
        }, n.merged_into));
      }
      if (n.verified_at || n.verified_commit) {
        addKv("Verified", h("span", { class: "mono" }, [n.verified_at, n.verified_commit].filter(Boolean).join(" · ")));
      }
    } else if (n.k === "resource") {
      addKv("Owner", n.owner && n.owner !== "unknown" ? `@${n.owner}` : "unknown");
      addKv("Runtime", n.runtime);
      if (n.deploys_from) {
        addKv("Deploys from", h("span", { class: "mono" }, [n.deploys_from.repo, n.deploys_from.workflow].filter(Boolean).join(" · ")));
      }
      if (n.public_hosts.length) addKv("Hosts", h("span", { class: "mono" }, n.public_hosts.join(", ")));
      addKv("Health probe", n.health_check);
      addKv("Verified", n.verified_at);
    } else if (n.k === "repo") {
      addKv("Repo", h("span", { class: "mono" }, n.repo_name || n.name));
      addKv("Features", plural((REPO_FEATURES.get(n.repo_name || n.name) || []).length, "feature", "features"));
    }

    if (kv.length) {
      const dl = h("dl", { class: "fm-kv" });
      for (const [k, v] of kv) dl.append(h("dt", null, k), h("dd", null, v));
      body.append(dl);
    }

    // Surfaces & entry points
    if (n.k === "feature" && (n.surface_names.length || n.surfaces.length)) {
      const chips = [];
      for (const sn of n.surface_names) {
        chips.push(h("span", { class: "fm-surf-pill" },
          h("span", { class: "fm-surf-kind" }, sn.kind),
          h("span", null, sn.name)
        ));
      }
      for (const sw of n.surfaces) {
        chips.push(h("span", { class: "fm-pill" }, sw));
      }
      body.append(h("section", { class: "fm-dr-sec" },
        h("h3", null, "Surfaces", h("span", null, fmt(chips.length))),
        h("div", { class: "fm-chips" }, chips)
      ));
    }

    // Checks & last_check evidence
    if (n.k === "feature") {
      const lc = n.last_check;
      const isFail = lc && lc.result === "fail";
      const isPass = lc && lc.result === "pass";
      const sec = h("section", { class: "fm-dr-sec" },
        h("h3", null, "Checks & evidence", h("span", null, n.check_runs.length ? plural(n.check_runs.length, "check", "checks") : "none"))
      );
      if (lc) {
        sec.append(h("div", { class: `fm-check-card${isFail ? " is-fail" : isPass ? " is-pass" : ""}` },
          h("div", { class: "fm-dr-badges" },
            checkBadgeEl(n),
            lc.at ? h("span", { class: "mono", style: "font-size:10.5px;color:var(--muted)" }, `${relTime(lc.at)} · ${lc.at}`) : null
          ),
          lc.by ? h("div", { class: "mono", style: "font-size:11px;color:var(--muted)" }, `ran by ${lc.by}`) : null,
          lc.evidence && /^https?:\/\//.test(lc.evidence)
            ? h("a", { class: "fm-link mono", href: lc.evidence, target: "_blank", rel: "noopener noreferrer" }, "View CI evidence ↗")
            : (lc.evidence ? h("div", { class: "mono", style: "font-size:11px;color:var(--muted)" }, lc.evidence) : null)
        ));
      }
      if (n.check_runs.length) {
        for (const cr of n.check_runs) {
          sec.append(h("div", { class: "fm-check-card" },
            h("strong", null, cr.name || "End-to-end check"),
            cr.run ? h("code", null, cr.run) : null
          ));
        }
      } else if (!lc) {
        sec.append(h("p", { style: "margin:0;font-size:12.5px;color:var(--muted)" }, "Nothing proves this feature yet."));
      }
      body.append(sec);
    }

    // Owned & shared code paths
    if (n.k === "feature" && (n.paths.length || n.shared_paths.length)) {
      if (n.paths.length) {
        body.append(h("section", { class: "fm-dr-sec" },
          h("h3", null, "Code paths", h("span", null, fmt(n.paths.length))),
          h("ul", { class: "fm-path-list" }, n.paths.map((p) =>
            h("li", null, h("span", { class: "fm-path-repo" }, p.repo), p.prefix)
          ))
        ));
      }
      if (n.shared_paths.length) {
        body.append(h("section", { class: "fm-dr-sec" },
          h("h3", null, "Shared paths", h("span", null, fmt(n.shared_paths.length))),
          h("ul", { class: "fm-path-list" }, n.shared_paths.map((p) =>
            h("li", null, h("span", { class: "fm-path-repo" }, p.repo), p.prefix)
          ))
        ));
      }
    }

    const addRelSection = (title, ids, tagFn) => {
      if (!ids || !ids.length) return;
      const sorted = [...ids].sort((a, b) => (NODE_BY_ID.get(a)?.name || a).localeCompare(NODE_BY_ID.get(b)?.name || b));
      body.append(h("section", { class: "fm-dr-sec" },
        h("h3", null, title, h("span", null, fmt(sorted.length))),
        h("div", { class: "fm-rel-list" }, sorted.map((id) => {
          const tNode = NODE_BY_ID.get(id);
          if (!tNode) return null;
          return h("button", {
            type: "button",
            class: "fm-rel-row",
            onclick: () => selectNode(id, { pushHistory: true, fly: true }),
          },
            nodeKindDotEl(tNode),
            h("span", { class: "nm" }, tNode.name),
            tNode.k === "feature" ? checkBadgeEl(tNode) : null,
            tagFn ? h("span", { class: "fm-pill" }, tagFn(id)) : h("span", { class: "fm-pill" }, tNode.t)
          );
        }))
      ));
    };

    if (n.k === "feature") {
      addRelSection("Runs on", outs(n.id, "runs_on"));
      addRelSection("Depends on", outs(n.id, "depends_on"), (id) => NODE_BY_ID.get(id)?.area || "feature");
      addRelSection("Depended on by", inns(n.id, "depends_on"), (id) => NODE_BY_ID.get(id)?.area || "feature");
    } else if (n.k === "resource" && blast) {
      addRelSection(
        `Blast radius · ${blast.headline}`,
        blast.featureIds,
        (id) => blast.direct.has(id) ? "direct" : blast.viaService.has(id) ? "via service" : "transitive"
      );
      addRelSection("Upstream services", [...blast.services]);
      addRelSection("Depends on", outs(n.id, "dependencies"));
    } else if (n.k === "repo") {
      addRelSection("Features in repo", REPO_FEATURES.get(n.repo_name || n.name) || [], (id) => NODE_BY_ID.get(id)?.area || "feature");
      addRelSection("Deployed services", inns(n.id, "deploys_from"));
    }

    drawer.append(termBar, actionBar, body);
  }

  /* ---------- 10. Cmd+K Grouped Command Palette ---------- */
  let paletteList = [];

  function runCommandSearch(q) {
    const trimmed = q.trim().toLowerCase();
    const words = trimmed.split(/\s+/).filter(Boolean);
    const groups = {
      Features: [],
      "Commands & Routes": [],
      "Code Paths": [],
      "Services & Infra": [],
      Repos: [],
      Owners: [],
    };

    if (!words.length) {
      for (const f of FAILING_FEATURES.slice(0, 2)) {
        groups.Features.push({ kind: "node", id: f.id, name: f.name, sub: f.id, match: "failing check", node: f });
      }
      const hero = NODE_BY_ID.get("billing.checkout") || FEATURES[0];
      if (hero && !FAILING_FEATURES.includes(hero)) {
        groups.Features.push({ kind: "node", id: hero.id, name: hero.name, sub: hero.id, match: "live canary", node: hero });
      }
      const topRes = RESOURCES.slice().sort((a, b) => (b.blastCount || 0) - (a.blastCount || 0)).slice(0, 3);
      for (const r of topRes) {
        groups["Services & Infra"].push({ kind: "node", id: r.id, name: r.name, sub: r.id, match: `${r.blastCount} stop if down`, node: r });
      }
      return flattenGroups(groups);
    }

    for (const n of NODES) {
      if (n.k === "feature") {
        for (const sn of n.surface_names) {
          const sh = `${sn.kind} ${sn.name} ${n.name} ${n.id}`.toLowerCase();
          if (words.every((w) => sh.includes(w)) && sn.name.toLowerCase().includes(words[0])) {
            groups["Commands & Routes"].push({
              kind: "node", id: n.id, name: sn.name, sub: `${n.name} · ${n.id}`, match: sn.kind, node: n,
              rank: sn.name.toLowerCase().includes(trimmed) ? 0 : 1,
            });
          }
        }
        for (const p of n.paths) {
          const ph = `${p.repo}:${p.prefix}`.toLowerCase();
          if (words.every((w) => ph.includes(w))) {
            groups["Code Paths"].push({
              kind: "node", id: n.id, name: `${p.repo}:${p.prefix}`, sub: `${n.name} · ${n.id}`, match: "path", node: n,
              rank: p.prefix.toLowerCase().includes(trimmed) ? 0 : 1,
            });
          }
        }
      }

      if (!words.every((w) => n.haystack.includes(w))) continue;
      const idL = n.id.toLowerCase();
      const nmL = n.name.toLowerCase();
      const rank = idL === trimmed || nmL === trimmed ? 0 : idL.includes(trimmed) || nmL.startsWith(words[0]) ? 1 : 2;
      const topSurf = n.surface_names[0]?.name || "";
      const item = {
        kind: "node", id: n.id, name: n.name, sub: n.id,
        match: n.k === "resource" ? `${n.blastCount} impact` : topSurf,
        node: n, rank,
      };
      if (n.k === "feature") groups.Features.push(item);
      else if (n.k === "resource") groups["Services & Infra"].push(item);
      else if (n.k === "repo") groups.Repos.push(item);
    }

    for (const [owner, count] of OWNER_SET.entries()) {
      const oh = `@${owner}`.toLowerCase();
      if (words.every((w) => oh.includes(w.replace(/^@/, "")))) {
        groups.Owners.push({
          kind: "owner", id: owner, name: `@${owner}`,
          sub: plural(count, "owned feature", "owned features"),
          match: "filter owner",
          rank: owner === trimmed.replace(/^@/, "") ? 0 : 1,
        });
      }
    }

    for (const k in groups) {
      groups[k].sort((a, b) => (a.rank ?? 2) - (b.rank ?? 2) || a.name.localeCompare(b.name));
      groups[k] = groups[k].slice(0, k === "Features" ? 6 : 4);
    }
    return flattenGroups(groups);
  }

  function flattenGroups(groups) {
    const out = [];
    for (const [group, items] of Object.entries(groups)) {
      for (const it of items) out.push({ ...it, group });
    }
    return out;
  }

  function renderPaletteResults() {
    const box = $("palette-results");
    paletteList = runCommandSearch(STATE.paletteQuery);
    STATE.paletteIdx = clamp(STATE.paletteIdx, 0, Math.max(0, paletteList.length - 1));
    box.textContent = "";

    if (!paletteList.length) {
      box.append(h("div", { class: "fm-pal-empty" }, `No matches for "${STATE.paletteQuery}"`));
      return;
    }

    let lastGroup = "";
    paletteList.forEach((it, idx) => {
      if (it.group !== lastGroup) {
        lastGroup = it.group;
        box.append(h("div", { class: "fm-pal-group" }, it.group));
      }
      box.append(h("button", {
        type: "button",
        class: `fm-pal-row${idx === STATE.paletteIdx ? " is-active" : ""}`,
        role: "option",
        "aria-selected": String(idx === STATE.paletteIdx),
        onclick: () => executePaletteItem(it),
      },
        it.node ? nodeKindDotEl(it.node) : h("span", { class: "fm-pill-dot", style: "--c:var(--ink-0)" }),
        h("span", { class: "fm-pal-main" },
          h("span", { class: "fm-pal-name" }, it.name),
          h("span", { class: "fm-pal-sub" }, it.sub)
        ),
        it.match ? h("span", { class: "fm-pal-match" }, it.match) : null,
        it.node && it.node.k === "feature" ? checkBadgeEl(it.node) : null
      ));
    });
  }

  function openPalette(initialQuery = "") {
    STATE.paletteOpen = true;
    STATE.paletteQuery = initialQuery;
    STATE.paletteIdx = 0;
    const scrim = $("palette-scrim");
    const input = $("palette-input");
    scrim.hidden = false;
    input.value = initialQuery;
    renderPaletteResults();
    if (!STATE.tourSeeking) {
      requestAnimationFrame(() => { input.focus(); input.select(); });
    }
  }

  function closePalette() {
    STATE.paletteOpen = false;
    $("palette-scrim").hidden = true;
  }

  function executePaletteItem(it) {
    closePalette();
    if (!it) return;
    if (it.kind === "owner") {
      STATE.ownerFilter = it.id;
      STATE.healthFilter = "";
      renderHealthRibbon();
      renderBlastBanner();
      const owned = FEATURES.filter((f) => f.owner === it.id);
      if (owned.length) {
        const fit = computeFitCamera(owned, 0.85);
        animateCameraTo(fit.x, fit.y, fit.scale, 650);
      }
    } else if (it.kind === "node") {
      selectNode(it.id, { pushHistory: true, fly: true });
    }
  }

  /* ---------- 11. Selection, Lens, Isolation & Theme Actions ---------- */
  function normalizeLens(lens) {
    if (lens === "areas" || lens === "star-chart" || !lens) return "starchart";
    return lens;
  }

  function setLens(rawLens, animate = true) {
    const lens = normalizeLens(rawLens);
    STATE.lens = lens;
    document.querySelectorAll("#lens-switcher button").forEach((btn) => {
      btn.setAttribute("aria-selected", String(btn.dataset.lens === lens));
    });
    renderLegend();
    if (lens === "blast" && STATE.selectedId && !STATE.isolated && animate) {
      setIsolated(true, true);
    }
  }

  function setIsolated(flag, animate = true) {
    STATE.isolated = Boolean(flag && STATE.selectedId);
    if (STATE.isolated) {
      STATE.shockStartTime = STATE.fxTime;
      STATE.shockProgress = STATE.tourSeeking ? STATE.shockProgress : 0;
      const b = computeBlast(STATE.selectedId);
      if (b && animate) {
        const impactedNodes = [...b.nodeSet].map((id) => NODE_BY_ID.get(id)).filter(Boolean);
        const fit = computeFitCamera(impactedNodes, 0.88, true);
        animateCameraTo(fit.x, fit.y, fit.scale, 760, drawerOffsetFor(true));
      }
    } else {
      STATE.shockProgress = 1;
    }
    renderDrawer();
    renderBlastBanner();
  }

  function selectNode(id, opts = {}) {
    const { pushHistory = true, fly = true, isolate = null } = opts;
    if (!NODE_BY_ID.has(id)) return;
    if (pushHistory && STATE.selectedId && STATE.selectedId !== id) {
      STATE.drawerHistory.push(STATE.selectedId);
    }
    STATE.selectedId = id;
    const n = NODE_BY_ID.get(id);

    if (isolate != null) {
      STATE.isolated = Boolean(isolate);
      if (STATE.isolated) { STATE.shockStartTime = STATE.fxTime; STATE.shockProgress = 0; }
    } else if (STATE.lens === "blast" && (n.k === "resource" || n.k === "repo")) {
      STATE.isolated = true;
      STATE.shockStartTime = STATE.fxTime;
      STATE.shockProgress = 0;
    } else {
      STATE.isolated = false;
    }

    renderDrawer();
    renderBlastBanner();

    if (fly) {
      if (STATE.isolated) {
        const b = computeBlast(id);
        const impacted = [...b.nodeSet].map((nid) => NODE_BY_ID.get(nid)).filter(Boolean);
        const fit = computeFitCamera(impacted, 0.88, true);
        animateCameraTo(fit.x, fit.y, fit.scale, 740, drawerOffsetFor(true));
      } else {
        const neighbors = [n, ...adj(id).slice(0, 8).map((e) => NODE_BY_ID.get(e.other)).filter(Boolean)];
        const fit = computeFitCamera(neighbors, 0.72, true);
        const targetScale = clamp(Math.max(fit.scale, 1.45), 1.1, 2.35);
        animateCameraTo(n.x, n.y, targetScale, 680, drawerOffsetFor(true));
      }
    }
  }

  function closeInspector(animate = true) {
    STATE.selectedId = "";
    STATE.isolated = false;
    STATE.drawerHistory = [];
    renderDrawer();
    renderBlastBanner();
    if (animate) {
      animateCameraTo(CAM.x, CAM.y, CAM.scale, 520, 0);
    } else {
      CAM.offsetX = 0;
    }
  }

  function stepSelection(dir) {
    const list = visibleNodes().filter((n) => matchesHealthOrOwnerFilter(n));
    if (!list.length) return;
    const idx = list.findIndex((n) => n.id === STATE.selectedId);
    const next = idx < 0 ? 0 : (idx + dir + list.length) % list.length;
    selectNode(list[next].id, { pushHistory: false, fly: true, isolate: false });
  }

  function toggleTheme() {
    STATE.theme = STATE.theme === "obsidian" ? "paper" : "obsidian";
    document.documentElement.setAttribute("data-theme", STATE.theme);
    $("theme-icon-moon").hidden = STATE.theme === "paper";
    $("theme-icon-sun").hidden = STATE.theme !== "paper";
    renderLegend();
    if (STATE.selectedId) renderDrawer();
    renderFrame();
  }

  /* ---------- 12. Deterministic Tour API (window.__mapTour) ---------- */
  const TOUR_FEATURE = NODE_BY_ID.get("billing.checkout")
    || FEATURES.slice().sort((a, b) => b.deg - a.deg)[0];
  const TOUR_FAIL = NODE_BY_ID.get("webhooks.retry-delivery")
    || FAILING_FEATURES[0]
    || FEATURES[Math.min(1, FEATURES.length - 1)];
  const TOUR_BLAST = NODE_BY_ID.get("db-postgres-primary")
    || RESOURCES.slice().sort((a, b) => (b.blastCount || 0) - (a.blastCount || 0))[0]
    || REPOS[0]
    || TOUR_FEATURE;

  const TOUR_DURATION = 36;
  const TOUR_BEATS = [
    { start: 0.0, end: 4.5, id: "overview", title: "Star Chart Overview" },
    { start: 4.5, end: 8.0, id: "search", title: "⌘K Command Search" },
    { start: 8.0, end: 13.5, id: "inspect", title: `Inspect ${TOUR_FEATURE?.id || "Feature"}` },
    { start: 13.5, end: 19.0, id: "health", title: "Live Health & Failing Canary" },
    { start: 19.0, end: 26.5, id: "blast", title: `Blast Radius · ${TOUR_BLAST?.id || "Core Infra"}` },
    { start: 26.5, end: 31.5, id: "gaps", title: "Coverage Gaps Lens" },
    { start: 31.5, end: 36.0, id: "pullback", title: "Full Star-Chart Pull-Back" },
  ];

  function beatAt(t) {
    return TOUR_BEATS.find((b) => t >= b.start && t < b.end) || TOUR_BEATS[TOUR_BEATS.length - 1];
  }

  function applyTourStateAt(tRaw) {
    const t = clamp(Number(tRaw) || 0, 0, TOUR_DURATION);
    STATE.tourTime = t;
    STATE.fxTime = t;
    STATE.tourSeeking = true;
    document.body.classList.add("is-tour-seeking");
    CAM.anim = null;

    STATE.healthFilter = "";
    STATE.ownerFilter = "";
    STATE.hoverId = "";
    $("tooltip").hidden = true;
    STATE.layers = { features: true, resources: true, repos: true, edges: true };

    const fullFit = computeFitCamera(NODES, 0.95, false);
    const featTarget = TOUR_FEATURE || NODES[0];
    const failTarget = TOUR_FAIL || featTarget;
    const blastTarget = TOUR_BLAST || featTarget;

    const inspectScale = clamp(Math.max(fullFit.scale * 2.15, 1.48), 1.25, 2.2);
    const failScale = clamp(Math.max(fullFit.scale * 2.3, 1.6), 1.3, 2.35);
    const blastInfo = blastTarget ? computeBlast(blastTarget.id) : null;
    const blastNodes = blastInfo ? [...blastInfo.nodeSet].map((id) => NODE_BY_ID.get(id)).filter(Boolean) : NODES;
    const blastFit = computeFitCamera(blastNodes, 0.88, true);

    let wantLens = "starchart";
    let wantSelected = "";
    let wantIsolated = false;
    let wantPalette = false;
    let wantQuery = "";
    let wantShock = 1;
    let camX = fullFit.x;
    let camY = fullFit.y;
    let camScale = fullFit.scale;
    let camOffX = 0;

    if (t < 4.5) {
      const u = easeOutExpo(t / 4.5);
      wantLens = "starchart";
      camScale = lerp(fullFit.scale * 0.94, fullFit.scale * 1.03, u);
    } else if (t < 8.0) {
      const u = clamp((t - 4.5) / 3.5, 0, 1);
      wantLens = "starchart";
      wantPalette = true;
      const queryWord = featTarget.id.includes("checkout") ? "checkout" : featTarget.name.slice(0, 8).toLowerCase();
      const chars = Math.round(clamp((t - 4.8) / 1.4, 0, 1) * queryWord.length);
      wantQuery = queryWord.slice(0, chars);
      camScale = lerp(fullFit.scale * 1.03, fullFit.scale * 1.07, easeOutExpo(u));
    } else if (t < 13.5) {
      const u = easeOutExpo(clamp((t - 8.0) / 1.8, 0, 1));
      wantLens = "starchart";
      wantSelected = featTarget.id;
      camX = lerp(fullFit.x, featTarget.x, u);
      camY = lerp(fullFit.y, featTarget.y, u);
      camScale = lerp(fullFit.scale * 1.07, inspectScale, u);
      camOffX = lerp(0, drawerOffsetFor(true), u);
    } else if (t < 19.0) {
      wantLens = "health";
      if (t < 15.2) {
        const u = easeOutExpo(clamp((t - 13.5) / 1.5, 0, 1));
        wantSelected = "";
        camX = lerp(featTarget.x, fullFit.x, u);
        camY = lerp(featTarget.y, fullFit.y, u);
        camScale = lerp(inspectScale, fullFit.scale * 1.0, u);
        camOffX = lerp(drawerOffsetFor(true), 0, u);
      } else {
        const u = easeOutExpo(clamp((t - 15.2) / 1.9, 0, 1));
        wantSelected = t >= 16.0 ? failTarget.id : "";
        camX = lerp(fullFit.x, failTarget.x, u);
        camY = lerp(fullFit.y, failTarget.y, u);
        camScale = lerp(fullFit.scale * 1.0, failScale, u);
        camOffX = t >= 16.0 ? lerp(0, drawerOffsetFor(true), easeOutExpo(clamp((t - 16.0) / 0.8, 0, 1))) : 0;
      }
    } else if (t < 26.5) {
      wantLens = "blast";
      wantSelected = blastTarget.id;
      const isoStart = 19.8;
      wantIsolated = t >= isoStart;
      wantShock = wantIsolated ? clamp((t - isoStart) / 2.4, 0, 1) : 0;
      const u = easeOutExpo(clamp((t - 19.0) / 2.0, 0, 1));
      camX = lerp(failTarget.x, blastFit.x, u);
      camY = lerp(failTarget.y, blastFit.y, u);
      camScale = lerp(failScale, blastFit.scale, u);
      camOffX = drawerOffsetFor(true);
    } else if (t < 31.5) {
      const u = easeOutExpo(clamp((t - 26.5) / 1.8, 0, 1));
      const panU = clamp((t - 26.5) / 5.0, 0, 1);
      wantLens = "gaps";
      wantSelected = "";
      wantIsolated = false;
      camX = lerp(blastFit.x, fullFit.x + (panU - 0.5) * 45, u);
      camY = lerp(blastFit.y, fullFit.y, u);
      camScale = lerp(blastFit.scale, fullFit.scale * 1.03, u);
      camOffX = lerp(drawerOffsetFor(true), 0, u);
    } else {
      const u = easeOutExpo(clamp((t - 31.5) / 2.6, 0, 1));
      wantLens = "starchart";
      wantSelected = "";
      wantIsolated = false;
      camX = lerp(fullFit.x + 22, fullFit.x, u);
      camY = fullFit.y;
      camScale = lerp(fullFit.scale * 1.03, fullFit.scale * 0.95, u);
      camOffX = 0;
    }

    const prevLens = STATE.lens;
    const prevSel = STATE.selectedId;
    const prevIso = STATE.isolated;
    const prevPal = STATE.paletteOpen;
    const prevQ = STATE.paletteQuery;

    STATE.lens = wantLens;
    STATE.selectedId = wantSelected;
    STATE.isolated = wantIsolated;
    STATE.shockProgress = wantShock;

    if (prevLens !== wantLens) {
      document.querySelectorAll("#lens-switcher button").forEach((btn) => {
        btn.setAttribute("aria-selected", String(btn.dataset.lens === wantLens));
      });
      renderLegend();
    }
    if (prevSel !== wantSelected || prevIso !== wantIsolated) {
      renderDrawer();
      renderBlastBanner();
    }
    if (wantPalette) {
      if (!prevPal || prevQ !== wantQuery) {
        openPalette(wantQuery);
        const matchIdx = paletteList.findIndex((it) => it.id === featTarget.id);
        if (matchIdx >= 0 && matchIdx !== STATE.paletteIdx) {
          STATE.paletteIdx = matchIdx;
          renderPaletteResults();
        }
      }
    } else if (prevPal) {
      closePalette();
    }

    CAM.x = camX;
    CAM.y = camY;
    CAM.scale = camScale;
    CAM.offsetX = camOffX;

    updateTourBar(t);
    renderFrame();

    const beat = beatAt(t);
    return {
      t,
      beat: beat.id,
      beatTitle: beat.title,
      lens: STATE.lens,
      selected: STATE.selectedId,
      isolated: STATE.isolated,
      drawerOpen: Boolean(STATE.selectedId),
      paletteOpen: STATE.paletteOpen,
      blastCount: wantIsolated && blastInfo ? blastInfo.featureIds.length : 0,
    };
  }

  function updateTourBar(t) {
    const bar = $("tour-bar");
    bar.hidden = !STATE.tourActive;
    $("tour-btn").classList.toggle("is-playing", STATE.tourActive);
    $("tour-btn-label").textContent = STATE.tourActive ? (STATE.tourPlaying ? "Playing" : "Paused") : "Tour";
    if (!STATE.tourActive) return;
    const beat = beatAt(t);
    $("tour-beat-title").textContent = beat.title;
    const sec = Math.floor(t);
    $("tour-clock").textContent = `00:${String(sec).padStart(2, "0")} / 00:${String(TOUR_DURATION).padStart(2, "0")}`;
    $("tour-fill").style.width = `${(t / TOUR_DURATION) * 100}%`;
    $("tour-track").setAttribute("aria-valuenow", String(Math.round(t)));
    $("tour-play-pause").textContent = STATE.tourPlaying ? "❚❚" : "▶";
  }

  let tourLastWall = 0;
  function startInteractiveTour(fromT = 0) {
    STATE.tourActive = true;
    STATE.tourPlaying = true;
    STATE.tourTime = fromT;
    tourLastWall = performance.now();
    applyTourStateAt(fromT);
  }

  function pauseInteractiveTour() {
    STATE.tourPlaying = false;
    updateTourBar(STATE.tourTime);
  }

  function stopInteractiveTour() {
    STATE.tourActive = false;
    STATE.tourPlaying = false;
    STATE.tourSeeking = false;
    document.body.classList.remove("is-tour-seeking");
    updateTourBar(0);
  }

  function stopTourIfInteractive() {
    if (STATE.tourActive) stopInteractiveTour();
    else {
      STATE.tourSeeking = false;
      document.body.classList.remove("is-tour-seeking");
    }
  }

  window.__mapTour = {
    duration: TOUR_DURATION,
    beats: TOUR_BEATS,
    seek(t) {
      STATE.tourActive = false;
      STATE.tourPlaying = false;
      updateTourBar(t);
      return applyTourStateAt(t);
    },
    play(fromT) {
      startInteractiveTour(typeof fromT === "number" ? fromT : (STATE.tourTime >= TOUR_DURATION ? 0 : STATE.tourTime));
    },
    pause() { pauseInteractiveTour(); },
    stop() { stopInteractiveTour(); },
    getState() {
      return {
        t: STATE.tourTime,
        lens: STATE.lens,
        selected: STATE.selectedId,
        isolated: STATE.isolated,
        paletteOpen: STATE.paletteOpen,
        theme: STATE.theme,
        counts: COUNTS,
        blastTarget: TOUR_BLAST?.id,
        blastCount: TOUR_BLAST ? computeBlast(TOUR_BLAST.id)?.featureIds.length : 0,
      };
    },
  };

  window.__featureMap = {
    nodes: NODES,
    edges: EDGES,
    clusters: CLUSTERS,
    counts: COUNTS,
    computeBlast,
    selectNode,
    closeInspector,
    setLens,
    setIsolated,
    toggleTheme,
    openPalette,
    closePalette,
    fitConstellation,
    savePositions,
    renderFrame,
    getState: () => ({ ...STATE }),
  };

  /* ---------- 13. Pointer, Wheel & Keyboard Interactions ---------- */
  function hitTest(mx, my) {
    const focus = computeActiveFocus();
    const list = focus && focus.mode === "blast"
      ? visibleNodes().filter((n) => focus.set.has(n.id))
      : visibleNodes();
    const scaleFactor = clamp(Math.pow(CAM.scale, 0.52), 0.74, 1.80);
    let best = null;
    let bestD = 20;
    for (const n of list) {
      const [sx, sy] = worldToScreen(n.x, n.y);
      const d = Math.hypot(sx - mx, sy - my);
      const hitR = Math.max(10, nodeRadius(n) * scaleFactor + 5);
      if (d <= hitR && d < bestD) { best = n; bestD = d; }
    }
    return best;
  }

  function showTooltip(node, mx, my) {
    const tip = $("tooltip");
    if (!node) { tip.hidden = true; return; }
    tip.hidden = false;
    tip.textContent = "";
    const meta = [];
    if (node.k === "feature") {
      meta.push(checkBadgeEl(node));
      if (node.area) meta.push(h("span", { class: "fm-pill" }, node.area));
      if (node.owner && node.owner !== "unknown") meta.push(h("span", { class: "fm-pill" }, `@${node.owner}`));
    } else if (node.k === "resource") {
      const b = computeBlast(node.id);
      meta.push(h("span", { class: "fm-pill" }, node.t));
      if (b) meta.push(h("span", { class: `fm-pill${b.featureIds.length >= 20 ? " is-blast-high" : ""}` }, b.headline));
    } else if (node.k === "repo") {
      meta.push(h("span", { class: "fm-pill" }, "repo"));
      meta.push(h("span", { class: "fm-pill" }, plural((REPO_FEATURES.get(node.repo_name || node.name) || []).length, "feature", "features")));
    }
    tip.append(
      h("div", { class: "fm-tip-title" }, node.name),
      h("div", { class: "fm-tip-id" }, node.id),
      h("div", { class: "fm-tip-meta" }, meta)
    );
    const maxRight = STATE.selectedId && viewW > 760 ? viewW - 492 : viewW - 20;
    const tx = clamp(mx + 16, 14, Math.max(14, maxRight - 300));
    const ty = clamp(my + 16, 62, viewH - 110);
    tip.style.left = `${tx}px`;
    tip.style.top = `${ty}px`;
  }

  let drag = null;
  canvas.addEventListener("pointerdown", (e) => {
    if (e.button !== 0) return;
    stopTourIfInteractive();
    CAM.anim = null;
    drag = { startX: e.clientX, startY: e.clientY, camX: CAM.x, camY: CAM.y, moved: false };
    canvas.setPointerCapture(e.pointerId);
  });

  canvas.addEventListener("pointermove", (e) => {
    const mx = e.clientX;
    const my = e.clientY;
    if (drag) {
      const dx = mx - drag.startX;
      const dy = my - drag.startY;
      if (Math.hypot(dx, dy) > 4) drag.moved = true;
      if (drag.moved) {
        canvas.classList.add("is-dragging");
        CAM.x = drag.camX - dx / CAM.scale;
        CAM.y = drag.camY - dy / CAM.scale;
        showTooltip(null);
        return;
      }
    }
    const hit = hitTest(mx, my);
    STATE.hoverId = hit ? hit.id : "";
    canvas.classList.toggle("is-pointer", Boolean(hit));
    showTooltip(hit, mx, my);
  });

  canvas.addEventListener("pointerup", (e) => {
    canvas.classList.remove("is-dragging");
    if (drag && !drag.moved) {
      const hit = hitTest(e.clientX, e.clientY);
      if (hit) selectNode(hit.id, { pushHistory: true, fly: true });
      else if (STATE.selectedId) closeInspector(true);
    }
    drag = null;
  });

  canvas.addEventListener("pointerleave", () => {
    if (!drag) {
      STATE.hoverId = "";
      showTooltip(null);
    }
  });

  canvas.addEventListener("wheel", (e) => {
    e.preventDefault();
    stopTourIfInteractive();
    CAM.anim = null;
    const [wx, wy] = screenToWorld(e.clientX, e.clientY);
    const factor = e.deltaY < 0 ? 1.14 : 1 / 1.14;
    CAM.scale = clamp(CAM.scale * factor, 0.22, 6.5);
    const cx = viewW / 2 + CAM.offsetX;
    const cy = viewH / 2 + 16;
    CAM.x = wx - (e.clientX - cx) / CAM.scale;
    CAM.y = wy - (e.clientY - cy) / CAM.scale;
  }, { passive: false });

  // HUD Controls wiring
  $("brand-home").addEventListener("click", () => {
    stopTourIfInteractive();
    STATE.healthFilter = "";
    STATE.ownerFilter = "";
    closeInspector(false);
    setLens("starchart", false);
    renderHealthRibbon();
    renderBlastBanner();
    fitConstellation(true);
  });

  document.querySelectorAll("#lens-switcher button").forEach((btn) => {
    btn.addEventListener("click", () => {
      stopTourIfInteractive();
      setLens(btn.dataset.lens, true);
    });
  });

  document.querySelectorAll(".fm-layer-chip").forEach((btn) => {
    btn.addEventListener("click", () => {
      stopTourIfInteractive();
      const k = btn.dataset.layer;
      STATE.layers[k] = !STATE.layers[k];
      btn.setAttribute("aria-pressed", String(STATE.layers[k]));
    });
  });

  $("zoom-in").addEventListener("click", () => {
    stopTourIfInteractive();
    animateCameraTo(CAM.x, CAM.y, clamp(CAM.scale * 1.38, 0.22, 6.5), 360);
  });
  $("zoom-out").addEventListener("click", () => {
    stopTourIfInteractive();
    animateCameraTo(CAM.x, CAM.y, clamp(CAM.scale / 1.38, 0.22, 6.5), 360);
  });
  $("zoom-fit").addEventListener("click", () => {
    stopTourIfInteractive();
    fitConstellation(true);
  });

  $("cmdk-trigger").addEventListener("click", () => {
    stopTourIfInteractive();
    openPalette("");
  });

  $("tour-btn").addEventListener("click", () => {
    if (!STATE.tourActive) startInteractiveTour(0);
    else if (STATE.tourPlaying) pauseInteractiveTour();
    else startInteractiveTour(STATE.tourTime >= TOUR_DURATION ? 0 : STATE.tourTime);
  });
  $("tour-play-pause").addEventListener("click", () => {
    if (STATE.tourPlaying) pauseInteractiveTour();
    else startInteractiveTour(STATE.tourTime >= TOUR_DURATION ? 0 : STATE.tourTime);
  });
  $("tour-exit").addEventListener("click", () => stopInteractiveTour());
  $("tour-track").addEventListener("click", (e) => {
    const rect = e.currentTarget.getBoundingClientRect();
    const ratio = clamp((e.clientX - rect.left) / rect.width, 0, 1);
    STATE.tourTime = ratio * TOUR_DURATION;
    tourLastWall = performance.now();
    applyTourStateAt(STATE.tourTime);
  });

  $("theme-toggle").addEventListener("click", toggleTheme);

  $("palette-scrim").addEventListener("click", (e) => {
    if (e.target === e.currentTarget) closePalette();
  });
  $("palette-input").addEventListener("input", (e) => {
    STATE.paletteQuery = e.target.value;
    STATE.paletteIdx = 0;
    renderPaletteResults();
  });
  $("palette-input").addEventListener("keydown", (e) => {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      if (paletteList.length) {
        STATE.paletteIdx = (STATE.paletteIdx + 1) % paletteList.length;
        renderPaletteResults();
      }
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      if (paletteList.length) {
        STATE.paletteIdx = (STATE.paletteIdx - 1 + paletteList.length) % paletteList.length;
        renderPaletteResults();
      }
    } else if (e.key === "Enter") {
      e.preventDefault();
      if (paletteList.length) executePaletteItem(paletteList[STATE.paletteIdx] || paletteList[0]);
    } else if (e.key === "Escape") {
      e.preventDefault();
      closePalette();
    }
  });

  document.addEventListener("keydown", (e) => {
    const inInput = /^(INPUT|TEXTAREA|SELECT)$/.test(document.activeElement?.tagName || "");
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
      e.preventDefault();
      stopTourIfInteractive();
      if (STATE.paletteOpen) closePalette();
      else openPalette("");
      return;
    }
    if (inInput) return;

    if (e.key === "/") {
      e.preventDefault();
      stopTourIfInteractive();
      openPalette("");
      return;
    }
    if (e.key === "Escape") {
      if (STATE.paletteOpen) { closePalette(); return; }
      if (STATE.tourActive) { stopInteractiveTour(); return; }
      if (STATE.isolated) { setIsolated(false); return; }
      if (STATE.selectedId) { closeInspector(true); return; }
    }
    if (e.key === "1") { stopTourIfInteractive(); setLens("starchart", true); return; }
    if (e.key === "2") { stopTourIfInteractive(); setLens("health", true); return; }
    if (e.key === "3") { stopTourIfInteractive(); setLens("blast", true); return; }
    if (e.key === "4") { stopTourIfInteractive(); setLens("gaps", true); return; }
    if (e.key === "0") { stopTourIfInteractive(); fitConstellation(true); return; }
    if (e.key === "ArrowDown" || e.key === "j") {
      if (STATE.selectedId) { e.preventDefault(); stepSelection(1); }
    } else if (e.key === "ArrowUp" || e.key === "k") {
      if (STATE.selectedId) { e.preventDefault(); stepSelection(-1); }
    }
  });

  /* ---------- 14. Resize & Main 60fps Loop ---------- */
  function resize() {
    viewW = window.innerWidth;
    viewH = window.innerHeight;
    dpr = Math.min(window.devicePixelRatio || 1, 2);
    canvas.width = Math.max(1, Math.floor(viewW * dpr));
    canvas.height = Math.max(1, Math.floor(viewH * dpr));
    if (!STATE.tourSeeking) {
      CAM.offsetX = drawerOffsetFor(Boolean(STATE.selectedId));
    }
    renderFrame();
  }

  window.addEventListener("resize", resize);

  renderHealthRibbon();
  renderLegend();
  resize();
  fitConstellation(false, 0.95);
  renderFrame();

  let lastFrameWall = performance.now();
  function tick(now) {
    const dt = Math.min(0.05, Math.max(0, (now - lastFrameWall) / 1000));
    lastFrameWall = now;

    if (STATE.tourActive && STATE.tourPlaying) {
      const tDelta = (now - tourLastWall) / 1000;
      tourLastWall = now;
      const nextT = STATE.tourTime + tDelta;
      if (nextT >= TOUR_DURATION) {
        applyTourStateAt(TOUR_DURATION);
        pauseInteractiveTour();
      } else {
        applyTourStateAt(nextT);
      }
    } else if (!STATE.tourSeeking) {
      if (!prefersReducedMotion) {
        STATE.fxTime += dt;
        if (STATE.isolated && STATE.shockProgress < 1) {
          STATE.shockProgress = clamp((STATE.fxTime - STATE.shockStartTime) / 2.2, 0, 1);
        }
      }
      if (CAM.anim) {
        const u = clamp((now - CAM.anim.start) / CAM.anim.dur, 0, 1);
        const e = easeOutExpo(u);
        CAM.x = lerp(CAM.anim.fromX, CAM.anim.toX, e);
        CAM.y = lerp(CAM.anim.fromY, CAM.anim.toY, e);
        CAM.scale = lerp(CAM.anim.fromScale, CAM.anim.toScale, e);
        CAM.offsetX = lerp(CAM.anim.fromOffX, CAM.anim.toOffX, e);
        if (u >= 1) CAM.anim = null;
      }
      renderFrame();
    }

    requestAnimationFrame(tick);
  }
  requestAnimationFrame(tick);
})();
