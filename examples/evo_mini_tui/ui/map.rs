//! Pixel map: the pixels in their spatial layout, colored by distance.

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Style, Stylize},
    text::Line,
    widgets::{Block, Paragraph},
};
use teraranger_evo::{Reading, mini::PixelMode};

use super::{pixel_color, pixel_label};
use crate::App;

/// Color for the nearest distance.
const NEAR: (i32, i32, i32) = (230, 70, 50);

/// Color in the middle of the range.
const MIDDLE: (i32, i32, i32) = (230, 200, 60);

/// Color for the maximum distance.
const FAR: (i32, i32, i32) = (50, 110, 230);

/// Draws the pixel map.
pub fn draw(frame: &mut Frame, area: Rect, app: &App) {
    let block = Block::bordered().title(" Where · red near, blue far ");
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let max_mm = app.config.max_range_mm();
    let latest = app.history.latest();
    for (index, cell) in cells(app.config.pixel_mode, inner).into_iter().enumerate() {
        let reading = latest.and_then(|f| f.readings().get(index).copied());
        draw_cell(frame, cell, index, reading, max_mm);
    }
}

/// Splits `area` into the pixel cells of `mode`, in sensor output order.
///
/// The layout is the view from behind the sensor (Evo Mini user manual, figure 15).
fn cells(mode: PixelMode, area: Rect) -> Vec<Rect> {
    let halves = |r: Rect| -> [Rect; 2] { Layout::horizontal([Constraint::Fill(1); 2]).areas(r) };
    match mode {
        PixelMode::Single => vec![area],
        PixelMode::Dual => halves(area).to_vec(),
        PixelMode::Quad => {
            let [top, bottom]: [Rect; 2] = Layout::vertical([Constraint::Fill(1); 2]).areas(area);
            [halves(top), halves(bottom)].concat()
        }
    }
}

/// Draws one pixel cell with its label and value, centered.
fn draw_cell(frame: &mut Frame, area: Rect, index: usize, reading: Option<Reading>, max_mm: u16) {
    let (background, text) = match reading {
        Some(Reading::Distance(mm)) => (distance_color(mm, max_mm), format!("{mm} mm")),
        Some(Reading::TooFar) => (Color::DarkGray, "beyond range".into()),
        Some(Reading::TooClose) => (Color::Red, "too close".into()),
        Some(Reading::Invalid) => (Color::Black, "no measurement".into()),
        None => (Color::Black, "waiting".into()),
    };
    let label = Line::from(pixel_label(index))
        .style(Style::new().fg(pixel_color(index)).bg(Color::Black).bold())
        .centered();
    let value = Line::from(text).bold().centered();

    let [_, middle, _] = Layout::vertical([
        Constraint::Fill(1),
        Constraint::Length(2),
        Constraint::Fill(1),
    ])
    .areas(area);
    frame.render_widget(Block::new().style(Style::new().bg(background)), area);
    frame.render_widget(
        Paragraph::new(vec![label, value]).style(Style::new().fg(Color::Black)),
        middle,
    );
}

/// Returns the gradient color for `mm` over `0..=max_mm`: red, then yellow, then blue.
fn distance_color(mm: u16, max_mm: u16) -> Color {
    let permille = i32::from(mm.min(max_mm))
        .saturating_mul(1000)
        .checked_div(i32::from(max_mm))
        .unwrap_or(0);
    let (from, to, t) = if permille < 500 {
        (NEAR, MIDDLE, permille.saturating_mul(2))
    } else {
        (MIDDLE, FAR, permille.saturating_sub(500).saturating_mul(2))
    };

    Color::Rgb(
        lerp(from.0, to.0, t),
        lerp(from.1, to.1, t),
        lerp(from.2, to.2, t),
    )
}

/// Interpolates one color channel. `t` is in permille, `0..=1000`.
fn lerp(from: i32, to: i32, t: i32) -> u8 {
    let step = to.saturating_sub(from).saturating_mul(t) / 1000;

    u8::try_from(from.saturating_add(step).clamp(0, 255)).unwrap_or(u8::MAX)
}
