//! Reads range frames from a TeraRanger Evo Mini on a host serial port.
//!
//! Usage: `cargo run --example evo_mini -- [PORT]`. The default port is `/dev/ttyACM0`.

use std::time::Duration;

use embedded_io_adapters::std::FromStd;
use teraranger_evo::mini::{Config, EvoMini};

/// Serial port that the example uses when no argument is given.
const DEFAULT_PORT: &str = "/dev/ttyACM0";

/// Baud rate of the USB backboard.
const BAUD_RATE: u32 = 115_200;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| DEFAULT_PORT.into());
    let port = serialport::new(&path, BAUD_RATE)
        .timeout(Duration::from_secs(1))
        .open()?;

    let mut sensor = EvoMini::new(FromStd::new(port), Config::default())?;
    loop {
        let frame = sensor.read()?;
        println!("{:?}", frame.readings());
    }
}
