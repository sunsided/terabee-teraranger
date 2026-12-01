//! Terminal UI for a TeraRanger Evo Mini: live distances, mode switching, noise statistics.
//!
//! Usage: `cargo run --example evo_mini_tui -- [PORT]`. The default port is `/dev/ttyACM0`.
//!
//! Keys: `p` next pixel mode, `r` toggle range mode, `c` clear history, `q` or `Esc` quit.

mod history;
mod sensor;
mod ui;

use std::time::{Duration, Instant};

use ratatui::{
    DefaultTerminal,
    crossterm::event::{self, Event as TermEvent, KeyCode, KeyEventKind},
};
use teraranger_evo::mini::{Config, PixelMode, RangeMode};

use history::History;
use sensor::{Event, Handle};

/// Serial port that the example uses when no argument is given.
const DEFAULT_PORT: &str = "/dev/ttyACM0";

/// Time that the UI waits for a key before it redraws.
const TICK: Duration = Duration::from_millis(50);

/// State of the UI.
pub struct App {
    /// Serial port path, for the title.
    pub port: String,
    /// Settings that the sensor acknowledged last.
    pub config: Config,
    /// Settings that the UI requested and the sensor did not yet acknowledge.
    pub pending: Option<Config>,
    /// Recent frames of the current settings.
    pub history: History,
    /// Last error from the sensor thread.
    pub last_error: Option<String>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let port = std::env::args()
        .nth(1)
        .unwrap_or_else(|| DEFAULT_PORT.into());
    let config = Config::default();
    let handle = sensor::spawn(&port, config)?;
    let app = App {
        port,
        config,
        pending: None,
        history: History::default(),
        last_error: None,
    };

    let mut terminal = ratatui::init();
    let result = run(&mut terminal, app, &handle);
    ratatui::restore();

    result
}

/// Main loop: draw, handle one key, apply sensor events. Returns when the user quits.
fn run(
    terminal: &mut DefaultTerminal,
    mut app: App,
    handle: &Handle,
) -> Result<(), Box<dyn std::error::Error>> {
    loop {
        terminal.draw(|frame| ui::draw(frame, &app, Instant::now()))?;
        if event::poll(TICK)?
            && let TermEvent::Key(key) = event::read()?
            && key.kind == KeyEventKind::Press
            && !handle_key(&mut app, handle, key.code)
        {
            return Ok(());
        }

        for event in handle.events.try_iter() {
            apply_event(&mut app, event);
        }
    }
}

/// Handles one key press. Returns `false` when the user quits.
fn handle_key(app: &mut App, handle: &Handle, key: KeyCode) -> bool {
    let base = app.pending.unwrap_or(app.config);
    let request = match key {
        KeyCode::Char('q') | KeyCode::Esc => return false,
        KeyCode::Char('c') => {
            app.history.clear();
            None
        }
        KeyCode::Char('p') => Some(Config {
            pixel_mode: next_pixel_mode(base.pixel_mode),
            ..base
        }),
        KeyCode::Char('r') => Some(Config {
            range_mode: other_range_mode(base.range_mode),
            ..base
        }),
        _ => None,
    };

    if let Some(config) = request {
        handle.request(config);
        app.pending = Some(config);
    }

    true
}

/// Applies one event from the sensor thread to the UI state.
fn apply_event(app: &mut App, event: Event) {
    match event {
        Event::Frame { frame, at } => app.history.push(frame, at),
        Event::Configured(config) => {
            app.config = config;
            app.history.clear();
            if app.pending == Some(config) {
                app.pending = None;
            }
        }
        Event::Error(message) => app.last_error = Some(message),
    }
}

/// Returns the pixel mode after `mode`, in the cycle 1, 2, 4.
const fn next_pixel_mode(mode: PixelMode) -> PixelMode {
    match mode {
        PixelMode::Single => PixelMode::Dual,
        PixelMode::Dual => PixelMode::Quad,
        PixelMode::Quad => PixelMode::Single,
    }
}

/// Returns the range mode that is not `mode`.
const fn other_range_mode(mode: RangeMode) -> RangeMode {
    match mode {
        RangeMode::Short => RangeMode::Long,
        RangeMode::Long => RangeMode::Short,
    }
}
