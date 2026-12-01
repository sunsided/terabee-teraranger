//! History chart: distance of each pixel over the last seconds.

use std::time::Instant;

use ratatui::{
    Frame,
    layout::{Constraint, Rect},
    style::{Style, Stylize},
    symbols::Marker,
    widgets::{Axis, Block, Chart, Dataset, GraphType},
};

use super::{pixel_color, pixel_label};
use crate::{App, history::CHART_WINDOW};

/// Draws the history chart.
pub fn draw(frame: &mut Frame, area: Rect, app: &App, now: Instant) {
    let window_s = CHART_WINDOW.as_secs_f64();
    let max_m = f64::from(app.config.max_range_mm()) / 1000.0;
    let series: Vec<Vec<(f64, f64)>> = (0..app.config.pixel_mode.pixel_count())
        .map(|index| app.history.series(index, now))
        .collect();
    let datasets = series
        .iter()
        .enumerate()
        .map(|(index, points)| {
            Dataset::default()
                .name(pixel_label(index))
                .marker(Marker::Braille)
                .graph_type(GraphType::Line)
                .style(Style::new().fg(pixel_color(index)))
                .data(points)
        })
        .collect();

    let x_axis = Axis::default()
        .bounds([-window_s, 0.0])
        .labels([
            format!("-{window_s:.0} s"),
            format!("-{:.0} s", window_s / 2.0),
            "now".into(),
        ])
        .dark_gray();
    let y_axis = Axis::default()
        .bounds([0.0, max_m])
        .labels([
            "0 m".into(),
            format!("{:.2} m", max_m / 2.0),
            format!("{max_m:.2} m"),
        ])
        .dark_gray();
    let chart = Chart::new(datasets)
        .block(Block::bordered().title(" When: distance history "))
        .x_axis(x_axis)
        .y_axis(y_axis)
        .hidden_legend_constraints((Constraint::Ratio(1, 2), Constraint::Ratio(1, 2)));

    frame.render_widget(chart, area);
}
