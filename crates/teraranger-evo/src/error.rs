//! Driver error type.

use core::fmt;

/// Error of a sensor driver operation.
///
/// `E` is the error type of the underlying [`embedded_io`] transport.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error<E> {
    /// The transport failed to read or write. This includes read timeouts.
    Io(E),
    /// The transport reported the end of the stream. The sensor is gone.
    EndOfStream,
    /// The sensor replied to a command with a negative acknowledgement.
    Nack,
    /// The sensor did not acknowledge a command in the byte limit of the driver.
    NoAck,
    /// The driver found no valid frame in the byte limit of the driver.
    ///
    /// The cause is usually a wrong mode setting, line noise or a different sensor.
    NoFrame,
    /// A response has an incorrect CRC-8.
    Checksum,
    /// The I2C address is not a 7-bit address for general use (`0x08..=0x77`).
    InvalidAddress,
}

impl<E: fmt::Debug> fmt::Display for Error<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "transport error: {e:?}"),
            Self::EndOfStream => f.write_str("transport reached end of stream"),
            Self::Nack => f.write_str("sensor rejected the command"),
            Self::NoAck => f.write_str("sensor did not acknowledge the command"),
            Self::NoFrame => f.write_str("no valid frame received"),
            Self::Checksum => f.write_str("response has an incorrect checksum"),
            Self::InvalidAddress => f.write_str("I2C address is not in 0x08..=0x77"),
        }
    }
}

impl<E: fmt::Debug> core::error::Error for Error<E> {}
