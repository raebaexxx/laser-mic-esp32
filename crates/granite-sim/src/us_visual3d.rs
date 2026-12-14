//! Interactive 3D UPV laboratory for the ultrasonic branch.
//!
//! A self-contained canvas page: a perspective 3D bench with the granite slab
//! on two rails, a mobile C-clamp carrying TX/RX transducers, the analog
//! electronics (TC4427 + NE5532 + LM311), an ESP32 board with an animated
//! Wi-Fi/UDP link and a laptop whose screen shows the live C-scan and A-scan.
//! The scene is drawn with a tiny software 3D projection engine (no external
//! libraries, no network access).  Scenario data comes from the real digital
//! twin run, embedded as JSON.

use std::fs;
use std::io;
use std::path::Path;

use crate::ultrasound::UsScenarioRun;
use crate::us_visual::lab_json;

/// Write the standalone interactive 3D UPV page.
pub fn write_us_lab3d(runs: &[UsScenarioRun], path: &Path) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    fs::write(path, render_us_lab3d_html(runs))
}

/// Render the interactive 3D UPV page.
pub fn render_us_lab3d_html(runs: &[UsScenarioRun]) -> String {
    let mut html = String::with_capacity(260 * 1024);
    html.push_str(
        "<!doctype html><html lang=\"ru\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>УЗ-лаборатория 3D — сквозное прозвучивание гранитных плит</title><style>",
    );
    html.push_str(CSS);
    html.push_str("</style></head><body>");
    html.push_str(BODY);
    html.push_str("<script>\nconst US_LAB = ");
    html.push_str(&lab_json(runs));
    html.push_str(";\n");
    html.push_str(JS);
    html.push_str("\n</script></body></html>");
    html
}

const CSS: &str = r##"
:root {
  --bg: #071120; --panel: #0b1829; --panel2: #0f2035; --line: #1c334d;
  --ink: #dbe7f4; --muted: #7f96af; --cyan: #4cc9f0; --blue: #1f6feb;
  --green: #06d6a0; --amber: #ffb703; --red: #ef476f;
}
* { box-sizing: border-box; }
html, body { margin: 0; height: 100%; }
body { background: var(--bg); color: var(--ink);
  font-family: "DejaVu Sans", system-ui, -apple-system, "Segoe UI", Roboto, Arial, sans-serif;
  font-size: 13px; overflow: hidden; }
button { font: inherit; }
header.top { height: 54px; display: flex; align-items: center; justify-content: space-between;
  gap: 12px; padding: 0 16px; background: #081321; border-bottom: 1px solid var(--line); }
.brand { display: flex; align-items: center; gap: 10px; min-width: 0; }
.brand .dot { width: 10px; height: 10px; border-radius: 50%; background: var(--cyan);
  box-shadow: 0 0 12px var(--cyan); flex: none; }
.brand b { font-size: 14px; letter-spacing: 0.01em; white-space: nowrap; }
.brand span { color: var(--muted); font-size: 11.5px; overflow: hidden; text-overflow: ellipsis;
  white-space: nowrap; }
.top-right { display: flex; align-items: center; gap: 8px; flex: none; }
.pill-link { color: #cfe7fb; text-decoration: none; font-size: 11.5px; border: 1px solid var(--line);
  border-radius: 999px; padding: 5px 10px; background: #0d1d31; white-space: nowrap; }
.pill-link:hover { border-color: var(--cyan); color: #fff; }
.tag { font-size: 11px; color: var(--cyan); border: 1px solid rgba(76,201,240,.35);
  background: rgba(76,201,240,.08); border-radius: 999px; padding: 4px 9px; white-space: nowrap; }

main { display: grid; grid-template-columns: 320px minmax(0, 1fr); height: calc(100vh - 54px); min-height: 0; }
aside { background: #081422; border-right: 1px solid var(--line); overflow-y: auto;
  padding: 12px 12px 20px; display: grid; gap: 11px; align-content: start; scrollbar-width: thin; }
.card { background: var(--panel); border: 1px solid var(--line); border-radius: 12px;
  padding: 11px 12px; min-width: 0; }
h2 { font-size: 12px; margin: 0 0 8px; text-transform: uppercase; letter-spacing: 0.07em; color: var(--muted); }
.scenario-list { display: grid; gap: 6px; }
.scenario-btn { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: 3px 8px;
  align-items: center; width: 100%; text-align: left; background: #0b192b; border: 1px solid #19304a;
  border-radius: 9px; padding: 7px 9px; cursor: pointer; color: var(--ink); }
.scenario-btn:hover { border-color: #2f5a84; background: #0e2138; }
.scenario-btn.active { border-color: var(--cyan); background: #10263f;
  box-shadow: 0 0 0 1px rgba(76,201,240,.25), inset 3px 0 0 var(--cyan); }
.scenario-btn > span:first-child { min-width: 0; }
.scenario-btn .name { font-size: 12px; font-weight: 650; line-height: 1.25; overflow-wrap: anywhere; }
.scenario-btn .id { font-size: 9.5px; color: var(--muted); font-family: "DejaVu Sans Mono", ui-monospace, monospace; }
.scenario-btn .score { font-size: 10.5px; color: var(--muted); text-align: right; font-variant-numeric: tabular-nums; margin-top: 2px; }
.badge { display: inline-block; padding: 2px 7px; border-radius: 999px; font-size: 9.5px; font-weight: 700;
  letter-spacing: 0.04em; color: #fff; white-space: nowrap; }
.badge.healthy { background: #17864b; }
.badge.suspect { background: #a86f18; }
.badge.defect { background: #c0392b; }
.badge.unknown { background: #64748b; }
.badge.big { font-size: 11px; padding: 4px 10px; }
.verdict-head { display: flex; align-items: center; justify-content: space-between; gap: 8px; margin-bottom: 6px; }
.verdict-title { font-size: 13px; font-weight: 700; line-height: 1.25; }
.verdict-score { font-size: 30px; font-weight: 750; letter-spacing: -0.03em; line-height: 1; color: #fff; }
.verdict-score small { font-size: 10px; color: var(--muted); font-weight: 500; letter-spacing: 0; }
.verdict-desc { color: var(--muted); font-size: 11px; margin: 6px 0 0; line-height: 1.4; }
.metrics { display: grid; grid-template-columns: 1fr 1fr; gap: 6px; margin-top: 9px; }
.metric { background: #0b1a2d; border: 1px solid #1a3049; border-radius: 8px; padding: 6px 8px; min-width: 0; }
.metric .label { font-size: 9px; text-transform: uppercase; letter-spacing: 0.05em; color: var(--muted); }
.metric .value { font-size: 13px; font-weight: 700; margin-top: 1px; font-variant-numeric: tabular-nums; white-space: nowrap; }
.metric .value span { font-size: 9.5px; color: var(--muted); font-weight: 500; }
.subhead { font-size: 10px; text-transform: uppercase; letter-spacing: 0.06em; color: var(--muted); margin: 10px 0 4px; }
.flag-list { margin: 0; padding-left: 16px; font-size: 11px; line-height: 1.4; color: #b9cde0; }
.flag-list li { margin: 2px 0; }
.truth-box { margin-top: 9px; background: rgba(31,111,235,.10); border: 1px solid rgba(76,140,230,.28);
  border-left: 3px solid var(--blue); border-radius: 8px; padding: 7px 8px; font-size: 11px; line-height: 1.4; }
.legend-row { display: flex; flex-wrap: wrap; gap: 7px 10px; margin-top: 7px; font-size: 10.5px; color: var(--muted); }
.legend-chip { display: inline-flex; align-items: center; gap: 5px; }
.legend-chip i { width: 9px; height: 9px; border-radius: 3px; display: inline-block; }
.hint { color: var(--muted); font-size: 11px; line-height: 1.42; margin: 0; }

.stage { position: relative; overflow: hidden; background: #071120; min-width: 0; min-height: 0; }
#scene { position: absolute; inset: 0; width: 100%; height: 100%; display: block;
  touch-action: none; cursor: grab; }
.stage-bar { position: absolute; top: 10px; left: 10px; right: 10px; display: flex; justify-content: space-between;
  gap: 8px; pointer-events: none; flex-wrap: wrap; z-index: 3; }
.stage-bar .group { display: flex; gap: 5px; flex-wrap: wrap; pointer-events: auto; }
.gbtn { background: rgba(8,20,35,.82); color: #c9daeb; border: 1px solid #1f3955; border-radius: 8px;
  padding: 6px 9px; font-size: 11px; cursor: pointer; backdrop-filter: blur(5px); white-space: nowrap; }
.gbtn:hover { border-color: #3a6b98; color: #fff; }
.gbtn.active { border-color: var(--cyan); color: var(--cyan); background: rgba(15,46,70,.82); }
.hud { position: absolute; top: 52px; left: 10px; width: 262px; max-width: calc(100% - 20px);
  background: rgba(7,18,32,.86); border: 1px solid #1d3957; border-radius: 11px; padding: 9px 10px;
  backdrop-filter: blur(6px); pointer-events: none; z-index: 2; }
.hud-head { display: flex; justify-content: space-between; align-items: center; gap: 8px; }
.hud-coord { font-size: 11.5px; font-weight: 700; color: #e6f2fc; }
.hud-grid { display: grid; grid-template-columns: repeat(4, 1fr); gap: 5px; margin-top: 7px; }
.hud-grid div { min-width: 0; }
.hud-grid b { display: block; font-size: 11.5px; color: #9fe8ff; font-variant-numeric: tabular-nums; white-space: nowrap; }
.hud-grid span { display: block; font-size: 8.5px; color: var(--muted); text-transform: uppercase; letter-spacing: 0.04em; }
.hud-note { color: var(--muted); font-size: 10.5px; margin-top: 6px; line-height: 1.35; }
.scan-note { position: absolute; left: 10px; bottom: 12px; font-size: 10.5px; color: var(--muted);
  background: rgba(7,18,32,.72); border: 1px solid #18314c; border-radius: 8px; padding: 5px 8px;
  pointer-events: none; z-index: 2; max-width: 44%; }
.controls { position: absolute; left: 50%; bottom: 12px; transform: translateX(-50%);
  display: flex; align-items: center; justify-content: center; gap: 7px; flex-wrap: wrap;
  background: rgba(6,16,29,.86); border: 1px solid #1d3957; border-radius: 13px; padding: 7px 9px;
  backdrop-filter: blur(6px); max-width: calc(100% - 24px); z-index: 3; }
.mode-group { display: flex; gap: 4px; flex-wrap: wrap; }
.pill { background: #0c1c30; color: #bed2e6; border: 1px solid #1e3854; border-radius: 999px;
  padding: 5px 9px; font-size: 10.5px; cursor: pointer; white-space: nowrap; }
.pill:hover { border-color: #3a6b98; }
.pill.active { background: #164263; color: #eaf7ff; border-color: var(--cyan); }
.play-btn { background: #1f6feb; color: #fff; border: 0; border-radius: 9px; padding: 6px 11px;
  font-size: 11.5px; font-weight: 700; cursor: pointer; white-space: nowrap; }
.play-btn:hover { filter: brightness(1.12); }
.play-btn.paused { background: #123a63; }
.ghost-btn { background: #0c1c30; color: #c6d9ec; border: 1px solid #1e3854; border-radius: 9px;
  padding: 6px 9px; font-size: 10.5px; cursor: pointer; white-space: nowrap; }
.ghost-btn:hover { border-color: #3a6b98; }
.speed-wrap { display: flex; align-items: center; gap: 5px; font-size: 10.5px; color: var(--muted); white-space: nowrap; }
input[type=range] { width: 82px; accent-color: var(--cyan); }

@media (max-width: 920px) {
  body { overflow: auto; }
  header.top { height: auto; min-height: 50px; padding: 8px 10px; flex-wrap: wrap; }
  .brand span { display: none; }
  main { grid-template-columns: 1fr; height: auto; }
  .stage { height: 58vh; min-height: 430px; order: 1; }
  aside { order: 2; border-right: 0; border-top: 1px solid var(--line); overflow: visible;
    grid-template-columns: 1fr; padding: 10px 10px 22px; }
  .scenario-list { grid-template-columns: 1fr 1fr; }
  .hud { top: 46px; width: 222px; padding: 7px 8px; }
  .hud-grid b { font-size: 10.5px; }
  .scan-note { display: none; }
  .controls { gap: 5px; padding: 6px 7px; bottom: 8px; }
  .gbtn { padding: 5px 7px; font-size: 10.5px; }
}
@media (max-width: 520px) {
  .stage { height: 54vh; min-height: 390px; }
  .scenario-list { grid-template-columns: 1fr; }
  .hud { top: 80px; width: 190px; }
  .hud-grid { grid-template-columns: repeat(2, 1fr); }
  .speed-wrap { display: none; }
  .brand b { font-size: 12.5px; }
}
"##;

const BODY: &str = r##"
<header class="top">
  <div class="brand">
    <span class="dot"></span>
    <b>УЗ-лаборатория 3D · сквозное прозвучивание</b>
    <span>UPV · 54 кГц · ESP32 · цифровой двойник</span>
  </div>
  <div class="top-right">
    <span class="tag" id="top-tag">8 / 8 сценариев</span>
    <a class="pill-link" href="us-lab.html">2D-лаборатория →</a>
  </div>
</header>
<main>
  <aside>
    <div class="card">
      <h2>Сценарии</h2>
      <div class="scenario-list" id="scenario-list"></div>
    </div>
    <div class="card" id="verdict"></div>
    <div class="card">
      <h2>Управление сценой</h2>
      <p class="hint">Потяните мышью или пальцем — поворот камеры. Колесо мыши или кнопки «＋ / －» — масштаб. Клик по клетке плиты выбирает точку и останавливает сканирование. «Рентген» показывает дефект внутри плиты, «Подписи» скрывает выноски.</p>
      <div class="legend-row">
        <span class="legend-chip"><i style="background:#17864b"></i>HEALTHY</span>
        <span class="legend-chip"><i style="background:#b7791f"></i>SUSPECT</span>
        <span class="legend-chip"><i style="background:#c0392b"></i>DEFECT</span>
        <span class="legend-chip"><i style="background:#d7dde4"></i>нет данных</span>
      </div>
    </div>
  </aside>
  <section class="stage" id="stage">
    <canvas id="scene" aria-label="Трёхмерная сцена ультразвуковой лаборатории"></canvas>
    <div class="stage-bar">
      <div class="group" id="view-group">
        <button class="gbtn active" data-view="overview">Обзор</button>
        <button class="gbtn" data-view="plate">Плита</button>
        <button class="gbtn" data-view="probe">Датчик</button>
        <button class="gbtn" data-view="laptop">ПК</button>
      </div>
      <div class="group">
        <button class="gbtn" id="zoom-in" title="Приблизить">＋</button>
        <button class="gbtn" id="zoom-out" title="Отдалить">－</button>
        <button class="gbtn active" id="labels-btn">Подписи</button>
        <button class="gbtn active" id="defect-btn">Рентген</button>
      </div>
    </div>
    <div class="hud" id="hud"></div>
    <div class="scan-note" id="scan-note"></div>
    <div class="controls">
      <div class="mode-group" id="mode-group">
        <button class="pill active" data-mode="score">Балл</button>
        <button class="pill" data-mode="velocity">Скорость</button>
        <button class="pill" data-mode="amplitude">Амплитуда</button>
        <button class="pill" data-mode="condition">Статус</button>
      </div>
      <button class="play-btn" id="play-btn">▶ Сканирование</button>
      <button class="ghost-btn" id="reset-btn">Показать всё</button>
      <label class="speed-wrap">Скорость <input type="range" id="speed" min="2" max="30" value="8" step="1"><span id="speed-label">8 т/с</span></label>
    </div>
  </section>
</main>
"##;

const JS: &str = r##"
(function () {
  'use strict';
  const LAB = US_LAB;
  const scenes = LAB.scenarios || [];
  const $ = (id) => document.getElementById(id);
  const canvas = $('scene');
  const stage = $('stage');
  const ctx = canvas.getContext('2d', { alpha: false });

  const GREEN = [23, 134, 75];
  const AMBER = [183, 121, 31];
  const RED = [192, 57, 43];
  const GRAY = [176, 186, 199];
  const clamp = (v, a, b) => Math.max(a, Math.min(b, v));
  const lerp = (a, b, t) => a + (b - a) * t;
  function mixRGB(a, b, t) {
    return [Math.round(lerp(a[0], b[0], t)), Math.round(lerp(a[1], b[1], t)), Math.round(lerp(a[2], b[2], t))];
  }
  function rgb(c, alpha) {
    if (alpha === undefined) return 'rgb(' + c[0] + ',' + c[1] + ',' + c[2] + ')';
    return 'rgba(' + c[0] + ',' + c[1] + ',' + c[2] + ',' + alpha + ')';
  }
  function shade(c, f) {
    return 'rgb(' + Math.min(255, Math.round(c[0] * f)) + ',' +
      Math.min(255, Math.round(c[1] * f)) + ',' + Math.min(255, Math.round(c[2] * f)) + ')';
  }
  function ramp(t) {
    t = clamp(t, 0, 1);
    if (t < 0.5) return mixRGB(GREEN, AMBER, t / 0.5);
    return mixRGB(AMBER, RED, (t - 0.5) / 0.5);
  }
  function condRGB(code) {
    if (code === 0) return GREEN;
    if (code === 1) return AMBER;
    if (code === 2) return RED;
    return [124, 135, 148];
  }
  function condLabel(code) {
    return ['HEALTHY', 'SUSPECT', 'DEFECT', 'UNKNOWN'][code] || 'UNKNOWN';
  }
  function condClass(code) {
    return ['healthy', 'suspect', 'defect', 'unknown'][code] || 'unknown';
  }
  function cellColorRGB(data, mode) {
    if (!data) return GRAY;
    if (mode === 'condition') return condRGB(data[7]);
    if (mode === 'velocity') return ramp((data[4] - 1.0) / 10.0);
    if (mode === 'amplitude') return ramp((data[5] - 1.5) / 17.0);
    return ramp(data[6] / 70.0);
  }

  const WIDTH_MM = LAB.width_default || 600;
  const LENGTH_MM = 600;
  const THICK_MM = 20;
  const SLAB_X0 = -60, SLAB_X1 = 60, SLAB_Y0 = -40, SLAB_Y1 = 40;
  const SLAB_Z0 = 54, BENCH_TOP = 44;
  function slabThickness(sc) {
    const d = sc.defect || {};
    if (d.kind === 'thickness') return (d.actual_thickness || 22) / 5;
    return (sc.thickness_mm || THICK_MM) / 5;
  }
  function slabTop(sc) { return SLAB_Z0 + slabThickness(sc); }
  function mmX(mm) { return SLAB_X0 + mm / 5; }
  function mmY(mm) { return SLAB_Y0 + mm / 5; }

  const state = {
    scenarioIndex: 0, mode: 'score', revealed: 0, scanning: false, speed: 8,
    selected: null, hover: null, labels: true, showDefect: true, view: 'overview',
    clock: 0, acc: 0, lastTs: 0, trace: null
  };

  function scenario() { return scenes[state.scenarioIndex] || scenes[0]; }
  function cell(sc, col, row) {
    if (!sc || col < 0 || row < 0 || col >= sc.columns || row >= sc.rows) return null;
    return sc.cells[row * sc.columns + col] || null;
  }
  function cellIndex(sc, col, row) { return row * sc.columns + col; }
  function scanOrder(sc) {
    const order = [];
    for (let r = 0; r < sc.rows; r++) {
      for (let k = 0; k < sc.columns; k++) {
        order.push([(r % 2 === 0) ? k : (sc.columns - 1 - k), r]);
      }
    }
    return order;
  }
  function scanProgressIndex(sc, col, row) {
    const order = scanOrder(sc);
    const idx = cellIndex(sc, col, row);
    for (let i = 0; i < order.length; i++) {
      if (cellIndex(sc, order[i][0], order[i][1]) === idx) return i;
    }
    return idx;
  }
  function cellPos(sc, col, row) {
    return [
      SLAB_X0 + (col + 0.5) * (SLAB_X1 - SLAB_X0) / sc.columns,
      SLAB_Y0 + (row + 0.5) * (SLAB_Y1 - SLAB_Y0) / sc.rows
    ];
  }
  function firstPresentCell(sc) {
    for (let r = 0; r < sc.rows; r++) {
      for (let c = 0; c < sc.columns; c++) {
        if (cell(sc, c, r)) return [c, r];
      }
    }
    return [0, 0];
  }
  function selectedCell(sc) {
    if (state.selected) return state.selected;
    if (sc.focus_cell && cell(sc, sc.focus_cell[0], sc.focus_cell[1])) return sc.focus_cell;
    if (sc.worst_cell && cell(sc, sc.worst_cell[0], sc.worst_cell[1])) return sc.worst_cell;
    return firstPresentCell(sc);
  }

  // ------------------------------------------------------------------ camera
  let W = 1, H = 1, DPR = 1, viewX = 0, viewY = 0, focal = 900;
  let eye = [0, 0, 0], vright = [1, 0, 0], vup = [0, 1, 0], vfwd = [0, 0, 1];
  const cam = { yaw: -1.02, pitch: 0.40, dist: 315, tx: 6, ty: -4, tz: 46 };
  const goal = { yaw: cam.yaw, pitch: cam.pitch, dist: cam.dist, tx: cam.tx, ty: cam.ty, tz: cam.tz };
  const VIEWS = {
    overview: { yaw: -1.02, pitch: 0.40, dist: 315, tx: 6, ty: -4, tz: 46 },
    plate: { yaw: -1.0, pitch: 0.78, dist: 188, tx: 0, ty: 0, tz: 56 },
    probe: { yaw: -0.95, pitch: 0.25, dist: 118, tx: 0, ty: 0, tz: 56 },
    laptop: { yaw: -1.57, pitch: 0.12, dist: 98, tx: 100, ty: -36, tz: 60 }
  };

  function sub(a, b) { return [a[0] - b[0], a[1] - b[1], a[2] - b[2]]; }
  function dot(a, b) { return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]; }
  function cross(a, b) {
    return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
  }
  function norm(a) {
    const len = Math.hypot(a[0], a[1], a[2]) || 1;
    return [a[0] / len, a[1] / len, a[2] / len];
  }
  function updateCamera() {
    const k = 0.12;
    cam.yaw += (goal.yaw - cam.yaw) * k;
    cam.pitch += (goal.pitch - cam.pitch) * k;
    cam.dist += (goal.dist - cam.dist) * k;
    cam.tx += (goal.tx - cam.tx) * k;
    cam.ty += (goal.ty - cam.ty) * k;
    cam.tz += (goal.tz - cam.tz) * k;
    const cp = Math.cos(cam.pitch), sp = Math.sin(cam.pitch);
    eye = [
      cam.tx + cam.dist * cp * Math.cos(cam.yaw),
      cam.ty + cam.dist * cp * Math.sin(cam.yaw),
      cam.tz + cam.dist * sp
    ];
    vfwd = norm([cam.tx - eye[0], cam.ty - eye[1], cam.tz - eye[2]]);
    vright = norm(cross(vfwd, [0, 0, 1]));
    vup = cross(vright, vfwd);
    focal = Math.max(W * 0.74, H * 0.62);
    viewX = W / 2;
    viewY = H / 2;
  }
  // Near-plane clipping keeps large faces (bench, wall, slab) alive when the
  // camera zooms in and part of a polygon goes behind the eye.  Without this
  // whole faces used to vanish as soon as one corner crossed the near plane.
  const NEAR = 4;
  function camPoint(p) {
    const dx = p[0] - eye[0], dy = p[1] - eye[1], dz = p[2] - eye[2];
    return [
      dx * vright[0] + dy * vright[1] + dz * vright[2],
      dx * vup[0] + dy * vup[1] + dz * vup[2],
      dx * vfwd[0] + dy * vfwd[1] + dz * vfwd[2]
    ];
  }
  function projCam(c) {
    return [viewX + c[0] * focal / c[2], viewY - c[1] * focal / c[2], c[2]];
  }
  function project(p) {
    if (!p || !isFinite(p[0]) || !isFinite(p[1]) || !isFinite(p[2])) return null;
    const c = camPoint(p);
    if (c[2] < NEAR) return null;
    return projCam(c);
  }
  function clipPoly(pts, near) {
    const out = [];
    for (let i = 0; i < pts.length; i++) {
      const a = pts[i], b = pts[(i + 1) % pts.length];
      const ain = a[2] >= near, bin = b[2] >= near;
      if (ain) out.push(a);
      if (ain !== bin) {
        const t = (near - a[2]) / (b[2] - a[2]);
        out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, near]);
      }
    }
    return out;
  }
  function clipSeg(a, b, near) {
    const ain = a[2] >= near, bin = b[2] >= near;
    if (!ain && !bin) return null;
    if (ain && bin) return [a, b];
    const t = (near - a[2]) / (b[2] - a[2]);
    const m = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, near];
    return ain ? [a, m] : [m, b];
  }
  function strokeSeg(a, b, color, width) {
    const s = clipSeg(camPoint(a), camPoint(b), NEAR);
    if (!s) return;
    const p = projCam(s[0]), q = projCam(s[1]);
    ctx.strokeStyle = color;
    ctx.lineWidth = width || 1;
    ctx.beginPath();
    ctx.moveTo(p[0], p[1]);
    ctx.lineTo(q[0], q[1]);
    ctx.stroke();
  }

  // ------------------------------------------------------------- draw queue
  let queue = [], underQueue = [], overlay = [], labels = [], drawnLabels = [], cellHits = [], targetQueue = null;
  function pushItem(item) { (targetQueue || queue).push(item); }
  function qface(points, fill, edge, lw, forceZ, zBias, normal) {
    if (normal) {
      let cx = 0, cy = 0, cz = 0;
      for (const p of points) { cx += p[0]; cy += p[1]; cz += p[2]; }
      const n = points.length || 1;
      cx /= n; cy /= n; cz /= n;
      if (normal[0] * (eye[0] - cx) + normal[1] * (eye[1] - cy) + normal[2] * (eye[2] - cz) <= 0) return null;
    }
    const cp = [];
    for (const p of points) {
      if (!p || !isFinite(p[0]) || !isFinite(p[1]) || !isFinite(p[2])) return null;
      cp.push(camPoint(p));
    }
    const clipped = clipPoly(cp, NEAR);
    if (clipped.length < 3) return null;
    let z = 0;
    for (const c of clipped) z += c[2];
    z /= clipped.length;
    if (forceZ !== undefined && forceZ !== null) z = forceZ;
    if (zBias) z -= zBias;
    pushItem({
      z: z,
      draw() {
        ctx.beginPath();
        let p0 = projCam(clipped[0]);
        ctx.moveTo(p0[0], p0[1]);
        for (let i = 1; i < clipped.length; i++) {
          const p = projCam(clipped[i]);
          ctx.lineTo(p[0], p[1]);
        }
        ctx.closePath();
        ctx.fillStyle = fill;
        ctx.fill();
        if (edge) {
          ctx.strokeStyle = edge;
          ctx.lineWidth = lw || 1;
          ctx.stroke();
        }
      }
    });
    return clipped.map(projCam);
  }
  function qline(a, b, color, width, forceZ) {
    if (!a || !b) return;
    const s = clipSeg(camPoint(a), camPoint(b), NEAR);
    if (!s) return;
    const p = projCam(s[0]), q = projCam(s[1]);
    const z = (forceZ !== undefined && forceZ !== null) ? forceZ : (p[2] + q[2]) / 2;
    pushItem({
      z: z,
      draw() {
        ctx.strokeStyle = color;
        ctx.lineWidth = width || 1.5;
        ctx.lineCap = 'round';
        ctx.beginPath();
        ctx.moveTo(p[0], p[1]);
        ctx.lineTo(q[0], q[1]);
        ctx.stroke();
      }
    });
  }
  function qpoly(points, color, width, forceZ, dash) {
    if (!points || points.length < 2) return null;
    const out = [];
    for (let i = 0; i < points.length - 1; i++) {
      const a = points[i], b = points[i + 1];
      if (!a || !b || !isFinite(a[0] + a[1] + a[2]) || !isFinite(b[0] + b[1] + b[2])) continue;
      const s = clipSeg(camPoint(a), camPoint(b), NEAR);
      if (!s) continue;
      const p = projCam(s[0]), q = projCam(s[1]);
      let z = (forceZ !== undefined && forceZ !== null) ? forceZ : (p[2] + q[2]) / 2;
      pushItem({
        z: z,
        draw() {
          ctx.save();
          if (dash) ctx.setLineDash(dash);
          ctx.strokeStyle = color;
          ctx.lineWidth = width || 1.4;
          ctx.lineCap = 'round';
          ctx.beginPath();
          ctx.moveTo(p[0], p[1]);
          ctx.lineTo(q[0], q[1]);
          ctx.stroke();
          ctx.restore();
        }
      });
      out.push(q);
    }
    return out.length ? out : null;
  }
  function strokeClippedPoly(points, color, width, dash, close) {
    if (!points || points.length < 2) return;
    const n = points.length;
    const count = close ? n : n - 1;
    const chunks = [];
    let prevEnd = null;
    for (let i = 0; i < count; i++) {
      const a = points[i], b = points[(i + 1) % n];
      if (!a || !b) { chunks.push(null); prevEnd = null; continue; }
      const s = clipSeg(camPoint(a), camPoint(b), NEAR);
      if (!s) { chunks.push(null); prevEnd = null; continue; }
      const p = projCam(s[0]), q = projCam(s[1]);
      const joins = prevEnd && Math.hypot(prevEnd[0] - p[0], prevEnd[1] - p[1]) < 0.01;
      chunks.push({ p: p, q: q, joins: joins });
      prevEnd = q;
    }
    ctx.save();
    if (dash) ctx.setLineDash(dash);
    ctx.strokeStyle = color;
    ctx.lineWidth = width || 1.4;
    ctx.lineCap = 'round';
    ctx.beginPath();
    let open = false;
    for (const seg of chunks) {
      if (!seg) { open = false; continue; }
      if (!seg.joins) { ctx.moveTo(seg.p[0], seg.p[1]); open = true; }
      if (open) ctx.lineTo(seg.q[0], seg.q[1]);
    }
    ctx.stroke();
    ctx.restore();
  }
  function qdot(p, radius, color, glow, zBias) {
    const s = project(p);
    if (!s) return;
    const r = Math.max(0.9, radius * focal / s[2]);
    pushItem({
      z: s[2] - (zBias || 0),
      draw() {
        if (glow) { ctx.shadowColor = color; ctx.shadowBlur = glow; }
        ctx.fillStyle = color;
        ctx.beginPath();
        ctx.arc(s[0], s[1], r, 0, Math.PI * 2);
        ctx.fill();
        ctx.shadowBlur = 0;
      }
    });
  }
  function glowDot(x, y, r, color, blur) {
    ctx.save();
    ctx.shadowColor = color;
    ctx.shadowBlur = blur || 8;
    ctx.fillStyle = color;
    ctx.beginPath();
    ctx.arc(x, y, r, 0, Math.PI * 2);
    ctx.fill();
    ctx.restore();
  }
  function rrect(x, y, w, h, r) {
    ctx.beginPath();
    ctx.moveTo(x + r, y);
    ctx.arcTo(x + w, y, x + w, y + h, r);
    ctx.arcTo(x + w, y + h, x, y + h, r);
    ctx.arcTo(x, y + h, x, y, r);
    ctx.arcTo(x, y, x + w, y, r);
    ctx.closePath();
  }
  function box(cx, cy, z0, w, d, h, color, edge, flat) {
    const x0 = cx - w / 2, x1 = cx + w / 2;
    const y0 = cy - d / 2, y1 = cy + d / 2;
    const z1 = z0 + h;
    const top = flat ? rgb(color) : shade(color, 1.10);
    const front = flat ? top : shade(color, 0.82);
    const back = flat ? top : shade(color, 0.55);
    const side = flat ? top : shade(color, 0.67);
    qface([[x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]], top, edge, 1, undefined, 0, [0, 0, 1]);
    qface([[x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1]], front, edge, 1, undefined, 0, [0, -1, 0]);
    qface([[x1, y0, z0], [x1, y1, z0], [x1, y1, z1], [x1, y0, z1]], side, edge, 1, undefined, 0, [1, 0, 0]);
    qface([[x0, y1, z0], [x1, y1, z0], [x1, y1, z1], [x0, y1, z1]], back, edge, 1, undefined, 0, [0, 1, 0]);
    qface([[x0, y0, z0], [x0, y1, z0], [x0, y1, z1], [x0, y0, z1]], side, edge, 1, undefined, 0, [-1, 0, 0]);
  }
  function cylinder(cx, cy, z0, z1, r, color, edge) {
    const N = 14;
    const bottom = [], topRing = [];
    for (let i = 0; i < N; i++) {
      const a = i / N * Math.PI * 2;
      const x = cx + Math.cos(a) * r, y = cy + Math.sin(a) * r;
      bottom.push([x, y, z0]);
      topRing.push([x, y, z1]);
    }
    for (let i = 0; i < N; i++) {
      const j = (i + 1) % N;
      const light = 0.70 + 0.34 * (0.5 + 0.5 * Math.cos((i + 0.5) / N * Math.PI * 2 + 0.8));
      const a = (i + 0.5) / N * Math.PI * 2;
      qface([bottom[i], bottom[j], topRing[j], topRing[i]], shade(color, light), edge, 0.9,
        undefined, 0, [Math.cos(a), Math.sin(a), 0]);
    }
    qface(topRing, shade(color, 1.16), edge, 0.9, undefined, 0, [0, 0, 1]);
  }
  function cubicPoints(a, b, c, d, steps) {
    const out = [];
    for (let i = 0; i <= steps; i++) {
      const t = i / steps, u = 1 - t;
      out.push([
        u * u * u * a[0] + 3 * u * u * t * b[0] + 3 * u * t * t * c[0] + t * t * t * d[0],
        u * u * u * a[1] + 3 * u * u * t * b[1] + 3 * u * t * t * c[1] + t * t * t * d[1],
        u * u * u * a[2] + 3 * u * u * t * b[2] + 3 * u * t * t * c[2] + t * t * t * d[2]
      ]);
    }
    return out;
  }
  function bezier(a, b, c, t) {
    const u = 1 - t;
    return [
      u * u * a[0] + 2 * u * t * b[0] + t * t * c[0],
      u * u * a[1] + 2 * u * t * b[1] + t * t * c[1],
      u * u * a[2] + 2 * u * t * b[2] + t * t * c[2]
    ];
  }
  function label(p, text, color, small) {
    labels.push({ p: p, text: text, color: color || '#cfe3f5', small: small !== false });
  }

  // ------------------------------------------------------- deterministic rng
  let rngState = 0x51ab13;
  function rnd() {
    rngState = (rngState * 1664525 + 1013904223) >>> 0;
    return rngState / 4294967296;
  }
  const topSpeckles = [];
  for (let i = 0; i < 170; i++) topSpeckles.push([rnd(), rnd(), rnd()]);
  const sideSpeckles = [];
  for (let i = 0; i < 55; i++) sideSpeckles.push([rnd(), rnd(), rnd()]);
  const benchSpeckles = [];
  for (let i = 0; i < 120; i++) benchSpeckles.push([-140 + rnd() * 280, -92 + rnd() * 184]);

  let W_level = 1;

  // ------------------------------------------------------------- scene parts
  function background() {
    const g = ctx.createLinearGradient(0, 0, 0, H);
    g.addColorStop(0, '#06101d');
    g.addColorStop(0.55, '#091728');
    g.addColorStop(1, '#040a13');
    ctx.fillStyle = g;
    ctx.fillRect(0, 0, W, H);
    const pool = ctx.createRadialGradient(viewX, viewY + 40, 20, viewX, viewY + 40, Math.max(W, H) * 0.58);
    pool.addColorStop(0, 'rgba(76, 201, 240, .10)');
    pool.addColorStop(1, 'rgba(76, 201, 240, 0)');
    ctx.fillStyle = pool;
    ctx.fillRect(0, 0, W, H);
  }
  function floorGrid() {
    ctx.lineWidth = 1;
    for (let x = -220; x <= 220; x += 20) {
      strokeSeg([x, -170, 0], [x, 150, 0],
        x % 100 === 0 ? 'rgba(76, 201, 240, .10)' : 'rgba(76, 201, 240, .035)', 1);
    }
    for (let y = -170; y <= 150; y += 20) {
      strokeSeg([-220, y, 0], [220, y, 0],
        y % 100 === 0 ? 'rgba(76, 201, 240, .10)' : 'rgba(76, 201, 240, .035)', 1);
    }
  }
  function drawWall() {
    qface([[-240, 118, 0], [240, 118, 0], [240, 118, 175], [-240, 118, 175]], '#071321', null, 0, 99999);
    for (let x = -220; x <= 220; x += 40) {
      qline([x, 117.4, 0], [x, 117.4, 175], 'rgba(76, 201, 240, .05)', 1, 99998);
    }
    for (let z = 20; z <= 160; z += 20) {
      qline([-220, 117.4, z], [220, 117.4, z], 'rgba(76, 201, 240, .04)', 1, 99998);
    }
  }
  function drawBench() {
    box(0, 0, 38, 310, 210, 6, [22, 30, 44], 'rgba(120, 170, 210, .12)');
    box(-146, -96, 0, 12, 12, 38, [14, 21, 32]);
    box(146, -96, 0, 12, 12, 38, [14, 21, 32]);
    box(-146, 96, 0, 12, 12, 38, [14, 21, 32]);
    box(146, 96, 0, 12, 12, 38, [14, 21, 32]);
    for (let i = 0; i < benchSpeckles.length; i++) {
      const s = benchSpeckles[i];
      qdot([s[0], s[1], BENCH_TOP + 0.02], 0.22, 'rgba(150, 178, 206, .18)');
    }
    for (let x = -120; x <= 120; x += 60) {
      qline([x, -100, BENCH_TOP + 0.03], [x, 100, BENCH_TOP + 0.03], 'rgba(120, 160, 200, .07)', 1);
    }
    // Four rubber pads support the slab at the corners and leave the
    // underside open for the RX probe and the lower clamp arm.
    box(-48, -32, BENCH_TOP, 7, 6, 10, [20, 25, 34], 'rgba(120, 160, 200, .16)');
    box(48, -32, BENCH_TOP, 7, 6, 10, [20, 25, 34], 'rgba(120, 160, 200, .16)');
    box(-48, 32, BENCH_TOP, 7, 6, 10, [20, 25, 34], 'rgba(120, 160, 200, .16)');
    box(48, 32, BENCH_TOP, 7, 6, 10, [20, 25, 34], 'rgba(120, 160, 200, .16)');
  }

  const SCREEN = (function () {
    // Axis-aligned screen facing the front of the bench (-Y).
    const x0 = 78, x1 = 122, y = -36, z0 = 48, z1 = 72;
    return [[x0, y, z0], [x1, y, z0], [x1, y, z1], [x0, y, z1]];
  })();

  function drawElectronics(sc) {
    // 12 V power brick.
    box(-132, -32, BENCH_TOP, 16, 12, 5, [28, 34, 46], 'rgba(140, 180, 220, .16)');
    box(-132, -32, BENCH_TOP + 5, 9, 2, 0.5, [204, 152, 58]);
    const pwrLed = project([-142, -33, BENCH_TOP + 5.5]);
    if (pwrLed) overlay.push(() => glowDot(pwrLed[0], pwrLed[1], 1.8, 'rgba(255,183,3,.9)', 8));
    label([-132, -32, BENCH_TOP + 10], '12 В', '#ffd166');

    // ESP32 dev board.
    box(-108, -72, BENCH_TOP + 0.6, 34, 22, 1.0, [18, 72, 56], 'rgba(130, 220, 190, .28)');
    box(-113, -74, BENCH_TOP + 1.6, 16, 12, 1.7, [164, 172, 182], 'rgba(230, 240, 250, .28)');
    box(-98, -72, BENCH_TOP + 1.6, 3.4, 8, 1.1, [206, 176, 86]);
    box(-92, -76, BENCH_TOP + 2.2, 1.6, 1.6, 0.9, [40, 46, 56]);
    box(-92, -68, BENCH_TOP + 2.2, 1.6, 1.6, 0.9, [40, 46, 56]);
    const espLed = project([-96, -63, BENCH_TOP + 2.8]);
    if (espLed) {
      overlay.push(() => {
        const on = (Math.sin(state.clock * 5.5) + 1) / 2;
        glowDot(espLed[0], espLed[1], 1.5 + on, 'rgba(76,201,240,' + (0.35 + on * 0.6) + ')', 8);
      });
    }
    label([-108, -72, BENCH_TOP + 8], 'ESP32 · Wi-Fi/UDP', '#4cc9f0');

    // Analog board: TC4427 + NE5532 x2 + LM311.
    box(-54, -76, BENCH_TOP + 0.6, 44, 23, 1.0, [20, 56, 70], 'rgba(120, 200, 220, .24)');
    box(-71, -77, BENCH_TOP + 1.6, 10, 8, 1.8, [32, 36, 46], 'rgba(170, 195, 220, .25)');
    box(-57, -80, BENCH_TOP + 1.6, 8, 7, 1.7, [26, 30, 38], 'rgba(170, 195, 220, .25)');
    box(-57, -72, BENCH_TOP + 1.6, 8, 7, 1.7, [26, 30, 38], 'rgba(170, 195, 220, .25)');
    box(-43, -76, BENCH_TOP + 1.6, 9, 7, 1.8, [32, 36, 46], 'rgba(170, 195, 220, .25)');
    box(-63, -65, BENCH_TOP + 1.6, 3, 3, 1.8, [160, 120, 60]);
    label([-54, -76, BENCH_TOP + 8], 'TC4427 → NE5532 ×2 → LM311', '#9fe8ff');

    // Laptop base aligned with the axis-aligned screen plane at y = -36.
    box(100, -48, BENCH_TOP + 0.5, 46, 28, 1.6, [28, 34, 46], 'rgba(130, 170, 210, .16)');
    box(100, -49, BENCH_TOP + 2.1, 36, 16, 0.35, [15, 21, 31]);
    box(100, -61, BENCH_TOP + 2.1, 18, 6, 0.35, [20, 27, 39]);
    box(100, -36, BENCH_TOP + 2.1, 46, 2.4, 2.8, [40, 46, 58], 'rgba(130, 170, 210, .16)');
    const bezel = SCREEN.map((p) => {
      const cx = 100, cz = 60;
      return [cx + (p[0] - cx) * 1.06, p[1] + 0.15, cz + (p[2] - cz) * 1.08];
    });
    qface(bezel, '#0a121e', '#2b425c', 1.2, undefined, 0.1, [0, -1, 0]);
    qface(bezel.map((p) => [p[0], p[1] + 0.35, p[2]]), '#101b2a', '#24384f', 1.0, undefined, 0.1, [0, 1, 0]);
    label([100, -36, 77], 'ПК · анализ и отчёт', '#4cc9f0');

    const screenCenterZ = camPoint([100, -36, 60])[2];
    const lookingAtFront = eye[1] < -36;
    if (lookingAtFront) {
      pushItem({
        z: screenCenterZ - 1.2,
        draw() { drawLaptopScreen(sc); }
      });
    }

    overlay.push(() => drawWifi(sc));
  }

  function drawSlab(sc) {
    const top = slabTop(sc);
    const h = slabThickness(sc);
    const x0 = SLAB_X0, x1 = SLAB_X1, y0 = SLAB_Y0, y1 = SLAB_Y1;
    const dx = (x1 - x0) / sc.columns;
    const dy = (y1 - y0) / sc.rows;
    // Slab sides and their granite speckles live in the lower layer so they
    // can never overpaint the scan grid on the top face.
    function slabSide(corners, fill, edge, specklePoint, count, offset, normal) {
      const cxw = (corners[0][0] + corners[1][0] + corners[2][0] + corners[3][0]) / 4;
      const cyw = (corners[0][1] + corners[1][1] + corners[2][1] + corners[3][1]) / 4;
      const czw = (corners[0][2] + corners[1][2] + corners[2][2] + corners[3][2]) / 4;
      if (normal[0] * (eye[0] - cxw) + normal[1] * (eye[1] - cyw) + normal[2] * (eye[2] - czw) <= 0) return;
      const cp = corners.map(camPoint);
      const clipped = clipPoly(cp, NEAR);
      if (clipped.length < 3) return;
      const pp = clipped.map(projCam);
      let z = 0;
      for (const v of pp) z += v[2];
      z /= pp.length;
      const pts = [];
      for (let i = 0; i < count; i++) {
        const s = sideSpeckles[(i * 7 + offset) % sideSpeckles.length];
        pts.push([specklePoint(s[0], s[1]), s[2] > 0.5]);
      }
      pushItem({
        z: z,
        draw() {
          ctx.beginPath();
          ctx.moveTo(pp[0][0], pp[0][1]);
          for (let i = 1; i < pp.length; i++) ctx.lineTo(pp[i][0], pp[i][1]);
          ctx.closePath();
          ctx.fillStyle = fill;
          ctx.fill();
          ctx.strokeStyle = edge;
          ctx.lineWidth = 0.8;
          ctx.stroke();
          for (const item of pts) {
            const sp = project(item[0]);
            if (!sp) continue;
            const rr = Math.max(0.65, 0.16 * focal / sp[2]);
            ctx.fillStyle = item[1] ? 'rgba(225,215,205,.30)' : 'rgba(25,22,20,.36)';
            ctx.beginPath();
            ctx.arc(sp[0], sp[1], rr, 0, Math.PI * 2);
            ctx.fill();
          }
        }
      });
    }
    targetQueue = underQueue;
    slabSide([[x0, y0, SLAB_Z0], [x1, y0, SLAB_Z0], [x1, y0, top], [x0, y0, top]],
      rgb([104, 97, 90]), 'rgba(8,14,22,.45)',
      (u, v) => [x0 + u * (x1 - x0), y0 - 0.02, SLAB_Z0 + v * h], 38, 0, [0, -1, 0]);
    slabSide([[x0, y1, SLAB_Z0], [x1, y1, SLAB_Z0], [x1, y1, top], [x0, y1, top]],
      rgb([72, 67, 62]), 'rgba(8,14,22,.45)',
      (u, v) => [x1 - u * (x1 - x0), y1 + 0.02, SLAB_Z0 + v * h], 20, 5, [0, 1, 0]);
    slabSide([[x1, y0, SLAB_Z0], [x1, y1, SLAB_Z0], [x1, y1, top], [x1, y0, top]],
      rgb([88, 82, 76]), 'rgba(8,14,22,.45)',
      (u, v) => [x1 + 0.02, y0 + u * (y1 - y0), SLAB_Z0 + v * h], 22, 11, [1, 0, 0]);
    slabSide([[x0, y0, SLAB_Z0], [x0, y1, SLAB_Z0], [x0, y1, top], [x0, y0, top]],
      rgb([80, 75, 69]), 'rgba(8,14,22,.45)',
      (u, v) => [x0 - 0.02, y1 - u * (y1 - y0), SLAB_Z0 + v * h], 18, 17, [-1, 0, 0]);
    qline([x0, y0, SLAB_Z0], [x1, y0, SLAB_Z0], 'rgba(8, 14, 22, .55)', 1);
    targetQueue = null;

    // Base granite top, one slightly grained patch per scan cell.
    for (let row = 0; row < sc.rows; row++) {
      for (let col = 0; col < sc.columns; col++) {
        const ax = x0 + col * dx, bx = ax + dx;
        const ay = y0 + row * dy, by = ay + dy;
        const grain = 0.5 + 0.5 * Math.sin((col + 1) * 12.3 + (row + 1) * 7.1 + sc.length_mm * 0.01);
        const base = mixRGB([128, 121, 112], [164, 156, 146], grain * 0.7 + col * 0.015);
        qface([[ax, ay, top], [bx, ay, top], [bx, by, top], [ax, by, top]], rgb(base), 'rgba(255,255,255,0.035)', 0.5);
      }
    }
    qline([x0, y0, top], [x1, y0, top], 'rgba(230, 240, 250, .22)', 1);
    // Top granite texture speckles.
    for (let i = 0; i < topSpeckles.length; i++) {
      const s = topSpeckles[i];
      qdot([x0 + s[0] * (x1 - x0), y0 + s[1] * (y1 - y0), top + 0.025],
        0.20, s[2] > 0.5 ? 'rgba(240,232,222,.30)' : 'rgba(40,35,30,.32)');
    }

    const total = sc.columns * sc.rows;
    const revealIndex = state.revealed;
    // C-scan cells: only revealed points are coloured.
    for (let row = 0; row < sc.rows; row++) {
      for (let col = 0; col < sc.columns; col++) {
        const ax = x0 + col * dx, bx = ax + dx;
        const ay = y0 + row * dy, by = ay + dy;
        const orderIdx = scanProgressIndex(sc, col, row);
        const center = project([(ax + bx) / 2, (ay + by) / 2, top + 0.06]);
        if (center) {
          const ea = project([bx, (ay + by) / 2, top + 0.06]);
          const eb = project([(ax + bx) / 2, by, top + 0.06]);
          const rad = Math.min(ea ? Math.hypot(ea[0] - center[0], ea[1] - center[1]) : 14,
            eb ? Math.hypot(eb[0] - center[0], eb[1] - center[1]) : 14);
          cellHits.push({ col: col, row: row, x: center[0], y: center[1], r: Math.max(7, rad) });
        }
        if (orderIdx >= revealIndex) continue;
        const data = cell(sc, col, row);
        if (data) {
          const col3 = cellColorRGB(data, state.mode);
          qface([[ax, ay, top + 0.04], [bx, ay, top + 0.04], [bx, by, top + 0.04], [ax, by, top + 0.04]],
            rgb(col3, 0.84), 'rgba(255,255,255,0.14)', 0.5);
        } else {
          qface([[ax, ay, top + 0.04], [bx, ay, top + 0.04], [bx, by, top + 0.04], [ax, by, top + 0.04]],
            'rgba(170, 182, 198, 0.52)', 'rgba(255,255,255,0.15)', 0.5);
          qline([ax, ay, top + 0.06], [bx, by, top + 0.06], 'rgba(60,75,95,.55)', 1);
        }
      }
    }
    // Grid lines.
    for (let col = 0; col <= sc.columns; col++) {
      const gx = x0 + col * dx;
      qline([gx, y0, top + 0.055], [gx, y1, top + 0.055], 'rgba(225, 240, 255, .10)', 1);
    }
    for (let row = 0; row <= sc.rows; row++) {
      const gy = y0 + row * dy;
      qline([x0, gy, top + 0.055], [x1, gy, top + 0.055], 'rgba(225, 240, 255, .10)', 1);
    }
    // Worst point ring once the full scan is visible.
    if (state.revealed >= total && sc.worst_cell) {
      const wc = sc.worst_cell;
      const wp = cellPos(sc, wc[0], wc[1]);
      const pts = [];
      const rr = Math.min(dx, dy) * 0.30;
      for (let i = 0; i < 22; i++) {
        const a = i / 22 * Math.PI * 2;
        pts.push([wp[0] + Math.cos(a) * rr, wp[1] + Math.sin(a) * rr, top + 0.09]);
      }
      qpoly(pts, 'rgba(10, 24, 40, .95)', 2.8);
      qpoly(pts, 'rgba(255, 255, 255, .9)', 1.2);
    }
    // Selected (or currently probed) cell outline.
    const sel = selectedCell(sc);
    const sp = cellPos(sc, sel[0], sel[1]);
    const sx0 = sp[0] - dx / 2, sx1 = sp[0] + dx / 2;
    const sy0 = sp[1] - dy / 2, sy1 = sp[1] + dy / 2;
    qpoly([[sx0, sy0, top + 0.10], [sx1, sy0, top + 0.10], [sx1, sy1, top + 0.10],
      [sx0, sy1, top + 0.10], [sx0, sy0, top + 0.10]], 'rgba(9, 24, 42, .9)', 3.0);
    qpoly([[sx0, sy0, top + 0.10], [sx1, sy0, top + 0.10], [sx1, sy1, top + 0.10],
      [sx0, sy1, top + 0.10], [sx0, sy0, top + 0.10]], 'rgba(127, 227, 255, .95)', 1.4);
    if (state.hover && !(state.hover[0] === sel[0] && state.hover[1] === sel[1])) {
      const hp = cellPos(sc, state.hover[0], state.hover[1]);
      const hx0 = hp[0] - dx / 2, hx1 = hp[0] + dx / 2;
      const hy0 = hp[1] - dy / 2, hy1 = hp[1] + dy / 2;
      qpoly([[hx0, hy0, top + 0.09], [hx1, hy0, top + 0.09], [hx1, hy1, top + 0.09],
        [hx0, hy1, top + 0.09], [hx0, hy0, top + 0.09]], 'rgba(255, 255, 255, .65)', 1.4);
    }
    const thickText = (sc.defect && sc.defect.kind === 'thickness')
      ? 'плита · введено ' + Math.round(sc.thickness_mm) + ' мм'
      : 'плита ' + Math.round(sc.length_mm) + '×' + Math.round(sc.width_mm) + '×' + Math.round(sc.thickness_mm) + ' мм';
    label([-42, -43, top + 1.5], thickText, '#cfe3f5');
  }

  function drawDefect(sc, top) {
    const d = sc.defect || { kind: 'none' };
    if (!state.showDefect || d.kind === 'none') return;
    if (d.kind === 'crack') {
      const cx = mmX(d.x || 300), cy = mmY(d.y || 200);
      const hl = (d.hl || 90) / 5;
      const ys = [cy - hl, cy - hl / 3, cy + hl / 3, cy + hl];
      const xs = [cx - 0.7, cx + 0.9, cx - 0.6, cx + 0.5];
      for (let i = 0; i < ys.length - 1; i++) {
        qface([[xs[i], ys[i], SLAB_Z0 + 0.3], [xs[i + 1], ys[i + 1], SLAB_Z0 + 0.3],
          [xs[i + 1], ys[i + 1], top], [xs[i], ys[i], top]],
          'rgba(255, 88, 112, 0.24)', 'rgba(255, 140, 158, 0.92)', 1.3, undefined, 2.4);
      }
      label([cx, cy, top + 3.2], 'трещина', '#ff8fa5');
    } else if (d.kind === 'void') {
      const cx = mmX(d.x || 180), cy = mmY(d.y || 140);
      const r = (d.r || 60) / 5;
      const cz = (SLAB_Z0 + top) / 2;
      const center = project([cx, cy, cz]);
      if (!center) return;
      pushItem({
        z: center[2] - 2.6,
        draw() {
          const rings = [
            { a: [cx, cy, cz], u: [1, 0, 0], v: [0, 1, 0] },
            { a: [cx, cy, cz], u: [1, 0, 0], v: [0, 0, 1] },
            { a: [cx, cy, cz], u: [0, 1, 0], v: [0, 0, 1] }
          ];
          ctx.save();
          ctx.shadowColor = 'rgba(255, 90, 115, .75)';
          ctx.shadowBlur = 9;
          for (const ring of rings) {
            const pts = [];
            for (let i = 0; i < 26; i++) {
              const a = i / 26 * Math.PI * 2;
              pts.push([
                ring.a[0] + (ring.u[0] * Math.cos(a) + ring.v[0] * Math.sin(a)) * r,
                ring.a[1] + (ring.u[1] * Math.cos(a) + ring.v[1] * Math.sin(a)) * r,
                ring.a[2] + (ring.u[2] * Math.cos(a) + ring.v[2] * Math.sin(a)) * r
              ]);
            }
            if (ring.u[2] === 0 && ring.v[2] === 0) {
              const cp = pts.map(camPoint);
              const cl = clipPoly(cp, NEAR);
              if (cl.length >= 3) {
                const pp = cl.map(projCam);
                ctx.fillStyle = 'rgba(255, 90, 115, .18)';
                ctx.beginPath();
                ctx.moveTo(pp[0][0], pp[0][1]);
                for (let i = 1; i < pp.length; i++) ctx.lineTo(pp[i][0], pp[i][1]);
                ctx.closePath();
                ctx.fill();
                strokeClippedPoly(pts, 'rgba(255, 138, 156, .88)', 1.35, null, true);
              }
            } else {
              strokeClippedPoly(pts, 'rgba(255, 138, 156, .88)', 1.35, null, true);
            }
          }
          ctx.restore();
        }
      });
      label([cx, cy, top + 3.2], 'пустота', '#ff8fa5');
    } else if (d.kind === 'delamination') {
      const cx = mmX(d.x || 420), cy = mmY(d.y || 250);
      const r = (d.r || 65) / 5;
      const cz = (SLAB_Z0 + top) / 2;
      const pts = [];
      for (let i = 0; i < 26; i++) {
        const a = i / 26 * Math.PI * 2;
        pts.push([cx + Math.cos(a) * r, cy + Math.sin(a) * r, cz]);
      }
      qface(pts, 'rgba(255, 88, 112, 0.32)', 'rgba(255, 140, 158, 0.92)', 1.4, undefined, 2.5);
      label([cx, cy, top + 3.2], 'расслоение', '#ff8fa5');
    } else if (d.kind === 'coupling') {
      const cx = mmX(d.x || 300), cy = mmY(d.y || 200);
      const r = (d.r || 90) / 5;
      const pts = [];
      for (let i = 0; i < 26; i++) {
        const a = i / 26 * Math.PI * 2;
        pts.push([cx + Math.cos(a) * r, cy + Math.sin(a) * r, top + 0.08]);
      }
      const c = project([cx, cy, top + 0.08]);
      if (c) {
        pushItem({
          z: c[2] - 2.2,
          draw() {
            const cl = clipPoly(pts.map(camPoint), NEAR);
            if (cl.length >= 3) {
              const pp = cl.map(projCam);
              ctx.save();
              ctx.fillStyle = 'rgba(246, 195, 67, .24)';
              ctx.beginPath();
              ctx.moveTo(pp[0][0], pp[0][1]);
              for (let i = 1; i < pp.length; i++) ctx.lineTo(pp[i][0], pp[i][1]);
              ctx.closePath();
              ctx.fill();
              ctx.restore();
            }
            strokeClippedPoly(pts, 'rgba(246, 195, 67, .95)', 1.5, [5, 4], true);
          }
        });
      }
      label([cx, cy, top + 3.2], 'нет геля', '#ffd166');
    } else if (d.kind === 'thickness') {
      const zNom = SLAB_Z0 + (sc.thickness_mm || 20) / 5;
      const x = SLAB_X1 + 4;
      qline([x, SLAB_Y0, SLAB_Z0], [x, SLAB_Y0, zNom], 'rgba(255, 143, 165, .9)', 1.6, undefined);
      qline([x, SLAB_Y0, zNom], [x, SLAB_Y0, top], 'rgba(255, 143, 165, .9)', 2.2, undefined);
      qline([x - 2, SLAB_Y0, SLAB_Z0], [x + 2, SLAB_Y0, SLAB_Z0], 'rgba(255, 143, 165, .9)', 1.4);
      qline([x - 2, SLAB_Y0, zNom], [x + 2, SLAB_Y0, zNom], 'rgba(255, 143, 165, .55)', 1.2);
      label([x + 2, SLAB_Y0, (SLAB_Z0 + top) / 2], 'факт. 22 мм', '#ff8fa5');
    }
  }

  function drawProbes(sc) {
    const sel = selectedCell(sc);
    const pos = cellPos(sc, sel[0], sel[1]);
    const px = pos[0], py = pos[1];
    const top = slabTop(sc);
    const bottom = SLAB_Z0;
    const steel = [108, 120, 136];
    const steelDark = [56, 64, 78];

    // Gel layers.
    const gel = (z, r) => {
      const pts = [];
      for (let i = 0; i < 20; i++) {
        const a = i / 20 * Math.PI * 2;
        pts.push([px + Math.cos(a) * r, py + Math.sin(a) * r, z]);
      }
      qface(pts, 'rgba(125, 211, 252, 0.42)', 'rgba(170, 235, 255, 0.75)', 1.0);
    };
    gel(top + 0.08, 3.6);
    gel(bottom - 0.08, 3.6);

    // TX transducer.
    cylinder(px, py, top + 0.25, top + 1.25, 3.3, [188, 158, 104], 'rgba(255, 235, 190, .35)');
    cylinder(px, py, top + 1.25, top + 7.8, 4.3, [30, 74, 128], 'rgba(150, 200, 255, .30)');
    cylinder(px, py, top + 7.8, top + 9.1, 1.55, [24, 30, 42], 'rgba(150, 180, 210, .3)');
    // RX transducer.
    cylinder(px, py, bottom - 1.25, bottom - 0.25, 3.3, [188, 158, 104], 'rgba(255, 235, 190, .35)');
    cylinder(px, py, bottom - 7.8, bottom - 1.25, 4.3, [24, 98, 76], 'rgba(140, 235, 190, .28)');
    cylinder(px, py, bottom - 9.1, bottom - 7.8, 1.55, [24, 30, 42], 'rgba(150, 180, 210, .3)');

    // C-clamp frame: the spine stays outside the front edge of the slab so
    // it never pierces the plate, while the two arms reach the current point.
    const spineY = SLAB_Y0 - 14;
    const span = Math.abs(py - spineY) + 1.2;
    const midY = (py + spineY) / 2;
    box(px, spineY, bottom - 8.4, 3.0, 2.4, (top + 8.4) - (bottom - 8.4), steelDark, 'rgba(160, 190, 220, .24)');
    box(px, midY, top + 6.9, 3.0, span, 1.4, steel, 'rgba(190, 215, 240, .25)');
    box(px, midY, bottom - 8.3, 3.0, span, 1.4, steel, 'rgba(190, 215, 240, .25)');
    const spring = [];
    const sy0 = spineY + 3.5, sy1 = py - 2.5;
    if (sy1 > sy0) {
      for (let i = 0; i <= 10; i++) {
        const t = i / 10;
        spring.push([px + (i % 2 ? 1.35 : -1.35), sy0 + t * (sy1 - sy0), top + 9.0]);
      }
      qpoly(spring, 'rgba(200, 212, 224, .85)', 1.5);
    }

    label([px, py, top + 12], 'TX 54 кГц', '#7fe3ff');
    label([px, py, bottom - 12], 'RX', '#7ef0cb');

    // Pulsing wavefronts through the slab (x-ray style overlay).
    overlay.push(() => {
      const a = project([px, py, top - 0.1]), b = project([px, py, bottom + 0.1]);
      if (a && b) {
        ctx.save();
        ctx.strokeStyle = 'rgba(76, 201, 240, .16)';
        ctx.lineWidth = 2.2;
        ctx.beginPath(); ctx.moveTo(a[0], a[1]); ctx.lineTo(b[0], b[1]); ctx.stroke();
        ctx.restore();
      }
      for (let k = 0; k < 3; k++) {
        const phase = ((state.clock * 1.15) + k / 3) % 1;
        const z = top - phase * (top - bottom);
        const pts = [];
        const r = 3.15;
        for (let i = 0; i <= 20; i++) {
          const ang = i / 20 * Math.PI * 2;
          pts.push(project([px + Math.cos(ang) * r, py + Math.sin(ang) * r, z]));
        }
        if (pts.some((p) => !p)) continue;
        ctx.save();
        ctx.shadowColor = '#4cc9f0';
        ctx.shadowBlur = 8;
        ctx.strokeStyle = 'rgba(76, 201, 240, ' + (0.78 * (1 - phase * 0.55)) + ')';
        ctx.lineWidth = 1.6;
        ctx.beginPath();
        ctx.moveTo(pts[0][0], pts[0][1]);
        for (let i = 1; i < pts.length; i++) ctx.lineTo(pts[i][0], pts[i][1]);
        ctx.stroke();
        ctx.restore();
      }
    });
  }

  function drawCables(sc) {
    const sel = selectedCell(sc);
    const pos = cellPos(sc, sel[0], sel[1]);
    const top = slabTop(sc);
    const bottom = SLAB_Z0;
    const txA = [-68, -70, BENCH_TOP + 4.5];
    const txB = [-74, -38, 84];
    const txC = [pos[0] + 17, pos[1] + 5, top + 19];
    const txD = [pos[0], pos[1], top + 9.3];
    const txPts = cubicPoints(txA, txB, txC, txD, 22);
    qpoly(txPts, 'rgba(76, 201, 240, .16)', 4.6);
    qpoly(txPts, 'rgba(76, 201, 240, .86)', 2.0);
    const rxPts = cubicPoints(
      [pos[0], pos[1], bottom - 9.3],
      [pos[0] - 12, pos[1] - 20, 40],
      [-44, -70, 48],
      [-52, -76, BENCH_TOP + 4.2],
      22
    );
    qpoly(rxPts, 'rgba(6, 214, 160, .16)', 4.2);
    qpoly(rxPts, 'rgba(6, 214, 160, .82)', 1.8);
    overlay.push(() => {
      const t = (state.clock * 0.9) % 1;
      const q = cubicPoint(txA, txB, txC, txD, t);
      const sp = project(q);
      if (sp) glowDot(sp[0], sp[1], 2.4, 'rgba(127, 227, 255, .95)', 10);
      const qr = cubicPoint([pos[0], pos[1], bottom - 9.3],
        [pos[0] - 12, pos[1] - 20, 40], [-44, -70, 48], [-52, -76, BENCH_TOP + 4.2], (t + 0.45) % 1);
      const sr = project(qr);
      if (sr) glowDot(sr[0], sr[1], 2.1, 'rgba(110, 245, 205, .9)', 9);
    });
  }
  function cubicPoint(a, b, c, d, t) {
    const u = 1 - t;
    return [
      u * u * u * a[0] + 3 * u * u * t * b[0] + 3 * u * t * t * c[0] + t * t * t * d[0],
      u * u * u * a[1] + 3 * u * u * t * b[1] + 3 * u * t * t * c[1] + t * t * t * d[1],
      u * u * u * a[2] + 3 * u * u * t * b[2] + 3 * u * t * t * c[2] + t * t * t * d[2]
    ];
  }

  function drawWifi(sc) {
    const a = [-96, -74, BENCH_TOP + 5];
    const b = [-10, -76, 96];
    const c = [86, -44, 70];
    const p0 = project(a);
    if (p0) {
      ctx.save();
      for (let k = 0; k < 3; k++) {
        const ph = ((state.clock * 0.85) + k / 3) % 1;
        ctx.strokeStyle = 'rgba(76, 201, 240, ' + (0.55 * (1 - ph)) + ')';
        ctx.lineWidth = 1.5;
        ctx.beginPath();
        ctx.arc(p0[0], p0[1], 6 + ph * 22, -1.35, 0.25);
        ctx.stroke();
      }
      ctx.restore();
    }
    const pts = [];
    for (let i = 0; i <= 20; i++) pts.push(bezier(a, b, c, i / 20));
    strokeClippedPoly(pts, 'rgba(76, 201, 240, .20)', 1.4, null, false);
    const lost = (sc.network_lost || 0) > 0;
    for (let i = 0; i < 10; i++) {
      const u = ((state.clock * 0.5) + i / 10) % 1;
      const dropped = lost && (i === 3 || i === 8);
      if (dropped && u > 0.62) continue;
      const p = bezier(a, b, c, u);
      const sp = project(p);
      if (!sp) continue;
      const color = dropped ? (u < 0.45 ? 'rgba(255,183,3,.85)' : 'rgba(239,71,111,.9)') : 'rgba(76,201,240,.72)';
      if (dropped) {
        glowDot(sp[0], sp[1], 2.1, color, 8);
      } else {
        glowDot(sp[0], sp[1], 1.7, color, 6);
      }
    }
  }

  function ascanForPoint(sc, col, row) {
    const data = cell(sc, col, row);
    const focus = sc.focus_cell && col === sc.focus_cell[0] && row === sc.focus_cell[1] &&
      sc.ascan && sc.ascan.samples && sc.ascan.samples.length;
    const fs = 4.0e6;
    const txFreq = sc.tx_freq_hz || 54000;
    const durationUs = 120;
    const n = Math.round(durationUs * 1e-6 * fs);
    if (!data) return { samples: null, tofUs: 0, durationUs: durationUs, selected: null };
    if (focus) {
      return {
        samples: sc.ascan.samples.slice(0, n),
        tofUs: data[0] / 1000,
        durationUs: durationUs
      };
    }
    const tofUs = data[0] / 1000;
    const amp = Math.max(0.02, data[1]);
    const burstDuration = 4.0 / txFreq;
    const seed = (sc.id.length * 131 + col * 17 + row * 53 + sc.score * 7) | 0;
    const samples = new Float32Array(n);
    for (let i = 0; i < n; i++) {
      const t = i / fs;
      const q = Math.sin((i + 1) * 12.9898 + seed * 78.233) * 43758.5453;
      let v = 0.006 * ((q - Math.floor(q)) * 2 - 1);
      const dt = t - tofUs * 1e-6;
      if (dt >= 0 && dt < burstDuration) {
        const phase = dt / burstDuration;
        const win = 0.5 - 0.5 * Math.cos(2 * Math.PI * phase);
        v += amp * win * Math.sin(2 * Math.PI * txFreq * dt);
      }
      samples[i] = v;
    }
    return { samples: samples, tofUs: tofUs, durationUs: durationUs };
  }

  function drawLaptopScreen(sc) {
    const p = SCREEN.map(project);
    if (p.some((v) => !v)) return;
    const screenWidth = Math.hypot(p[1][0] - p[0][0], p[1][1] - p[0][1]);
    const bil = (u, v) => {
      const bx = p[0][0] + (p[1][0] - p[0][0]) * u;
      const by = p[0][1] + (p[1][1] - p[0][1]) * u;
      const tx = p[3][0] + (p[2][0] - p[3][0]) * u;
      const ty = p[3][1] + (p[2][1] - p[3][1]) * u;
      return [bx + (tx - bx) * v, by + (ty - by) * v];
    };
    ctx.save();
    ctx.beginPath();
    ctx.moveTo(p[0][0], p[0][1]);
    ctx.lineTo(p[1][0], p[1][1]);
    ctx.lineTo(p[2][0], p[2][1]);
    ctx.lineTo(p[3][0], p[3][1]);
    ctx.closePath();
    ctx.clip();
    ctx.fillStyle = '#06121e';
    ctx.fillRect(0, 0, W, H);
    // header strip
    const hp0 = bil(0, 0.86), hp1 = bil(1, 0.86), hp2 = bil(1, 1), hp3 = bil(0, 1);
    ctx.fillStyle = 'rgba(31,111,235,.16)';
    ctx.beginPath();
    ctx.moveTo(hp0[0], hp0[1]);
    ctx.lineTo(hp1[0], hp1[1]);
    ctx.lineTo(hp2[0], hp2[1]);
    ctx.lineTo(hp3[0], hp3[1]);
    ctx.closePath();
    ctx.fill();

    const fs = clamp(screenWidth * 0.072, 6, 10);
    ctx.textBaseline = 'middle';
    ctx.textAlign = 'left';
    ctx.font = '700 ' + (fs * 0.95).toFixed(1) + 'px "DejaVu Sans", system-ui, sans-serif';
    ctx.fillStyle = '#9fe8ff';
    const head = bil(0.04, 0.935);
    ctx.fillText('УЗ-КОНТРОЛ · C-СКАН', head[0], head[1]);

    // Mini C-scan.
    const cu0 = 0.055, cu1 = 0.55, cv0 = 0.20, cv1 = 0.83;
    const cw = (cu1 - cu0) / sc.columns, ch = (cv1 - cv0) / sc.rows;
    const order = scanOrder(sc);
    const total = sc.columns * sc.rows;
    for (let row = 0; row < sc.rows; row++) {
      for (let col = 0; col < sc.columns; col++) {
        const orderIdx = scanProgressIndex(sc, col, row);
        const a = bil(cu0 + col * cw, cv0 + row * ch);
        const b = bil(cu0 + (col + 1) * cw, cv0 + row * ch);
        const c = bil(cu0 + (col + 1) * cw, cv0 + (row + 1) * ch);
        const d = bil(cu0 + col * cw, cv0 + (row + 1) * ch);
        if (orderIdx >= state.revealed) {
          ctx.fillStyle = '#0b1c2d';
        } else {
          const data = cell(sc, col, row);
          if (data) ctx.fillStyle = rgb(cellColorRGB(data, state.mode));
          else ctx.fillStyle = '#98a6b5';
        }
        ctx.beginPath();
        ctx.moveTo(a[0], a[1]); ctx.lineTo(b[0], b[1]);
        ctx.lineTo(c[0], c[1]); ctx.lineTo(d[0], d[1]);
        ctx.closePath();
        ctx.fill();
      }
    }
    // Selected cell outline on screen.
    const sel = selectedCell(sc);
    const sa = bil(cu0 + sel[0] * cw, cv0 + sel[1] * ch);
    const sb = bil(cu0 + (sel[0] + 1) * cw, cv0 + (sel[1] + 1) * ch);
    ctx.strokeStyle = '#ffffff';
    ctx.lineWidth = Math.max(1, fs * 0.16);
    ctx.strokeRect(Math.min(sa[0], sb[0]), Math.min(sa[1], sb[1]),
      Math.abs(sb[0] - sa[0]), Math.abs(sb[1] - sa[1]));

    // A-scan panel.
    const au0 = 0.60, au1 = 0.95, av0 = 0.44, av1 = 0.80;
    const ap0 = bil(au0, av0), ap1 = bil(au1, av0), ap2 = bil(au1, av1), ap3 = bil(au0, av1);
    ctx.fillStyle = 'rgba(8, 24, 40, .85)';
    ctx.beginPath();
    ctx.moveTo(ap0[0], ap0[1]); ctx.lineTo(ap1[0], ap1[1]);
    ctx.lineTo(ap2[0], ap2[1]); ctx.lineTo(ap3[0], ap3[1]);
    ctx.closePath();
    ctx.fill();
    ctx.strokeStyle = 'rgba(76,201,240,.22)';
    ctx.lineWidth = 1;
    for (let k = 1; k < 3; k++) {
      const l0 = bil(au0, av0 + (av1 - av0) * k / 3);
      const l1 = bil(au1, av0 + (av1 - av0) * k / 3);
      ctx.beginPath(); ctx.moveTo(l0[0], l0[1]); ctx.lineTo(l1[0], l1[1]); ctx.stroke();
    }
    ctx.font = '700 ' + (fs * 0.8).toFixed(1) + 'px "DejaVu Sans", system-ui, sans-serif';
    ctx.fillStyle = '#9fe8ff';
    const alab = bil(au0, 0.85);
    ctx.fillText('A-СКАН', alab[0], alab[1]);
    const trace = state.trace;
    if (trace && trace.samples && trace.samples.length) {
      let maxAbs = 1e-6;
      for (let i = 0; i < trace.samples.length; i++) maxAbs = Math.max(maxAbs, Math.abs(trace.samples[i]));
      ctx.beginPath();
      const count = trace.samples.length;
      const ptsN = Math.min(170, count);
      for (let i = 0; i < ptsN; i++) {
        const idx = Math.floor(i / (ptsN - 1) * (count - 1));
        const t = idx / count;
        const v = 0.62 + clamp(trace.samples[idx] / maxAbs, -1, 1) * 0.16;
        const qq = bil(au0 + (au1 - au0) * t, av0 + (av1 - av0) * clamp((v - av0) / (av1 - av0), 0, 1));
        if (i === 0) ctx.moveTo(qq[0], qq[1]); else ctx.lineTo(qq[0], qq[1]);
      }
      ctx.strokeStyle = '#4cc9f0';
      ctx.lineWidth = Math.max(1, fs * 0.15);
      ctx.shadowColor = '#4cc9f0';
      ctx.shadowBlur = 5;
      ctx.stroke();
      ctx.shadowBlur = 0;
      const tu = clamp((trace.tofUs || 0) / trace.durationUs, 0, 1);
      const m0 = bil(au0 + (au1 - au0) * tu, av0);
      const m1 = bil(au0 + (au1 - au0) * tu, av1);
      ctx.strokeStyle = 'rgba(255,143,165,.95)';
      ctx.lineWidth = Math.max(1, fs * 0.12);
      ctx.setLineDash([3, 3]);
      ctx.beginPath(); ctx.moveTo(m0[0], m0[1]); ctx.lineTo(m1[0], m1[1]); ctx.stroke();
      ctx.setLineDash([]);
    }
    const data = cell(sc, sel[0], sel[1]);
    ctx.font = '600 ' + (fs * 0.72).toFixed(1) + 'px "DejaVu Sans", system-ui, sans-serif';
    ctx.fillStyle = '#b9d5eb';
    const y1 = bil(0.60, 0.33), y2 = bil(0.60, 0.25), y3 = bil(0.60, 0.17);
    if (data) {
      ctx.fillText('TOF ' + (data[0] / 1000).toFixed(2) + ' мкс', y1[0], y1[1]);
      ctx.fillText('Vp ' + Math.round(data[3]) + ' м/с', y2[0], y2[1]);
      ctx.fillText('ΔA ' + (-data[5]).toFixed(1) + ' дБ', y3[0], y3[1]);
    } else {
      ctx.fillText('нет данных', y1[0], y1[1]);
    }
    // Footer verdict.
    const scColor = condRGB(sc.condition_code);
    const foot = bil(0.055, 0.10);
    ctx.font = '700 ' + (fs * 0.95).toFixed(1) + 'px "DejaVu Sans", system-ui, sans-serif';
    ctx.fillStyle = rgb(scColor);
    ctx.fillText((sc.predicted || '') + ' · ' + (sc.score || 0).toFixed(1), foot[0], foot[1]);
    ctx.restore();
  }

  function drawLabels() {
    if (!state.labels) return;
    ctx.textAlign = 'left';
    ctx.textBaseline = 'middle';
    const placed = [];
    const overlaps = (a, b) => !(a.x2 <= b.x1 || b.x2 <= a.x1 || a.y2 <= b.y1 || b.y2 <= a.y1);
    for (const item of labels) {
      const s = project(item.p);
      if (!s) continue;
      if (s[0] < 8 || s[0] > W - 8 || s[1] < 8 || s[1] > H - 8) continue;
      const font = item.small ? 10 : 11;
      ctx.font = '600 ' + font + 'px ui-monospace, SFMono-Regular, Menlo, monospace';
      const width = ctx.measureText(item.text).width;
      const bw = width + 10, bh = 18;
      const candidates = [
        [0, 0], [0, -24], [0, 24], [-bw * 0.55, -18], [bw * 0.55, -18],
        [-bw * 0.55, 18], [bw * 0.55, 18], [0, -48], [0, 48], [-bw * 0.85, 0], [bw * 0.85, 0]
      ];
      let bx = s[0] - bw / 2, by = s[1] - bh / 2;
      let chosen = null;
      for (const off of candidates) {
        const cx = clamp(s[0] - bw / 2 + off[0], 6, W - bw - 6);
        const cy = clamp(s[1] - bh / 2 + off[1], 6, H - bh - 6);
        const box = { x1: cx, y1: cy, x2: cx + bw, y2: cy + bh };
        let hit = false;
        for (const p of placed) if (overlaps(box, p)) { hit = true; break; }
        if (!hit) { chosen = { box: box, bx: cx, by: cy }; break; }
      }
      if (!chosen) {
        bx = clamp(bx, 6, W - bw - 6);
        by = clamp(by, 6, H - bh - 6);
        chosen = { box: { x1: bx, y1: by, x2: bx + bw, y2: by + bh }, bx: bx, by: by };
      }
      bx = chosen.bx; by = chosen.by;
      placed.push(chosen.box);
      // Leader from anchor to the label when the label had to move away.
      const mx = bx + bw / 2, my = by + bh / 2;
      if (Math.hypot(mx - s[0], my - s[1]) > 4) {
        ctx.strokeStyle = 'rgba(76, 201, 240, .35)';
        ctx.lineWidth = 1;
        ctx.beginPath();
        ctx.moveTo(s[0], s[1]);
        ctx.lineTo(clamp(s[0], bx, bx + bw), clamp(s[1], by, by + bh));
        ctx.stroke();
      }
      drawnLabels.push({ text: item.text, x: bx + bw / 2, y: by + bh / 2, w: bw, h: bh });
      rrect(bx, by, bw, bh, 5);
      ctx.fillStyle = 'rgba(5, 12, 21, .82)';
      ctx.fill();
      ctx.strokeStyle = 'rgba(76, 201, 240, .30)';
      ctx.lineWidth = 1;
      ctx.stroke();
      ctx.fillStyle = item.color || '#c9daee';
      ctx.fillText(item.text, bx + 5, by + 9.5);
      ctx.fillStyle = 'rgba(76, 201, 240, .75)';
      ctx.beginPath();
      ctx.arc(s[0], s[1], 1.8, 0, Math.PI * 2);
      ctx.fill();
    }
  }

  // --------------------------------------------------------------- rendering
  function resize() {
    const rect = stage.getBoundingClientRect();
    W = Math.max(200, Math.round(rect.width));
    H = Math.max(200, Math.round(rect.height));
    DPR = Math.min(2, window.devicePixelRatio || 1);
    canvas.width = Math.round(W * DPR);
    canvas.height = Math.round(H * DPR);
    canvas.style.width = W + 'px';
    canvas.style.height = H + 'px';
  }
  window.addEventListener('resize', resize);
  if (window.ResizeObserver) {
    try { new ResizeObserver(resize).observe(stage); } catch (e) {}
  }

  function render() {
    ctx.setTransform(DPR, 0, 0, DPR, 0, 0);
    background();
    floorGrid();
    queue = [];
    underQueue = [];
    overlay = [];
    labels = [];
    drawnLabels = [];
    cellHits = [];
    targetQueue = null;
    if (!scenes.length) return;
    const sc = scenario();
    targetQueue = underQueue;
    drawWall();
    drawBench();
    targetQueue = null;
    drawElectronics(sc);
    drawSlab(sc);
    drawDefect(sc, slabTop(sc));
    drawProbes(sc);
    drawCables(sc);
    underQueue.sort((a, b) => b.z - a.z);
    for (const item of underQueue) item.draw();
    queue.sort((a, b) => b.z - a.z);
    for (const item of queue) item.draw();
    for (const fn of overlay) fn();
    drawLabels();
  }

  // --------------------------------------------------------------------- UI
  function escapeHtml(text) {
    return String(text == null ? '' : text).replace(/[&<>"']/g, (ch) => ({
      '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;'
    }[ch]));
  }
  function renderTop() {
    const tag = $('top-tag');
    if (tag) tag.textContent = LAB.matched + ' / ' + LAB.total + ' сценариев';
  }
  function renderScenarioList() {
    const list = $('scenario-list');
    list.textContent = '';
    scenes.forEach((sc, index) => {
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = 'scenario-btn' + (index === state.scenarioIndex ? ' active' : '');
      const left = document.createElement('span');
      const name = document.createElement('div');
      name.className = 'name'; name.textContent = sc.title;
      const id = document.createElement('div');
      id.className = 'id'; id.textContent = sc.id + ' · ' + sc.expected;
      left.appendChild(name); left.appendChild(id);
      const right = document.createElement('span');
      const badge = document.createElement('span');
      badge.className = 'badge ' + condClass(sc.condition_code);
      badge.textContent = sc.predicted;
      const score = document.createElement('div');
      score.className = 'score';
      score.textContent = (sc.score || 0).toFixed(1);
      right.appendChild(badge); right.appendChild(score);
      btn.appendChild(left); btn.appendChild(right);
      btn.addEventListener('click', () => selectScenario(index));
      list.appendChild(btn);
    });
  }
  function renderVerdict() {
    const sc = scenario();
    const el = $('verdict');
    el.innerHTML = '';
    const head = document.createElement('div');
    head.className = 'verdict-head';
    const title = document.createElement('div');
    title.className = 'verdict-title'; title.textContent = sc.title;
    const badge = document.createElement('span');
    badge.className = 'badge ' + sc.condition;
    badge.textContent = sc.predicted;
    head.appendChild(title); head.appendChild(badge);
    el.appendChild(head);
    const score = document.createElement('div');
    score.className = 'verdict-score';
    score.innerHTML = Number(sc.score || 0).toFixed(1) + ' <small>балл аномалии (0–100)</small>';
    el.appendChild(score);
    const desc = document.createElement('p');
    desc.className = 'verdict-desc'; desc.textContent = sc.description || '';
    el.appendChild(desc);
    const metrics = document.createElement('div');
    metrics.className = 'metrics';
    const items = [
      ['Средняя V', Math.round(sc.mean_velocity_mps || 0), 'м/с'],
      ['Минимальная V', Math.round(sc.min_velocity_mps || 0), 'м/с'],
      ['ΔA средн.', (-(sc.mean_amplitude_drop_db || 0)).toFixed(1), 'дБ'],
      ['Точек', sc.valid_points + ' / ' + sc.total_points, '']
    ];
    items.forEach((it) => {
      const d = document.createElement('div');
      d.className = 'metric';
      const l = document.createElement('div'); l.className = 'label'; l.textContent = it[0];
      const v = document.createElement('div'); v.className = 'value'; v.textContent = it[1] + ' ';
      if (it[2]) { const s = document.createElement('span'); s.textContent = it[2]; v.appendChild(s); }
      d.appendChild(l); d.appendChild(v); metrics.appendChild(d);
    });
    el.appendChild(metrics);
    if (sc.flags && sc.flags.length) {
      const sub = document.createElement('div');
      sub.className = 'subhead'; sub.textContent = 'Признаки';
      el.appendChild(sub);
      const ul = document.createElement('ul');
      ul.className = 'flag-list';
      sc.flags.slice(0, 4).forEach((flag) => {
        const li = document.createElement('li'); li.textContent = flag; ul.appendChild(li);
      });
      el.appendChild(ul);
    }
    const truth = document.createElement('div');
    truth.className = 'truth-box';
    truth.innerHTML = 'Ожидалось <b>' + escapeHtml(sc.expected) + '</b> · получено <b>' +
      escapeHtml(sc.predicted) + '</b><br>' + escapeHtml(sc.truth || '');
    el.appendChild(truth);
  }
  function renderHud() {
    const sc = scenario();
    const sel = selectedCell(sc);
    const el = $('hud');
    const data = cell(sc, sel[0], sel[1]);
    const x = (sel[0] + 0.5) * sc.length_mm / sc.columns;
    const y = (sel[1] + 0.5) * sc.width_mm / sc.rows;
    state.trace = ascanForPoint(sc, sel[0], sel[1]);
    if (!data) {
      el.innerHTML = '<div class="hud-head"><span class="hud-coord">Точка (' + x.toFixed(0) + '; ' + y.toFixed(0) + ') мм</span>' +
        '<span class="badge unknown">НЕТ ДАННЫХ</span></div>' +
        '<div class="hud-note">Пакет потерян или SNR ниже порога; точка исключена из классификации.</div>';
      return;
    }
    el.innerHTML = '<div class="hud-head"><span class="hud-coord">Точка (' + x.toFixed(0) + '; ' + y.toFixed(0) + ') мм</span>' +
      '<span class="badge ' + condClass(data[7]) + '">' + condLabel(data[7]) + '</span></div>' +
      '<div class="hud-grid">' +
      '<div><b>' + (data[0] / 1000).toFixed(2) + '</b><span>TOF, мкс</span></div>' +
      '<div><b>' + Math.round(data[3]) + '</b><span>Vp, м/с</span></div>' +
      '<div><b>' + (-data[4]).toFixed(1) + '%</b><span>ΔV</span></div>' +
      '<div><b>' + data[6].toFixed(1) + '</b><span>балл</span></div>' +
      '</div>';
  }
  function updateScanNote() {
    const sc = scenario();
    const note = $('scan-note');
    if (!note) return;
    const total = sc.columns * sc.rows;
    if (state.scanning) {
      note.textContent = 'Сканирование: ' + state.revealed + ' / ' + total + ' · ' + state.speed + ' т/с';
    } else if (state.revealed < total) {
      note.textContent = 'Пауза: ' + state.revealed + ' / ' + total + ' · клик по клетке или «Показать всё»';
    } else {
      note.textContent = 'Полный скан · ' + sc.valid_points + ' / ' + total + ' достоверных точек · клик по клетке выбирает точку';
    }
  }
  function updatePlayButton() {
    const btn = $('play-btn');
    if (!btn) return;
    if (state.scanning) {
      btn.textContent = '⏸ Пауза';
      btn.classList.add('paused');
    } else {
      btn.textContent = '▶ Сканирование';
      btn.classList.remove('paused');
    }
  }
  function applyViewTarget(name) {
    const v = VIEWS[name] || VIEWS.overview;
    goal.yaw = v.yaw; goal.pitch = v.pitch; goal.dist = v.dist;
    goal.tx = v.tx; goal.ty = v.ty; goal.tz = v.tz;
    if (name === 'probe' && scenes.length) {
      const sc = scenario();
      const sel = selectedCell(sc);
      const p = cellPos(sc, sel[0], sel[1]);
      goal.tx = p[0]; goal.ty = p[1]; goal.tz = slabTop(sc) - 1.5;
    }
    state.view = name;
    $('view-group').querySelectorAll('button').forEach((btn) => {
      btn.classList.toggle('active', btn.getAttribute('data-view') === name);
    });
  }
  function selectScenario(index) {
    state.scenarioIndex = clamp(index, 0, scenes.length - 1);
    const sc = scenario();
    state.scanning = false;
    state.revealed = sc.columns * sc.rows;
    const focusOk = sc.focus_cell && cell(sc, sc.focus_cell[0], sc.focus_cell[1]);
    state.selected = focusOk ? sc.focus_cell.slice() : (sc.worst_cell ? sc.worst_cell.slice() : firstPresentCell(sc));
    state.hover = null;
    if (state.view === 'probe') applyViewTarget('probe');
    renderScenarioList();
    renderVerdict();
    renderHud();
    updatePlayButton();
    updateScanNote();
  }
  function selectCell(col, row) {
    const sc = scenario();
    const total = sc.columns * sc.rows;
    const orderIdx = scanProgressIndex(sc, col, row);
    state.selected = [col, row];
    if (state.revealed < total) state.revealed = Math.max(state.revealed, orderIdx + 1);
    renderHud();
    updateScanNote();
    if (state.view === 'probe') applyViewTarget('probe');
  }
  function startScan() {
    const sc = scenario();
    if (state.scanning) {
      state.scanning = false;
      updatePlayButton();
      updateScanNote();
      return;
    }
    state.revealed = 0;
    state.acc = 0;
    state.lastTs = performance.now();
    state.scanning = true;
    const order = scanOrder(sc);
    state.selected = order[0].slice();
    renderHud();
    updatePlayButton();
    updateScanNote();
  }
  function resetToAll() {
    const sc = scenario();
    state.scanning = false;
    state.revealed = sc.columns * sc.rows;
    updatePlayButton();
    updateScanNote();
  }

  function findCellAt(clientX, clientY) {
    const rect = canvas.getBoundingClientRect();
    const x = clientX - rect.left, y = clientY - rect.top;
    let best = null, bestD = Infinity;
    for (const hit of cellHits) {
      const dx = hit.x - x, dy = hit.y - y;
      const d = Math.hypot(dx, dy);
      if (d < bestD) { bestD = d; best = hit; }
    }
    if (best && bestD <= Math.max(10, best.r * 1.05)) return best;
    return null;
  }

  // ------------------------------------------------------------- interaction
  const activePointers = new Map();
  let drag = { active: false, moved: false, lastX: 0, lastY: 0, downX: 0, downY: 0, pinch: 0 };

  function pointerDistance() {
    const list = Array.from(activePointers.values());
    if (list.length < 2) return 0;
    return Math.hypot(list[0].x - list[1].x, list[0].y - list[1].y);
  }
  canvas.addEventListener('pointerdown', (e) => {
    try { canvas.setPointerCapture(e.pointerId); } catch (err) {}
    activePointers.set(e.pointerId, { x: e.clientX, y: e.clientY });
    if (activePointers.size === 1) {
      drag = { active: true, moved: false, lastX: e.clientX, lastY: e.clientY,
        downX: e.clientX, downY: e.clientY, pinch: 0 };
      canvas.style.cursor = 'grabbing';
    } else if (activePointers.size === 2) {
      drag.pinch = pointerDistance();
      drag.moved = true;
      drag.active = false;
    }
  });
  canvas.addEventListener('pointermove', (e) => {
    if (!activePointers.has(e.pointerId)) {
      const hit = findCellAt(e.clientX, e.clientY);
      const next = hit ? [hit.col, hit.row] : null;
      if (!next || !state.hover || next[0] !== state.hover[0] || next[1] !== state.hover[1] || !state.hover) {
        state.hover = next;
      }
      canvas.style.cursor = hit ? 'pointer' : 'grab';
      return;
    }
    activePointers.set(e.pointerId, { x: e.clientX, y: e.clientY });
    if (activePointers.size === 2) {
      const d = pointerDistance();
      if (drag.pinch > 0 && d > 0) goal.dist = clamp(goal.dist * drag.pinch / d, 82, 480);
      drag.pinch = d;
      drag.moved = true;
      return;
    }
    if (drag.active) {
      const dx = e.clientX - drag.lastX, dy = e.clientY - drag.lastY;
      if (Math.hypot(e.clientX - drag.downX, e.clientY - drag.downY) > 5) drag.moved = true;
      drag.lastX = e.clientX; drag.lastY = e.clientY;
      goal.yaw -= dx * 0.006;
      goal.pitch = clamp(goal.pitch + dy * 0.0045, 0.16, 1.36);
    }
  });
  function finishPointer(e) {
    if (activePointers.has(e.pointerId)) activePointers.delete(e.pointerId);
    if (activePointers.size === 0) {
      if (drag.active && !drag.moved) {
        const hit = findCellAt(e.clientX, e.clientY);
        if (hit) {
          if (state.scanning) {
            state.scanning = false;
            updatePlayButton();
          }
          selectCell(hit.col, hit.row);
        }
      }
      drag.active = false;
      drag.pinch = 0;
      canvas.style.cursor = 'grab';
    } else if (activePointers.size === 1) {
      const p = Array.from(activePointers.values())[0];
      drag.active = true;
      drag.moved = true;
      drag.lastX = p.x; drag.lastY = p.y;
      drag.pinch = 0;
    }
  }
  canvas.addEventListener('pointerup', finishPointer);
  canvas.addEventListener('pointercancel', finishPointer);
  canvas.addEventListener('pointerleave', () => {
    if (!activePointers.size && state.hover) state.hover = null;
  });
  canvas.addEventListener('wheel', (e) => {
    e.preventDefault();
    goal.dist = clamp(goal.dist * Math.exp(e.deltaY * 0.0012), 82, 480);
  }, { passive: false });
  canvas.addEventListener('contextmenu', (e) => e.preventDefault());

  $('view-group').querySelectorAll('button').forEach((btn) => {
    btn.addEventListener('click', () => applyViewTarget(btn.getAttribute('data-view')));
  });
  $('zoom-in').addEventListener('click', () => { goal.dist = clamp(goal.dist * 0.82, 82, 480); });
  $('zoom-out').addEventListener('click', () => { goal.dist = clamp(goal.dist * 1.22, 82, 480); });
  $('labels-btn').addEventListener('click', () => {
    state.labels = !state.labels;
    $('labels-btn').classList.toggle('active', state.labels);
  });
  $('defect-btn').addEventListener('click', () => {
    state.showDefect = !state.showDefect;
    $('defect-btn').classList.toggle('active', state.showDefect);
  });
  $('play-btn').addEventListener('click', startScan);
  $('reset-btn').addEventListener('click', resetToAll);
  $('speed').addEventListener('input', (e) => {
    state.speed = clamp(Number(e.target.value) || 8, 1, 60);
    $('speed-label').textContent = state.speed + ' т/с';
  });
  $('mode-group').querySelectorAll('button').forEach((btn) => {
    btn.addEventListener('click', () => {
      state.mode = btn.getAttribute('data-mode');
      $('mode-group').querySelectorAll('button').forEach((b) => b.classList.toggle('active', b === btn));
    });
  });

  // ------------------------------------------------------------------- loop
  function frame(now) {
    if (!state.lastTs) state.lastTs = now;
    const dt = Math.min(0.08, Math.max(0, (now - state.lastTs) / 1000));
    state.lastTs = now;
    state.clock += dt;
    if (state.scanning && scenes.length) {
      const sc = scenario();
      const order = scanOrder(sc);
      const total = sc.columns * sc.rows;
      state.acc += dt * state.speed;
      let changed = false;
      while (state.acc >= 1 && state.revealed < total) {
        state.acc -= 1;
        state.revealed += 1;
        state.selected = order[state.revealed - 1].slice();
        changed = true;
      }
      if (changed) {
        renderHud();
        updateScanNote();
        if (state.view === 'probe') applyViewTarget('probe');
      }
      if (state.revealed >= total) {
        state.scanning = false;
        updatePlayButton();
        updateScanNote();
      }
    }
    updateCamera();
    render();
    requestAnimationFrame(frame);
  }

  renderTop();
  resize();
  if (scenes.length) {
    selectScenario(Math.max(0, scenes.findIndex((sc) => sc.id === LAB.selected)));
  }
  requestAnimationFrame(frame);
  window.__USLAB3D = {
    state: state, scenes: scenes, cam: cam, goal: goal, project: project,
    selectScenario: selectScenario, setView: applyViewTarget, renderHud: renderHud,
    getCellHits: () => cellHits,
    getLabels: () => drawnLabels.map((item) => ({
      text: item.text, x: item.x, y: item.y, w: item.w, h: item.h
    }))
  };
})();
"##;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ultrasound::{find, run_scenario};

    #[test]
    fn ultrasound_lab3d_is_self_contained() {
        let scenario = find("crack").unwrap();
        let run = run_scenario(&scenario, 0x5eed_1234).unwrap();
        let html = render_us_lab3d_html(&[run]);
        assert!(html.starts_with("<!doctype html>"));
        assert!(html.contains("const US_LAB = {"));
        assert!(html.contains("\"id\":\"crack\""));
        assert!(html.contains("\"defect\":{\"kind\":\"crack\""));
        assert!(html.contains("requestAnimationFrame"));
        assert!(html.contains("drawLaptopScreen"));
        assert!(html.contains("clipPoly"));
        assert!(html.contains("strokeClippedPoly"));
        assert!(!html.contains("http://"));
        assert!(!html.contains("https://"));
        assert!(!html.contains("{{"));
    }
}
