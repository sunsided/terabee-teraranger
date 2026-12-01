//! Fuzzes the Evo 64px serial driver with an arbitrary byte stream from the sensor.
//!
//! The first input byte selects the settings. The rest is what the sensor sends: ACK replies,
//! frames and noise. The driver must never panic, and a frame has ambient values exactly
//! when the settings ask for them.
#![no_main]

use libfuzzer_sys::fuzz_target;
use teraranger_evo::px64::{Config, EvoPx64, Interface, MeasurementMode, OutputMode};
use teraranger_evo_fuzz::ByteStream;

fuzz_target!(|data: &[u8]| {
    let Some((&selector, stream)) = data.split_first() else {
        return;
    };
    let config = config_from(selector);
    let Ok(mut sensor) = EvoPx64::new(ByteStream::new(stream), config) else {
        return;
    };

    while let Ok(frame) = sensor.read() {
        assert_eq!(
            frame.ambient().is_some(),
            config.output_mode == OutputMode::DistanceAndAmbient,
            "ambient values must match the output mode"
        );
    }
});

/// Maps one byte to sensor settings: bit 0 output mode, bit 1 measurement mode, bit 2 interface.
fn config_from(selector: u8) -> Config {
    Config {
        output_mode: if selector & 0b001 == 0 {
            OutputMode::Distance
        } else {
            OutputMode::DistanceAndAmbient
        },
        measurement_mode: if selector & 0b010 == 0 {
            MeasurementMode::CloseRange
        } else {
            MeasurementMode::Fast
        },
        interface: if selector & 0b100 == 0 {
            Interface::Usb
        } else {
            Interface::Uart
        },
    }
}
