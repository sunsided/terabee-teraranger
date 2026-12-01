//! Driver for the TeraRanger Evo Mini.
//!
//! The Evo Mini measures 1, 2 or 2x2 pixels in a 27° field of view. [`Config`] gives the
//! range, accuracy and update rate of each mode, from the Terabee specification sheet.
//!
//! [`EvoMini`] uses the serial protocol. It does not depend on USB: any [`embedded_io`] byte
//! stream works. Examples:
//!
//! - USB backboard: CDC-ACM port (`0483:5740`) on the host.
//! - I2C/UART backboard: UART at 3.3 V logic, 115200 baud, 8N1.
//!
//! The [`i2c`] submodule has the driver for the I2C interface.
//!
//! # Examples
//!
//! ```no_run
//! # fn run<IO: embedded_io::Read + embedded_io::Write>(io: IO) -> Result<(), teraranger_evo::Error<IO::Error>> {
//! use teraranger_evo::mini::{Config, EvoMini};
//!
//! let mut sensor = EvoMini::new(io, Config::default())?;
//! let frame = sensor.read()?;
//! for reading in frame.readings() {
//!     // Use the reading.
//! }
//! # Ok(())
//! # }
//! ```

use embedded_io::{Read, Write};

use crate::{Error, Reading, crc::crc8, link::Link, sync::FrameSync};

pub mod i2c;

/// Field of view of the full sensor in degrees.
pub const FIELD_OF_VIEW_DEG: u8 = 27;

/// Minimum range of all modes in millimeters.
pub const MIN_RANGE_MM: u16 = 30;

/// First byte of a range frame (`'T'`).
pub(crate) const FRAME_HEADER: u8 = 0x54;

/// First byte of an ACK reply.
const ACK_HEADER: u8 = 0x12;

/// Raw range value for "no target in range".
const TOO_FAR: u16 = 0xFFFF;

/// Largest number of pixels in one frame.
const MAX_PIXELS: usize = 4;

/// Length of the largest frame in bytes: header, 2 bytes per pixel, CRC-8.
const MAX_FRAME_LEN: usize = 2 * MAX_PIXELS + 2;

/// Number of stream bytes that the driver skips while it waits for an ACK reply.
///
/// This covers about 100 frames of the largest size.
const MAX_ACK_SKIP: usize = 1024;

/// Number of stream bytes that [`EvoMini::read`] examines before it gives up.
const MAX_FRAME_SEARCH: usize = 16 * MAX_FRAME_LEN;

/// Command: send range frames in binary format.
pub(crate) const BINARY_MODE: [u8; 4] = [0x00, 0x11, 0x02, 0x4C];

/// Number and layout of the measured pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PixelMode {
    /// One pixel for the full field of view.
    #[default]
    Single,
    /// Two pixels side by side: `#1` left, `#2` right, seen from behind the sensor.
    Dual,
    /// Four pixels in a 2x2 grid: `#1 #2` above `#3 #4`, seen from behind the sensor.
    Quad,
}

impl PixelMode {
    /// Returns the number of pixels in one frame.
    #[must_use]
    pub const fn pixel_count(self) -> usize {
        match self {
            Self::Single => 1,
            Self::Dual => 2,
            Self::Quad => 4,
        }
    }

    /// Returns the frame length in bytes: header, 2 bytes per pixel, CRC-8.
    const fn frame_len(self) -> usize {
        match self {
            Self::Single => 4,
            Self::Dual => 6,
            Self::Quad => 10,
        }
    }

    /// Returns the command that selects this mode.
    const fn command(self) -> [u8; 4] {
        match self {
            Self::Single => [0x00, 0x21, 0x01, 0xBC],
            Self::Dual => [0x00, 0x21, 0x03, 0xB2],
            Self::Quad => [0x00, 0x21, 0x02, 0xB5],
        }
    }
}

/// Measurement range of the sensor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RangeMode {
    /// 0.03 m to 1.35 m, with a higher update rate and accuracy.
    Short,
    /// 0.03 m to 3.3 m.
    #[default]
    Long,
}

impl From<RangeMode> for teraranger_evo_registers::RangeMode {
    fn from(value: RangeMode) -> Self {
        match value {
            RangeMode::Short => Self::Short,
            RangeMode::Long => Self::Long,
        }
    }
}

/// Returns the serial command that selects `range_mode`: `00 61`, the mode code, CRC-8.
///
/// The serial and the I²C interface use the same mode codes, so the register map supplies it.
fn range_mode_command(range_mode: RangeMode) -> [u8; 4] {
    let code = teraranger_evo_registers::RangeMode::from(range_mode).code();
    let body = [0x00, 0x61, code];
    let [address, command, code] = body;

    [address, command, code, crc8(&body)]
}

/// Sensor settings that [`EvoMini::new`] and [`EvoMini::set_config`] apply.
///
/// The specification functions give the values of the Terabee performance matrix. Terabee
/// measured them with a target of 80 % diffuse reflectivity, indoors, at about 25 °C.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Config {
    /// Number and layout of the measured pixels.
    pub pixel_mode: PixelMode,
    /// Measurement range.
    pub range_mode: RangeMode,
}

impl Config {
    /// Returns the specified maximum range in millimeters.
    ///
    /// The minimum range is [`MIN_RANGE_MM`] in all modes.
    #[must_use]
    pub const fn max_range_mm(self) -> u16 {
        match (self.range_mode, self.pixel_mode) {
            (RangeMode::Short, _) => 1350,
            (RangeMode::Long, PixelMode::Single) => 3300,
            (RangeMode::Long, PixelMode::Dual) => 2300,
            (RangeMode::Long, PixelMode::Quad) => 1650,
        }
    }

    /// Returns the specified accuracy in millimeters (plus or minus this value).
    #[must_use]
    pub const fn accuracy_mm(self) -> u16 {
        match (self.range_mode, self.pixel_mode) {
            (RangeMode::Short, PixelMode::Single | PixelMode::Dual)
            | (RangeMode::Long, PixelMode::Dual) => 15,
            (RangeMode::Short, PixelMode::Quad) | (RangeMode::Long, PixelMode::Single) => 20,
            (RangeMode::Long, PixelMode::Quad) => 30,
        }
    }

    /// Returns the specified update rate in frames per second.
    #[must_use]
    pub const fn update_rate_hz(self) -> u8 {
        match (self.range_mode, self.pixel_mode) {
            (RangeMode::Short, PixelMode::Single) => 40,
            (RangeMode::Short, PixelMode::Dual) => 13,
            (RangeMode::Short, PixelMode::Quad) => 6,
            (RangeMode::Long, PixelMode::Single) => 20,
            (RangeMode::Long, PixelMode::Dual) => 8,
            (RangeMode::Long, PixelMode::Quad) => 4,
        }
    }
}

/// One range frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Frame {
    /// Pixel values. Only `readings[..len]` is valid.
    readings: [Reading; MAX_PIXELS],
    /// Number of valid pixels. Always 1, 2 or 4.
    len: usize,
}

impl Frame {
    /// Returns the pixel values.
    ///
    /// The order is the sensor output order. [`PixelMode`] gives the position of each pixel
    /// (Evo Mini user manual, figure 15).
    ///
    /// # Panics
    ///
    /// Never in practice: `decode()` sets the pixel count to at most 4. A panic here means a
    /// bug in the decoder, not bad sensor data.
    #[must_use]
    pub fn readings(&self) -> &[Reading] {
        self.readings
            .get(..self.len)
            .expect("len <= MAX_PIXELS: decode() counts at most MAX_PIXELS pixels")
    }
}

/// Driver for one TeraRanger Evo Mini.
pub struct EvoMini<IO> {
    /// Byte link to the sensor.
    link: Link<IO>,
    /// Frame sync, set to the frame length of the configured pixel mode.
    sync: FrameSync<MAX_FRAME_LEN>,
    /// Settings that the sensor acknowledged last.
    config: Config,
}

impl<IO: Read + Write> EvoMini<IO> {
    /// Configures the sensor on `io` and returns the driver.
    ///
    /// The function selects binary output, then the pixel mode, then the range mode. It waits
    /// for the ACK of each command.
    ///
    /// # Errors
    ///
    /// - [`Error::Io`] or [`Error::EndOfStream`] if the transport fails.
    /// - [`Error::Nack`] if the sensor rejects a command.
    /// - [`Error::NoAck`] if the sensor does not reply to a command.
    pub fn new(io: IO, config: Config) -> Result<Self, Error<IO::Error>> {
        let mut link = Link::new(io);
        link.command(&BINARY_MODE, ACK_HEADER, MAX_ACK_SKIP)?;
        apply_config(&mut link, config)?;

        Ok(Self {
            link,
            sync: FrameSync::new(FRAME_HEADER, config.pixel_mode.frame_len()),
            config,
        })
    }

    /// Changes the pixel mode and the range mode while the sensor streams.
    ///
    /// The sensor keeps the settings until power off. Frames of the old mode that are still in
    /// the receive buffer are discarded.
    ///
    /// # Errors
    ///
    /// Returns the same errors as [`EvoMini::new`]. After an error the sensor can be in a mix
    /// of the old and the new settings. Call this function again to recover.
    pub fn set_config(&mut self, config: Config) -> Result<(), Error<IO::Error>> {
        apply_config(&mut self.link, config)?;
        self.sync = FrameSync::new(FRAME_HEADER, config.pixel_mode.frame_len());
        self.config = config;

        Ok(())
    }

    /// Returns the settings that the sensor acknowledged last.
    #[must_use]
    pub const fn config(&self) -> Config {
        self.config
    }

    /// Reads the next valid range frame. It blocks until a frame is available.
    ///
    /// # Errors
    ///
    /// - [`Error::Io`] or [`Error::EndOfStream`] if the transport fails.
    /// - [`Error::NoFrame`] if no valid frame occurs in a bounded number of bytes.
    pub fn read(&mut self) -> Result<Frame, Error<IO::Error>> {
        for _ in 0..MAX_FRAME_SEARCH {
            let byte = self.link.next_byte()?;
            if let Some(frame) = self.sync.push(byte, decode) {
                return Ok(frame);
            }
        }

        Err(Error::NoFrame)
    }

    /// Returns the transport.
    pub fn release(self) -> IO {
        self.link.into_inner()
    }
}

/// Sends the pixel mode and the range mode commands of `config` and waits for each ACK.
fn apply_config<IO: Read + Write>(
    link: &mut Link<IO>,
    config: Config,
) -> Result<(), Error<IO::Error>> {
    link.command(&config.pixel_mode.command(), ACK_HEADER, MAX_ACK_SKIP)?;
    link.command(
        &range_mode_command(config.range_mode),
        ACK_HEADER,
        MAX_ACK_SKIP,
    )
}

/// Decodes a candidate frame. Returns `None` if the CRC-8 is not correct.
///
/// Layout: `'T'`, one big-endian `u16` per pixel in millimeters, CRC-8 of all bytes before.
pub(crate) fn decode(bytes: &[u8]) -> Option<Frame> {
    let (crc, body) = bytes.split_last()?;
    if crc8(body) != *crc {
        return None;
    }

    let pairs = body.get(1..)?.as_chunks::<2>().0;
    let mut readings = [Reading::Invalid; MAX_PIXELS];
    for (slot, &pair) in readings.iter_mut().zip(pairs) {
        *slot = Reading::from_raw(u16::from_be_bytes(pair), TOO_FAR);
    }

    Some(Frame {
        readings,
        len: pairs.len().min(MAX_PIXELS),
    })
}

#[cfg(test)]
mod tests {
    extern crate std;

    use std::vec::Vec;

    use proptest::prelude::*;

    use super::{
        ACK_HEADER, BINARY_MODE, Config, EvoMini, PixelMode, RangeMode, range_mode_command,
    };
    use crate::{
        Reading,
        crc::crc8,
        link::tests::{MockIo, ack},
    };

    /// Builds a range frame for `raw` pixel values.
    fn frame(raw: &[u16]) -> Vec<u8> {
        let mut bytes = std::vec![0x54];
        bytes.extend(raw.iter().flat_map(|r| r.to_be_bytes()));
        bytes.push(crc8(&bytes));
        bytes
    }

    #[test]
    fn range_mode_commands_match_terabee_sdk() {
        assert_eq!(
            range_mode_command(RangeMode::Short),
            [0x00, 0x61, 0x01, 0xE7]
        );
        assert_eq!(
            range_mode_command(RangeMode::Long),
            [0x00, 0x61, 0x03, 0xE9]
        );
    }

    #[test]
    fn command_constants_have_valid_crc() {
        let commands = [
            BINARY_MODE,
            PixelMode::Single.command(),
            PixelMode::Dual.command(),
            PixelMode::Quad.command(),
            range_mode_command(RangeMode::Short),
            range_mode_command(RangeMode::Long),
        ];
        for command in commands {
            assert_eq!(crc8(&command[..3]), command[3], "{command:02X?}");
        }
    }

    #[test]
    fn configures_then_reads_quad_frame() {
        let mut rx = Vec::new();
        for _ in 0..3 {
            rx.extend_from_slice(&ack(ACK_HEADER, 0x00, 0));
        }
        rx.extend_from_slice(&[0x54, 0x00]);
        rx.extend(frame(&[1234, 0, 0xFFFF, 1]));
        let config = Config {
            pixel_mode: PixelMode::Quad,
            range_mode: RangeMode::Short,
        };

        let mut sensor = EvoMini::new(MockIo::new(&rx), config).expect("mock sends 3 ACKs");
        let readings = sensor.read().expect("mock sends one valid frame");

        assert_eq!(
            readings.readings(),
            [
                Reading::Distance(1234),
                Reading::TooClose,
                Reading::TooFar,
                Reading::Invalid
            ]
        );
        let mut sent = BINARY_MODE.to_vec();
        sent.extend(PixelMode::Quad.command());
        sent.extend(range_mode_command(RangeMode::Short));
        assert_eq!(sensor.release().tx, sent);
    }

    #[test]
    fn set_config_switches_frame_length() {
        let mut rx = Vec::new();
        for _ in 0..3 {
            rx.extend_from_slice(&ack(ACK_HEADER, 0x00, 0));
        }
        rx.extend(frame(&[500]));
        rx.extend(frame(&[501]));
        for _ in 0..2 {
            rx.extend_from_slice(&ack(ACK_HEADER, 0x00, 0));
        }
        rx.extend(frame(&[700, 800]));
        let dual = Config {
            pixel_mode: PixelMode::Dual,
            range_mode: RangeMode::Long,
        };

        let mut sensor = EvoMini::new(MockIo::new(&rx), Config::default()).expect("3 ACKs");
        let first = sensor.read().expect("one single-pixel frame");
        sensor
            .set_config(dual)
            .expect("2 ACKs after the stale frame");
        let second = sensor.read().expect("one dual-pixel frame");

        assert_eq!(first.readings(), [Reading::Distance(500)]);
        assert_eq!(
            second.readings(),
            [Reading::Distance(700), Reading::Distance(800)]
        );
        assert_eq!(sensor.config(), dual);
    }

    #[test]
    fn specification_matches_performance_matrix() {
        let quad_long = Config {
            pixel_mode: PixelMode::Quad,
            range_mode: RangeMode::Long,
        };

        assert_eq!(Config::default().max_range_mm(), 3300);
        assert_eq!(Config::default().update_rate_hz(), 20);
        assert_eq!(quad_long.max_range_mm(), 1650);
        assert_eq!(quad_long.accuracy_mm(), 30);
    }

    proptest! {
        /// A frame after noise without header bytes decodes to exactly the encoded values.
        #[test]
        fn frame_survives_noise_prefix(
            pixel_mode in proptest::sample::select(&[PixelMode::Single, PixelMode::Dual, PixelMode::Quad][..]),
            raw in proptest::collection::vec(any::<u16>(), 4),
            noise in proptest::collection::vec(any::<u8>().prop_filter("no frame header", |&b| b != 0x54), 0..64),
        ) {
            let raw = &raw[..pixel_mode.pixel_count()];
            let mut rx = Vec::new();
            for _ in 0..3 {
                rx.extend_from_slice(&ack(ACK_HEADER, 0x00, 0));
            }
            rx.extend(noise);
            rx.extend(frame(raw));
            let config = Config {
                pixel_mode,
                ..Config::default()
            };

            let mut sensor = EvoMini::new(MockIo::new(&rx), config).expect("mock sends 3 ACKs");
            let decoded = sensor.read().expect("mock sends one valid frame");

            let expected: Vec<Reading> = raw.iter().map(|&r| Reading::from_raw(r, 0xFFFF)).collect();
            prop_assert_eq!(decoded.readings(), &expected[..]);
        }
    }
}
