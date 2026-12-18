"use strict";
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (s) => document.querySelector(s);
const $$ = (s) => [...document.querySelectorAll(s)];

let T = {}, init, cfg, busy = false, hwLoaded = false;
const t = (k) => T[k] ?? k;
const errText = (e) => (typeof e === "string" ? e : e?.message || JSON.stringify(e));

// Safe DOM builder: text is always inserted as text nodes.
function h(tag, props = {}, ...kids) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(props)) {
    if (k === "class") e.className = v;
    else if (k.startsWith("on")) e.addEventListener(k.slice(2), v);
    else if (k in e) e[k] = v;
    else e.setAttribute(k, v);
  }
  for (const c of kids.flat()) if (c != null) e.append(c.nodeType ? c : document.createTextNode(String(c)));
  return e;
}

let toastTimer;
function toast(msg, isErr = false) {
  const el = $("#toast");
  el.textContent = msg;
  el.className = "toast" + (isErr ? " err" : "");
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => el.classList.add("hidden"), isErr ? 7000 : 2500);
}
const fail = (e) => toast(`${t("error")}: ${errText(e)}`, true);

// ---------- i18n ----------
async function setLang(lang) {
  T = JSON.parse(await invoke("get_locale", { lang }));
  document.documentElement.lang = lang;
  document.documentElement.dir = lang === "ar" ? "rtl" : "ltr";
  $$("[data-i18n]").forEach((el) => (el.textContent = t(el.dataset.i18n)));
  $$("[data-i18n-ph]").forEach((el) => (el.placeholder = t(el.dataset.i18nPh)));
  setStatus(t("ready"));
}

// ---------- config ----------
function collect() {
  cfg.username = $("#username").value.trim() || "Player";
  cfg.mc_version = $("#mc").value;
  cfg.loader = $("#loader").value;
  cfg.loader_version = $("#lv").value;
  cfg.include_snapshots = $("#snap").checked;
  cfg.ram_mb = Math.max(0, parseInt($("#ram").value || "0", 10) || 0);
  cfg.jvm_args = $("#jvm").value.trim();
  cfg.java_path = $("#jpath").value.trim();
  cfg.ms_client_id = $("#msid").value.trim();
  cfg.curseforge_key = $("#cfkey").value.trim();
  cfg.closer.enabled = $("#cl-en").checked;
  cfg.closer.relaunch = $("#cl-re").checked;
  cfg.closer.timeout_secs = Math.min(60, Math.max(1, parseInt($("#cl-to").value || "8", 10) || 8));
  // only overwrite the saved selection once the process list has actually been rendered
  if ($$("#procs input").length) cfg.closer.processes = $$("#procs input:checked").map((i) => i.dataset.name);
}
async function save(silent = true) {
  collect();
  try {
    await invoke("save_config", { config: cfg });
    if (!silent) toast(t("saved"));
  } catch (e) { fail(e); }
}
function fillControls() {
  $("#username").value = cfg.username;
  $("#snap").checked = cfg.include_snapshots;
  $("#ram").value = cfg.ram_mb;
  $("#jvm").value = cfg.jvm_args;
  $("#jpath").value = cfg.java_path;
  $("#msid").value = cfg.ms_client_id;
  $("#cfkey").value = cfg.curseforge_key;
  $("#cl-en").checked = cfg.closer.enabled;
  $("#cl-re").checked = cfg.closer.relaunch;
  $("#cl-to").value = cfg.closer.timeout_secs;
  $("#cl-body").classList.toggle("hidden", !cfg.closer.enabled);
}

// ---------- nav ----------
function showTab(name) {
  $$(".nav").forEach((b) => b.classList.toggle("active", b.dataset.tab === name));
  $$(".tab").forEach((s) => s.classList.toggle("active", s.id === "tab-" + name));
  if (name === "mods") renderMods();
  if (name === "settings") loadHardware();
}

// ---------- account ----------
function renderAccount() {
  const ms = cfg.account_kind === "microsoft";
  $$("#acc-seg button").forEach((b) => b.classList.toggle("on", b.dataset.kind === cfg.account_kind));
  $("#acc-offline").classList.toggle("hidden", ms);
  $("#acc-ms").classList.toggle("hidden", !ms);
  const signed = ms && !!cfg.username && cfg.username !== "Player" && cfg.ms_signed;
  $("#ms-signed").classList.toggle("hidden", !signed);
  $("#ms-signin").classList.toggle("hidden", signed);
  $("#ms-name").textContent = cfg.username;
}

async function msLogin() {
  try {
    await save();
    const dc = await invoke("ms_start");
    $("#ms-user-code").textContent = dc.user_code;
    $("#ms-uri").textContent = dc.verification_uri;
    $("#ms-code").classList.remove("hidden");
    const name = await invoke("ms_finish");
    $("#ms-code").classList.add("hidden");
    cfg = (await invoke("get_init")).config;
    cfg.ms_signed = true;
    renderAccount();
    toast(`${t("signed_in")} ${name}`);
  } catch (e) {
    $("#ms-code").classList.add("hidden");
    fail(e);
  }
}

// ---------- versions / loaders ----------
async function loadVersions() {
  const sel = $("#mc");
  sel.replaceChildren(h("option", { textContent: t("loading") }));
  try {
    const list = await invoke("list_versions", { includeSnapshots: cfg.include_snapshots });
    sel.replaceChildren(...list.map((v) => h("option", { value: v.id, textContent: v.kind === "snapshot" ? `${v.id} (snapshot)` : v.id })));
    if (!list.some((v) => v.id === cfg.mc_version)) cfg.mc_version = list[0]?.id || "";
    sel.value = cfg.mc_version;
    await loadLoaderVersions();
  } catch (e) {
    sel.replaceChildren();
    fail(e);
  }
}

async function loadLoaderVersions() {
  const loader = $("#loader").value;
  const mc = $("#mc").value;
  $("#lv-wrap").classList.toggle("hidden", loader === "vanilla");
  const sel = $("#lv");
  sel.replaceChildren(h("option", { value: "", textContent: t("latest") }));
  if (loader === "vanilla" || !mc) return;
  try {
    const vs = await invoke("loader_versions", { loader, mc });
    vs.slice(0, 40).forEach((v) => sel.append(h("option", { value: v, textContent: v })));
    if (!vs.length) sel.replaceChildren(h("option", { value: "", textContent: "✗ " + loader + " / " + mc }));
    else if (vs.includes(cfg.loader_version)) sel.value = cfg.loader_version;
    else cfg.loader_version = "";
  } catch (e) {
    fail(e);
  }
}

// ---------- play ----------
function setStatus(s) { $("#status").textContent = s; }
function setBusy(b) {
  busy = b;
  $("#play").disabled = b;
}

async function play() {
  if (!$("#mc").value) return toast(t("no_version"), true);
  await save();
  setBusy(true);
  setStatus(t("working"));
  try {
    await invoke("launch");
  } catch (e) {
    setBusy(false);
    $("#bar").className = "";
    $("#bar").style.width = "0";
    setStatus(t("ready"));
    fail(e);
  }
}

function onProgress({ stage, current, total }) {
  const bar = $("#bar");
  if (total > 0) {
    bar.className = "";
    bar.style.width = Math.min(100, (current / total) * 100) + "%";
    const pct = Math.floor((current / total) * 100);
    setStatus(`${stage} — ${total > 1000 ? (current / 1048576).toFixed(1) + " / " + (total / 1048576).toFixed(1) + " MB" : current + " / " + total} (${pct}%)`);
  } else {
    bar.className = "indet";
    setStatus(stage);
  }
}

function onGameState({ state, code }) {
  const map = { auth: "st_auth", install: "st_install", java: "st_java", closing: "st_closing", running: "st_running", exited: "st_exited" };
  setStatus(t(map[state] || "working") + (state === "exited" && code != null ? ` (${code})` : ""));
  const bar = $("#bar");
  if (state === "running" || state === "exited") { bar.className = ""; bar.style.width = state === "running" ? "100%" : "0"; }
  if (state === "exited") setBusy(false);
}

// ---------- mods ----------
const cur = () => ({ loader: cfg.loader, mc: cfg.mc_version });

function modsAvailable() {
  const van = cfg.loader === "vanilla";
  $("#mods-vanilla").classList.toggle("hidden", !van);
  $("#mods-main").classList.toggle("hidden", van);
  return !van;
}

async function renderMods() {
  if (!modsAvailable()) return;
  collect();
  const { loader, mc } = cur();
  $("#mods-head").textContent = `${loader} ${mc}`;
  const box = $("#installed");
  try {
    const mods = await invoke("list_mods", { loader, mc });
    box.replaceChildren(...(mods.length ? mods.map(modRow) : [h("div", { class: "muted" }, t("mods_empty"))]));
  } catch (e) { fail(e); }
}

function modRow(m) {
  const toggle = h("input", { type: "checkbox", checked: m.enabled, title: m.enabled ? t("enabled") : t("disabled"),
    onchange: async () => { try { await invoke("toggle_mod", { ...cur(), file: m.file_name }); renderMods(); } catch (e) { fail(e); } } });
  return h("div", { class: "item" + (m.enabled ? "" : " off") },
    m.icon ? h("img", { src: m.icon, alt: "" }) : h("div", { class: "ph" }, "🧩"),
    h("div", { class: "meta" },
      h("div", { class: "name" }, m.name, m.version ? h("span", { class: "muted small" }, "  " + m.version) : null),
      h("div", { class: "desc" }, m.description || m.file_name)),
    h("label", { class: "sw" }, toggle, h("i")),
    h("button", { class: "btn ghost sm", onclick: async () => {
      try { await invoke("remove_mod", { ...cur(), file: m.file_name }); renderMods(); } catch (e) { fail(e); } } }, t("btn_remove")));
}

async function addFiles(paths) {
  if (!paths?.length || !modsAvailable()) return;
  try {
    const res = await invoke("add_mod_files", { ...cur(), paths });
    const bad = res.filter((r) => !r.ok);
    if (bad.length) toast(bad.map((r) => `${r.file}: ${r.message}`).join("\n"), true);
    else toast(`✓ ${res.length}`);
    renderMods();
  } catch (e) { fail(e); }
}

async function pickFiles() {
  try {
    const sel = await window.__TAURI__.dialog.open({ multiple: true, filters: [{ name: "Mods", extensions: ["jar"] }] });
    if (sel) addFiles(Array.isArray(sel) ? sel : [sel]);
  } catch (e) { fail(e); }
}

async function searchMods() {
  const q = $("#q").value.trim();
  if (!q) return;
  const box = $("#results");
  box.replaceChildren(h("div", { class: "muted" }, t("loading")));
  try {
    const hits = await invoke("search_mods", { query: q, ...cur(), source: $("#src").value });
    box.replaceChildren(...hits.map((m) => {
      const btn = h("button", { class: "btn sm", onclick: async () => {
        btn.disabled = true;
        try {
          const files = await invoke("install_mod", { projectId: m.project_id, source: m.source, ...cur() });
          toast(files.length ? "✓ " + files.join(", ") : "✓");
          renderMods();
        } catch (e) { fail(e); }
        btn.disabled = false;
      } }, t("btn_install"));
      return h("div", { class: "item" },
        m.icon_url ? h("img", { src: m.icon_url, alt: "", loading: "lazy" }) : h("div", { class: "ph" }, "🧩"),
        h("div", { class: "meta" },
          h("div", { class: "name" }, m.title),
          h("div", { class: "desc" }, m.description),
          h("div", { class: "muted small" }, `${t("by")} ${m.author} · ${m.downloads.toLocaleString()} ${t("downloads")}`)),
        btn);
    }));
    if (!hits.length) box.replaceChildren(h("div", { class: "muted" }, "—"));
  } catch (e) { box.replaceChildren(); fail(e); }
}

async function fpsPack() {
  const btn = $("#btn-fps");
  btn.disabled = true;
  try {
    const res = await invoke("install_fps_pack", cur());
    const icon = { installed: "✓", unavailable: "–", error: "✗" };
    const note = $("#mods-note");
    note.textContent = t("fps_done") + "\n" + res.map((r) => `${icon[r.status] || "?"} ${r.slug}${r.status !== "installed" ? " — " + r.detail : ""}`).join("\n");
    note.classList.remove("hidden");
    renderMods();
  } catch (e) { fail(e); }
  btn.disabled = false;
  $("#bar").style.width = "0";
}

async function checkUpdates() {
  const box = $("#updates");
  box.classList.remove("hidden");
  box.replaceChildren(h("div", { class: "muted" }, t("loading")));
  try {
    const ups = await invoke("check_mod_updates", cur());
    if (!ups.length) return box.replaceChildren(h("div", {}, t("updates_none")));
    box.replaceChildren(h("h3", {}, t("updates_found")), ...ups.map((u) => {
      const b = h("button", { class: "btn sm", onclick: async () => {
        b.disabled = true;
        try { await invoke("apply_mod_update", { ...cur(), info: u }); row.remove(); renderMods(); } catch (e) { fail(e); b.disabled = false; }
      } }, t("btn_update"));
      const row = h("div", { class: "item" }, h("div", { class: "meta" }, h("div", { class: "name" }, u.file_name), h("div", { class: "desc" }, "→ " + u.new_version)), b);
      return row;
    }));
  } catch (e) { box.classList.add("hidden"); fail(e); }
}

// ---------- settings ----------
async function loadHardware() {
  if (hwLoaded) return;
  hwLoaded = true;
  try {
    collect();
    const [hw, plan] = await invoke("jvm_plan", { config: cfg });
    $("#hw").textContent = `${t("cpu")}: ${hw.cpu_name || "?"} (${hw.cpu_cores} ${t("cores")})\n${t("ram_total")}: ${hw.total_ram_mb} MB (free ${hw.available_ram_mb} MB)\n${t("gpu")}: ${hw.gpu || "?"}`;
    $("#hw").style.whiteSpace = "pre-line";
    $("#plan").textContent = `${t("plan_heap")}: ${plan.xms_mb}–${plan.xmx_mb} MB · ${t("plan_gc")}: ${plan.gc}\n${t("plan_flags")}: ${plan.flags.join(" ")}\n${plan.notes.map((n) => "• " + n).join("\n")}`;
    $("#plan").style.whiteSpace = "pre-wrap";
  } catch (e) { hwLoaded = false; fail(e); }
}

async function loadProcesses() {
  const box = $("#procs");
  box.replaceChildren(h("div", { class: "muted" }, t("loading")));
  try {
    const list = await invoke("list_processes");
    const chosen = new Set(cfg.closer.processes.map((n) => n.toLowerCase()));
    box.replaceChildren(...list.map((p) =>
      h("label", { class: "item check" },
        h("input", { type: "checkbox", checked: chosen.has(p.name.toLowerCase()), onchange: () => save() }),
        h("span", { class: "meta" }, p.name + (p.count > 1 ? ` ×${p.count}` : "")),
        h("span", { class: "muted small" }, `${p.memory_mb} MB`))));
    $$("#procs input").forEach((i, idx) => (i.dataset.name = list[idx].name));
  } catch (e) { box.replaceChildren(); fail(e); }
}

// ---------- boot ----------
async function boot() {
  init = await invoke("get_init");
  cfg = init.config;
  cfg.language = init.language;
  cfg.ms_signed = cfg.account_kind === "microsoft";
  await setLang(init.language);

  $("#lang").replaceChildren(...init.langs.map(([c, n]) => h("option", { value: c, textContent: n })));
  $("#lang").value = init.language;
  $("#loader").replaceChildren(...init.loaders.map(([id, n]) => h("option", { value: id, textContent: n })));
  $("#loader").value = cfg.loader;
  fillControls();
  renderAccount();

  $$(".nav").forEach((b) => b.addEventListener("click", () => showTab(b.dataset.tab)));
  $$("#acc-seg button").forEach((b) => b.addEventListener("click", () => { cfg.account_kind = b.dataset.kind; renderAccount(); save(); }));
  $("#username").addEventListener("change", () => save());
  $("#ms-in").addEventListener("click", msLogin);
  $("#ms-out").addEventListener("click", async () => { try { await invoke("ms_logout"); cfg.account_kind = "offline"; cfg.ms_signed = false; renderAccount(); } catch (e) { fail(e); } });
  $("#snap").addEventListener("change", async () => { await save(); await loadVersions(); });
  $("#mc").addEventListener("change", async () => { cfg.loader_version = ""; await save(); await loadLoaderVersions(); });
  $("#loader").addEventListener("change", async () => { cfg.loader_version = ""; await save(); await loadLoaderVersions(); });
  $("#lv").addEventListener("change", () => save());
  $("#play").addEventListener("click", play);

  $("#pick").addEventListener("click", pickFiles);
  $("#btn-search").addEventListener("click", searchMods);
  $("#q").addEventListener("keydown", (e) => e.key === "Enter" && searchMods());
  $("#btn-fps").addEventListener("click", fpsPack);
  $("#btn-updates").addEventListener("click", checkUpdates);

  $("#save").addEventListener("click", async () => {
    const langChanged = $("#lang").value !== cfg.language;
    cfg.language = $("#lang").value;
    await save(false);
    if (langChanged) { await setLang(cfg.language); }
    hwLoaded = false; loadHardware();
  });
  $("#logs").addEventListener("click", () => invoke("open_logs"));
  $("#cl-en").addEventListener("change", () => {
    $("#cl-body").classList.toggle("hidden", !$("#cl-en").checked);
    if ($("#cl-en").checked) loadProcesses();
    save();
  });
  $("#cl-re").addEventListener("change", () => save());
  $("#cl-to").addEventListener("change", () => save());
  $("#cl-refresh").addEventListener("click", loadProcesses);
  if (cfg.closer.enabled) loadProcesses();

  await listen("progress", (e) => onProgress(e.payload));
  await listen("game-state", (e) => onGameState(e.payload));

  try {
    await window.__TAURI__.webview.getCurrentWebview().onDragDropEvent((ev) => {
      const p = ev.payload, drop = $("#drop");
      if (!$("#tab-mods").classList.contains("active")) return;
      if (p.type === "over" || p.type === "enter") drop.classList.add("over");
      else if (p.type === "drop") { drop.classList.remove("over"); addFiles(p.paths); }
      else drop.classList.remove("over");
    });
  } catch (_) { /* drag & drop unavailable: file picker still works */ }

  await loadVersions();
}

boot().catch((e) => { document.body.textContent = "Startup error: " + errText(e); });
