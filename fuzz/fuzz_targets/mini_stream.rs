//! Fuzzes the Evo Mini serial driver with an arbitrary byte stream from the sensor.
//!
//! The first input byte selects the settings. The rest is what the sensor sends: ACK replies,
//! frames and noise. The driver must never panic, and every frame must have the pixel count
//! of the settings.
#![no_main]

use libfuzzer_sys::fuzz_target;
use teraranger_evo::mini::{Config, EvoMini, PixelMode, RangeMode};
use teraranger_evo_fuzz::ByteStream;

fuzz_target!(|data: &[u8]| {
    let Some((&selector, stream)) = data.split_first() else {
        return;
    };
    let config = config_from(selector);
    let Ok(mut sensor) = EvoMini::new(ByteStream::new(stream), config) else {
        return;
    };

    while let Ok(frame) = sensor.read() {
        assert_eq!(
            frame.readings().len(),
            config.pixel_mode.pixel_count(),
            "frame pixel count must match the pixel mode"
        );
    }
});

/// Maps one byte to sensor settings: the low bits pick the pixel mode, bit 7 the range mode.
fn config_from(selector: u8) -> Config {
    let pixel_mode = match selector % 3 {
        0 => PixelMode::Single,
        1 => PixelMode::Dual,
        _ => PixelMode::Quad,
    };
    let range_mode = if selector & 0x80 == 0 {
        RangeMode::Short
    } else {
        RangeMode::Long
    };

    Config {
        pixel_mode,
        range_mode,
    }
}
