"use strict";
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => [...r.querySelectorAll(s)];
const NS = "http://www.w3.org/2000/svg";

let T = {}, init, cfg, hw = null, accounts = { active: "", accounts: [] };
let busy = false, curTab = "dashboard", saveTimer, toastTimer, statsTimer, planTimer;
let lang = "en";
const t = (k) => T[k] ?? k;
const errText = (e) => (typeof e === "string" ? e : e?.message || JSON.stringify(e));

// Safe DOM builder: text always inserted as text nodes.
function h(tag, props = {}, ...kids) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(props)) {
    if (k === "class") e.className = v;
    else if (k === "style") e.setAttribute("style", v);
    else if (k.startsWith("on")) e.addEventListener(k.slice(2), v);
    else if (k === "dataset") Object.assign(e.dataset, v);
    else if (k in e) e[k] = v;
    else e.setAttribute(k, v);
  }
  for (const c of kids.flat()) if (c != null) e.append(c.nodeType ? c : document.createTextNode(String(c)));
  return e;
}
function icon(n) {
  const s = document.createElementNS(NS, "svg");
  s.setAttribute("class", "ico");
  const u = document.createElementNS(NS, "use");
  u.setAttribute("href", "#i-" + n);
  s.append(u);
  return s;
}
function toast(msg, isErr = false) {
  const el = $("#toast");
  el.textContent = msg;
  el.className = "toast" + (isErr ? " err" : "");
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => el.classList.add("hidden"), isErr ? 7000 : 2800);
}
const fail = (e) => toast(`${t("error")}: ${errText(e)}`, true);

function modal(build) {
  const root = $("#modal-root");
  const box = h("div", { class: "modal" });
  const ov = h("div", { class: "overlay" }, box);
  const close = () => { ov.style.opacity = "0"; ov.style.transition = "opacity .2s"; setTimeout(() => ov.remove(), 200); };
  ov.addEventListener("pointerdown", (e) => { if (e.target === ov && build.dismissable !== false) close(); });
  build(box, close);
  root.append(ov);
  return close;
}
function confirmBox(text) {
  return new Promise((res) => {
    modal((box, close) => {
      box.append(h("h3", {}, text), h("div", { class: "btn-row" },
        h("button", { class: "btn", onclick: () => { close(); res(false); } }, t("btn_cancel")),
        h("button", { class: "btn primary", onclick: () => { close(); res(true); } }, t("btn_confirm"))));
    });
  });
}

// ---------- activity ----------
function activity() { try { return JSON.parse(localStorage.getItem("pm_activity") || "[]"); } catch { return []; } }
function addActivity(msg) {
  const a = activity();
  a.unshift({ t: Date.now(), msg });
  localStorage.setItem("pm_activity", JSON.stringify(a.slice(0, 20)));
  renderActivity();
}
function renderActivity() {
  const ul = $("#activity");
  ul.replaceChildren();
  const a = activity();
  if (!a.length) { ul.append(h("li", { class: "muted" }, t("dash_no_activity"))); return; }
  for (const x of a.slice(0, 8)) {
    const d = new Date(x.t);
    ul.append(h("li", {}, h("time", {}, d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })), h("span", {}, x.msg)));
  }
}

// ---------- i18n ----------
async function setLang(l) {
  lang = l;
  T = JSON.parse(await invoke("get_locale", { lang: l }));
  document.documentElement.lang = l;
  document.documentElement.dir = l === "ar" ? "rtl" : "ltr";
  $$("[data-i18n]").forEach((el) => (el.textContent = t(el.dataset.i18n)));
  $$("[data-i18n-ph]").forEach((el) => (el.placeholder = t(el.dataset.i18nPh)));
  renderDynamic();
}
function renderDynamic() {
  setStatus(busy ? t("working") : t("ready"));
  renderActivity();
  renderCats();
  renderMemPresets();
  renderJvmPresets();
  renderResPresets();
  renderAccounts();
  renderMsState();
  renderJavaList();
  updateHeader();
  if (curTab === "mods") renderModsMode();
}

// ---------- config ----------
function scheduleSave() {
  clearTimeout(saveTimer);
  saveTimer = setTimeout(saveNow, 450);
}
async function saveNow() {
  clearTimeout(saveTimer);
  try { await invoke("save_config", { config: cfg }); } catch (e) { fail(e); }
}
const BIND = [
  ["#mc", "mc_version", "v"], ["#loader", "loader", "v"], ["#lv", "loader_version", "v"], ["#snap", "include_snapshots", "c"],
  ["#vis", "launcher_visibility", "v"], ["#jvm", "jvm_args", "v"], ["#msid", "ms_client_id", "v"], ["#cfkey", "curseforge_key", "v"],
  ["#gw", "width", "n"], ["#gh", "height", "n"], ["#gfull", "fullscreen", "c"], ["#potato-on", "potato_client", "c"],
];
function fillControls() {
  for (const [sel, key, kind] of BIND) {
    const el = $(sel);
    if (kind === "c") el.checked = !!cfg[key]; else el.value = cfg[key] ?? "";
  }
  $("#jpath").value = cfg.java_path;
  $("#cl-en").checked = cfg.closer.enabled;
  $("#cl-re").checked = cfg.closer.relaunch;
  $("#cl-to").value = cfg.closer.timeout_secs;
  $("#cl-body").classList.toggle("hidden", !cfg.closer.enabled);
  $("#lowfx").checked = lowfx();
  $("#gw").disabled = $("#gh").disabled = cfg.fullscreen;
}
function bindControls() {
  for (const [sel, key, kind] of BIND) {
    const el = $(sel);
    el.addEventListener(sel === "#jvm" ? "input" : "change", () => {
      cfg[key] = kind === "c" ? el.checked : kind === "n" ? Math.max(0, parseInt(el.value || "0", 10) || 0) : el.value;
      if (key === "fullscreen") $("#gw").disabled = $("#gh").disabled = el.checked;
      if (key === "jvm_args") renderJvmPresets();
      afterCfgChange(key);
      scheduleSave();
    });
  }
}
function afterCfgChange(key) {
  updateHeader();
  if (["jvm_args", "ram_mb", "xms_mb", "java_path"].includes(key)) schedulePlan();
  if (["mc_version", "loader", "potato_client"].includes(key)) updatePotato();
}

// ---------- low-effects mode ----------
const lowfx = () => localStorage.getItem("pm_lowfx") === "1";
function applyLowfx() {
  document.body.classList.toggle("lowfx", lowfx());
  for (const v of Object.values(viewers)) v?.setAnimate(!lowfx());
}

// ---------- status ----------
function setStatus(text, mode = "") {
  $$(".status-text").forEach((e) => (e.textContent = text));
  $$(".status-line").forEach((e) => (e.className = "status-line " + mode));
}
function setProgress(pct) { $$(".prog-fill").forEach((e) => (e.style.width = Math.max(0, Math.min(100, pct)) + "%")); }
function setBusy(b) {
  busy = b;
  $$(".play-btn").forEach((x) => (x.disabled = b));
  $$(".play-label").forEach((x) => (x.textContent = b ? t("working") : t("play")));
}
function onProgress(p) {
  const pct = p.total ? (p.current / p.total) * 100 : 0;
  setProgress(pct);
  setStatus(`${p.stage}${p.total ? "  " + Math.round(pct) + "%" : ""}`, "busy");
}
function onGameState({ state, code }) {
  const map = { auth: "st_auth", install: "st_install", java: "st_java", closing: "st_closing", running: "st_running", exited: "st_exited" };
  setStatus(t(map[state]) + (state === "exited" && code ? ` (${code})` : ""), state === "running" ? "run" : state === "exited" ? "" : "busy");
  if (state === "running") { setProgress(100); setBusy(true); }
  if (state === "exited") { setBusy(false); setProgress(0); }
}
async function play() {
  if (busy) return;
  if (!cfg.mc_version) { toast(t("no_version"), true); return; }
  await saveNow();
  setBusy(true);
  setProgress(0);
  setStatus(t("working"), "busy");
  try {
    await invoke("launch");
    addActivity(`${t("act_launch")}: ${cfg.mc_version} (${cfg.loader})`);
  } catch (e) {
    fail(e);
    setBusy(false);
    setStatus(t("ready"));
  }
}

// ---------- header / identity ----------
function activeName() { return cfg.account_kind === "microsoft" ? cfg.username : accounts.active || cfg.username; }
function updateHeader() {
  if (!cfg) return;
  $("#dash-name").textContent = activeName();
  $("#dash-profile").textContent = cfg.mc_version ? `${cfg.mc_version} - ${cfg.loader}` : "-";
}

// ---------- navigation ----------
const enterHooks = {
  dashboard: () => { startStats(); viewerShow("dash"); refreshDashSkin(); },
  play: () => updatePotato(),
  mods: () => { renderModsMode(); if (mods.dirty) fetchMods(true); },
  skins: () => { viewerShow("skin"); loadSkinFor($("#skin-account").value); },
  accounts: () => renderAccounts(),
  settings: () => { schedulePlan(); if (!javaDetected) detectJava(); },
};
const leaveHooks = { dashboard: () => { stopStats(); viewerHide("dash"); }, skins: () => viewerHide("skin") };
function showTab(id) {
  if (id === curTab) return;
  leaveHooks[curTab]?.();
  $$(".page").forEach((p) => p.classList.toggle("active", p.id === "tab-" + id));
  $$(".nav").forEach((n) => n.classList.toggle("active", n.dataset.tab === id));
  curTab = id;
  $("main").scrollTop = 0;
  enterHooks[id]?.();
}

// ---------- tilt + ripple micro-interactions ----------
function initFx() {
  let raf = 0;
  document.addEventListener("pointermove", (e) => {
    if (lowfx()) return;
    const el = e.target.closest?.(".tilt");
    if (!el || raf) return;
    raf = requestAnimationFrame(() => {
      raf = 0;
      const r = el.getBoundingClientRect();
      const x = (e.clientX - r.left) / r.width - 0.5, y = (e.clientY - r.top) / r.height - 0.5;
      el.style.transform = `perspective(900px) rotateX(${(-y * 5).toFixed(2)}deg) rotateY(${(x * 6).toFixed(2)}deg) translateZ(0)`;
    });
  });
  document.addEventListener("pointerout", (e) => {
    const el = e.target.closest?.(".tilt");
    if (el && !el.contains(e.relatedTarget)) el.style.transform = "";
  });
  document.addEventListener("pointerdown", (e) => {
    const b = e.target.closest?.(".btn");
    if (!b || lowfx() || b.disabled) return;
    const r = b.getBoundingClientRect(), s = Math.max(r.width, r.height);
    const rip = h("span", { class: "rip", style: `width:${s}px;height:${s}px;left:${e.clientX - r.left - s / 2}px;top:${e.clientY - r.top - s / 2}px` });
    b.append(rip);
    setTimeout(() => rip.remove(), 600);
  });
  $$(".stagger").forEach((c) => [...c.children].forEach((el, i) => el.style.setProperty("--i", i)));
}

// ---------- 3D viewers ----------
const viewers = { dash: null, skin: null };
const canv = { dash: "#viewer-dash", skin: "#viewer-skin" };
function viewerShow(k) {
  if (viewers[k] === null) {
    viewers[k] = Skin3D.createViewer($(canv[k])) || false;
    if (viewers[k]) viewers[k].setAnimate(!lowfx());
  }
  viewers[k]?.start();
}
function viewerHide(k) { viewers[k]?.stop(); }

// ---------- skins ----------
const skinCache = {};
let skinState = { name: "", slim: false, colors: { ...Skin3D.DEFAULT_COLORS }, canvas: null, custom: false };
function imageToCanvas(src) {
  return new Promise((res, rej) => {
    const img = new Image();
    img.onload = () => {
      if (img.width !== 64 || img.height !== 64) return rej(new Error(t("skin_invalid")));
      const c = h("canvas", { width: 64, height: 64 });
      c.getContext("2d").drawImage(img, 0, 0);
      res(c);
    };
    img.onerror = () => rej(new Error(t("skin_invalid")));
    img.src = src;
  });
}
async function skinCanvasFor(name) {
  if (skinCache[name]) return skinCache[name];
  const acc = accounts.accounts.find((a) => a.name === name);
  let c;
  try {
    const b64 = await invoke("get_skin", { name });
    c = b64 ? await imageToCanvas("data:image/png;base64," + b64) : Skin3D.paintDefault({}, acc?.slim);
  } catch { c = Skin3D.paintDefault({}, acc?.slim); }
  skinCache[name] = c;
  return c;
}
async function refreshDashSkin() {
  const name = activeName();
  if (!viewers.dash) return;
  const acc = accounts.accounts.find((a) => a.name === name);
  viewers.dash.setSkin(await skinCanvasFor(name), !!acc?.slim);
}
async function loadSkinFor(name) {
  if (!name) return;
  const acc = accounts.accounts.find((a) => a.name === name);
  skinState.name = name;
  skinState.slim = !!acc?.slim;
  skinState.colors = { ...Skin3D.DEFAULT_COLORS };
  skinState.canvas = await skinCanvasFor(name);
  syncSkinUi();
  pushSkin();
}
function pushSkin() { viewers.skin?.setSkin(skinState.canvas, skinState.slim); }
function syncSkinUi() {
  $$("#skin-model button").forEach((b) => b.classList.toggle("on", (b.dataset.slim === "1") === skinState.slim));
  for (const k of Object.keys(skinState.colors)) { const i = $(`#sc-${k}`); if (i) i.value = skinState.colors[k]; }
}
function initSkins() {
  const box = $("#skin-colors");
  for (const k of ["skin", "hair", "eyes", "shirt", "pants", "shoes"]) {
    const inp = h("input", { type: "color", id: "sc-" + k, value: skinState.colors[k] });
    inp.addEventListener("input", () => {
      skinState.colors[k] = inp.value;
      skinState.canvas = Skin3D.paintDefault(skinState.colors, skinState.slim);
      pushSkin();
    });
    box.append(h("div", {}, inp, h("span", { dataset: { i18n: "skin_" + k } }, t("skin_" + k))));
  }
  $("#skin-account").addEventListener("change", (e) => loadSkinFor(e.target.value));
  $$("#skin-model button").forEach((b) => b.addEventListener("click", () => {
    skinState.slim = b.dataset.slim === "1";
    syncSkinUi();
    if (!skinState.custom) skinState.canvas = Skin3D.paintDefault(skinState.colors, skinState.slim);
    pushSkin();
  }));
  $("#skin-upload").addEventListener("click", () => $("#skin-file").click());
  $("#skin-file").addEventListener("change", async (e) => {
    const f = e.target.files[0];
    e.target.value = "";
    if (!f) return;
    try {
      skinState.canvas = await imageToCanvas(URL.createObjectURL(f));
      skinState.custom = true;
      pushSkin();
    } catch (err) { fail(err); }
  });
  $("#skin-export").addEventListener("click", () => {
    const a = h("a", { href: skinState.canvas.toDataURL("image/png"), download: `${skinState.name || "skin"}.png` });
    a.click();
  });
  $("#skin-reset").addEventListener("click", async () => {
    try {
      await invoke("reset_skin", { name: skinState.name });
      delete skinCache[skinState.name];
      skinState.custom = false;
      skinState.colors = { ...Skin3D.DEFAULT_COLORS };
      skinState.canvas = Skin3D.paintDefault(skinState.colors, skinState.slim);
      skinCache[skinState.name] = skinState.canvas;
      syncSkinUi();
      pushSkin();
      renderAccounts();
    } catch (e) { fail(e); }
  });
  $("#skin-apply").addEventListener("click", async () => {
    if (!skinState.name) return;
    try {
      const data = skinState.canvas.toDataURL("image/png").split(",")[1];
      accounts = await invoke("save_skin", { name: skinState.name, data, slim: skinState.slim });
      skinCache[skinState.name] = skinState.canvas;
      addActivity(`${t("act_skin")} ${skinState.name}`);
      toast(t("skin_applied"));
      renderAccounts();
    } catch (e) { fail(e); }
  });
}

// ---------- accounts ----------
async function faceFor(name) {
  const src = await skinCanvasFor(name);
  const c = h("canvas", { class: "face", width: 8, height: 8 });
  const g = c.getContext("2d");
  g.imageSmoothingEnabled = false;
  g.drawImage(src, 8, 8, 8, 8, 0, 0, 8, 8);
  g.drawImage(src, 40, 8, 8, 8, 0, 0, 8, 8);
  return c;
}
async function renderAccounts() {
  const ul = $("#acc-list");
  if (!ul) return;
  ul.replaceChildren();
  if (!accounts.accounts.length) ul.append(h("li", { class: "muted" }, t("acc_none")));
  let i = 0;
  for (const a of accounts.accounts) {
    const isActive = a.name === accounts.active && cfg.account_kind !== "microsoft";
    const li = h("li", { class: isActive ? "active" : "", style: `--i:${i++}` },
      await faceFor(a.name),
      h("div", { class: "grow" }, h("b", {}, a.name), isActive ? h("span", { class: "badge" }, t("acc_active")) : null),
      isActive ? null : h("button", { class: "btn sm", onclick: () => selectAccount(a.name) }, t("acc_use")),
      h("button", { class: "btn sm danger", title: t("acc_delete"), onclick: () => removeAccount(a.name) }, icon("trash")));
    ul.append(li);
  }
  // account selectors
  const fill = (sel, val) => {
    const s = $(sel);
    s.replaceChildren(...accounts.accounts.map((a) => h("option", { value: a.name }, a.name)));
    s.value = val;
  };
  fill("#play-account", accounts.active);
  const keep = $("#skin-account").value || accounts.active;
  fill("#skin-account", accounts.accounts.some((a) => a.name === keep) ? keep : accounts.active);
  updateHeader();
}
async function selectAccount(name) {
  try {
    accounts = await invoke("select_account", { name });
    cfg.account_kind = "offline";
    cfg.username = accounts.active;
    addActivity(`${t("act_switch")} ${name}`);
    setSegKind();
    renderAccounts();
    refreshDashSkin();
  } catch (e) { fail(e); }
}
async function removeAccount(name) {
  if (!(await confirmBox(`${t("acc_confirm_delete")} (${name})`))) return;
  try {
    accounts = await invoke("remove_account", { name });
    delete skinCache[name];
    cfg.username = accounts.active || cfg.username;
    renderAccounts();
  } catch (e) { fail(e); }
}
async function addAccount() {
  const inp = $("#acc-new");
  try {
    accounts = await invoke("add_account", { name: inp.value.trim() });
    addActivity(`${t("act_account")}: ${inp.value.trim()}`);
    inp.value = "";
    renderAccounts();
  } catch (e) { fail(e); }
}
function setSegKind() {
  $$("#acc-seg button").forEach((b) => b.classList.toggle("on", b.dataset.kind === cfg.account_kind));
  $("#play-offline").classList.toggle("hidden", cfg.account_kind === "microsoft");
  $("#play-ms").classList.toggle("hidden", cfg.account_kind !== "microsoft");
  $("#play-ms-name").textContent = cfg.account_kind === "microsoft" ? `${t("signed_in")} ${cfg.username}` : "";
  renderMsState();
  updateHeader();
}
function renderMsState() {
  const ms = cfg?.account_kind === "microsoft";
  $("#ms-out").classList.toggle("hidden", ms);
  $("#ms-signed").classList.toggle("hidden", !ms);
  $("#ms-name").textContent = ms ? cfg.username : "";
}
async function msSignIn() {
  let dc;
  try { dc = await invoke("ms_start"); } catch (e) { fail(e); return; }
  const close = modal((box, close) => {
    box.append(h("h3", {}, t("sign_in_ms")), h("p", { class: "muted" }, t("ms_open_hint")),
      h("p", {}, h("b", {}, dc.verification_uri)), h("div", { class: "code" }, dc.user_code),
      h("p", { class: "muted" }, t("ms_waiting")),
      h("div", { class: "btn-row" }, h("button", { class: "btn", onclick: close }, t("btn_cancel"))));
  });
  try {
    const name = await invoke("ms_finish");
    cfg.account_kind = "microsoft";
    cfg.username = name;
    close();
    setSegKind();
    renderAccounts();
    toast(`${t("signed_in")} ${name}`);
  } catch (e) { close(); fail(e); }
}
async function msSignOut() {
  try {
    await invoke("ms_logout");
    cfg.account_kind = "offline";
    cfg.username = accounts.active || cfg.username;
    setSegKind();
    renderAccounts();
  } catch (e) { fail(e); }
}

// ---------- versions / loaders ----------
async function loadVersions() {
  const sel = $("#mc");
  try {
    const list = await invoke("list_versions", { includeSnapshots: cfg.include_snapshots });
    sel.replaceChildren(...list.map((v) => h("option", { value: v.id }, v.id)));
    if (!list.some((v) => v.id === cfg.mc_version)) cfg.mc_version = list[0]?.id || "";
    sel.value = cfg.mc_version;
  } catch (e) { fail(e); }
  await loadLoaderVersions();
  updateHeader();
  updatePotato();
}
async function loadLoaderVersions() {
  const sel = $("#lv");
  sel.replaceChildren(h("option", { value: "" }, t("latest")));
  if (cfg.loader !== "vanilla" && cfg.mc_version) {
    try {
      const vs = await invoke("loader_versions", { loader: cfg.loader, mc: cfg.mc_version });
      sel.append(...vs.map((v) => h("option", { value: v }, v)));
    } catch (_) { /* leave "latest" */ }
  }
  sel.value = cfg.loader_version || "";
}
async function updatePotato() {
  let st;
  try { st = await invoke("potato_status"); } catch { return; }
  $("#potato-warn").classList.toggle("hidden", st.supported);
  $("#qa-potato").disabled = false;
}

// ---------- dashboard stats ----------
async function loadHardware() {
  try { hw = await invoke("hardware"); } catch { return; }
  const ul = $("#hw-list");
  ul.replaceChildren(
    ...[[t("cpu"), hw.cpu_name || "-"], [t("cores"), String(hw.cpu_cores)], [t("gpu"), hw.gpu || "-"], [t("ram_total"), `${(hw.total_ram_mb / 1024).toFixed(1)} GB`]]
      .map(([k, v]) => h("li", {}, h("span", {}, k), h("b", {}, v))));
  $("#cpu-name").textContent = hw.cpu_name;
  $("#sys-ram").textContent = `${(hw.total_ram_mb / 1024).toFixed(1)} GB`;
  setupMem();
}
async function pollStats() {
  try {
    const s = await invoke("sys_stats");
    const pct = s.total_mb ? s.used_mb / s.total_mb : 0;
    $("#ring-ram").style.strokeDashoffset = String(201 * (1 - pct));
    $("#ram-pct").textContent = Math.round(pct * 100) + "%";
    $("#ram-txt").textContent = `${(s.used_mb / 1024).toFixed(1)} / ${(s.total_mb / 1024).toFixed(1)} GB`;
    $("#cpu-pct").textContent = Math.round(s.cpu_pct);
    $("#cpu-bar").style.width = Math.min(100, s.cpu_pct) + "%";
  } catch (_) { /* ignore */ }
}
function startStats() { pollStats(); clearInterval(statsTimer); statsTimer = setInterval(pollStats, 3000); }
function stopStats() { clearInterval(statsTimer); }

// ---------- settings sub-tabs ----------
function initSettings() {
  $$("#subnav button").forEach((b) => b.addEventListener("click", () => {
    $$("#subnav button").forEach((x) => x.classList.toggle("on", x === b));
    $$(".sub").forEach((s) => s.classList.toggle("active", s.id === "s-" + b.dataset.s));
    if (b.dataset.s === "java") { schedulePlan(); if (!javaDetected) detectJava(); }
    if (b.dataset.s === "closer" && cfg.closer.enabled) loadProcs();
  }));
  $("#lang").replaceChildren(...init.langs.map(([c, n]) => h("option", { value: c }, n)));
  $("#lang").addEventListener("change", async (e) => { cfg.language = e.target.value; await setLang(e.target.value); scheduleSave(); });
  $("#lowfx").addEventListener("change", (e) => { localStorage.setItem("pm_lowfx", e.target.checked ? "1" : "0"); applyLowfx(); });
  $("#open-logs").addEventListener("click", () => invoke("open_logs"));
}

// ---------- Java ----------
let javaDetected = false, javaInstalls = [];
async function detectJava() {
  javaDetected = true;
  try { javaInstalls = await invoke("detect_java"); } catch (e) { fail(e); javaInstalls = []; }
  renderJavaList();
}
function renderJavaList() {
  const ul = $("#java-list");
  if (!ul) return;
  ul.replaceChildren();
  const pick = (path) => { cfg.java_path = path; $("#jpath").value = path; renderJavaList(); schedulePlan(); scheduleSave(); };
  ul.append(h("li", { class: !cfg.java_path ? "sel" : "", style: "--i:0", onclick: () => pick("") }, h("span", { class: "jv" }, t("java_auto")), h("span", { class: "jp" }, "")));
  javaInstalls.forEach((j, i) => ul.append(h("li", { class: cfg.java_path === j.path ? "sel" : "", style: `--i:${i + 1}`, onclick: () => pick(j.path) },
    h("span", { class: "jv" }, j.major ? `Java ${j.major}` : "Java"), h("div", { class: "grow" }, h("div", {}, `${j.vendor || ""} ${j.version || ""}`.trim()), h("div", { class: "jp" }, j.path)))));
  if (javaDetected && !javaInstalls.length) ul.append(h("li", { class: "muted" }, t("java_none")));
}
async function browseJava() {
  try {
    const sel = await window.__TAURI__.dialog.open({ multiple: false, filters: [{ name: "Java", extensions: ["exe", ""] }] });
    if (sel) { cfg.java_path = sel; $("#jpath").value = sel; renderJavaList(); schedulePlan(); scheduleSave(); }
  } catch (e) { fail(e); }
}

// ---------- memory / JVM ----------
const round = (v, s) => Math.max(s, Math.round(v / s) * s);
let recXmx = 0;
function memLimits() { return { max: Math.max(1024, Math.floor(((hw?.total_ram_mb || 8192) * 0.8) / 128) * 128) }; }
function setupMem() {
  const { max } = memLimits();
  $("#xmx").max = max; $("#xms").max = max;
  syncMem();
  renderMemPresets();
}
function syncMem() {
  const auto = cfg.ram_mb === 0;
  $("#ram-auto").checked = auto;
  const xmx = auto ? recXmx || 2048 : cfg.ram_mb;
  $("#xmx").value = xmx; $("#xmx").disabled = auto;
  $("#xmx-out").textContent = auto ? `${t("ram_auto")} (${xmx} MB)` : `${xmx} MB`;
  $("#xms").max = Math.max(128, xmx);
  $("#xms").value = Math.min(cfg.xms_mb, xmx);
  $("#xms-out").textContent = cfg.xms_mb ? `${cfg.xms_mb} MB` : t("ram_auto");
  $("#xms").disabled = false;
  $$("#mem-presets .chip").forEach((c) => c.classList.toggle("on", !auto && Number(c.dataset.mb) === cfg.ram_mb));
}
function renderMemPresets() {
  const box = $("#mem-presets");
  if (!box || !hw) return;
  const tot = hw.total_ram_mb, { max } = memLimits();
  const defs = [["preset_potato", 1024], ["preset_balanced", Math.max(2048, round(tot * 0.25, 256))], ["preset_high", round(tot * 0.5, 256)], ["preset_max", round(tot * 0.75, 256)]];
  const seen = new Set();
  box.replaceChildren(...defs.filter(([, mb]) => mb <= max && !seen.has(mb) && seen.add(mb)).map(([k, mb]) =>
    h("button", { class: "chip", dataset: { mb }, onclick: () => { cfg.ram_mb = mb; syncMem(); schedulePlan(); scheduleSave(); } }, `${t(k)}  ${mb} MB`)));
  syncMem();
}
const JVM_PRESETS = {
  jvm_auto: "",
  jvm_g1: "-XX:+UseG1GC -XX:+ParallelRefProcEnabled -XX:MaxGCPauseMillis=200 -XX:+UnlockExperimentalVMOptions -XX:+DisableExplicitGC -XX:G1NewSizePercent=30 -XX:G1MaxNewSizePercent=40 -XX:G1HeapRegionSize=8M -XX:G1ReservePercent=20 -XX:InitiatingHeapOccupancyPercent=15 -Xshare:auto",
  jvm_zgc: "-XX:+UseZGC -XX:+ZGenerational -XX:+DisableExplicitGC -Xshare:auto",
  jvm_serial: "-XX:+UseSerialGC -XX:+DisableExplicitGC -Xshare:auto",
  jvm_parallel: "-XX:+UseParallelGC -XX:+DisableExplicitGC -Xshare:auto",
  jvm_potato: "-XX:+UseSerialGC -XX:+DisableExplicitGC -Xshare:auto -XX:ReservedCodeCacheSize=128m -XX:-UsePerfData -XX:TieredStopAtLevel=1",
};
function renderJvmPresets() {
  const box = $("#jvm-presets");
  if (!box) return;
  const cur = (cfg.jvm_args || "").trim();
  box.replaceChildren(...Object.entries(JVM_PRESETS).map(([k, v]) =>
    h("button", { class: "chip" + (cur === v ? " on" : ""), onclick: () => { cfg.jvm_args = v; $("#jvm").value = v; renderJvmPresets(); schedulePlan(); scheduleSave(); } }, t(k))));
  $("#zgc-warn").classList.toggle("hidden", !cur.includes("UseZGC"));
}
function renderResPresets() {
  const box = $("#res-presets");
  box.replaceChildren(...[[854, 480], [1280, 720], [1600, 900], [1920, 1080]].map(([w, hh]) =>
    h("button", { class: "chip" + (cfg.width === w && cfg.height === hh ? " on" : ""), onclick: () => { cfg.width = w; cfg.height = hh; $("#gw").value = w; $("#gh").value = hh; renderResPresets(); scheduleSave(); } }, `${w} x ${hh}`)));
}
function schedulePlan() { clearTimeout(planTimer); planTimer = setTimeout(refreshPlan, 300); }
async function refreshPlan() {
  try {
    const [, plan] = await invoke("jvm_plan", { config: cfg });
    recXmx = plan.xmx_mb;
    $("#rec-ram").textContent = `${plan.xmx_mb} MB`;
    $("#plan").textContent = `${t("plan_heap")}: ${plan.xms_mb}-${plan.xmx_mb} MB | ${t("plan_gc")}: ${plan.gc}\n${plan.flags.join(" ")}`;
    syncMem();
  } catch (_) { /* ignore */ }
}
function initMem() {
  $("#ram-auto").addEventListener("change", (e) => { cfg.ram_mb = e.target.checked ? 0 : (recXmx || 2048); syncMem(); schedulePlan(); scheduleSave(); });
  $("#xmx").addEventListener("input", (e) => {
    cfg.ram_mb = Number(e.target.value);
    if (cfg.xms_mb > cfg.ram_mb) cfg.xms_mb = cfg.ram_mb;
    syncMem(); schedulePlan(); scheduleSave();
  });
  $("#xms").addEventListener("input", (e) => { cfg.xms_mb = Number(e.target.value); syncMem(); scheduleSave(); });
  $("#jdetect").addEventListener("click", detectJava);
  $("#jbrowse").addEventListener("click", browseJava);
}

// ---------- closer ----------
async function loadProcs() {
  const box = $("#procs");
  box.replaceChildren(h("p", { class: "muted" }, t("loading")));
  try {
    const list = await invoke("list_processes");
    box.replaceChildren(...list.map((p) => {
      const cb = h("input", { type: "checkbox" });
      cb.dataset.name = p.name;
      cb.checked = cfg.closer.processes.includes(p.name);
      cb.addEventListener("change", () => {
        cfg.closer.processes = $$("#procs input:checked").map((i) => i.dataset.name);
        scheduleSave();
      });
      return h("label", { class: "check" }, cb, h("span", {}, `${p.name}  (${p.memory_mb} MB${p.count > 1 ? ", x" + p.count : ""})`));
    }));
  } catch (e) { box.replaceChildren(); fail(e); }
}
function initCloser() {
  $("#cl-en").addEventListener("change", (e) => { cfg.closer.enabled = e.target.checked; $("#cl-body").classList.toggle("hidden", !e.target.checked); if (e.target.checked) loadProcs(); scheduleSave(); });
  $("#cl-re").addEventListener("change", (e) => { cfg.closer.relaunch = e.target.checked; scheduleSave(); });
  $("#cl-to").addEventListener("change", (e) => { cfg.closer.timeout_secs = Math.min(60, Math.max(1, parseInt(e.target.value || "8", 10) || 8)); scheduleSave(); });
  $("#cl-refresh").addEventListener("click", loadProcs);
}

// ---------- mods ----------
const mods = { q: "", cat: "", sort: "downloads", source: "modrinth", offset: 0, loading: false, more: false, dirty: true, view: "discover", seq: 0 };
const CATS = ["", "optimization", "utility", "adventure", "technology", "magic", "decoration", "library", "worldgen", "mobs", "storage"];
function renderCats() {
  const box = $("#mod-cats");
  if (!box) return;
  box.replaceChildren(...CATS.map((c) => h("button", { class: "chip" + (mods.cat === c ? " on" : ""), onclick: () => { mods.cat = c; renderCats(); fetchMods(true); } }, t(c ? "cat_" + c : "cat_all"))));
}
function renderModsMode() {
  const vanilla = cfg.loader === "vanilla";
  $("#mods-vanilla").classList.toggle("hidden", !vanilla);
  $("#mods-discover").classList.toggle("hidden", vanilla || mods.view !== "discover");
  $("#mods-installed").classList.toggle("hidden", vanilla || mods.view !== "installed");
  $("#mods-for").textContent = `${cfg.mc_version || "-"} / ${cfg.loader}`;
  $$("#mods-seg button").forEach((b) => b.classList.toggle("on", b.dataset.m === mods.view));
  const cf = $("#mod-source option[value=curseforge]");
  cf.disabled = !cfg.curseforge_key;
  if (!cfg.curseforge_key && mods.source === "curseforge") { mods.source = "modrinth"; $("#mod-source").value = "modrinth"; }
  if (mods.view === "installed" && !vanilla) loadInstalled();
}
function fmtNum(n) { return n >= 1e6 ? (n / 1e6).toFixed(1) + "M" : n >= 1e3 ? (n / 1e3).toFixed(1) + "K" : String(n); }
function modCard(m, i) {
  const btn = h("button", { class: "btn primary sm" }, icon("download"), t("btn_install"));
  btn.addEventListener("click", async () => {
    btn.disabled = true;
    btn.replaceChildren(t("mods_installing"));
    try {
      await invoke("install_mod", { projectId: m.project_id, source: m.source, loader: cfg.loader, mc: cfg.mc_version });
      btn.replaceChildren(icon("check"), t("mods_done"));
      addActivity(`${t("act_mod")}: ${m.title}`);
    } catch (e) { btn.disabled = false; btn.replaceChildren(icon("download"), t("btn_install")); fail(e); }
  });
  return h("div", { class: "mod-card", style: `--i:${i % 12}` },
    h("div", { class: "mod-top" },
      h("div", { class: "mod-icon", style: m.icon_url ? `background-image:url("${m.icon_url.replace(/"/g, "")}")` : "" }),
      h("div", { class: "grow" }, h("div", { class: "mod-title" }, m.title), h("div", { class: "mod-meta" }, `${t("by")} ${m.author}`))),
    h("div", { class: "mod-desc" }, m.description),
    h("div", { class: "tags" }, (m.categories || []).slice(0, 3).map((c) => h("span", { class: "tag" }, c))),
    h("div", { class: "mod-foot" }, h("span", { class: "mod-meta" }, `${fmtNum(m.downloads)} ${t("downloads")}${m.updated ? "  |  " + m.updated : ""}`), btn));
}
async function fetchMods(reset) {
  mods.dirty = false;
  if (cfg.loader === "vanilla" || !cfg.mc_version) { renderModsMode(); return; }
  const grid = $("#mod-grid");
  if (reset) {
    mods.offset = 0;
    grid.replaceChildren(...Array.from({ length: 8 }, () => h("div", { class: "skeleton" })));
  }
  const seq = ++mods.seq;
  $("#mod-more").classList.add("hidden");
  try {
    const hits = await invoke("browse_mods", { query: mods.q, loader: cfg.loader, mc: cfg.mc_version, source: mods.source, category: mods.cat, sort: mods.sort, offset: mods.offset });
    if (seq !== mods.seq) return;
    if (reset) grid.replaceChildren();
    if (reset && !hits.length) grid.append(h("p", { class: "muted" }, t("mods_none")));
    const base = grid.children.length;
    hits.forEach((m, i) => grid.append(modCard(m, i)));
    mods.offset += hits.length;
    mods.more = hits.length >= 24 && mods.source === "modrinth";
    $("#mod-more").classList.toggle("hidden", !mods.more);
    void base;
  } catch (e) {
    if (seq !== mods.seq) return;
    if (reset) grid.replaceChildren();
    fail(e);
  }
}
async function loadInstalled() {
  const ul = $("#mod-list");
  try {
    const list = await invoke("list_mods", { loader: cfg.loader, mc: cfg.mc_version });
    ul.replaceChildren();
    if (!list.length) ul.append(h("li", { class: "muted" }, t("mods_empty")));
    list.forEach((m, i) => {
      const sw = h("label", { class: "switch" }, h("input", { type: "checkbox", checked: m.enabled }), h("i"));
      sw.firstChild.addEventListener("change", async () => {
        try { await invoke("toggle_mod", { loader: cfg.loader, mc: cfg.mc_version, file: m.file_name }); loadInstalled(); } catch (e) { fail(e); }
      });
      ul.append(h("li", { class: m.enabled ? "" : "off", style: `--i:${i}` },
        h("div", { class: "mod-icon", style: m.icon ? `background-image:url("${m.icon}")` : "" }),
        h("div", { class: "grow" }, h("div", { class: "mod-title" }, m.name || m.file_name), h("div", { class: "mod-meta" }, `${m.version || ""}  ${m.file_name}`)),
        sw,
        h("button", { class: "btn sm danger", title: t("btn_remove"), onclick: async () => {
          if (!(await confirmBox(`${t("btn_remove")}: ${m.name || m.file_name}`))) return;
          try { await invoke("remove_mod", { loader: cfg.loader, mc: cfg.mc_version, file: m.file_name }); loadInstalled(); } catch (e) { fail(e); }
        } }, icon("trash"))));
    });
  } catch (e) { fail(e); }
}
async function addFiles(paths) {
  if (!paths?.length || cfg.loader === "vanilla") return;
  try {
    const res = await invoke("add_mod_files", { loader: cfg.loader, mc: cfg.mc_version, paths });
    const bad = res.filter((r) => !r.ok);
    toast(bad.length ? bad.map((b) => `${b.file}: ${b.message}`).join("; ") : t("saved"), !!bad.length);
    loadInstalled();
  } catch (e) { fail(e); }
}
async function checkUpdates() {
  const box = $("#updates");
  try {
    const ups = await invoke("check_mod_updates", { loader: cfg.loader, mc: cfg.mc_version });
    box.replaceChildren();
    if (!ups.length) { toast(t("updates_none")); return; }
    box.append(h("p", { class: "warn" }, t("updates_found")), ...ups.map((u) => {
      const b = h("button", { class: "btn sm primary" }, t("btn_update"));
      b.addEventListener("click", async () => {
        b.disabled = true;
        try { await invoke("apply_mod_update", { loader: cfg.loader, mc: cfg.mc_version, info: u }); b.replaceChildren(t("mods_updated")); loadInstalled(); } catch (e) { b.disabled = false; fail(e); }
      });
      return h("div", { class: "card", style: "display:flex;align-items:center;gap:12px;padding:10px 14px;margin-bottom:8px" }, h("span", { class: "grow" }, `${u.file_name}  ->  ${u.new_version}`), b);
    }));
  } catch (e) { fail(e); }
}
async function installFps() {
  setStatus(t("working"), "busy");
  try {
    const res = await invoke("install_fps_pack", { loader: cfg.loader, mc: cfg.mc_version });
    addActivity(t("act_fps"));
    toast(`${t("fps_done")}: ${res.filter((r) => r.status === "ok" || r.status === "installed").length}/${res.length}`);
    if (curTab === "mods") loadInstalled();
  } catch (e) { fail(e); }
  setStatus(busy ? t("working") : t("ready"));
}
function initMods() {
  $("#mod-q").addEventListener("input", (e) => { clearTimeout(initMods.t); initMods.t = setTimeout(() => { mods.q = e.target.value.trim(); fetchMods(true); }, 400); });
  $("#mod-sort").addEventListener("change", (e) => { mods.sort = e.target.value; fetchMods(true); });
  $("#mod-source").addEventListener("change", (e) => { mods.source = e.target.value; fetchMods(true); });
  $("#mod-more").addEventListener("click", () => fetchMods(false));
  $$("#mods-seg button").forEach((b) => b.addEventListener("click", () => { mods.view = b.dataset.m; renderModsMode(); if (mods.view === "discover" && mods.dirty) fetchMods(true); }));
  $("#mods-add").addEventListener("click", async () => {
    try { const sel = await window.__TAURI__.dialog.open({ multiple: true, filters: [{ name: "Mods", extensions: ["jar"] }] }); if (sel) addFiles(Array.isArray(sel) ? sel : [sel]); } catch (e) { fail(e); }
  });
  $("#mods-updates").addEventListener("click", checkUpdates);
  $("#mods-fps").addEventListener("click", installFps);
}

// ---------- boot ----------
async function boot() {
  const started = Date.now();
  init = await invoke("get_init");
  cfg = init.config;
  cfg.closer = cfg.closer || { enabled: false, processes: [], relaunch: true, timeout_secs: 8 };
  applyLowfx();
  try { accounts = await invoke("get_accounts"); } catch (_) { /* keep empty */ }
  await setLang(init.language);
  $("#lang") && ($("#lang").value = init.language);
  initSettings();
  $("#lang").value = init.language;
  initSkins();
  initMem();
  initCloser();
  initMods();
  fillControls();
  bindControls();
  initFx();
  setSegKind();

  $$(".nav").forEach((n) => n.addEventListener("click", () => showTab(n.dataset.tab)));
  $$("[data-go]").forEach((b) => b.addEventListener("click", () => showTab(b.dataset.go)));
  $$(".play-btn").forEach((b) => b.addEventListener("click", play));
  $("#mc").addEventListener("change", async () => { await loadLoaderVersions(); mods.dirty = true; updatePotato(); });
  $("#loader").replaceChildren(...init.loaders.map(([id, name]) => h("option", { value: id }, name)));
  $("#loader").value = cfg.loader;
  $("#loader").addEventListener("change", async () => { cfg.loader = $("#loader").value; await loadLoaderVersions(); mods.dirty = true; updatePotato(); });
  $("#snap").addEventListener("change", async () => { cfg.include_snapshots = $("#snap").checked; await loadVersions(); mods.dirty = true; });
  $$("#acc-seg button").forEach((b) => b.addEventListener("click", () => {
    if (b.dataset.kind === "microsoft" && cfg.account_kind !== "microsoft") { msSignIn(); return; }
    cfg.account_kind = b.dataset.kind; setSegKind(); scheduleSave(); renderAccounts();
  }));
  $("#play-account").addEventListener("change", (e) => selectAccount(e.target.value));
  $("#acc-add").addEventListener("click", addAccount);
  $("#acc-new").addEventListener("keydown", (e) => { if (e.key === "Enter") addAccount(); });
  $("#ms-in").addEventListener("click", msSignIn);
  $("#ms-out-btn").addEventListener("click", msSignOut);
  $("#qa-logs").addEventListener("click", () => invoke("open_logs"));
  $("#qa-fps").addEventListener("click", () => { if (cfg.loader === "vanilla") { toast(t("mods_vanilla"), true); showTab("mods"); } else installFps(); });
  $("#qa-java").addEventListener("click", () => { showTab("settings"); $('#subnav [data-s="java"]').click(); });
  $("#qa-potato").addEventListener("click", async () => {
    try { await invoke("install_potato_client"); addActivity(t("act_potato")); toast(t("potato_installed")); } catch (e) { fail(e); }
  });

  await listen("progress", (e) => onProgress(e.payload));
  await listen("game-state", (e) => onGameState(e.payload));
  try {
    await window.__TAURI__.webview.getCurrentWebview().onDragDropEvent((ev) => {
      const p = ev.payload, drop = $("#drop");
      if (curTab !== "mods" || mods.view !== "installed") return;
      if (p.type === "over" || p.type === "enter") drop.classList.add("over");
      else if (p.type === "drop") { drop.classList.remove("over"); addFiles(p.paths); }
      else drop.classList.remove("over");
    });
  } catch (_) { /* file picker still works */ }

  await Promise.all([loadVersions(), loadHardware()]);
  enterHooks.dashboard();
  schedulePlan();
  const wait = Math.max(0, 1100 - (Date.now() - started));
  setTimeout(() => { $("#splash").classList.add("out"); setTimeout(() => $("#splash").remove(), 700); }, wait);
}
boot().catch((e) => { document.body.append(h("pre", { style: "position:fixed;inset:0;z-index:999;background:#200;color:#fcc;padding:20px;white-space:pre-wrap" }, "Startup error: " + errText(e))); $("#splash")?.remove(); });
