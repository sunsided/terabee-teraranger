//! Reads distances from a single-pixel TeraRanger Evo (3 m, 15 m, 40 m, 60 m, 600 Hz) on a host
//! serial port.
//!
//! Usage: `cargo run --example evo_single -- [PORT]`. The default port is `/dev/ttyACM0`.

use std::time::Duration;

use embedded_io_adapters::std::FromStd;
use teraranger_evo::single::EvoSingle;

/// Serial port that the example uses when no argument is given.
const DEFAULT_PORT: &str = "/dev/ttyACM0";

/// Baud rate of the USB backboard and the UART.
const BAUD_RATE: u32 = 115_200;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| DEFAULT_PORT.into());
    let port = serialport::new(&path, BAUD_RATE)
        .timeout(Duration::from_secs(1))
        .open()?;

    let mut sensor = EvoSingle::new(FromStd::new(port))?;
    loop {
        println!("{:?}", sensor.read()?);
    }
}
