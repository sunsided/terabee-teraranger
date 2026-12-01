//! `no_std` drivers for the Terabee TeraRanger Evo Mini, single-pixel Evo and Evo 64px sensors.
//!
//! The drivers use the [`embedded_io`] traits. Thus they work on a microcontroller UART and,
//! through `embedded-io-adapters`, on a host serial port (USB backboard, `/dev/ttyACM*`).
//!
//! - [`mini::EvoMini`]: Evo Mini, 1, 2 or 2x2 pixels, short or long range.
//! - [`single::EvoSingle`]: single-pixel Evo models (3 m, 15 m, 40 m, 60 m, 600 Hz).
//! - [`px64::EvoPx64`]: Evo 64px, 8x8 pixels, optional ambient light values.
//!
//! The protocol details come from Terabee's MIT-licensed `terabee_api` and `sample_codes`
//! repositories (Copyright (c) 2018, 2021 Terabee).
//!
//! ```mermaid
//! flowchart LR
//!     IO[embedded-io Read + Write] --> Link
//!     Link -->|bytes| FrameSync
//!     FrameSync -->|candidate frame| Decode[sensor decode + CRC]
//!     Decode --> Frame
//!     Link -->|command + ACK| Sensor
//! ```
#![no_std]
#![forbid(unsafe_code)]

mod crc;
mod error;
mod link;
pub mod mini;
pub mod px64;
mod reading;
pub mod single;
mod sync;

pub use error::Error;
pub use reading::Reading;
