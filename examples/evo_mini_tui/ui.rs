//! Screen layout and the panels that do not need their own module.

mod bars;
mod chart;
mod map;

use std::time::Instant;

use ratatui::{
    Frame,
    layout::{Constraint, Layout},
    style::{Color, Style, Stylize},
    text::{Line, Span},
    widgets::{Block, Paragraph},
};
use teraranger_evo::mini::{Config, FIELD_OF_VIEW_DEG, MIN_RANGE_MM, PixelMode, RangeMode};

use crate::App;

/// Line color of each pixel in the bars, the map labels and the chart.
const PIXEL_COLORS: [Color; 4] = [Color::Cyan, Color::Magenta, Color::Yellow, Color::Green];

/// Width of the pixel map panel in columns.
const MAP_WIDTH: u16 = 36;

/// Height of the info panel in rows, borders included.
const INFO_HEIGHT: u16 = 7;

/// Draws the full screen.
pub fn draw(frame: &mut Frame, app: &App, now: Instant) {
    let [title, bars, middle, info] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(bars::height(app.config)),
        Constraint::Min(8),
        Constraint::Length(INFO_HEIGHT),
    ])
    .areas(frame.area());
    let [map, chart] =
        Layout::horizontal([Constraint::Length(MAP_WIDTH), Constraint::Min(20)]).areas(middle);

    frame.render_widget(title_line(app), title);
    bars::draw(frame, bars, app, now);
    map::draw(frame, map, app);
    chart::draw(frame, chart, app, now);
    frame.render_widget(info_panel(app, now), info);
}

/// Returns the label of pixel `index` (zero-based) as the sensor manual names it: `#1`, `#2`, ...
fn pixel_label(index: usize) -> String {
    format!("#{}", index.saturating_add(1))
}

/// Returns `value * numerator / denominator`, saturating, or 0 for a zero denominator.
fn scale(value: usize, numerator: usize, denominator: usize) -> usize {
    value
        .saturating_mul(numerator)
        .checked_div(denominator)
        .unwrap_or(0)
}

/// Returns the color of pixel `index`.
fn pixel_color(index: usize) -> Color {
    PIXEL_COLORS.get(index).copied().unwrap_or(Color::White)
}

/// Returns a short name of the settings, for example `2 px · long range`.
fn mode_name(config: Config) -> String {
    let pixels = match config.pixel_mode {
        PixelMode::Single => "1 px",
        PixelMode::Dual => "2 px",
        PixelMode::Quad => "4 px (2x2)",
    };
    let range = match config.range_mode {
        RangeMode::Short => "short range",
        RangeMode::Long => "long range",
    };

    format!("{pixels} · {range}")
}

/// Formats millimeters as meters with 2 decimals.
fn meters(mm: u16) -> String {
    format!("{:.2} m", f64::from(mm) / 1000.0)
}

/// Returns the title line.
fn title_line(app: &App) -> Line<'static> {
    Line::from(format!(" TeraRanger Evo Mini · {} ", app.port))
        .bold()
        .centered()
}

/// Returns the info panel: mode specification, field of view, keys and errors.
fn info_panel(app: &App, now: Instant) -> Paragraph<'static> {
    let mut lines = std::vec![mode_line(app, now), view_line(app)];
    lines.push(Line::from(
        "Noise σ: standard deviation over the last 2 s. Compare it with the accuracy above."
            .dark_gray(),
    ));
    lines.push(Line::from(vec![
        "Keys  ".bold(),
        "p".bold().cyan(),
        " pixel mode   ".into(),
        "r".bold().cyan(),
        " range mode   ".into(),
        "c".bold().cyan(),
        " clear   ".into(),
        "q".bold().cyan(),
        " quit".into(),
    ]));
    if let Some(error) = &app.last_error {
        lines.push(Line::from(format!("Last error: {error}")).red());
    }

    Paragraph::new(lines).block(Block::bordered().title(" Sensor "))
}

/// Returns the line with the mode, its specification and the measured frame rate.
fn mode_line(app: &App, now: Instant) -> Line<'static> {
    let config = app.config;
    let measured = app
        .history
        .frame_rate(now)
        .map_or_else(|| "–".into(), |rate| format!("{rate:.1} Hz"));
    let mut spans = vec![
        "Mode  ".bold(),
        Span::styled(mode_name(config), Style::new().cyan()),
        format!(
            "   spec: {} – {}, ±{:.1} cm, {} Hz   measured: ",
            meters(MIN_RANGE_MM),
            meters(config.max_range_mm()),
            f64::from(config.accuracy_mm()) / 10.0,
            config.update_rate_hz(),
        )
        .into(),
        measured.bold(),
    ];
    if let Some(pending) = app.pending {
        spans.push(format!("   switching to {} …", mode_name(pending)).yellow());
    }

    Line::from(spans)
}

/// Returns the line that explains the field of view at the nearest measured distance.
fn view_line(app: &App) -> Line<'static> {
    let nearest = app.history.latest().and_then(|frame| {
        frame
            .readings()
            .iter()
            .filter_map(|r| r.millimeters())
            .min()
    });
    let text = nearest.map_or_else(
        || format!("{FIELD_OF_VIEW_DEG}° field of view. Waiting for a distance."),
        |mm| {
            let side_cm = footprint_mm(mm) / 10.0;
            let split = match app.config.pixel_mode.pixel_count() {
                1 => String::new(),
                n => format!(", split into {n} pixels"),
            };
            format!(
                "{FIELD_OF_VIEW_DEG}° field of view: at {} the sensor sees about {side_cm:.0} × {side_cm:.0} cm{split}",
                meters(mm),
            )
        },
    );

    Line::from(vec!["View  ".bold(), text.into()])
}

/// Returns the side length of the square that the field of view covers at `mm`, in mm.
fn footprint_mm(mm: u16) -> f64 {
    2.0 * f64::from(mm) * (f64::from(FIELD_OF_VIEW_DEG) / 2.0).to_radians().tan()
}
