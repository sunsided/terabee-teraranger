//! Sensor thread: it owns the driver, applies mode changes and forwards frames.

use std::{
    sync::mpsc::{self, Receiver, Sender, TryRecvError},
    thread,
    time::{Duration, Instant},
};

use embedded_io_adapters::std::FromStd;
use teraranger_evo::mini::{Config, EvoMini, Frame};

/// Baud rate of the serial link. USB CDC-ACM ignores it, a UART needs it.
const BAUD_RATE: u32 = 115_200;

/// Read timeout of the serial port. The slowest mode sends 4 frames per second.
const READ_TIMEOUT: Duration = Duration::from_secs(1);

/// Driver on a host serial port.
type Sensor = EvoMini<FromStd<Box<dyn serialport::SerialPort>>>;

/// Message from the sensor thread to the UI.
pub enum Event {
    /// The sensor sent a valid frame.
    Frame {
        /// Decoded frame.
        frame: Frame,
        /// Time when the driver returned the frame.
        at: Instant,
    },
    /// The sensor acknowledged new settings. All next frames use them.
    Configured(Config),
    /// A driver operation failed. The thread continues.
    Error(String),
}

/// UI side of the sensor thread.
pub struct Handle {
    /// Events from the sensor thread, in order.
    pub events: Receiver<Event>,
    /// Requests for new settings.
    requests: Sender<Config>,
}

impl Handle {
    /// Asks the sensor thread to apply `config`. An [`Event::Configured`] confirms it.
    pub fn request(&self, config: Config) {
        // A send fails only after the thread stopped. Its last event tells the UI why.
        self.requests.send(config).ok();
    }
}

/// Opens `path`, configures the sensor with `config` and starts the sensor thread.
///
/// The thread stops when the UI drops the [`Handle`].
///
/// # Errors
///
/// Returns an error if the port does not open or the sensor does not accept `config`.
pub fn spawn(path: &str, config: Config) -> Result<Handle, Box<dyn std::error::Error>> {
    let port = serialport::new(path, BAUD_RATE)
        .timeout(READ_TIMEOUT)
        .open()?;
    let sensor = EvoMini::new(FromStd::new(port), config)?;

    let (event_tx, events) = mpsc::channel();
    let (requests, request_rx) = mpsc::channel();
    thread::spawn(move || run(sensor, &request_rx, &event_tx));

    Ok(Handle { events, requests })
}

/// Loop of the sensor thread: apply open requests, then read one frame.
fn run(mut sensor: Sensor, requests: &Receiver<Config>, events: &Sender<Event>) {
    loop {
        let event = match requests.try_recv() {
            Ok(config) => apply(&mut sensor, config),
            Err(TryRecvError::Empty) => read(&mut sensor),
            Err(TryRecvError::Disconnected) => return,
        };

        if events.send(event).is_err() {
            return;
        }
    }
}

/// Applies `config` and returns the event that reports the result.
fn apply(sensor: &mut Sensor, config: Config) -> Event {
    match sensor.set_config(config) {
        Ok(()) => Event::Configured(config),
        Err(e) => Event::Error(format!("mode change failed: {e}")),
    }
}

/// Reads one frame and returns the event that reports the result.
fn read(sensor: &mut Sensor) -> Event {
    match sensor.read() {
        Ok(frame) => Event::Frame {
            frame,
            at: Instant::now(),
        },
        Err(e) => Event::Error(format!("read failed: {e}")),
    }
}
