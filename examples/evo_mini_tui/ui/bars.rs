//! Range bars: one bar per pixel over the full range of the mode.

use std::time::Instant;

use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style, Stylize},
    text::{Line, Span},
    widgets::{Block, Paragraph},
};
use teraranger_evo::{
    Reading,
    mini::{Config, MIN_RANGE_MM},
};

use super::{meters, pixel_color, pixel_label, scale};
use crate::{App, history::PixelStats};

/// Width of the label in front of each bar (`#1 `).
const LABEL_WIDTH: u16 = 4;

/// Width of the value text after each bar.
const VALUE_WIDTH: u16 = 30;

/// Returns the panel height in rows for `config`: borders, one row per pixel, scale.
pub fn height(config: Config) -> u16 {
    u16::try_from(config.pixel_mode.pixel_count())
        .unwrap_or(4)
        .saturating_add(3)
}

/// Draws the range bars.
pub fn draw(frame: &mut Frame, area: Rect, app: &App, now: Instant) {
    let config = app.config;
    let track_width = usize::from(area.width.saturating_sub(2 + LABEL_WIDTH + VALUE_WIDTH)).max(10);
    let latest = app.history.latest();
    let mut lines: Vec<Line> = (0..config.pixel_mode.pixel_count())
        .map(|index| {
            let reading = latest.and_then(|f| f.readings().get(index).copied());
            let stats = app.history.pixel_stats(index, now);
            let track = Track {
                width: track_width,
                max_mm: config.max_range_mm(),
            };
            bar_line(index, reading, stats, track)
        })
        .collect();
    lines.push(scale_line(track_width, config.max_range_mm()));

    let block = Block::bordered()
        .title(" Range: full scale of the mode · █ object · ▒ ±σ noise · ░ below minimum ");
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

/// Geometry of one bar.
#[derive(Clone, Copy)]
struct Track {
    /// Number of cells. At least 10, because `draw()` clamps it.
    width: usize,
    /// Distance at the last cell, in millimeters. Not zero.
    max_mm: u16,
}

impl Track {
    /// Returns the distance at the center of cell `cell`, in millimeters.
    fn mm_at(self, cell: usize) -> u16 {
        let mm = scale(cell, usize::from(self.max_mm), self.width.saturating_sub(1));
        u16::try_from(mm).unwrap_or(self.max_mm)
    }

    /// Returns the cell of the distance `mm`. Distances beyond the range use the last cell.
    fn cell_of(self, mm: u16) -> usize {
        scale(
            usize::from(mm.min(self.max_mm)),
            self.width.saturating_sub(1),
            usize::from(self.max_mm),
        )
    }
}

/// Returns the bar line of pixel `index`.
fn bar_line(
    index: usize,
    reading: Option<Reading>,
    stats: PixelStats,
    track: Track,
) -> Line<'static> {
    let color = pixel_color(index);
    let mut spans = vec![Span::styled(
        format!("{} ", pixel_label(index)),
        Style::new().fg(color).bold(),
    )];
    spans.extend(track_cells(reading, stats, track, color));
    spans.push(value_span(reading, stats));

    Line::from(spans)
}

/// Returns the cells of one track: background, noise band and object marker.
fn track_cells(
    reading: Option<Reading>,
    stats: PixelStats,
    track: Track,
    color: Color,
) -> Vec<Span<'static>> {
    let marker = match reading {
        Some(Reading::Distance(mm)) => Some((track.cell_of(mm), '█', color)),
        // The `▶` marker takes the last cell on purpose: `cell_of(max_mm)` maps there too.
        Some(Reading::TooFar) => Some((track.width.saturating_sub(1), '▶', Color::DarkGray)),
        Some(Reading::TooClose) => Some((0, '◀', Color::Red)),
        Some(Reading::Invalid) | None => None,
    };

    (0..track.width)
        .map(|cell| match marker {
            Some((at, symbol, fg)) if at == cell => {
                Span::styled(symbol.to_string(), Style::new().fg(fg))
            }
            _ => background_cell(track.mm_at(cell), stats, color),
        })
        .collect()
}

/// Returns a track cell without the marker.
fn background_cell(mm: u16, stats: PixelStats, color: Color) -> Span<'static> {
    let in_noise_band = stats
        .mean_mm
        .zip(stats.std_dev_mm)
        .is_some_and(|(mean, sigma)| (f64::from(mm) - mean).abs() <= sigma.max(1.0));
    if in_noise_band {
        return Span::styled("▒", Style::new().fg(color));
    }

    if mm < MIN_RANGE_MM {
        "░".dark_gray()
    } else {
        "·".dark_gray()
    }
}

/// Returns the value text after the bar: distance and noise, or the special state.
fn value_span(reading: Option<Reading>, stats: PixelStats) -> Span<'static> {
    let text = match reading {
        Some(Reading::Distance(mm)) => {
            let sigma = stats
                .std_dev_mm
                .map_or_else(|| "–".into(), |s| format!("{s:.1}"));
            format!(
                " {mm:>5} mm  σ {sigma:>4} mm  {}/{}",
                stats.valid, stats.frames
            )
        }
        Some(Reading::TooFar) => " beyond the range".into(),
        Some(Reading::TooClose) => " closer than the minimum".into(),
        Some(Reading::Invalid) => " no measurement".into(),
        None => " waiting for data".into(),
    };

    text.into()
}

/// Returns the scale line under the bars: 0, middle and maximum of the range.
fn scale_line(track_width: usize, max_mm: u16) -> Line<'static> {
    let mut cells = vec![' '; track_width];
    let labels = [
        (0, meters(0)),
        (track_width / 2, meters(max_mm / 2)),
        (track_width, meters(max_mm)),
    ];
    for (at, label) in labels {
        let start = at.saturating_sub(scale(label.chars().count(), at, track_width));
        for (cell, ch) in cells.iter_mut().skip(start).zip(label.chars()) {
            *cell = ch;
        }
    }

    let indent = " ".repeat(usize::from(LABEL_WIDTH));
    Line::from(format!("{indent}{}", cells.into_iter().collect::<String>())).dark_gray()
}
