//! Fuzzes the single-pixel Evo serial driver with an arbitrary byte stream from the sensor.
//!
//! The input is what the sensor sends: frames, replies and noise. The driver must never panic.
#![no_main]

use libfuzzer_sys::fuzz_target;
use teraranger_evo::single::EvoSingle;
use teraranger_evo_fuzz::ByteStream;

fuzz_target!(|data: &[u8]| {
    let Ok(mut sensor) = EvoSingle::new(ByteStream::new(data)) else {
        return;
    };

    while sensor.read().is_ok() {}
});
