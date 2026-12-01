//! Buffered byte link to a sensor.

use embedded_io::{Read, Write};

use crate::{Error, crc::crc8};

/// Capacity of the receive buffer in bytes.
const RX_BUFFER_LEN: usize = 64;

/// Length of an ACK reply in bytes: header, command echo, status, CRC-8.
const ACK_LEN: usize = 4;

/// Byte link to a sensor with a small receive buffer.
///
/// The buffer lets the driver read the transport in chunks but decode byte by byte. On a
/// host serial port this prevents one system call per byte.
pub(crate) struct Link<IO> {
    /// Transport to the sensor.
    io: IO,
    /// Received bytes. Only `rx[start..end]` is not yet consumed.
    rx: [u8; RX_BUFFER_LEN],
    /// Index of the next byte to consume. Always `start <= end`.
    start: usize,
    /// End of the received bytes. Always `end <= RX_BUFFER_LEN`.
    end: usize,
}

impl<IO: Read + Write> Link<IO> {
    /// Creates a link on `io` with an empty receive buffer.
    pub(crate) const fn new(io: IO) -> Self {
        Self {
            io,
            rx: [0; RX_BUFFER_LEN],
            start: 0,
            end: 0,
        }
    }

    /// Returns the transport. Bytes in the receive buffer are lost.
    pub(crate) fn into_inner(self) -> IO {
        self.io
    }

    /// Returns the next byte from the sensor. It blocks until a byte is available.
    ///
    /// # Errors
    ///
    /// - [`Error::Io`] if the transport fails or times out.
    /// - [`Error::EndOfStream`] if the transport has no more bytes.
    pub(crate) fn next_byte(&mut self) -> Result<u8, Error<IO::Error>> {
        if self.start == self.end {
            self.fill()?;
        }

        let byte = *self
            .rx
            .get(self.start)
            .expect("start < end <= RX_BUFFER_LEN: fill() refills an empty buffer above");
        self.start = self
            .start
            .checked_add(1)
            .expect("start < RX_BUFFER_LEN, so start + 1 does not overflow");

        Ok(byte)
    }

    /// Reads the next chunk from the transport into the empty receive buffer.
    fn fill(&mut self) -> Result<(), Error<IO::Error>> {
        let count = self.io.read(&mut self.rx).map_err(Error::Io)?;
        if count == 0 {
            return Err(Error::EndOfStream);
        }

        self.start = 0;
        self.end = count;

        Ok(())
    }

    /// Sends `command` and waits for its ACK reply.
    ///
    /// The sensor can stream range frames before the reply. The function skips at most
    /// `max_skip` bytes to find a reply that starts with `ack_header` and has a valid CRC-8.
    ///
    /// # Errors
    ///
    /// - [`Error::Io`] or [`Error::EndOfStream`] if the transport fails.
    /// - [`Error::Nack`] if the sensor rejects the command.
    /// - [`Error::NoAck`] if no reply arrives in `max_skip` bytes.
    pub(crate) fn command(
        &mut self,
        command: &[u8],
        ack_header: u8,
        max_skip: usize,
    ) -> Result<(), Error<IO::Error>> {
        self.send(command)?;

        self.wait_for_ack(ack_header, max_skip)
    }

    /// Sends `command` and does not wait for a reply.
    ///
    /// # Errors
    ///
    /// [`Error::Io`] if the transport fails.
    pub(crate) fn send(&mut self, command: &[u8]) -> Result<(), Error<IO::Error>> {
        self.io.write_all(command).map_err(Error::Io)?;

        self.io.flush().map_err(Error::Io)
    }

    /// Scans the byte stream for an ACK reply. See [`Link::command`].
    fn wait_for_ack(&mut self, ack_header: u8, max_skip: usize) -> Result<(), Error<IO::Error>> {
        // A zero header never matches, so the initial window cannot give a false reply.
        let mut window = [0; ACK_LEN];
        for _ in 0..max_skip.saturating_add(ACK_LEN) {
            window.rotate_left(1);
            window[ACK_LEN - 1] = self.next_byte()?;
            if is_ack_reply(window, ack_header) {
                return if window[2] == 0 {
                    Ok(())
                } else {
                    Err(Error::Nack)
                };
            }
        }

        Err(Error::NoAck)
    }
}

/// Tells if `window` is an ACK reply with `ack_header` and a valid CRC-8.
fn is_ack_reply(window: [u8; ACK_LEN], ack_header: u8) -> bool {
    window[0] == ack_header && crc8(&window[..ACK_LEN - 1]) == window[ACK_LEN - 1]
}

#[cfg(test)]
pub(crate) mod tests {
    extern crate std;

    use std::vec::Vec;

    use super::Link;
    use crate::{Error, crc::crc8};

    /// In-memory transport. It replays `rx` and records all written bytes.
    #[derive(Debug, Default)]
    pub(crate) struct MockIo {
        /// Bytes that the sensor sends. Reads consume them from the front.
        pub(crate) rx: Vec<u8>,
        /// Bytes that the driver wrote.
        pub(crate) tx: Vec<u8>,
    }

    impl MockIo {
        /// Creates a transport that replays `rx`.
        pub(crate) fn new(rx: &[u8]) -> Self {
            Self {
                rx: rx.to_vec(),
                tx: Vec::new(),
            }
        }
    }

    impl embedded_io::ErrorType for MockIo {
        type Error = embedded_io::ErrorKind;
    }

    impl embedded_io::Read for MockIo {
        fn read(&mut self, buf: &mut [u8]) -> Result<usize, Self::Error> {
            let count = buf.len().min(self.rx.len());
            buf[..count].copy_from_slice(&self.rx[..count]);
            self.rx.drain(..count);
            Ok(count)
        }
    }

    impl embedded_io::Write for MockIo {
        fn write(&mut self, buf: &[u8]) -> Result<usize, Self::Error> {
            self.tx.extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> Result<(), Self::Error> {
            Ok(())
        }
    }

    /// Builds an ACK reply with `header`, command echo `echo` and `status`.
    pub(crate) fn ack(header: u8, echo: u8, status: u8) -> [u8; 4] {
        let body = [header, echo, status];
        [header, echo, status, crc8(&body)]
    }

    #[test]
    fn command_skips_stream_bytes_before_ack() {
        let mut rx = std::vec![0x12, 0x54, 0x01, 0x02];
        rx.extend_from_slice(&ack(0x12, 0x01, 0));
        let mut link = Link::new(MockIo::new(&rx));

        assert_eq!(link.command(&[0xAB], 0x12, 16), Ok(()));
        assert_eq!(link.into_inner().tx, [0xAB]);
    }

    #[test]
    fn command_reports_nack() {
        let mut link = Link::new(MockIo::new(&ack(0x12, 0x01, 1)));

        assert_eq!(link.command(&[0xAB], 0x12, 16), Err(Error::Nack));
    }

    #[test]
    fn command_gives_up_after_limit() {
        let mut link = Link::new(MockIo::new(&[0x55; 32]));

        assert_eq!(link.command(&[0xAB], 0x12, 8), Err(Error::NoAck));
    }

    #[test]
    fn empty_transport_is_end_of_stream() {
        let mut link = Link::new(MockIo::default());

        assert_eq!(link.next_byte(), Err(Error::EndOfStream));
    }
}
