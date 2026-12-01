//! Driver for the single-pixel TeraRanger Evo models: 3 m, 15 m, 40 m, 60 m and 600 Hz.
//!
//! These sensors send one distance per frame. Their binary frame is the Evo Mini 1 pixel
//! frame: `'T'`, the distance as a big-endian `u16` in millimeters, and the CRC-8 of the 3 bytes
//! before. The special values are the same as for the Evo Mini (see [`Reading`]).
//!
//! The serial link runs at 115200 baud, 8N1: as a CDC-ACM port on the USB backboard, or as a
//! 3.3 V UART on the I2C/UART backboard. The [`i2c`] submodule has the I2C driver.
//!
//! The protocol comes from the TeraRanger Evo user manual (firmware 1.0.0) and from
//! `TerarangerBasicCommon` in Terabee's MIT-licensed `terabee_api`. This driver is not yet tested
//! on a single-pixel Evo. An Evo Mini in 1 pixel mode sends the same frames.
//!
//! # Examples
//!
//! ```no_run
//! # fn run<IO: embedded_io::Read + embedded_io::Write>(io: IO) -> Result<(), teraranger_evo::Error<IO::Error>> {
//! use teraranger_evo::single::EvoSingle;
//!
//! let mut sensor = EvoSingle::new(io)?;
//! let reading = sensor.read()?;
//! # Ok(())
//! # }
//! ```

use embedded_io::{Read, Write};

use crate::{Error, Reading, link::Link, mini, sync::FrameSync};

pub mod i2c;

/// Length of one frame in bytes: header, 2 distance bytes, CRC-8.
const FRAME_LEN: usize = 4;

/// Number of stream bytes that [`EvoSingle::read`] examines before it gives up.
const MAX_FRAME_SEARCH: usize = 16 * FRAME_LEN;

/// Driver for one single-pixel TeraRanger Evo on a serial link.
pub struct EvoSingle<IO> {
    /// Byte link to the sensor.
    link: Link<IO>,
    /// Frame sync for 4-byte frames.
    sync: FrameSync<FRAME_LEN>,
}

impl<IO: Read + Write> EvoSingle<IO> {
    /// Selects binary output on the sensor at `io` and returns the driver.
    ///
    /// Binary output is the default of the sensor. The function sends the command anyway, in
    /// case a host selected text output before. It does not wait for a reply: the Terabee SDK
    /// does not read one either, and the frame sync skips a reply in the stream.
    ///
    /// # Errors
    ///
    /// [`Error::Io`] if the transport fails.
    pub fn new(io: IO) -> Result<Self, Error<IO::Error>> {
        let mut link = Link::new(io);
        link.send(&mini::BINARY_MODE)?;

        Ok(Self {
            link,
            sync: FrameSync::new(mini::FRAME_HEADER, FRAME_LEN),
        })
    }

    /// Reads the next valid distance. It blocks until a frame is available.
    ///
    /// # Errors
    ///
    /// - [`Error::Io`] or [`Error::EndOfStream`] if the transport fails.
    /// - [`Error::NoFrame`] if no valid frame occurs in a bounded number of bytes.
    pub fn read(&mut self) -> Result<Reading, Error<IO::Error>> {
        for _ in 0..MAX_FRAME_SEARCH {
            let byte = self.link.next_byte()?;
            if let Some(reading) = self.sync.push(byte, decode) {
                return Ok(reading);
            }
        }

        Err(Error::NoFrame)
    }

    /// Returns the transport.
    pub fn release(self) -> IO {
        self.link.into_inner()
    }
}

/// Decodes a candidate frame with the Evo Mini decoder. Returns `None` if the CRC-8 is wrong.
fn decode(bytes: &[u8]) -> Option<Reading> {
    mini::decode(bytes)?.readings().first().copied()
}

#[cfg(test)]
mod tests {
    extern crate std;

    use std::vec::Vec;

    use super::EvoSingle;
    use crate::{
        Error, Reading,
        crc::crc8,
        link::tests::{MockIo, ack},
        mini::BINARY_MODE,
    };

    /// Builds a frame for the raw value `raw`.
    fn frame(raw: u16) -> Vec<u8> {
        let [high, low] = raw.to_be_bytes();
        let mut bytes = std::vec![0x54, high, low];
        bytes.push(crc8(&bytes));
        bytes
    }

    #[test]
    fn selects_binary_output_then_reads_frames() {
        let mut rx = ack(0x12, 0x00, 0).to_vec();
        rx.extend([0x00, 0x54, 0x99]);
        rx.extend(frame(4321));
        rx.extend(frame(0xFFFF));
        rx.extend(frame(0));

        let mut sensor = EvoSingle::new(MockIo::new(&rx)).expect("mock accepts the command");

        assert_eq!(sensor.read(), Ok(Reading::Distance(4321)));
        assert_eq!(sensor.read(), Ok(Reading::TooFar));
        assert_eq!(sensor.read(), Ok(Reading::TooClose));
        assert_eq!(sensor.read(), Err(Error::EndOfStream));
        assert_eq!(sensor.release().tx, BINARY_MODE);
    }

    #[test]
    fn gives_up_on_noise() {
        let mut sensor =
            EvoSingle::new(MockIo::new(&[0x55; 128])).expect("mock accepts the command");

        assert_eq!(sensor.read(), Err(Error::NoFrame));
    }
}
