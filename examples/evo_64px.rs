//! Reads 8x8 frames from a TeraRanger Evo 64px on a host serial port.
//!
//! Usage: `cargo run --example evo_64px -- [PORT]`. The default port is `/dev/ttyACM0`.

use std::time::Duration;

use embedded_io_adapters::std::FromStd;
use teraranger_evo::{
    Reading,
    px64::{Config, EvoPx64},
};

/// Serial port that the example uses when no argument is given.
const DEFAULT_PORT: &str = "/dev/ttyACM0";

/// Baud rate of the USB backboard. The UART backboard uses 3000000.
const BAUD_RATE: u32 = 115_200;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| DEFAULT_PORT.into());
    let port = serialport::new(&path, BAUD_RATE)
        .timeout(Duration::from_secs(1))
        .open()?;

    let mut sensor = EvoPx64::new(FromStd::new(port), Config::default())?;
    loop {
        let frame = sensor.read()?;
        for row in frame.distances().as_chunks::<8>().0 {
            println!(
                "{}",
                row.iter().copied().map(cell).collect::<Vec<_>>().join(" ")
            );
        }
        println!();
    }
}

/// Formats one pixel as a 5-character cell: millimeters or a marker.
fn cell(reading: Reading) -> String {
    match reading {
        Reading::Distance(mm) => format!("{mm:5}"),
        Reading::TooClose => "  <<<".into(),
        Reading::TooFar => "  >>>".into(),
        Reading::Invalid => "  ---".into(),
    }
}
