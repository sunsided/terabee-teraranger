//! Shared helpers for the fuzz targets.

use core::convert::Infallible;

/// Sensor transport that replays fuzz input and discards everything the driver writes.
///
/// A read returns `Ok(0)` once the input is used up, so every driver loop ends with
/// `Error::EndOfStream`.
pub struct ByteStream<'a> {
    /// Bytes that the sensor has not sent yet.
    remaining: &'a [u8],
}

impl<'a> ByteStream<'a> {
    /// Creates a transport that replays `input`.
    #[must_use]
    pub const fn new(input: &'a [u8]) -> Self {
        Self { remaining: input }
    }
}

impl embedded_io::ErrorType for ByteStream<'_> {
    type Error = Infallible;
}

impl embedded_io::Read for ByteStream<'_> {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize, Self::Error> {
        let count = buf.len().min(self.remaining.len());
        let (head, tail) = self.remaining.split_at(count);
        buf[..count].copy_from_slice(head);
        self.remaining = tail;

        Ok(count)
    }
}

impl embedded_io::Write for ByteStream<'_> {
    fn write(&mut self, buf: &[u8]) -> Result<usize, Self::Error> {
        Ok(buf.len())
    }

    fn flush(&mut self) -> Result<(), Self::Error> {
        Ok(())
    }
}
