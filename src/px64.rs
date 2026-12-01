//! Driver for the TeraRanger Evo 64px.
//!
//! The Evo 64px measures 8x8 pixels from 0.1 m to 5 m. It can also send one ambient light
//! value per pixel.
//!
//! [`EvoPx64`] works on any [`embedded_io`] byte stream. Set [`Config::interface`] to match it:
//!
//! - [`Interface::Usb`]: USB backboard, CDC-ACM port on the host. The sensor streams only
//!   after a start command.
//! - [`Interface::Uart`]: UART backboard, 3.3 V logic, 3000000 baud, 8N1. The sensor streams
//!   from power on.
//!
//! In each frame, data bytes have bit 7 set and header bytes have bit 7 clear. Thus a header
//! byte cannot occur in the data.
//!
//! This module follows the Terabee SDK and the Evo 64px user manual. It is not yet tested on a
//! real sensor.

use embedded_io::{Read, Write};

use crate::{Error, Reading, crc::crc32_mpeg2, link::Link, sync::FrameSync};

/// First byte of a range frame.
const DISTANCE_HEADER: u8 = 0x11;

/// First byte of the ambient block in a [`OutputMode::DistanceAndAmbient`] frame.
const AMBIENT_HEADER: u8 = 0x13;

/// First byte of an ACK reply.
const ACK_HEADER: u8 = 0x14;

/// Last byte of each frame (`'\n'`).
const TRAILER: u8 = b'\n';

/// Raw 14-bit range value for "no target in range".
const TOO_FAR: u16 = 0x3FFF;

/// Number of pixels in one frame (8x8).
pub const PIXELS: usize = 64;

/// Number of bytes for 64 packed 14-bit values.
const BLOCK_LEN: usize = 2 * PIXELS;

/// Number of CRC-32 bytes. Each byte carries one nibble in its low 4 bits.
const CRC_LEN: usize = 8;

/// Frame length in bytes for [`OutputMode::Distance`].
const DISTANCE_FRAME_LEN: usize = 141;

/// Frame length in bytes for [`OutputMode::DistanceAndAmbient`].
const FULL_FRAME_LEN: usize = 269;

/// Number of stream bytes that the driver skips while it waits for an ACK reply.
///
/// This covers about 15 frames of the largest size.
const MAX_ACK_SKIP: usize = 4096;

/// Number of stream bytes that [`EvoPx64::read`] examines before it gives up.
const MAX_FRAME_SEARCH: usize = 4 * FULL_FRAME_LEN;

/// Command: start the frame output.
const START_OUTPUT: [u8; 5] = [0x00, 0x52, 0x02, 0x01, 0xDF];

/// Command: stop the frame output.
const STOP_OUTPUT: [u8; 5] = [0x00, 0x52, 0x02, 0x00, 0xD8];

/// Content of each frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OutputMode {
    /// 64 range values.
    Distance,
    /// 64 range values and 64 ambient light values.
    #[default]
    DistanceAndAmbient,
}

impl OutputMode {
    /// Returns the frame length in bytes.
    const fn frame_len(self) -> usize {
        match self {
            Self::Distance => DISTANCE_FRAME_LEN,
            Self::DistanceAndAmbient => FULL_FRAME_LEN,
        }
    }

    /// Returns the command that selects this mode.
    const fn command(self) -> [u8; 4] {
        match self {
            Self::Distance => [0x00, 0x11, 0x02, 0x4C],
            Self::DistanceAndAmbient => [0x00, 0x11, 0x03, 0x4B],
        }
    }
}

/// Measurement method of the sensor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MeasurementMode {
    /// 0.1 m to 5 m. The sensor merges 2 frames at different modulation frequencies.
    /// The update rate is lower.
    #[default]
    CloseRange,
    /// 0.5 m to 5 m, with a higher update rate.
    Fast,
}

impl MeasurementMode {
    /// Returns the command that selects this mode.
    const fn command(self) -> [u8; 4] {
        match self {
            Self::CloseRange => [0x00, 0x21, 0x01, 0xBC],
            Self::Fast => [0x00, 0x21, 0x02, 0xB5],
        }
    }
}

/// Host interface of the sensor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Interface {
    /// USB virtual COM port. The driver starts the output on creation and stops it on
    /// release.
    #[default]
    Usb,
    /// UART. The sensor streams from power on. The USB start and stop commands do not apply.
    Uart,
}

/// Sensor settings that [`EvoPx64::new`] applies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Config {
    /// Content of each frame.
    pub output_mode: OutputMode,
    /// Measurement method.
    pub measurement_mode: MeasurementMode,
    /// Host interface of the sensor.
    pub interface: Interface,
}

/// One 8x8 frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Frame {
    /// Range values in row-major order.
    distances: [Reading; PIXELS],
    /// Ambient light values in row-major order. `None` in [`OutputMode::Distance`].
    ambient: Option<[u16; PIXELS]>,
}

impl Frame {
    /// Returns the 64 range values in row-major order (8 rows of 8 pixels).
    #[must_use]
    pub const fn distances(&self) -> &[Reading; PIXELS] {
        &self.distances
    }

    /// Returns the 64 ambient light values in row-major order, in sensor units.
    ///
    /// Returns `None` in [`OutputMode::Distance`].
    #[must_use]
    pub const fn ambient(&self) -> Option<&[u16; PIXELS]> {
        self.ambient.as_ref()
    }
}

/// Driver for one TeraRanger Evo 64px.
pub struct EvoPx64<IO> {
    /// Byte link to the sensor.
    link: Link<IO>,
    /// Frame sync, set to the frame length of the configured output mode.
    sync: FrameSync<FULL_FRAME_LEN>,
    /// Configured frame content.
    output_mode: OutputMode,
    /// Host interface of the sensor.
    interface: Interface,
}

impl<IO: Read + Write> EvoPx64<IO> {
    /// Configures the sensor on `io` and returns the driver.
    ///
    /// The function selects the output mode and the measurement mode. On
    /// [`Interface::Usb`] it stops the output before and starts it after. It waits for the ACK
    /// of each command.
    ///
    /// # Errors
    ///
    /// - [`Error::Io`] or [`Error::EndOfStream`] if the transport fails.
    /// - [`Error::Nack`] if the sensor rejects a command.
    /// - [`Error::NoAck`] if the sensor does not reply to a command.
    pub fn new(io: IO, config: Config) -> Result<Self, Error<IO::Error>> {
        let usb = config.interface == Interface::Usb;
        let mut link = Link::new(io);
        if usb {
            link.command(&STOP_OUTPUT, ACK_HEADER, MAX_ACK_SKIP)?;
        }

        link.command(&config.output_mode.command(), ACK_HEADER, MAX_ACK_SKIP)?;
        link.command(&config.measurement_mode.command(), ACK_HEADER, MAX_ACK_SKIP)?;
        if usb {
            link.command(&START_OUTPUT, ACK_HEADER, MAX_ACK_SKIP)?;
        }

        Ok(Self {
            link,
            sync: FrameSync::new(DISTANCE_HEADER, config.output_mode.frame_len()),
            output_mode: config.output_mode,
            interface: config.interface,
        })
    }

    /// Reads the next valid frame. It blocks until a frame is available.
    ///
    /// # Errors
    ///
    /// - [`Error::Io`] or [`Error::EndOfStream`] if the transport fails.
    /// - [`Error::NoFrame`] if no valid frame occurs in a bounded number of bytes.
    pub fn read(&mut self) -> Result<Frame, Error<IO::Error>> {
        let output_mode = self.output_mode;
        for _ in 0..MAX_FRAME_SEARCH {
            let byte = self.link.next_byte()?;
            if let Some(frame) = self.sync.push(byte, |b| decode(b, output_mode)) {
                return Ok(frame);
            }
        }

        Err(Error::NoFrame)
    }

    /// Returns the transport. On [`Interface::Usb`] it stops the frame output first.
    ///
    /// # Errors
    ///
    /// - [`Error::Io`] or [`Error::EndOfStream`] if the transport fails.
    /// - [`Error::Nack`] if the sensor rejects the command.
    /// - [`Error::NoAck`] if the sensor does not reply to the command.
    ///
    /// The transport is lost on error.
    pub fn release(mut self) -> Result<IO, Error<IO::Error>> {
        if self.interface == Interface::Usb {
            self.link.command(&STOP_OUTPUT, ACK_HEADER, MAX_ACK_SKIP)?;
        }

        Ok(self.link.into_inner())
    }
}

/// Decodes a candidate frame. Returns `None` if the trailer or the CRC-32 is not correct.
///
/// Layout: `0x11`, 64 packed range values, in ambient mode `0x13` and 64 packed ambient
/// values, `0x80` padding to a multiple of 4 bytes, 8 CRC nibble bytes, `'\n'`. The CRC covers all bytes before the
/// nibbles.
fn decode(bytes: &[u8], output_mode: OutputMode) -> Option<Frame> {
    let (&trailer, body) = bytes.split_last()?;
    if trailer != TRAILER {
        return None;
    }

    let (payload, nibbles) = body.split_at_checked(body.len().checked_sub(CRC_LEN)?)?;
    if crc32_mpeg2(payload) != crc_from_nibbles(nibbles) {
        return None;
    }

    let distances = unpack(payload.get(1..=BLOCK_LEN)?).map(|raw| Reading::from_raw(raw, TOO_FAR));
    let ambient = match output_mode {
        OutputMode::Distance => None,
        OutputMode::DistanceAndAmbient => Some(decode_ambient(payload)?),
    };

    Some(Frame { distances, ambient })
}

/// Decodes the ambient block that follows the range block.
fn decode_ambient(payload: &[u8]) -> Option<[u16; PIXELS]> {
    let start = BLOCK_LEN + 1;
    if *payload.get(start)? != AMBIENT_HEADER {
        return None;
    }

    Some(unpack(payload.get(start + 1..=start + BLOCK_LEN)?))
}

/// Joins 8 nibble bytes (high nibble first) into a CRC-32 value.
fn crc_from_nibbles(nibbles: &[u8]) -> u32 {
    nibbles
        .iter()
        .fold(0, |crc, &n| (crc << 4) | u32::from(n & 0x0F))
}

/// Unpacks 64 14-bit values. Each value uses 2 bytes with 7 data bits each, high byte first.
fn unpack(block: &[u8]) -> [u16; PIXELS] {
    let mut values = [0; PIXELS];
    for (value, pair) in values.iter_mut().zip(block.as_chunks::<2>().0) {
        *value = ((u16::from(pair[0]) << 7) | u16::from(pair[1] & 0x7F)) & 0x3FFF;
    }

    values
}

/// Tells if `command` ends with its CRC-8. Only the tests use it.
#[cfg(test)]
fn has_valid_crc(command: &[u8]) -> bool {
    command
        .split_last()
        .is_some_and(|(crc, body)| crate::crc::crc8(body) == *crc)
}

#[cfg(test)]
mod tests {
    extern crate std;

    use std::vec::Vec;

    use proptest::prelude::*;

    use super::{
        ACK_HEADER, CRC_LEN, Config, EvoPx64, FULL_FRAME_LEN, Interface, MeasurementMode,
        OutputMode, PIXELS, START_OUTPUT, STOP_OUTPUT, has_valid_crc,
    };
    use crate::{
        Reading,
        crc::crc32_mpeg2,
        link::tests::{MockIo, ack},
    };

    /// Packs one 14-bit value into 2 bytes with 7 data bits each.
    fn pack(value: u16) -> [u8; 2] {
        let [hi, lo] = ((value << 1) & 0x7F00 | (value & 0x7F)).to_be_bytes();
        [hi, lo]
    }

    /// Builds a [`OutputMode::DistanceAndAmbient`] frame.
    fn full_frame(distances: &[u16; PIXELS], ambient: &[u16; PIXELS]) -> Vec<u8> {
        let mut bytes = std::vec![0x11];
        bytes.extend(distances.iter().flat_map(|&d| pack(d)));
        bytes.push(0x13);
        bytes.extend(ambient.iter().flat_map(|&a| pack(a)));
        bytes.resize(FULL_FRAME_LEN - CRC_LEN - 1, 0x80);
        let crc = crc32_mpeg2(&bytes);
        bytes.extend(
            (0..CRC_LEN)
                .rev()
                .map(|i| u8::try_from((crc >> (4 * i)) & 0x0F).expect("nibble fits u8")),
        );
        bytes.push(b'\n');
        bytes
    }

    #[test]
    fn command_constants_have_valid_crc() {
        let commands: [&[u8]; 6] = [
            &START_OUTPUT,
            &STOP_OUTPUT,
            &OutputMode::Distance.command(),
            &OutputMode::DistanceAndAmbient.command(),
            &MeasurementMode::CloseRange.command(),
            &MeasurementMode::Fast.command(),
        ];
        for command in commands {
            assert!(has_valid_crc(command), "{command:02X?}");
        }
    }

    #[test]
    fn configures_then_reads_full_frame() {
        let mut distances = [2500; PIXELS];
        distances[0] = 0;
        distances[1] = 1;
        distances[2] = 0x3FFF;
        let ambient = core::array::from_fn(|i| u16::try_from(i * 100).expect("fits u16"));
        let mut rx = Vec::new();
        for _ in 0..4 {
            rx.extend_from_slice(&ack(ACK_HEADER, 0x00, 0));
        }
        rx.extend(full_frame(&distances, &ambient));

        let mut sensor =
            EvoPx64::new(MockIo::new(&rx), Config::default()).expect("mock sends 4 ACKs");
        let frame = sensor.read().expect("mock sends one valid frame");

        assert_eq!(
            frame.distances()[..4],
            [
                Reading::TooClose,
                Reading::Invalid,
                Reading::TooFar,
                Reading::Distance(2500)
            ]
        );
        assert_eq!(frame.ambient(), Some(&ambient));
    }

    #[test]
    fn uart_skips_usb_output_commands() {
        let mut rx = Vec::new();
        for _ in 0..2 {
            rx.extend_from_slice(&ack(ACK_HEADER, 0x00, 0));
        }
        let config = Config {
            interface: Interface::Uart,
            ..Config::default()
        };

        let sensor = EvoPx64::new(MockIo::new(&rx), config).expect("mock sends 2 ACKs");
        let io = sensor.release().expect("UART release sends no command");

        let mut sent = OutputMode::DistanceAndAmbient.command().to_vec();
        sent.extend(MeasurementMode::CloseRange.command());
        assert_eq!(io.tx, sent);
    }

    proptest! {
        /// A frame after noise without header bytes decodes to exactly the encoded values.
        #[test]
        fn frame_survives_noise_prefix(
            distances in proptest::collection::vec(0..=0x3FFF_u16, PIXELS),
            ambient in proptest::collection::vec(0..=0x3FFF_u16, PIXELS),
            noise in proptest::collection::vec(any::<u8>().prop_filter("no frame header", |&b| b != 0x11), 0..300),
        ) {
            let distances: [u16; PIXELS] = distances.try_into().expect("strategy yields 64 values");
            let ambient: [u16; PIXELS] = ambient.try_into().expect("strategy yields 64 values");
            let mut rx = Vec::new();
            for _ in 0..4 {
                rx.extend_from_slice(&ack(ACK_HEADER, 0x00, 0));
            }
            rx.extend(noise);
            rx.extend(full_frame(&distances, &ambient));

            let mut sensor = EvoPx64::new(MockIo::new(&rx), Config::default()).expect("mock sends 4 ACKs");
            let frame = sensor.read().expect("mock sends one valid frame");

            prop_assert_eq!(frame.distances(), &distances.map(|d| Reading::from_raw(d, 0x3FFF)));
            prop_assert_eq!(frame.ambient(), Some(&ambient));
        }
    }
}
