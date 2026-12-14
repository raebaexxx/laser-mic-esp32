//! Interactive, self-contained UPV laboratory page for the ultrasonic branch.
//!
//! The generated HTML embeds the real digital-twin scan grids, A-scans,
//! references and classifier verdicts.  Nothing is fetched from the network:
//! JavaScript draws the C-scan heat map, animates a serpentine probe pass,
//! updates live point readouts, plots the A-scan and animates the
//! through-transmission cross-section.

use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::Path;

use granite_core::classify::Condition;
use granite_core::time::{format_unix_utc, now_unix_s};

use crate::ultrasound::{UsDefect, UsScenarioRun};

const WIDTH_MM_DEFAULT: f64 = 600.0;

/// Write the interactive UPV lab page for a set of finished runs.
pub fn write_us_lab(runs: &[UsScenarioRun], path: &Path) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    fs::write(path, render_us_lab_html(runs))
}

/// Render the standalone interactive UPV page.
pub fn render_us_lab_html(runs: &[UsScenarioRun]) -> String {
    let mut html = String::with_capacity(256 * 1024);
    html.push_str(
        "<!doctype html><html lang=\"ru\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>Ультразвуковая лаборатория — UPV-контроль гранитных плит</title><style>",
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

fn json_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '<' => out.push_str("\\u003c"),
            '>' => out.push_str("\\u003e"),
            '&' => out.push_str("\\u0026"),
            ch if (ch as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", ch as u32);
            }
            ch => out.push(ch),
        }
    }
    out.push('"');
    out
}

fn json_number(value: f64) -> String {
    if !value.is_finite() {
        return "null".to_string();
    }
    let mut text = format!("{value:.4}");
    if text.contains('.') {
        while text.ends_with('0') {
            text.pop();
        }
        if text.ends_with('.') {
            text.pop();
        }
    }
    if text == "-0" {
        text = "0".to_string();
    }
    text
}

fn condition_code(condition: Condition) -> u8 {
    match condition {
        Condition::Healthy => 0,
        Condition::Suspect => 1,
        Condition::Defect => 2,
        Condition::Unknown => 3,
    }
}

fn defect_kind(defect: &UsDefect) -> &'static str {
    match defect {
        UsDefect::None => "none",
        UsDefect::Crack { .. } => "crack",
        UsDefect::Void { .. } => "void",
        UsDefect::Delamination { .. } => "delamination",
        UsDefect::Thickness { .. } => "thickness",
        UsDefect::CouplingLoss { .. } => "coupling",
    }
}

fn json_string_array(items: &[String]) -> String {
    let mut out = String::from("[");
    for (index, item) in items.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str(&json_string(item));
    }
    out.push(']');
    out
}

fn write_scenario(out: &mut String, run: &UsScenarioRun) {
    let scenario = &run.scenario;
    let analysis = &run.analysis;
    let assessment = &analysis.assessment;
    let predicted = assessment.condition.label();
    let expected = scenario.expected.label();
    let (focus_x, focus_y) = scenario
        .defect
        .focus_point(scenario.length_mm / 2.0, scenario.width_mm / 2.0);
    let (focus_col, focus_row) = run.scan.nearest_cell(focus_x, focus_y);
    let focus_cell = if run
        .scan
        .point(focus_col, focus_row)
        .zip(analysis.point(focus_col, focus_row))
        .is_some()
    {
        [focus_col, focus_row]
    } else if let Some((column, row)) = assessment.worst_point {
        [column, row]
    } else {
        [0, 0]
    };

    out.push('{');
    let _ = write!(
        out,
        "\"id\":{},\"title\":{},\"description\":{},\"expected\":{},\"predicted\":{},\"condition\":{},\"condition_code\":{},",
        json_string(&scenario.id),
        json_string(&scenario.title),
        json_string(&scenario.description),
        json_string(expected),
        json_string(predicted),
        json_string(assessment.condition.css_class()),
        condition_code(assessment.condition)
    );
    let _ = write!(
        out,
        "\"score\":{},\"confidence\":{},\"mean_velocity_mps\":{},\"min_velocity_mps\":{},\"mean_amplitude\":{},\"mean_velocity_drop_pct\":{},\"mean_amplitude_drop_db\":{},\"max_amplitude_drop_db\":{},",
        json_number(assessment.anomaly_score),
        json_number(assessment.confidence),
        json_number(assessment.mean_velocity_mps),
        json_number(assessment.min_velocity_mps),
        json_number(assessment.mean_amplitude),
        json_number(assessment.mean_velocity_drop_pct),
        json_number(assessment.mean_amplitude_drop_db),
        json_number(assessment.max_amplitude_drop_db)
    );
    let _ = write!(
        out,
        "\"valid_points\":{},\"missing_points\":{},\"total_points\":{},\"flags\":{},\"truth\":{},\"notes\":{},\"defect_kind\":{},",
        assessment.valid_points,
        assessment.missing_points,
        run.scan.total_cells(),
        json_string_array(&assessment.flags),
        json_string(&run.truth.description),
        json_string_array(&scenario.notes),
        json_string(defect_kind(&scenario.defect))
    );
    out.push_str("\"defect\":");
    match &scenario.defect {
        UsDefect::None => out.push_str("{\"kind\":\"none\"}"),
        UsDefect::Crack {
            x_mm,
            y_mm,
            half_width_mm,
            half_length_mm,
        } => {
            let _ = write!(
                out,
                "{{\"kind\":\"crack\",\"x\":{},\"y\":{},\"hw\":{},\"hl\":{}}}",
                json_number(*x_mm),
                json_number(*y_mm),
                json_number(*half_width_mm),
                json_number(*half_length_mm)
            );
        }
        UsDefect::Void {
            x_mm,
            y_mm,
            radius_mm,
        } => {
            let _ = write!(
                out,
                "{{\"kind\":\"void\",\"x\":{},\"y\":{},\"r\":{}}}",
                json_number(*x_mm),
                json_number(*y_mm),
                json_number(*radius_mm)
            );
        }
        UsDefect::Delamination {
            x_mm,
            y_mm,
            radius_mm,
        } => {
            let _ = write!(
                out,
                "{{\"kind\":\"delamination\",\"x\":{},\"y\":{},\"r\":{}}}",
                json_number(*x_mm),
                json_number(*y_mm),
                json_number(*radius_mm)
            );
        }
        UsDefect::Thickness {
            actual_thickness_mm,
        } => {
            let _ = write!(
                out,
                "{{\"kind\":\"thickness\",\"actual_thickness\":{}}}",
                json_number(*actual_thickness_mm)
            );
        }
        UsDefect::CouplingLoss {
            x_mm,
            y_mm,
            radius_mm,
            loss_db,
        } => {
            let _ = write!(
                out,
                "{{\"kind\":\"coupling\",\"x\":{},\"y\":{},\"r\":{},\"loss_db\":{}}}",
                json_number(*x_mm),
                json_number(*y_mm),
                json_number(*radius_mm),
                json_number(*loss_db)
            );
        }
    }
    out.push(',');
    let _ = write!(
        out,
        "\"material\":{},\"length_mm\":{},\"width_mm\":{},\"thickness_mm\":{},\"delay_ns\":{},\"reference_velocity_mps\":{},\"reference_amplitude\":{},",
        json_string(scenario.material.name),
        json_number(scenario.length_mm),
        json_number(scenario.width_mm),
        json_number(scenario.nominal_thickness_mm),
        json_number(scenario.delay_ns),
        json_number(run.reference.velocity_mps),
        json_number(run.reference.amplitude)
    );
    let _ = write!(
        out,
        "\"tx_freq_hz\":{},\"columns\":{},\"rows\":{},\"focus_cell\":[{},{}],\"worst_cell\":{},",
        54_000.0,
        run.scan.columns,
        run.scan.rows,
        focus_cell[0],
        focus_cell[1],
        match assessment.worst_point {
            Some((column, row)) => format!("[{column},{row}]"),
            None => "null".to_string(),
        }
    );
    let _ = write!(
        out,
        "\"network_lost\":{},\"network_invalid\":{},\"datagrams\":{},\"nominal_modulus_gpa\":{},",
        run.lost_points,
        run.invalid_packets,
        run.datagrams,
        json_number(run.nominal_modulus_gpa)
    );

    // Stored representative A-scan.
    out.push_str("\"ascan\":{\"sample_rate_hz\":");
    out.push_str(&json_number(run.ascan.sample_rate_hz));
    out.push_str(",\"picked_arrival_s\":");
    match run.ascan.picked_arrival_s {
        Some(value) => out.push_str(&json_number(value)),
        None => out.push_str("null"),
    }
    out.push_str(",\"true_arrival_s\":");
    match run.ascan.true_arrival_s {
        Some(value) => out.push_str(&json_number(value)),
        None => out.push_str("null"),
    }
    out.push_str(",\"point_label\":");
    out.push_str(&json_string(&run.ascan.point_label));
    out.push_str(",\"samples\":[");
    for (index, sample) in run.ascan.samples.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        let _ = write!(out, "{:.4}", sample);
    }
    out.push_str("]},");

    // Grid cells: [tof_ns, amplitude, path_mm, velocity_mps, velocity_drop_pct,
    //              amplitude_drop_db, score, condition_code] or null.
    out.push_str("\"cells\":[");
    let mut first_cell = true;
    for row in 0..run.scan.rows {
        for column in 0..run.scan.columns {
            if !first_cell {
                out.push(',');
            }
            first_cell = false;
            match (run.scan.point(column, row), run.analysis.point(column, row)) {
                (Some(point), Some(entry)) => {
                    let _ = write!(
                        out,
                        "[{:.1},{:.4},{:.2},{:.1},{:.2},{:.2},{:.2},{}]",
                        point.tof_ns,
                        point.amplitude,
                        point.path_mm,
                        entry.velocity_mps,
                        entry.velocity_drop_pct,
                        entry.amplitude_drop_db,
                        entry.score,
                        condition_code(entry.condition)
                    );
                }
                _ => out.push_str("null"),
            }
        }
    }
    out.push_str("]}");
}

pub(crate) fn lab_json(runs: &[UsScenarioRun]) -> String {
    let matched = runs
        .iter()
        .filter(|run| {
            run.scenario
                .expected
                .label()
                .eq_ignore_ascii_case(run.analysis.assessment.condition.label())
        })
        .count();
    let selected = runs
        .iter()
        .find(|run| run.scenario.id == "crack")
        .or_else(|| runs.first())
        .map(|run| run.scenario.id.clone())
        .unwrap_or_default();
    let mut out = String::with_capacity(runs.len() * 18_000 + 1024);
    let _ = write!(
        out,
        "{{\"generated\":{},\"matched\":{},\"total\":{},\"selected\":{},\"width_default\":{},\"scenarios\":[",
        json_string(&format_unix_utc(now_unix_s())),
        matched,
        runs.len(),
        json_string(&selected),
        json_number(WIDTH_MM_DEFAULT)
    );
    for (index, run) in runs.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        write_scenario(&mut out, run);
    }
    out.push_str("]}");
    out
}

const CSS: &str = r##"
:root {
  --ink: #17212b; --muted: #5d6b7a; --line: #d8e0e9; --bg: #eef2f6;
  --card: #ffffff; --navy: #10243f; --blue: #1f6feb; --green: #17864b;
  --amber: #b7791f; --red: #c0392b; --soft: #f5f8fb;
}
* { box-sizing: border-box; }
html, body { margin: 0; }
body { background: var(--bg); color: var(--ink); line-height: 1.5;
  font-family: "DejaVu Sans", system-ui, -apple-system, "Segoe UI", Roboto, Arial, sans-serif;
  font-size: 14px; }
header.hero { background: linear-gradient(135deg, #0d1f36 0%, #1c4b78 62%, #23608f 100%);
  color: #fff; padding: 28px 22px 26px; }
header.hero .inner, main, footer .inner { max-width: 1320px; margin: 0 auto; }
.eyebrow { text-transform: uppercase; letter-spacing: 0.13em; font-size: 11px;
  color: #9fc3e6; font-weight: 700; }
header.hero h1 { margin: 8px 0 8px; font-size: 27px; line-height: 1.18; letter-spacing: -0.02em; }
header.hero p { margin: 0; color: #d3e2f2; max-width: 900px; font-size: 14px; }
.hero-stats { display: flex; flex-wrap: wrap; gap: 10px; margin-top: 16px; }
.hero-stats div { background: rgba(255,255,255,0.09); border: 1px solid rgba(255,255,255,0.16);
  border-radius: 10px; padding: 7px 12px; font-size: 12px; color: #dce9f6; }
.hero-stats b { color: #fff; font-size: 14px; }
main { padding: 18px 18px 34px; display: grid; grid-template-columns: 292px minmax(0, 1fr); gap: 18px; align-items: start; }
.sidebar { display: grid; gap: 14px; position: sticky; top: 12px; max-height: calc(100vh - 24px); overflow: auto; padding-right: 2px; }
.workspace { display: grid; gap: 16px; min-width: 0; }
.card { background: var(--card); border: 1px solid var(--line); border-radius: 14px;
  padding: 16px 17px; box-shadow: 0 1px 3px rgba(16, 36, 63, 0.05); min-width: 0; }
h2 { font-size: 15px; margin: 0 0 10px; letter-spacing: -0.01em; }
h3 { font-size: 13px; margin: 12px 0 6px; color: var(--muted); text-transform: uppercase; letter-spacing: 0.05em; }
p { margin: 0 0 8px; }
.muted { color: var(--muted); }
.small { font-size: 12px; }
.scenario-list { display: grid; gap: 7px; }
.scenario-btn { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: 4px 8px; align-items: center;
  width: 100%; min-width: 0; text-align: left; background: var(--soft); border: 1px solid var(--line);
  border-radius: 10px; padding: 8px 10px; cursor: pointer; color: var(--ink); font: inherit; }
.scenario-btn > span:first-child { min-width: 0; }
.scenario-btn:hover { border-color: #9fc0ea; background: #eef5fd; }
.scenario-btn.active { border-color: var(--blue); background: #eaf2ff; box-shadow: 0 0 0 2px rgba(31,111,235,0.12); }
.scenario-btn .name { font-size: 13px; font-weight: 650; line-height: 1.25; overflow-wrap: anywhere; }
.scenario-btn .id { font-size: 10.5px; color: var(--muted); font-family: "DejaVu Sans Mono", ui-monospace, monospace; }
.scenario-btn .score { font-size: 12px; color: var(--muted); font-variant-numeric: tabular-nums; }
.badge { display: inline-block; padding: 3px 8px; border-radius: 999px; color: #fff;
  font-size: 10.5px; font-weight: 700; letter-spacing: 0.04em; white-space: nowrap; }
.badge.healthy { background: var(--green); }
.badge.suspect { background: var(--amber); }
.badge.defect { background: var(--red); }
.badge.unknown { background: #64748b; }
.badge.big { font-size: 12px; padding: 5px 11px; }
.verdict-head { display: flex; align-items: center; justify-content: space-between; gap: 10px; margin-bottom: 8px; }
.verdict-score { font-size: 32px; font-weight: 750; letter-spacing: -0.03em; line-height: 1; }
.verdict-score small { font-size: 11px; font-weight: 500; color: var(--muted); letter-spacing: 0; }
.metrics { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; margin-top: 12px; }
.metric { background: var(--soft); border: 1px solid var(--line); border-radius: 9px; padding: 7px 9px; }
.metric .label { font-size: 10px; text-transform: uppercase; letter-spacing: 0.05em; color: var(--muted); }
.metric .value { font-size: 15px; font-weight: 700; margin-top: 1px; font-variant-numeric: tabular-nums; }
.metric .value span { font-size: 10.5px; color: var(--muted); font-weight: 500; }
.toolbar { display: flex; flex-wrap: wrap; gap: 10px; align-items: center; justify-content: space-between; }
.mode-group { display: flex; flex-wrap: wrap; gap: 6px; }
.pill { background: var(--soft); border: 1px solid var(--line); border-radius: 999px;
  padding: 6px 12px; font: inherit; font-size: 12.5px; color: var(--ink); cursor: pointer; }
.pill:hover { border-color: #9fc0ea; }
.pill.active { background: var(--navy); color: #fff; border-color: var(--navy); }
.controls { display: flex; flex-wrap: wrap; gap: 8px; align-items: center; }
.play-btn { background: var(--blue); color: #fff; border: 0; border-radius: 10px;
  padding: 8px 14px; font: inherit; font-weight: 650; font-size: 13px; cursor: pointer; }
.play-btn.paused { background: var(--navy); }
.play-btn:hover { filter: brightness(1.07); }
.ghost-btn { background: var(--soft); color: var(--ink); border: 1px solid var(--line);
  border-radius: 10px; padding: 8px 12px; font: inherit; font-size: 12.5px; cursor: pointer; }
.ghost-btn:hover { border-color: #9fc0ea; }
.speed-wrap { display: flex; align-items: center; gap: 6px; font-size: 12px; color: var(--muted); }
input[type=range] { width: 96px; accent-color: var(--blue); }
.upper-grid { display: grid; grid-template-columns: minmax(0, 1fr) 250px; gap: 16px; align-items: start; }
.lower-grid { display: grid; grid-template-columns: minmax(0, 1.25fr) minmax(0, 1fr); gap: 16px; align-items: stretch; }
canvas { display: block; width: 100%; touch-action: manipulation; }
#cscan { height: clamp(290px, 40vw, 430px); cursor: crosshair; border-radius: 8px; }
#ascan { height: 230px; }
#section { height: 250px; }
.canvas-hint { font-size: 11.5px; color: var(--muted); margin-top: 8px; }
.point-title { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
.point-title h2 { margin: 0; }
.point-score { font-size: 30px; font-weight: 750; letter-spacing: -0.03em; line-height: 1.05; margin: 8px 0 2px; }
.point-score small { font-size: 11px; color: var(--muted); font-weight: 500; letter-spacing: 0; }
.point-metrics { display: grid; grid-template-columns: 1fr 1fr; gap: 7px; margin-top: 10px; }
.point-metrics .metric { padding: 6px 8px; }
.point-metrics .metric .value { font-size: 13.5px; }
.point-note { margin-top: 10px; font-size: 11.5px; color: var(--muted); min-height: 32px; }
.flag-list { margin: 6px 0 0; padding-left: 18px; font-size: 12.5px; }
.flag-list li { margin: 3px 0; }
.truth-box { background: #f2f8ff; border: 1px solid #cfe1f6; border-left: 4px solid var(--blue);
  border-radius: 9px; padding: 8px 10px; font-size: 12.5px; margin-top: 10px; }
.legend-row { display: flex; flex-wrap: wrap; gap: 8px; margin-top: 8px; }
.legend-chip { display: inline-flex; align-items: center; gap: 6px; font-size: 11.5px; color: var(--muted); }
.legend-chip i { width: 11px; height: 11px; border-radius: 3px; display: inline-block; }
.info-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(170px, 1fr)); gap: 8px 16px; font-size: 12.5px; }
.info-grid b { display: block; font-size: 10.5px; color: var(--muted); text-transform: uppercase; letter-spacing: 0.05em; }
footer { padding: 0 18px 26px; color: var(--muted); font-size: 11.5px; text-align: center; }
@media (max-width: 1050px) {
  main { grid-template-columns: 1fr; }
  .sidebar { position: static; max-height: none; grid-template-columns: 1fr 1fr; align-items: start; }
  .sidebar > div:first-child { grid-column: 1 / -1; }
  .upper-grid, .lower-grid { grid-template-columns: 1fr; }
}
@media (max-width: 680px) {
  main { padding: 12px 10px 24px; }
  .sidebar { grid-template-columns: 1fr; }
  header.hero h1 { font-size: 22px; }
  .scenario-list { grid-template-columns: 1fr; }
  .upper-grid .card, .lower-grid .card { padding: 13px 12px; }
}
"##;

const BODY: &str = r##"
<header class="hero">
  <div class="inner">
    <div class="eyebrow">Цифровой двойник · ультразвуковой контроль · сквозное прозвучивание (UPV)</div>
    <h1>Интерактивная лаборатория ультразвукового контроля гранитных плит</h1>
    <p>Выберите сценарий, включите анимацию сканирования и проследите, как по время пролёта и амплитуде первого прихода строятся C-карта, вердикт и акустический образ дефекта. Все данные — реальный прогон цифрового двойника через протокол и классификатор.</p>
    <p style="margin-top:10px"><a href="us-lab3d.html" style="color:#fff;font-weight:700;text-decoration:underline">Открыть 3D-лабораторию: плита, датчики, платы и ПК в объёмной сцене →</a></p>
    <div class="hero-stats" id="hero-stats"></div>
  </div>
</header>
<main>
  <aside class="sidebar">
    <div class="card">
      <h2>Сценарии</h2>
      <div class="scenario-list" id="scenario-list"></div>
    </div>
    <div class="card" id="verdict"></div>
    <div class="card">
      <h2>Как читать</h2>
      <p class="small muted">Цвет клетки — выбранная величина в точке прозвучивания. Клик по клетке останавливает анимацию и открывает её A-скан и показатели. Тёмное кольцо — худшая точка скана, пунктир — контрольная точка дефекта.</p>
      <div class="legend-row">
        <span class="legend-chip"><i style="background:#17864b"></i>HEALTHY</span>
        <span class="legend-chip"><i style="background:#b7791f"></i>SUSPECT</span>
        <span class="legend-chip"><i style="background:#c0392b"></i>DEFECT</span>
        <span class="legend-chip"><i style="background:#d7dde4"></i>нет данных</span>
      </div>
    </div>
  </aside>
  <section class="workspace">
    <div class="card toolbar">
      <div class="mode-group" id="mode-group">
        <button class="pill active" data-mode="score">Балл</button>
        <button class="pill" data-mode="velocity">Скорость Vp</button>
        <button class="pill" data-mode="amplitude">Амплитуда</button>
        <button class="pill" data-mode="condition">Статус</button>
      </div>
      <div class="controls">
        <button class="play-btn" id="play-btn">▶ Анимация сканирования</button>
        <button class="ghost-btn" id="reset-btn">Показать всё</button>
        <label class="speed-wrap">Скорость <input type="range" id="speed" min="2" max="30" value="10" step="1"><span id="speed-label">10 т/с</span></label>
      </div>
    </div>
    <div class="upper-grid">
      <div class="card">
        <h2 id="map-title">C-карта: балл аномалии</h2>
        <canvas id="cscan" aria-label="C-карта сканирования"></canvas>
        <div class="canvas-hint" id="map-hint">Наведите или нажмите на клетку, чтобы увидеть показатели точки.</div>
      </div>
      <div class="card" id="point-card"></div>
    </div>
    <div class="lower-grid">
      <div class="card">
        <h2>A-скан приёмника</h2>
        <canvas id="ascan" aria-label="A-скан ультразвукового сигнала"></canvas>
        <div class="canvas-hint" id="ascan-hint"></div>
      </div>
      <div class="card">
        <h2>Сечение плиты: сквозное прозвучивание</h2>
        <canvas id="section" aria-label="Схема сквозного прозвучивания"></canvas>
        <div class="canvas-hint">Схема не в масштабе времени: импульс 54 кГц проходит путь L со скоростью Vp. Справа — дефект сценария.</div>
      </div>
    </div>
    <div class="card">
      <h2>Описание сценария</h2>
      <div id="scenario-info"></div>
    </div>
  </section>
</main>
<footer>
  <div class="inner">Курсовой проект «Разработка управляющей программы системы неразрушающего контроля гранитных плит» · ультразвуковая ветка · данные цифрового двойника, учебный инструмент</div>
</footer>
"##;

const JS: &str = r##"
(function () {
  "use strict";
  const LAB = US_LAB;
  const scenarios = LAB.scenarios;
  const C = {
    green: [23, 134, 75],
    amber: [183, 121, 31],
    red: [192, 57, 43],
    gray: "#d7dde4",
    ink: "#17212b",
    muted: "#5d6b7a",
    line: "#d8e0e9"
  };
  const state = {
    scenarioIndex: 0,
    mode: "score",
    revealed: 0,
    scanning: false,
    speed: 10,
    selected: null,
    hover: null,
    lastTs: 0,
    acc: 0
  };
  const $ = (id) => document.getElementById(id);
  const canvasMap = $("cscan");
  const canvasAsc = $("ascan");
  const canvasSec = $("section");

  function clamp(v, a, b) { return Math.max(a, Math.min(b, v)); }
  function lerp(a, b, t) { return a + (b - a) * t; }
  function rgb(c) { return "rgb(" + c[0] + "," + c[1] + "," + c[2] + ")"; }
  function mix(a, b, t) { return [Math.round(lerp(a[0], b[0], t)), Math.round(lerp(a[1], b[1], t)), Math.round(lerp(a[2], b[2], t))]; }
  function ramp(t) {
    t = clamp(t, 0, 1);
    if (t < 0.5) return mix(C.green, C.amber, t / 0.5);
    return mix(C.amber, C.red, (t - 0.5) / 0.5);
  }
  function conditionColor(code) {
    if (code === 0) return rgb(C.green);
    if (code === 1) return rgb(C.amber);
    if (code === 2) return rgb(C.red);
    return "#7c8794";
  }
  function conditionLabel(code) {
    return ["HEALTHY", "SUSPECT", "DEFECT", "UNKNOWN"][code] || "UNKNOWN";
  }
  function conditionClass(code) {
    return ["healthy", "suspect", "defect", "unknown"][code] || "unknown";
  }
  function scenario() { return scenarios[state.scenarioIndex]; }
  function cell(sc, col, row) { return sc.cells[row * sc.columns + col]; }
  function cellColor(sc, c, mode) {
    if (!c) return C.gray;
    if (mode === "condition") return conditionColor(c[7]);
    if (mode === "velocity") return rgb(ramp((c[4] - 1.0) / 10.0));
    if (mode === "amplitude") return rgb(ramp((c[5] - 1.5) / 17.0));
    return rgb(ramp(c[6] / 70.0));
  }
  function modeTitle(mode) {
    return {
      score: "C-карта: балл аномалии (0–100)",
      velocity: "C-карта: локальное снижение скорости Vp",
      amplitude: "C-карта: локальное снижение амплитуды",
      condition: "C-карта: классификация точек"
    }[mode];
  }

  function prepareCanvas(canvas) {
    const dpr = window.devicePixelRatio || 1;
    const rect = canvas.getBoundingClientRect();
    const w = Math.max(10, Math.round(rect.width));
    const h = Math.max(10, Math.round(rect.height));
    if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) {
      canvas.width = Math.round(w * dpr);
      canvas.height = Math.round(h * dpr);
    }
    const ctx = canvas.getContext("2d");
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, w, h);
    return { ctx: ctx, w: w, h: h };
  }

  function scanOrder(sc) {
    const order = [];
    for (let r = 0; r < sc.rows; r++) {
      for (let k = 0; k < sc.columns; k++) {
        const c = (r % 2 === 0) ? k : (sc.columns - 1 - k);
        order.push([c, r]);
      }
    }
    return order;
  }
  function cellIndex(sc, col, row) { return row * sc.columns + col; }
  function scanProgressIndex(sc, col, row) {
    const order = scanOrder(sc);
    const idx = cellIndex(sc, col, row);
    for (let i = 0; i < order.length; i++) {
      if (cellIndex(sc, order[i][0], order[i][1]) === idx) return i;
    }
    return idx;
  }

  function rebuildScenarioList() {
    const list = $("scenario-list");
    list.textContent = "";
    scenarios.forEach((sc, index) => {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "scenario-btn" + (index === state.scenarioIndex ? " active" : "");
      const left = document.createElement("span");
      const name = document.createElement("div");
      name.className = "name";
      name.textContent = sc.title;
      const id = document.createElement("div");
      id.className = "id";
      id.textContent = sc.id + " · " + sc.expected;
      left.appendChild(name);
      left.appendChild(id);
      const right = document.createElement("span");
      const badge = document.createElement("span");
      badge.className = "badge " + conditionClass(sc.condition_code);
      badge.textContent = sc.predicted;
      right.appendChild(badge);
      const score = document.createElement("div");
      score.className = "score";
      score.style.textAlign = "right";
      score.style.marginTop = "3px";
      score.textContent = sc.score.toFixed(1);
      right.appendChild(score);
      btn.appendChild(left);
      btn.appendChild(right);
      btn.addEventListener("click", () => selectScenario(index));
      list.appendChild(btn);
    });
  }

  function selectScenario(index) {
    state.scenarioIndex = clamp(index, 0, scenarios.length - 1);
    state.scanning = false;
    const sc = scenario();
    state.revealed = sc.columns * sc.rows;
    const focusOk = cell(sc, sc.focus_cell[0], sc.focus_cell[1]) != null;
    state.selected = focusOk ? sc.focus_cell.slice() : (sc.worst_cell ? sc.worst_cell.slice() : firstPresentCell(sc));
    state.hover = null;
    rebuildScenarioList();
    renderVerdict();
    renderScenarioInfo();
    updatePlayButton();
    drawAll();
  }

  function firstPresentCell(sc) {
    for (let r = 0; r < sc.rows; r++) {
      for (let c = 0; c < sc.columns; c++) {
        if (cell(sc, c, r)) return [c, r];
      }
    }
    return [0, 0];
  }

  function renderHero() {
    const box = $("hero-stats");
    box.innerHTML =
      "<div><b>" + LAB.matched + " / " + LAB.total + "</b> сценариев совпали с эталонной классификацией</div>" +
      "<div><b>11 × 7</b> точек в C-скане · шаг 50 × 50 мм</div>" +
      "<div><b>54 кГц</b> пачка 3–4 периода · таймер ESP32 12,5 нс</div>" +
      "<div><b>UPV</b> EN 14579 / ASTM C597</div>";
  }

  function renderVerdict() {
    const sc = scenario();
    const el = $("verdict");
    el.innerHTML = "";
    const head = document.createElement("div");
    head.className = "verdict-head";
    const title = document.createElement("h2");
    title.textContent = "Заключение по скану";
    title.style.margin = "0";
    const badge = document.createElement("span");
    badge.className = "badge big " + sc.condition;
    badge.textContent = sc.predicted;
    head.appendChild(title); head.appendChild(badge);
    el.appendChild(head);
    const score = document.createElement("div");
    score.className = "verdict-score";
    score.innerHTML = sc.score.toFixed(1) + " <small>балл аномалии (0–100)</small>";
    el.appendChild(score);
    const sub = document.createElement("p");
    sub.className = "small muted";
    sub.style.margin = "4px 0 0";
    sub.textContent = "Уверенность " + Math.round(sc.confidence * 100) + "% · эталон " + Math.round(sc.reference_velocity_mps) + " м/с · задержка " + Math.round(sc.delay_ns) + " нс";
    el.appendChild(sub);
    const metrics = document.createElement("div");
    metrics.className = "metrics";
    const items = [
      ["Средняя V", sc.mean_velocity_mps.toFixed(0), "м/с"],
      ["Минимальная V", sc.min_velocity_mps.toFixed(0), "м/с"],
      ["ΔA средн.", (-sc.mean_amplitude_drop_db).toFixed(1), "дБ"],
      ["Точек", sc.valid_points + " / " + sc.total_points, ""]
    ];
    items.forEach((it) => {
      const d = document.createElement("div");
      d.className = "metric";
      const l = document.createElement("div"); l.className = "label"; l.textContent = it[0];
      const v = document.createElement("div"); v.className = "value"; v.textContent = it[1] + " ";
      if (it[2]) { const s = document.createElement("span"); s.textContent = it[2]; v.appendChild(s); }
      d.appendChild(l); d.appendChild(v); metrics.appendChild(d);
    });
    el.appendChild(metrics);
    if (sc.flags && sc.flags.length) {
      const h3 = document.createElement("h3"); h3.textContent = "Признаки";
      el.appendChild(h3);
      const ul = document.createElement("ul"); ul.className = "flag-list";
      sc.flags.forEach((flag) => { const li = document.createElement("li"); li.textContent = flag; ul.appendChild(li); });
      el.appendChild(ul);
    } else {
      const p = document.createElement("p");
      p.className = "small muted"; p.style.marginTop = "10px";
      p.textContent = "Патологических признаков не обнаружено.";
      el.appendChild(p);
    }
  }

  function renderScenarioInfo() {
    const sc = scenario();
    const el = $("scenario-info");
    el.innerHTML = "";
    const lead = document.createElement("p");
    lead.textContent = sc.description;
    el.appendChild(lead);
    const grid = document.createElement("div");
    grid.className = "info-grid";
    const info = [
      ["Материал", sc.material],
      ["Размер плиты", sc.length_mm.toFixed(0) + " × " + sc.width_mm.toFixed(0) + " × " + sc.thickness_mm.toFixed(0) + " мм"],
      ["Эталонная Vp", Math.round(sc.reference_velocity_mps) + " м/с"],
      ["Модуль E_d", sc.nominal_modulus_gpa.toFixed(1) + " ГПа"],
      ["Сетка", sc.columns + " × " + sc.rows + " (шаг " + (sc.length_mm / sc.columns).toFixed(0) + " × " + (sc.width_mm / sc.rows).toFixed(0) + " мм)"],
      ["Пакеты", sc.datagrams + " отправлено · " + sc.network_invalid + " отброшено · " + sc.network_lost + " точек потеряно"]
    ];
    info.forEach((pair) => {
      const d = document.createElement("div");
      const b = document.createElement("b"); b.textContent = pair[0];
      const v = document.createElement("span"); v.textContent = pair[1];
      d.appendChild(b); d.appendChild(v); grid.appendChild(d);
    });
    el.appendChild(grid);
    const truth = document.createElement("div");
    truth.className = "truth-box";
    const b = document.createElement("b");
    b.textContent = "Истина цифрового двойника (" + sc.expected + "): ";
    truth.appendChild(b);
    truth.appendChild(document.createTextNode(sc.truth + "."));
    el.appendChild(truth);
    if (sc.notes && sc.notes.length) {
      const h3 = document.createElement("h3"); h3.textContent = "Примечания двойника";
      el.appendChild(h3);
      const ul = document.createElement("ul"); ul.className = "flag-list";
      sc.notes.forEach((note) => { const li = document.createElement("li"); li.textContent = note; ul.appendChild(li); });
      el.appendChild(ul);
    }
  }

  function mapGeometry(sc, w, h) {
    const left = 54;
    const right = state.mode === "condition" ? 86 : 92;
    const top = 12;
    const bottom = 34;
    const plotW = Math.max(40, w - left - right);
    const plotH = Math.max(40, h - top - bottom);
    return { left: left, top: top, plotW: plotW, plotH: plotH, cellW: plotW / sc.columns, cellH: plotH / sc.rows };
  }

  function drawMap() {
    const sc = scenario();
    const c = prepareCanvas(canvasMap);
    const ctx = c.ctx, w = c.w, h = c.h;
    const g = mapGeometry(sc, w, h);
    const order = scanOrder(sc);
    const revealIndex = state.scanning || state.revealed < sc.columns * sc.rows ? state.revealed : sc.columns * sc.rows;
    // Background.
    ctx.fillStyle = "#f7f9fc";
    ctx.fillRect(g.left, g.top, g.plotW, g.plotH);
    // Cells: row 0 is at the bottom (y grows upwards, matching the axes).
    for (let row = 0; row < sc.rows; row++) {
      for (let col = 0; col < sc.columns; col++) {
        const idx = cellIndex(sc, col, row);
        const orderIdx = scanProgressIndex(sc, col, row);
        const x = g.left + col * g.cellW;
        const y = g.top + g.plotH - (row + 1) * g.cellH;
        const data = cell(sc, col, row);
        if (revealIndex < sc.columns * sc.rows && orderIdx >= revealIndex) {
          ctx.fillStyle = "#eef2f6";
          ctx.fillRect(x + 0.6, y + 0.6, g.cellW - 1.2, g.cellH - 1.2);
          continue;
        }
        if (!data) {
          ctx.fillStyle = C.gray;
          ctx.fillRect(x + 0.6, y + 0.6, g.cellW - 1.2, g.cellH - 1.2);
          ctx.strokeStyle = "rgba(93,107,122,0.35)";
          ctx.lineWidth = 1;
          ctx.beginPath();
          ctx.moveTo(x + 4, y + g.cellH - 4);
          ctx.lineTo(x + g.cellW - 4, y + 4);
          ctx.stroke();
          continue;
        }
        ctx.fillStyle = cellColor(sc, data, state.mode);
        ctx.fillRect(x + 0.6, y + 0.6, g.cellW - 1.2, g.cellH - 1.2);
      }
    }
    // Cell grid lines.
    ctx.strokeStyle = "rgba(255,255,255,0.65)";
    ctx.lineWidth = 1;
    for (let col = 0; col <= sc.columns; col++) {
      const x = g.left + col * g.cellW;
      ctx.beginPath(); ctx.moveTo(x, g.top); ctx.lineTo(x, g.top + g.plotH); ctx.stroke();
    }
    for (let row = 0; row <= sc.rows; row++) {
      const y = g.top + row * g.cellH;
      ctx.beginPath(); ctx.moveTo(g.left, y); ctx.lineTo(g.left + g.plotW, y); ctx.stroke();
    }
    // Axes.
    ctx.strokeStyle = "#9aa8b6";
    ctx.lineWidth = 1;
    ctx.beginPath(); ctx.moveTo(g.left, g.top); ctx.lineTo(g.left, g.top + g.plotH); ctx.lineTo(g.left + g.plotW, g.top + g.plotH); ctx.stroke();
    ctx.fillStyle = C.muted;
    ctx.font = "11px 'DejaVu Sans', system-ui, sans-serif";
    ctx.textBaseline = "top";
    for (let k = 0; k <= 4; k++) {
      const v = sc.length_mm * k / 4;
      const x = g.left + g.plotW * k / 4;
      ctx.textAlign = "center";
      ctx.fillText(v.toFixed(0), x, g.top + g.plotH + 7);
    }
    ctx.textAlign = "right";
    for (let k = 0; k <= 4; k++) {
      const v = sc.width_mm * k / 4;
      const y = g.top + g.plotH - g.plotH * k / 4;
      ctx.textBaseline = "middle";
      ctx.fillText(v.toFixed(0), g.left - 8, y);
    }
    ctx.textBaseline = "top";
    ctx.textAlign = "right";
    ctx.fillText("x, мм", g.left + g.plotW, g.top + g.plotH + 21);
    ctx.save();
    ctx.translate(14, g.top + g.plotH / 2);
    ctx.rotate(-Math.PI / 2);
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillText("y, мм", 0, 0);
    ctx.restore();

    // Worst point marker.
    if (sc.worst_cell && revealIndex >= sc.columns * sc.rows) {
      const wc = sc.worst_cell;
      const wx = g.left + (wc[0] + 0.5) * g.cellW;
      const wy = g.top + g.plotH - (wc[1] + 0.5) * g.cellH;
      ctx.strokeStyle = "#10243f";
      ctx.lineWidth = 2;
      ctx.beginPath();
      ctx.arc(wx, wy, Math.max(5, Math.min(g.cellW, g.cellH) * 0.31), 0, Math.PI * 2);
      ctx.stroke();
    }
    // Focus point marker (dashed).
    const fc = sc.focus_cell;
    if (cell(sc, fc[0], fc[1])) {
      const fx = g.left + (fc[0] + 0.5) * g.cellW;
      const fy = g.top + g.plotH - (fc[1] + 0.5) * g.cellH;
      ctx.save();
      ctx.strokeStyle = "rgba(255,255,255,0.9)";
      ctx.lineWidth = 1.6;
      ctx.setLineDash([4, 3]);
      ctx.beginPath();
      ctx.arc(fx, fy, Math.max(7, Math.min(g.cellW, g.cellH) * 0.38), 0, Math.PI * 2);
      ctx.stroke();
      ctx.restore();
    }
    // Selected cell outline.
    if (state.selected) {
      const s = state.selected;
      const sx = g.left + s[0] * g.cellW;
      const sy = g.top + g.plotH - (s[1] + 1) * g.cellH;
      ctx.strokeStyle = "#10243f";
      ctx.lineWidth = 2.4;
      ctx.strokeRect(sx + 1.2, sy + 1.2, g.cellW - 2.4, g.cellH - 2.4);
      ctx.strokeStyle = "rgba(255,255,255,0.9)";
      ctx.lineWidth = 1;
      ctx.strokeRect(sx + 3.0, sy + 3.0, g.cellW - 6.0, g.cellH - 6.0);
    }
    // Hover outline.
    if (state.hover && !state.scanning) {
      const s = state.hover;
      const sx = g.left + s[0] * g.cellW;
      const sy = g.top + g.plotH - (s[1] + 1) * g.cellH;
      ctx.strokeStyle = "rgba(31,111,235,0.85)";
      ctx.lineWidth = 2;
      ctx.strokeRect(sx + 1, sy + 1, g.cellW - 2, g.cellH - 2);
    }
    // Probe position during animation.
    if (state.scanning && state.selected) {
      const s = state.selected;
      const px = g.left + (s[0] + 0.5) * g.cellW;
      const py = g.top + g.plotH - (s[1] + 0.5) * g.cellH;
      ctx.strokeStyle = "#ffffff";
      ctx.lineWidth = 5;
      ctx.beginPath(); ctx.arc(px, py, Math.max(8, Math.min(g.cellW, g.cellH) * 0.40), 0, Math.PI * 2); ctx.stroke();
      ctx.strokeStyle = "#1f6feb";
      ctx.lineWidth = 2.6;
      ctx.beginPath(); ctx.arc(px, py, Math.max(8, Math.min(g.cellW, g.cellH) * 0.40), 0, Math.PI * 2); ctx.stroke();
      ctx.fillStyle = "#1f6feb";
      ctx.beginPath(); ctx.arc(px, py, 3.2, 0, Math.PI * 2); ctx.fill();
    }
    drawColorbar(ctx, sc, g, w, h);
    $("map-title").textContent = modeTitle(state.mode);
  }

  function drawColorbar(ctx, sc, g, w, h) {
    const x = g.left + g.plotW + 18;
    const top = g.top;
    const barW = 14;
    const barH = Math.min(g.plotH, 190);
    if (state.mode === "condition") {
      const items = [
        [0, "HEALTHY"],
        [1, "SUSPECT"],
        [2, "DEFECT"],
        [3, "нет данных"]
      ];
      ctx.font = "10.5px 'DejaVu Sans', system-ui, sans-serif";
      ctx.textBaseline = "middle";
      let y = top + 6;
      items.forEach((it) => {
        ctx.fillStyle = it[0] === 3 ? C.gray : conditionColor(it[0]);
        ctx.fillRect(x, y, barW, 14);
        ctx.fillStyle = C.muted;
        ctx.textAlign = "left";
        ctx.fillText(it[1], x + barW + 6, y + 7);
        y += 22;
      });
      return;
    }
    const grad = ctx.createLinearGradient(0, top + barH, 0, top);
    grad.addColorStop(0, rgb(C.green));
    grad.addColorStop(0.5, rgb(C.amber));
    grad.addColorStop(1, rgb(C.red));
    ctx.fillStyle = grad;
    ctx.fillRect(x, top, barW, barH);
    ctx.strokeStyle = C.line;
    ctx.lineWidth = 1;
    ctx.strokeRect(x, top, barW, barH);
    ctx.fillStyle = C.muted;
    ctx.font = "10px 'DejaVu Sans', system-ui, sans-serif";
    ctx.textAlign = "left";
    ctx.textBaseline = "middle";
    let labels;
    if (state.mode === "score") {
      labels = [[0, "0 норма"], [0.3, "30 порог"], [0.55, "55 дефект"], [1, "70+"]];
    } else if (state.mode === "velocity") {
      labels = [[0, "0%"], [0.45, "5,5%"], [1, "11%+"]];
    } else {
      labels = [[0, "0 дБ"], [0.43, "8 дБ"], [1, "17 дБ+"]];
    }
    labels.forEach((it) => {
      const y = top + barH - it[0] * barH;
      ctx.fillText(it[1], x + barW + 5, y);
    });
    ctx.save();
    ctx.translate(x - 4, top + barH / 2);
    ctx.rotate(-Math.PI / 2);
    ctx.textAlign = "center";
    ctx.fillStyle = C.muted;
    ctx.font = "10px 'DejaVu Sans', system-ui, sans-serif";
    const legendTitle = state.mode === "score" ? "балл" : (state.mode === "velocity" ? "ΔV к эталону" : "ΔA к эталону");
    ctx.fillText(legendTitle, 0, 0);
    ctx.restore();
  }

  function updatePointCard() {
    const sc = scenario();
    const el = $("point-card");
    if (!state.selected) {
      el.innerHTML = "<h2>Точка сканирования</h2><p class='small muted'>Выберите клетку на карте.</p>";
      return;
    }
    const col = state.selected[0], row = state.selected[1];
    const data = cell(sc, col, row);
    const x = (col + 0.5) * sc.length_mm / sc.columns;
    const y = (row + 0.5) * sc.width_mm / sc.rows;
    el.innerHTML = "";
    const head = document.createElement("div");
    head.className = "point-title";
    const h2 = document.createElement("h2");
    h2.textContent = "Точка (" + x.toFixed(0) + "; " + y.toFixed(0) + ") мм";
    head.appendChild(h2);
    if (!data) {
      const badge = document.createElement("span");
      badge.className = "badge unknown";
      badge.textContent = "НЕТ ДАННЫХ";
      head.appendChild(badge);
      el.appendChild(head);
      const p = document.createElement("p");
      p.className = "point-note";
      p.textContent = "Измерение недостоверно: пакет потерян в сети или SNR ниже порога. Точка не участвует в классификации скана.";
      el.appendChild(p);
      return;
    }
    const badge = document.createElement("span");
    badge.className = "badge " + conditionClass(data[7]);
    badge.textContent = conditionLabel(data[7]);
    head.appendChild(badge);
    el.appendChild(head);
    const score = document.createElement("div");
    score.className = "point-score";
    score.innerHTML = data[6].toFixed(1) + " <small>балл точки</small>";
    el.appendChild(score);
    const metrics = document.createElement("div");
    metrics.className = "point-metrics";
    const items = [
      ["TOF", (data[0] / 1000).toFixed(2), "мкс"],
      ["Скорость Vp", data[3].toFixed(0), "м/с"],
      ["ΔV к эталону", (-data[4]).toFixed(1), "%"],
      ["ΔA к эталону", (-data[5]).toFixed(1), "дБ"],
      ["Амплитуда", data[1].toFixed(3), "отн."],
      ["Путь", data[2].toFixed(1), "мм"]
    ];
    items.forEach((it) => {
      const d = document.createElement("div");
      d.className = "metric";
      const l = document.createElement("div"); l.className = "label"; l.textContent = it[0];
      const v = document.createElement("div"); v.className = "value"; v.textContent = it[1] + " ";
      const s = document.createElement("span"); s.textContent = it[2]; v.appendChild(s);
      d.appendChild(l); d.appendChild(v); metrics.appendChild(d);
    });
    el.appendChild(metrics);
    const note = document.createElement("div");
    note.className = "point-note";
    const lines = [];
    lines.push("t_чистое = " + ((data[0] - sc.delay_ns) / 1000).toFixed(2) + " мкс (TOF минус задержка " + sc.delay_ns.toFixed(0) + " нс)");
    if (col === sc.focus_cell[0] && row === sc.focus_cell[1]) {
      lines.push("Контрольная точка дефекта: A-скан ниже взят из цифрового двойника.");
    } else {
      lines.push("A-скан ниже синтезирован по TOF и амплитуде этой точки.");
    }
    note.textContent = lines.join(" · ");
    el.appendChild(note);
  }

  function pointSeed(sc, col, row) {
    return (sc.id.length * 131 + col * 17 + row * 53 + sc.score * 7) | 0;
  }
  function pseudoNoise(i, seed) {
    let x = Math.sin((i + 1) * 12.9898 + seed * 78.233) * 43758.5453;
    return (x - Math.floor(x)) * 2 - 1;
  }

  function synthAScan(sc, data, col, row) {
    const fs = 4.0e6;
    const txFreq = sc.tx_freq_hz || 54000;
    const durationUs = 120;
    const n = Math.round(durationUs * 1e-6 * fs);
    const tofUs = data[0] / 1000;
    const amplitude = Math.max(0.02, data[1]);
    const burstDuration = 4.0 / txFreq;
    const seed = pointSeed(sc, col, row);
    const samples = new Float32Array(n);
    for (let i = 0; i < n; i++) {
      const t = i / fs;
      let value = 0.006 * pseudoNoise(i, seed);
      const dt = t - tofUs * 1e-6;
      if (dt >= 0 && dt < burstDuration) {
        const phase = dt / burstDuration;
        const window = 0.5 - 0.5 * Math.cos(2 * Math.PI * phase);
        value += amplitude * window * Math.sin(2 * Math.PI * txFreq * dt);
      }
      samples[i] = value;
    }
    return {
      samples: samples,
      sampleRate: fs,
      durationUs: durationUs,
      pickedUs: tofUs,
      trueUs: tofUs,
      source: "synthetic"
    };
  }

  function drawAscan() {
    const sc = scenario();
    const c = prepareCanvas(canvasAsc);
    const ctx = c.ctx, w = c.w, h = c.h;
    const left = 50, right = 16, top = 16, bottom = 30;
    const plotW = w - left - right;
    const plotH = h - top - bottom;
    ctx.fillStyle = "#fbfcfe";
    ctx.fillRect(left, top, plotW, plotH);
    let trace, tofUs, pickedUs, trueUs, sourceLabel, durationUs;
    const sel = state.selected;
    const data = sel ? cell(sc, sel[0], sel[1]) : null;
    if (!sel || !data) {
      ctx.fillStyle = C.muted;
      ctx.font = "13px 'DejaVu Sans', system-ui, sans-serif";
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      ctx.fillText("Нет достоверного сигнала в выбранной точке", w / 2, h / 2);
      $("ascan-hint").textContent = "Выберите точку с данными.";
      return;
    }
    const isFocus = sel[0] === sc.focus_cell[0] && sel[1] === sc.focus_cell[1] && sc.ascan && sc.ascan.samples && sc.ascan.samples.length > 0;
    if (isFocus) {
      durationUs = 120;
      const fs = sc.ascan.sample_rate_hz;
      const total = Math.min(sc.ascan.samples.length, Math.round(durationUs * 1e-6 * fs));
      trace = sc.ascan.samples.slice(0, total);
      pickedUs = sc.ascan.picked_arrival_s != null ? sc.ascan.picked_arrival_s * 1e6 : null;
      trueUs = sc.ascan.true_arrival_s != null ? sc.ascan.true_arrival_s * 1e6 : null;
      tofUs = data[0] / 1000;
      sourceLabel = "A-скан контрольной точки (" + sc.ascan.point_label + ") из цифрового двойника · окно 0–120 мкс, fs = " + (fs / 1e6).toFixed(0) + " МГц";
    } else {
      const syn = synthAScan(sc, data, sel[0], sel[1]);
      trace = syn.samples;
      durationUs = syn.durationUs;
      pickedUs = syn.pickedUs;
      trueUs = syn.trueUs;
      tofUs = syn.pickedUs;
      sourceLabel = "A-скан синтезирован по TOF (" + tofUs.toFixed(2) + " мкс) и амплитуде (" + data[1].toFixed(3) + ") выбранной точки · 54 кГц, 4 периода";
    }
    const maxAbs = trace.reduce((m, v) => Math.max(m, Math.abs(v)), 1e-6);
    const midY = top + plotH / 2;
    const scale = plotH * 0.43 / maxAbs;
    // Grid.
    ctx.strokeStyle = "#e6ebf1";
    ctx.lineWidth = 1;
    for (let k = 0; k <= 4; k++) {
      const y = top + plotH * k / 4;
      ctx.beginPath(); ctx.moveTo(left, y); ctx.lineTo(left + plotW, y); ctx.stroke();
    }
    for (let k = 0; k <= 6; k++) {
      const x = left + plotW * k / 6;
      ctx.beginPath(); ctx.moveTo(x, top); ctx.lineTo(x, top + plotH); ctx.stroke();
    }
    // Zero line.
    ctx.strokeStyle = "#cfd8e3";
    ctx.beginPath(); ctx.moveTo(left, midY); ctx.lineTo(left + plotW, midY); ctx.stroke();
    // Waveform.
    ctx.strokeStyle = "#1f6feb";
    ctx.lineWidth = 1.25;
    ctx.beginPath();
    const durationS = durationUs * 1e-6;
    const fs = trace.length / durationS;
    for (let i = 0; i < trace.length; i++) {
      const x = left + (i / fs) / durationS * plotW;
      const y = midY - trace[i] * scale;
      if (i === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
    }
    ctx.stroke();
    // Marker helper.
    function marker(timeUs, color, dash, label) {
      if (timeUs == null) return;
      const x = left + clamp(timeUs / durationUs, 0, 1) * plotW;
      ctx.save();
      ctx.strokeStyle = color;
      ctx.lineWidth = 1.4;
      ctx.setLineDash(dash);
      ctx.beginPath(); ctx.moveTo(x, top); ctx.lineTo(x, top + plotH); ctx.stroke();
      ctx.restore();
      ctx.fillStyle = color;
      ctx.font = "10.5px 'DejaVu Sans', system-ui, sans-serif";
      ctx.textAlign = x > left + plotW * 0.7 ? "right" : "left";
      ctx.textBaseline = "top";
      ctx.fillText(label, x + (x > left + plotW * 0.7 ? -4 : 4), top + 4);
    }
    marker(trueUs, "#c0392b", [4, 3], "приход " + (trueUs != null ? trueUs.toFixed(2) : "—") + " мкс");
    if (pickedUs != null && (trueUs == null || Math.abs(pickedUs - trueUs) > 0.03)) {
      marker(pickedUs, "#10243f", [7, 3], "детектор " + pickedUs.toFixed(2) + " мкс");
    }
    // Axes.
    ctx.strokeStyle = "#9aa8b6";
    ctx.lineWidth = 1;
    ctx.beginPath(); ctx.moveTo(left, top); ctx.lineTo(left, top + plotH); ctx.lineTo(left + plotW, top + plotH); ctx.stroke();
    ctx.fillStyle = C.muted;
    ctx.font = "10.5px 'DejaVu Sans', system-ui, sans-serif";
    ctx.textAlign = "center";
    ctx.textBaseline = "top";
    for (let k = 0; k <= 6; k++) {
      const v = durationUs * k / 6;
      ctx.fillText(v.toFixed(0), left + plotW * k / 6, top + plotH + 7);
    }
    ctx.textAlign = "right";
    ctx.fillText("время, мкс", left + plotW, top + plotH + 19);
    ctx.textAlign = "left";
    ctx.fillText(maxAbs.toFixed(2), 4, top + 2);
    ctx.fillText("0", 4, midY - 5);
    ctx.fillText("-" + maxAbs.toFixed(2), 4, top + plotH - 12);
    $("ascan-hint").textContent = sourceLabel;
  }

  function drawSection(now) {
    const sc = scenario();
    const c = prepareCanvas(canvasSec);
    const ctx = c.ctx, w = c.w, h = c.h;
    const slabLeft = 62, slabRight = w - 62;
    const slabTop = 72, slabBottom = h - 72;
    const slabW = slabRight - slabLeft;
    const slabH = slabBottom - slabTop;
    // Granite slab.
    const grad = ctx.createLinearGradient(0, slabTop, 0, slabBottom);
    grad.addColorStop(0, "#ece4dc");
    grad.addColorStop(1, "#d3c7bb");
    ctx.fillStyle = grad;
    ctx.fillRect(slabLeft, slabTop, slabW, slabH);
    // Speckles (static deterministic texture).
    for (let i = 0; i < 260; i++) {
      const fx = Math.abs(Math.sin(i * 12.9898) * 43758.5453) % 1;
      const fy = Math.abs(Math.sin(i * 78.233 + 3.1) * 24634.6345) % 1;
      const bright = i % 3 === 0;
      ctx.fillStyle = bright ? "rgba(255,255,255,0.45)" : "rgba(90,78,66,0.16)";
      const r = 0.7 + (i % 4) * 0.35;
      ctx.beginPath();
      ctx.arc(slabLeft + 4 + fx * (slabW - 8), slabTop + 4 + fy * (slabH - 8), r, 0, Math.PI * 2);
      ctx.fill();
    }
    ctx.strokeStyle = "#9b8f83";
    ctx.lineWidth = 1.4;
    ctx.strokeRect(slabLeft, slabTop, slabW, slabH);

    const midX = slabLeft + slabW * 0.5;
    // Gel layers.
    ctx.fillStyle = "rgba(125,211,252,0.85)";
    ctx.fillRect(midX - 52, slabTop - 5, 104, 5);
    ctx.fillRect(midX - 52, slabBottom, 104, 5);
    // Transducers.
    function transducer(x, y, label, color) {
      ctx.fillStyle = color;
      ctx.beginPath();
      ctx.roundRect(x - 48, y, 96, 34, 7);
      ctx.fill();
      ctx.strokeStyle = "rgba(16,36,63,0.35)";
      ctx.lineWidth = 1;
      ctx.stroke();
      ctx.fillStyle = "#ffffff";
      ctx.font = "700 11.5px 'DejaVu Sans', system-ui, sans-serif";
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      ctx.fillText(label, x, y + 17);
    }
    transducer(midX, slabTop - 44, "TX 54 кГц", "#1f6feb");
    transducer(midX, slabBottom + 10, "RX", "#17864b");
    // Stubs / leads.
    ctx.strokeStyle = "#1f6feb";
    ctx.lineWidth = 2;
    ctx.beginPath(); ctx.moveTo(midX - 48, slabTop - 27); ctx.lineTo(slabLeft + 8, slabTop - 27); ctx.stroke();
    ctx.strokeStyle = "#17864b";
    ctx.beginPath(); ctx.moveTo(midX + 48, slabBottom + 27); ctx.lineTo(slabRight - 8, slabBottom + 27); ctx.stroke();

    // Defect graphic in the slab.
    const kind = sc.defect_kind;
    const fx = slabLeft + slabW * 0.68;
    const fy = slabTop + slabH * 0.5;
    ctx.save();
    if (kind === "crack") {
      ctx.strokeStyle = "#c0392b";
      ctx.lineWidth = 3;
      ctx.beginPath();
      ctx.moveTo(fx - 6, slabTop + 4);
      ctx.lineTo(fx + 3, slabTop + slabH * 0.32);
      ctx.lineTo(fx - 4, slabTop + slabH * 0.58);
      ctx.lineTo(fx + 5, slabTop + slabH * 0.8);
      ctx.lineTo(fx, slabBottom - 4);
      ctx.stroke();
      labelDefect(ctx, fx, slabTop - 12, "трещина");
    } else if (kind === "void") {
      ctx.fillStyle = "rgba(192,57,43,0.22)";
      ctx.strokeStyle = "#c0392b";
      ctx.lineWidth = 2;
      ctx.beginPath(); ctx.ellipse(fx, fy, 28, 20, 0, 0, Math.PI * 2); ctx.fill(); ctx.stroke();
      labelDefect(ctx, fx, slabTop - 12, "пустота");
    } else if (kind === "delamination") {
      ctx.fillStyle = "rgba(192,57,43,0.24)";
      ctx.strokeStyle = "#c0392b";
      ctx.lineWidth = 2;
      ctx.beginPath(); ctx.ellipse(fx, fy, 42, 9, 0, 0, Math.PI * 2); ctx.fill(); ctx.stroke();
      labelDefect(ctx, fx, slabTop - 12, "расслоение");
    } else if (kind === "coupling") {
      ctx.fillStyle = "#f6c343";
      ctx.fillRect(midX - 52, slabTop - 5, 104, 5);
      ctx.fillStyle = "#c0392b";
      ctx.font = "10.5px 'DejaVu Sans', system-ui, sans-serif";
      ctx.textAlign = "center";
      ctx.fillText("нет геля", midX, slabTop - 15);
      labelDefect(ctx, fx, slabTop - 12, "потеря контакта");
    } else if (kind === "thickness") {
      ctx.strokeStyle = "#c0392b";
      ctx.setLineDash([5, 4]);
      ctx.lineWidth = 1.5;
      ctx.strokeRect(slabLeft, slabTop - 8, slabW, slabH + 16);
      labelDefect(ctx, fx, slabTop - 16, "фактически толще");
    } else if (sc.id === "lossy-link") {
      ctx.fillStyle = C.muted;
      ctx.font = "10.5px 'DejaVu Sans', system-ui, sans-serif";
      ctx.textAlign = "center";
      ctx.fillText("8% UDP-пакетов потеряно", midX, slabTop + slabH / 2);
    } else {
      ctx.fillStyle = C.muted;
      ctx.font = "10.5px 'DejaVu Sans', system-ui, sans-serif";
      ctx.textAlign = "center";
      ctx.fillText("дефектов нет", midX, slabTop + slabH / 2);
    }
    ctx.restore();

    // Traveling tone-burst wavefronts.
    const period = 1500;
    const phase = ((now || 0) % period) / period;
    const travel = clamp(phase * 1.08, 0, 1);
    const waveY = slabTop + travel * slabH;
    for (let k = 0; k < 4; k++) {
      const yy = waveY - k * 11;
      if (yy < slabTop + 2) continue;
      const alpha = 0.85 * (1 - k * 0.2);
      ctx.strokeStyle = "rgba(31,111,235," + alpha.toFixed(3) + ")";
      ctx.lineWidth = k === 0 ? 2.2 : 1.4;
      ctx.beginPath();
      const visibleW = slabW * (0.55 + 0.35 * Math.min(1, travel * 2.2));
      const startX = midX - visibleW / 2;
      const endX = midX + visibleW / 2;
      for (let x = startX; x <= endX; x += 6) {
        const ripple = 3.2 * Math.sin((x - startX) / 18 + (now || 0) * 0.008);
        const y = yy + ripple;
        if (x === startX) ctx.moveTo(x, y); else ctx.lineTo(x, y);
      }
      ctx.stroke();
    }
    if (travel > 0.97) {
      ctx.strokeStyle = "rgba(23,134,75,0.8)";
      ctx.lineWidth = 2.5;
      ctx.beginPath();
      ctx.arc(midX, slabBottom + 5, 10 + (travel - 0.97) * 200, 0, Math.PI * 2);
      ctx.stroke();
    }

    // Dimensions and labels.
    ctx.fillStyle = C.ink;
    ctx.font = "11.5px 'DejaVu Sans', system-ui, sans-serif";
    ctx.textAlign = "left";
    ctx.textBaseline = "middle";
    const selData = state.selected ? cell(sc, state.selected[0], state.selected[1]) : null;
    const tofUs = selData ? selData[0] / 1000 : (sc.thickness_mm * 1e-3 / sc.reference_velocity_mps) * 1e6 + sc.delay_ns / 1000;
    ctx.fillText("L = " + sc.thickness_mm.toFixed(0) + " мм", 6, slabTop + 12);
    ctx.fillText("Vp = " + Math.round(sc.reference_velocity_mps) + " м/с", 6, slabTop + 28);
    ctx.fillText("TOF ≈ " + tofUs.toFixed(2) + " мкс", 6, slabTop + 44);
    if (selData) {
      const x = (state.selected[0] + 0.5) * sc.length_mm / sc.columns;
      const y = (state.selected[1] + 0.5) * sc.width_mm / sc.rows;
      ctx.textAlign = "center";
      ctx.fillStyle = C.muted;
      ctx.fillText("точка (" + x.toFixed(0) + "; " + y.toFixed(0) + ") мм", midX, h - 12);
    }
  }

  function labelDefect(ctx, x, y, text) {
    ctx.fillStyle = "#c0392b";
    ctx.font = "10.5px 'DejaVu Sans', system-ui, sans-serif";
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillText(text, x, y);
  }

  function drawAll() {
    drawMap();
    updatePointCard();
    drawAscan();
  }

  function selectCell(col, row) {
    state.selected = [col, row];
    drawAll();
  }

  function updatePlayButton() {
    const btn = $("play-btn");
    if (state.scanning) {
      btn.textContent = "⏸ Пауза";
      btn.classList.add("paused");
    } else {
      btn.textContent = "▶ Анимация сканирования";
      btn.classList.remove("paused");
    }
  }

  function resetToAll() {
    state.scanning = false;
    const sc = scenario();
    state.revealed = sc.columns * sc.rows;
    updatePlayButton();
    drawMap();
  }

  function startScan() {
    const sc = scenario();
    if (state.scanning) {
      state.scanning = false;
      updatePlayButton();
      drawMap();
      return;
    }
    state.revealed = 0;
    state.acc = 0;
    state.lastTs = performance.now();
    state.scanning = true;
    const order = scanOrder(sc);
    state.selected = order[0].slice();
    updatePlayButton();
    drawAll();
  }

  function scanTick(now) {
    if (!state.scanning) return;
    const sc = scenario();
    const dt = Math.min(0.1, (now - state.lastTs) / 1000);
    state.lastTs = now;
    state.acc += dt * state.speed;
    const order = scanOrder(sc);
    const total = sc.columns * sc.rows;
    let changed = false;
    while (state.acc >= 1 && state.revealed < total) {
      state.acc -= 1;
      state.revealed += 1;
      state.selected = order[state.revealed - 1].slice();
      changed = true;
    }
    if (changed) drawAll();
    if (state.revealed >= total) {
      state.scanning = false;
      updatePlayButton();
      drawMap();
      return;
    }
    requestAnimationFrame(scanTick);
  }

  function mapCellFromEvent(ev, sc) {
    const rect = canvasMap.getBoundingClientRect();
    const x = ev.clientX - rect.left;
    const y = ev.clientY - rect.top;
    const g = mapGeometry(sc, rect.width, rect.height);
    if (x < g.left || x > g.left + g.plotW || y < g.top || y > g.top + g.plotH) return null;
    const col = Math.floor((x - g.left) / g.cellW);
    const rowFromTop = Math.floor((y - g.top) / g.cellH);
    const row = sc.rows - 1 - rowFromTop;
    if (col < 0 || col >= sc.columns || row < 0 || row >= sc.rows) return null;
    return [col, row];
  }

  canvasMap.addEventListener("mousemove", (ev) => {
    const pos = mapCellFromEvent(ev, scenario());
    const changed = (pos && state.hover) ? (pos[0] !== state.hover[0] || pos[1] !== state.hover[1]) : (pos !== state.hover);
    if (changed) {
      state.hover = pos;
      drawMap();
    }
  });
  canvasMap.addEventListener("mouseleave", () => {
    if (state.hover) { state.hover = null; drawMap(); }
  });
  canvasMap.addEventListener("click", (ev) => {
    const pos = mapCellFromEvent(ev, scenario());
    if (!pos) return;
    if (state.scanning) {
      state.scanning = false;
      updatePlayButton();
    }
    const orderIdx = scanProgressIndex(scenario(), pos[0], pos[1]);
    const total = scenario().columns * scenario().rows;
    if (state.revealed < total) {
      state.revealed = Math.max(state.revealed, orderIdx + 1);
    }
    selectCell(pos[0], pos[1]);
  });

  $("play-btn").addEventListener("click", startScan);
  $("reset-btn").addEventListener("click", resetToAll);
  $("speed").addEventListener("input", (ev) => {
    state.speed = clamp(Number(ev.target.value) || 10, 1, 60);
    $("speed-label").textContent = state.speed + " т/с";
  });
  $("mode-group").querySelectorAll("button").forEach((btn) => {
    btn.addEventListener("click", () => {
      state.mode = btn.getAttribute("data-mode");
      $("mode-group").querySelectorAll("button").forEach((b) => b.classList.toggle("active", b === btn));
      drawMap();
    });
  });
  window.addEventListener("resize", () => drawAll());

  function sectionLoop(now) {
    drawSection(now);
    if (!document.hidden) requestAnimationFrame(sectionLoop);
  }

  renderHero();
  selectScenario(Math.max(0, scenarios.findIndex((sc) => sc.id === LAB.selected)));
  requestAnimationFrame(sectionLoop);
  if (state.scanning) requestAnimationFrame(scanTick);
})();
"##;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ultrasound::{find, run_scenario};

    #[test]
    fn ultrasound_lab_is_self_contained() {
        let scenario = find("crack").unwrap();
        let run = run_scenario(&scenario, 0x5eed_1234).unwrap();
        let html = render_us_lab_html(&[run]);
        assert!(html.starts_with("<!doctype html>"));
        assert!(html.contains("const US_LAB = {"));
        assert!(html.contains("\"id\":\"crack\""));
        assert!(html.contains("\"cells\":["));
        assert!(html.contains("requestAnimationFrame"));
        assert!(!html.contains("http://"));
        assert!(!html.contains("https://"));
    }
}
