//! Self-contained HTML and SVG reports for ultrasonic UPV scans.

use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::Path;

use crate::classify::Condition;
use crate::ultrasound::{UsScan, UsScanAnalysis};

/// Ground truth shown next to the prediction in digital-twin reports.
#[derive(Clone, Debug)]
pub struct UsGroundTruth {
    pub condition: String,
    pub description: String,
    pub notes: Vec<String>,
}

/// A single A-scan trace shown in a report.
#[derive(Clone, Debug)]
pub struct UsAScan {
    pub sample_rate_hz: f64,
    pub samples: Vec<f64>,
    pub picked_arrival_s: Option<f64>,
    pub true_arrival_s: Option<f64>,
    pub point_label: String,
}

/// Everything needed to render one UPV report.
#[derive(Clone, Debug)]
pub struct UsReportData {
    pub title: String,
    pub subtitle: String,
    pub generated_at: String,
    pub scenario: Option<String>,
    pub notes: Vec<String>,
    pub scan: UsScan,
    pub analysis: UsScanAnalysis,
    pub ground_truth: Option<UsGroundTruth>,
    pub ascan: Option<UsAScan>,
}

/// One row of the multi-scenario UPV validation index.
#[derive(Clone, Debug)]
pub struct UsSuiteEntry {
    pub title: String,
    pub scenario: String,
    pub expected: String,
    pub predicted: String,
    pub score: f64,
    pub mean_velocity_mps: f64,
    pub valid_points: usize,
    pub missing_points: usize,
    pub report_path: String,
}

const CSS: &str = r##"
:root {
  --ink: #17212b; --muted: #5d6b7a; --line: #dbe2ea; --bg: #f4f6f9;
  --card: #ffffff; --accent: #1f6feb; --healthy: #17864b; --suspect: #b7791f;
  --defect: #c0392b; --unknown: #6b7280;
}
* { box-sizing: border-box; }
body { margin: 0; background: var(--bg); color: var(--ink);
  font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, Helvetica, Arial, sans-serif;
  line-height: 1.5; }
header { background: linear-gradient(135deg, #10243f 0%, #1f4f7a 100%); color: #fff;
  padding: 34px 24px 30px; }
header .inner, main, footer .inner { max-width: 1180px; margin: 0 auto; }
header h1 { margin: 0 0 6px; font-size: 28px; letter-spacing: -0.02em; }
header p { margin: 0; color: #c9d8e8; max-width: 900px; }
header .meta { margin-top: 14px; font-size: 13px; color: #9fb6cd; }
main { padding: 24px; }
section { margin: 0 0 22px; }
.card { background: var(--card); border: 1px solid var(--line); border-radius: 14px;
  padding: 20px; box-shadow: 0 1px 2px rgba(16, 36, 63, 0.04); }
h2 { font-size: 18px; margin: 0 0 14px; letter-spacing: -0.01em; }
h3 { font-size: 15px; margin: 18px 0 8px; }
p { margin: 0 0 10px; }
.muted { color: var(--muted); }
.small { font-size: 13px; }
.hero { display: grid; grid-template-columns: 1.1fr 1.4fr; gap: 20px; }
@media (max-width: 900px) { .hero { grid-template-columns: 1fr; } }
.badge { display: inline-block; padding: 5px 11px; border-radius: 999px; color: #fff;
  font-weight: 700; font-size: 13px; letter-spacing: 0.04em; }
.badge.healthy { background: var(--healthy); }
.badge.suspect { background: var(--suspect); }
.badge.defect { background: var(--defect); }
.badge.unknown { background: var(--unknown); }
.score-line { display: flex; align-items: baseline; gap: 10px; margin-top: 10px; }
.score-line .value { font-size: 34px; font-weight: 750; letter-spacing: -0.03em; }
.cards { display: grid; grid-template-columns: repeat(auto-fit, minmax(165px, 1fr)); gap: 14px; }
.metric { background: var(--card); border: 1px solid var(--line); border-radius: 12px;
  padding: 14px 16px; }
.metric .label { color: var(--muted); font-size: 12px; text-transform: uppercase;
  letter-spacing: 0.06em; }
.metric .value { font-size: 22px; font-weight: 700; margin-top: 3px; }
.metric .unit { font-size: 13px; color: var(--muted); font-weight: 500; }
table { width: 100%; border-collapse: collapse; font-size: 14px; }
th, td { text-align: left; padding: 8px 10px; border-bottom: 1px solid var(--line); }
th { color: var(--muted); font-size: 12px; text-transform: uppercase; letter-spacing: 0.05em; }
tr:last-child td { border-bottom: 0; }
td.num, th.num { text-align: right; font-variant-numeric: tabular-nums; }
.flag-list { margin: 0; padding-left: 20px; }
.flag-list li { margin: 4px 0; }
.warning { color: #8a5a00; background: #fff8e6; border: 1px solid #f0dca8; padding: 10px 12px;
  border-radius: 10px; margin: 8px 0; }
.ok { color: #146c43; background: #eaf7ef; border: 1px solid #bfe6cc; padding: 10px 12px;
  border-radius: 10px; }
.chart { width: 100%; height: auto; display: block; }
.axis { stroke: #9aa8b6; stroke-width: 1; }
.axis-label { fill: #5d6b7a; font-size: 12px; }
.chart-title { fill: #17212b; font-size: 14px; font-weight: 600; }
.scan-cell { stroke: #ffffff; stroke-width: 1; }
.marker { stroke: #10243f; stroke-width: 2; fill: none; }
footer { padding: 0 24px 28px; color: var(--muted); font-size: 12px; }
"##;

fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

fn condition_class(condition: Condition) -> &'static str {
    condition.css_class()
}

fn score_color(score: f64) -> (u8, u8, u8) {
    let t = (score / 70.0).clamp(0.0, 1.0);
    if t < 0.5 {
        let u = t / 0.5;
        (
            (47.0 + (224.0 - 47.0) * u) as u8,
            (158.0 + (169.0 - 158.0) * u) as u8,
            (107.0 + (42.0 - 107.0) * u) as u8,
        )
    } else {
        let u = (t - 0.5) / 0.5;
        (
            (224.0 + (192.0 - 224.0) * u) as u8,
            (169.0 + (57.0 - 169.0) * u) as u8,
            (42.0 + (43.0 - 42.0) * u) as u8,
        )
    }
}

fn scan_map_svg(scan: &UsScan, analysis: &UsScanAnalysis) -> String {
    let map_w = 640.0_f64;
    let map_h = (map_w * scan.width_mm / scan.length_mm.max(1.0)).clamp(220.0, 520.0);
    let left = 56.0_f64;
    let top = 34.0_f64;
    let cell_w = map_w / scan.columns.max(1) as f64;
    let cell_h = map_h / scan.rows.max(1) as f64;
    let total_w = left + map_w + 130.0;
    let total_h = top + map_h + 44.0;
    let mut svg = String::new();
    write!(
        svg,
        "<svg class=\"chart\" viewBox=\"0 0 {total_w:.0} {total_h:.0}\" xmlns=\"http://www.w3.org/2000/svg\" role=\"img\" aria-label=\"Карта сканирования\">"
    )
    .unwrap();
    write!(
        svg,
        "<text class=\"chart-title\" x=\"{left:.0}\" y=\"20\">Карта сканирования: балл аномалии</text>"
    )
    .unwrap();
    for row in 0..scan.rows {
        for column in 0..scan.columns {
            let x = left + column as f64 * cell_w;
            // Row 0 is at y = 0, which is the bottom of the plot.
            let y = top + map_h - (row as f64 + 1.0) * cell_h;
            let assessment = analysis.point(column, row);
            let (fill, title) = match (scan.point(column, row), assessment) {
                (Some(point), Some(entry)) => {
                    let (r, g, b) = score_color(entry.score);
                    let title = format!(
                        "({:.0}; {:.0}) мм: V={:.0} м/с, dV={:+.1}%, dA={:+.1} дБ, балл {:.1} ({})",
                        point.x_mm,
                        point.y_mm,
                        entry.velocity_mps,
                        -entry.velocity_drop_pct,
                        -entry.amplitude_drop_db,
                        entry.score,
                        entry.condition.label()
                    );
                    (format!("rgb({r},{g},{b})"), title)
                }
                _ => {
                    let (cx, cy) = scan.cell_center(column, row);
                    (
                        "#d7dde4".to_string(),
                        format!("({cx:.0}; {cy:.0}) мм: нет данных"),
                    )
                }
            };
            write!(
                svg,
                "<rect class=\"scan-cell\" x=\"{x:.1}\" y=\"{y:.1}\" width=\"{cell_w:.1}\" height=\"{cell_h:.1}\" fill=\"{fill}\"><title>{}</title></rect>",
                escape(&title)
            )
            .unwrap();
        }
    }
    if let Some((column, row)) = analysis.assessment.worst_point {
        let cx = left + (column as f64 + 0.5) * cell_w;
        let cy = top + map_h - (row as f64 + 0.5) * cell_h;
        write!(
            svg,
            "<circle class=\"marker\" cx=\"{cx:.1}\" cy=\"{cy:.1}\" r=\"{:.1}\" />",
            (cell_w.min(cell_h) * 0.30).max(5.0)
        )
        .unwrap();
    }
    // Axes.
    write!(
        svg,
        "<line class=\"axis\" x1=\"{left:.0}\" y1=\"{:.0}\" x2=\"{left:.0}\" y2=\"{top:.0}\" />",
        top + map_h
    )
    .unwrap();
    write!(
        svg,
        "<line class=\"axis\" x1=\"{left:.0}\" y1=\"{:.0}\" x2=\"{:.0}\" y2=\"{:.0}\" />",
        top + map_h,
        left + map_w,
        top + map_h
    )
    .unwrap();
    write!(
        svg,
        "<text class=\"axis-label\" x=\"{:.1}\" y=\"{:.0}\">0</text>",
        left,
        top + map_h + 18.0
    )
    .unwrap();
    write!(
        svg,
        "<text class=\"axis-label\" x=\"{:.1}\" y=\"{:.0}\" text-anchor=\"end\">x, мм ({:.0})</text>",
        left + map_w,
        top + map_h + 18.0,
        scan.length_mm
    )
    .unwrap();
    write!(
        svg,
        "<text class=\"axis-label\" x=\"14\" y=\"{top:.0}\" text-anchor=\"middle\" transform=\"rotate(-90 14 {top:.0})\">y, мм</text>"
    )
    .unwrap();
    for tick in 0..=4 {
        let value = scan.width_mm * tick as f64 / 4.0;
        let y = top + map_h - tick as f64 / 4.0 * map_h;
        write!(
            svg,
            "<text class=\"axis-label\" x=\"{:.0}\" y=\"{:.1}\" text-anchor=\"end\">{value:.0}</text>",
            left - 8.0,
            y + 4.0
        )
        .unwrap();
    }
    // Colour legend.
    let legend_x = left + map_w + 28.0;
    let legend_h = 180.0_f64;
    for step in 0..=36 {
        let t = step as f64 / 36.0;
        let score = t * 70.0;
        let (r, g, b) = score_color(score);
        let y = top + (1.0 - t) * legend_h;
        write!(
            svg,
            "<rect x=\"{legend_x:.0}\" y=\"{y:.1}\" width=\"18\" height=\"{:.1}\" fill=\"rgb({r},{g},{b})\" />",
            legend_h / 36.0 + 0.5
        )
        .unwrap();
    }
    for (score, label) in [
        (0.0, "0 — норма"),
        (30.0, "30 — порог"),
        (55.0, "55 — дефект"),
        (70.0, "70+"),
    ] {
        let y = top + (1.0 - score / 70.0) * legend_h;
        write!(
            svg,
            "<text class=\"axis-label\" x=\"{:.0}\" y=\"{:.1}\">{label}</text>",
            legend_x + 24.0,
            y + 4.0
        )
        .unwrap();
    }
    svg.push_str("</svg>");
    svg
}

fn ascan_svg(ascan: &UsAScan) -> String {
    let width = 720.0_f64;
    let height = 250.0_f64;
    let left = 56.0_f64;
    let top = 30.0_f64;
    let plot_w = width - left - 24.0;
    let plot_h = height - top - 42.0;
    let duration_s = ascan.samples.len() as f64 / ascan.sample_rate_hz.max(1.0);
    let max_abs = ascan
        .samples
        .iter()
        .map(|value| value.abs())
        .fold(1.0e-6_f64, f64::max);
    let mut svg = String::new();
    write!(
        svg,
        "<svg class=\"chart\" viewBox=\"0 0 {width:.0} {height:.0}\" xmlns=\"http://www.w3.org/2000/svg\" role=\"img\" aria-label=\"A-скан\">"
    )
    .unwrap();
    write!(
        svg,
        "<text class=\"chart-title\" x=\"{left:.0}\" y=\"20\">A-скан: {}</text>",
        escape(&ascan.point_label)
    )
    .unwrap();
    // Grid and waveform.
    for tick in 0..=4 {
        let y = top + tick as f64 / 4.0 * plot_h;
        write!(
            svg,
            "<line x1=\"{left:.0}\" y1=\"{y:.1}\" x2=\"{:.0}\" y2=\"{y:.1}\" stroke=\"#e6ebf1\" />",
            left + plot_w
        )
        .unwrap();
    }
    write!(
        svg,
        "<line class=\"axis\" x1=\"{left:.0}\" y1=\"{:.0}\" x2=\"{left:.0}\" y2=\"{top:.0}\" />",
        top + plot_h
    )
    .unwrap();
    write!(
        svg,
        "<line class=\"axis\" x1=\"{left:.0}\" y1=\"{:.0}\" x2=\"{:.0}\" y2=\"{:.0}\" />",
        top + plot_h,
        left + plot_w,
        top + plot_h
    )
    .unwrap();
    let mid_y = top + plot_h / 2.0;
    let amplitude_scale = plot_h * 0.42 / max_abs;
    let mut points = String::new();
    let step = (ascan.samples.len() / 700).max(1);
    for (index, sample) in ascan.samples.iter().enumerate().step_by(step) {
        let t = index as f64 / ascan.sample_rate_hz;
        let x = left + t / duration_s * plot_w;
        let y = mid_y - sample * amplitude_scale;
        write!(points, "{x:.1},{y:.1} ").unwrap();
    }
    write!(
        svg,
        "<polyline points=\"{}\" fill=\"none\" stroke=\"#1f6feb\" stroke-width=\"1.2\" />",
        points.trim()
    )
    .unwrap();
    let marker = |time_s: f64, color: &str, label: &str, dash: &str| {
        let x = left + (time_s / duration_s).clamp(0.0, 1.0) * plot_w;
        format!(
            "<line x1=\"{x:.1}\" y1=\"{top:.0}\" x2=\"{x:.1}\" y2=\"{:.0}\" stroke=\"{color}\" stroke-width=\"1.4\" stroke-dasharray=\"{dash}\" /><text x=\"{:.1}\" y=\"{:.0}\" fill=\"{color}\" font-size=\"11\">{label}</text>",
            top + plot_h,
            x + 4.0,
            top + 12.0
        )
    };
    if let Some(true_s) = ascan.true_arrival_s {
        svg.push_str(&marker(
            true_s,
            "#c0392b",
            &format!("истинный приход {:.1} мкс", true_s * 1e6),
            "3 3",
        ));
    }
    if let Some(picked_s) = ascan.picked_arrival_s {
        svg.push_str(&marker(
            picked_s,
            "#10243f",
            &format!("детектор {:.1} мкс", picked_s * 1e6),
            "6 3",
        ));
    }
    write!(
        svg,
        "<text class=\"axis-label\" x=\"{left:.0}\" y=\"{:.0}\">0</text>",
        height - 12.0
    )
    .unwrap();
    write!(
        svg,
        "<text class=\"axis-label\" x=\"{:.0}\" y=\"{:.0}\" text-anchor=\"end\">время, мкс ({:.0})</text>",
        left + plot_w,
        height - 12.0,
        duration_s * 1e6
    )
    .unwrap();
    svg.push_str("</svg>");
    svg
}

fn flag_list(flags: &[String]) -> String {
    if flags.is_empty() {
        return "<p class=\"muted\">Патологических признаков не обнаружено.</p>".to_string();
    }
    let mut out = String::from("<ul class=\"flag-list\">");
    for flag in flags {
        write!(out, "<li>{}</li>", escape(flag)).unwrap();
    }
    out.push_str("</ul>");
    out
}

/// Render a complete standalone UPV report.
pub fn render_us_report_html(data: &UsReportData) -> String {
    let analysis = &data.analysis;
    let assessment = &analysis.assessment;
    let mut html = String::new();
    html.push_str("<!doctype html><html lang=\"ru\"><head><meta charset=\"utf-8\">");
    html.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">");
    write!(html, "<title>{}</title>", escape(&data.title)).unwrap();
    write!(html, "<style>{CSS}</style></head><body>").unwrap();
    html.push_str("<header><div class=\"inner\">");
    write!(html, "<h1>{}</h1>", escape(&data.title)).unwrap();
    write!(html, "<p>{}</p>", escape(&data.subtitle)).unwrap();
    write!(
        html,
        "<div class=\"meta\">Сформировано: {} · ультразвуковой контроль сквозным прозвучиванием (UPV)",
        escape(&data.generated_at)
    )
    .unwrap();
    if let Some(scenario) = &data.scenario {
        write!(html, " · сценарий: {}", escape(scenario)).unwrap();
    }
    html.push_str("</div></div></header><main>");

    // Verdict + map.
    html.push_str("<section class=\"hero\">");
    html.push_str("<div class=\"card\"><h2>Заключение</h2>");
    write!(
        html,
        "<span class=\"badge {}\">{}</span>",
        condition_class(assessment.condition),
        assessment.condition.label()
    )
    .unwrap();
    write!(
        html,
        "<div class=\"score-line\"><span class=\"value\">{:.1}</span><span class=\"muted\">балл аномалии (0–100)</span></div>",
        assessment.anomaly_score
    )
    .unwrap();
    write!(
        html,
        "<p class=\"small muted\">Уверенность: {:.0}% · эталон: {} · V<sub>эт</sub> = {:.0} м/с</p>",
        assessment.confidence * 100.0,
        escape(&analysis.reference.name),
        analysis.reference.velocity_mps
    )
    .unwrap();
    html.push_str("<h3>Признаки</h3>");
    html.push_str(&flag_list(&assessment.flags));
    if let Some(truth) = &data.ground_truth {
        html.push_str("<h3>Истина цифрового двойника</h3>");
        write!(
            html,
            "<p class=\"small\"><b>Ожидается:</b> {} — {}</p>",
            escape(&truth.condition),
            escape(&truth.description)
        )
        .unwrap();
        if !truth.notes.is_empty() {
            html.push_str("<ul class=\"flag-list small\">");
            for note in &truth.notes {
                write!(html, "<li>{}</li>", escape(note)).unwrap();
            }
            html.push_str("</ul>");
        }
    }
    html.push_str("</div>");
    write!(
        html,
        "<div class=\"card\"><h2>Карта сканирования</h2>{}</div>",
        scan_map_svg(&data.scan, analysis)
    )
    .unwrap();
    html.push_str("</section>");

    // Metric cards.
    html.push_str("<section class=\"cards\">");
    let card = |label: &str, value: &str, unit: &str| {
        format!(
            "<div class=\"metric\"><div class=\"label\">{label}</div><div class=\"value\">{value} <span class=\"unit\">{unit}</span></div></div>"
        )
    };
    html.push_str(&card(
        "Средняя скорость",
        &format!("{:.0}", assessment.mean_velocity_mps),
        "м/с",
    ));
    html.push_str(&card(
        "Минимальная скорость",
        &format!("{:.0}", assessment.min_velocity_mps),
        "м/с",
    ));
    html.push_str(&card(
        "Среднее снижение амплитуды",
        &format!("{:+.1}", -assessment.mean_amplitude_drop_db),
        "дБ",
    ));
    html.push_str(&card(
        "Точек достоверно",
        &format!("{} / {}", assessment.valid_points, data.scan.total_cells()),
        "",
    ));
    html.push_str(&card(
        "Средняя амплитуда",
        &format!("{:.3}", assessment.mean_amplitude),
        "отн.",
    ));
    html.push_str(&card(
        "Макс. потеря амплитуды",
        &format!("{:.1}", assessment.max_amplitude_drop_db),
        "дБ",
    ));
    html.push_str("</section>");

    // A-scan.
    if let Some(ascan) = &data.ascan {
        write!(
            html,
            "<section class=\"card\"><h2>A-скан (форма сигнала приёмника)</h2>{}</section>",
            ascan_svg(ascan)
        )
        .unwrap();
    }

    // Notes.
    if !data.notes.is_empty() {
        html.push_str("<section class=\"card\"><h2>Примечания</h2><ul class=\"flag-list\">");
        for note in &data.notes {
            write!(html, "<li>{}</li>", escape(note)).unwrap();
        }
        html.push_str("</ul></section>");
    }

    // Points table (worst first).
    let mut entries: Vec<(usize, usize, &crate::ultrasound::UsPointAssessment)> =
        analysis.iter().collect();
    entries.sort_by(|a, b| {
        b.2.score
            .partial_cmp(&a.2.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    html.push_str("<section class=\"card\"><h2>Точки сканирования (худшие 12)</h2>");
    html.push_str("<table><thead><tr><th>X, мм</th><th>Y, мм</th><th class=\"num\">V, м/с</th><th class=\"num\">ΔV, %</th><th class=\"num\">ΔA, дБ</th><th class=\"num\">Балл</th><th>Статус</th></tr></thead><tbody>");
    for (column, row, entry) in entries.into_iter().take(12) {
        let (x, y) = data.scan.cell_center(column, row);
        write!(
            html,
            "<tr><td>{x:.1}</td><td>{y:.1}</td><td class=\"num\">{:.0}</td><td class=\"num\">{:+.1}</td><td class=\"num\">{:+.1}</td><td class=\"num\">{:.1}</td><td><span class=\"badge {}\">{}</span></td></tr>",
            entry.velocity_mps,
            -entry.velocity_drop_pct,
            -entry.amplitude_drop_db,
            entry.score,
            condition_class(entry.condition),
            entry.condition.label()
        )
        .unwrap();
    }
    html.push_str("</tbody></table></section>");

    // Reference.
    let reference = &analysis.reference;
    html.push_str("<section class=\"card\"><h2>Эталон здоровой плиты</h2><table><tbody>");
    write!(
        html,
        "<tr><td>Имя</td><td>{}</td></tr><tr><td>Материал</td><td>{}</td></tr><tr><td>Номинальный путь</td><td>{:.1} мм</td></tr><tr><td>Скорость V<sub>p</sub></td><td>{:.0} ± {:.0} м/с</td></tr><tr><td>Амплитуда</td><td>{:.3} ± {:.4}</td></tr><tr><td>Частота</td><td>{:.0} кГц</td></tr><tr><td>Точек в эталоне</td><td>{}</td></tr></tbody></table></section>",
        escape(&reference.name),
        escape(&reference.material),
        reference.nominal_path_mm,
        reference.velocity_mps,
        reference.velocity_spread_mps,
        reference.amplitude,
        reference.amplitude_spread,
        reference.tx_freq_hz / 1000.0,
        reference.points
    )
    .unwrap();

    html.push_str("</main><footer><div class=\"inner\">Учебный/исследовательский инструмент. Не является сертифицированным средством неразрушающего контроля и не должен использоваться как единственное основание для приёмки конструкций.</div></footer></body></html>");
    html
}

/// Render the multi-scenario validation index for UPV.
pub fn render_us_suite_html(title: &str, entries: &[UsSuiteEntry], matched: usize) -> String {
    let mut html = String::new();
    html.push_str("<!doctype html><html lang=\"ru\"><head><meta charset=\"utf-8\">");
    html.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">");
    write!(html, "<title>{}</title>", escape(title)).unwrap();
    write!(html, "<style>{CSS}</style></head><body>").unwrap();
    write!(
        html,
        "<header><div class=\"inner\"><h1>{}</h1><p>Цифровой двойник ультразвукового контроля: {} из {} сценариев распознаны верно. <a href=\"us-lab.html\" style=\"color:#fff;font-weight:700\">Интерактивная УЗ-лаборатория →</a> · <a href=\"us-lab3d.html\" style=\"color:#fff;font-weight:700\">3D-лаборатория →</a></p></div></header><main><section class=\"card\"><table><thead><tr><th>Сценарий</th><th>Название</th><th>Ожидается</th><th>Получено</th><th class=\"num\">Балл</th><th class=\"num\">V ср., м/с</th><th class=\"num\">Точек</th><th>Отчёт</th></tr></thead><tbody>",
        escape(title),
        matched,
        entries.len()
    )
    .unwrap();
    for entry in entries {
        let ok = entry.expected.eq_ignore_ascii_case(&entry.predicted);
        write!(
            html,
            "<tr><td><code>{}</code></td><td>{}</td><td>{}</td><td><span class=\"badge {}\">{}</span> {}</td><td class=\"num\">{:.1}</td><td class=\"num\">{:.0}</td><td class=\"num\">{}/{}</td><td><a href=\"{}\">report.html</a></td></tr>",
            escape(&entry.scenario),
            escape(&entry.title),
            escape(&entry.expected),
            condition_class(parse_condition(&entry.predicted)),
            escape(&entry.predicted),
            if ok { "✓" } else { "✗" },
            entry.score,
            entry.mean_velocity_mps,
            entry.valid_points,
            entry.valid_points + entry.missing_points,
            escape(&entry.report_path)
        )
        .unwrap();
    }
    html.push_str("</tbody></table></section></main></body></html>");
    html
}

fn parse_condition(label: &str) -> Condition {
    match label.to_ascii_uppercase().as_str() {
        "HEALTHY" => Condition::Healthy,
        "SUSPECT" => Condition::Suspect,
        "DEFECT" => Condition::Defect,
        _ => Condition::Unknown,
    }
}

/// Write the scan table as CSV.
pub fn write_us_scan_csv(path: &Path, scan: &UsScan, analysis: &UsScanAnalysis) -> io::Result<()> {
    let mut out = String::new();
    out.push_str("column,row,x_mm,y_mm,tof_ns,path_mm,velocity_mps,velocity_drop_pct,amplitude,amplitude_drop_db,score,condition\n");
    for row in 0..scan.rows {
        for column in 0..scan.columns {
            if let (Some(point), Some(entry)) =
                (scan.point(column, row), analysis.point(column, row))
            {
                writeln!(
                    out,
                    "{column},{row},{:.3},{:.3},{:.1},{:.3},{:.3},{:.3},{:.5},{:.3},{:.2},{}",
                    point.x_mm,
                    point.y_mm,
                    point.tof_ns,
                    point.path_mm,
                    entry.velocity_mps,
                    entry.velocity_drop_pct,
                    point.amplitude,
                    entry.amplitude_drop_db,
                    entry.score,
                    entry.condition.label()
                )
                .unwrap();
            }
        }
    }
    fs::write(path, out)
}
