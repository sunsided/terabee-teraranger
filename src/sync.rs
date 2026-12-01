//! Frame synchronization on a byte stream.

/// Finds fixed-length frames that start with a header byte in a byte stream.
///
/// The sensors stream frames without a length field. A header byte can also occur in the
/// payload, so the caller validates each candidate (CRC). When a candidate is not valid,
/// the sync drops its first byte and continues at the next header byte in the buffer.
///
/// `N` is the buffer capacity in bytes. It must be at least the frame length.
pub(crate) struct FrameSync<const N: usize> {
    /// Byte that starts each frame.
    header: u8,
    /// Length of one frame in bytes. Always in `1..=N`.
    frame_len: usize,
    /// Bytes of the current candidate. Only `buf[..len]` is valid.
    buf: [u8; N],
    /// Number of valid bytes in `buf`. Always less than `frame_len` between calls.
    len: usize,
}

impl<const N: usize> FrameSync<N> {
    /// Creates a sync for frames of `frame_len` bytes that start with `header`.
    ///
    /// # Panics
    ///
    /// Panics if `frame_len` is zero or larger than `N`. The drivers use only constant lengths.
    pub(crate) const fn new(header: u8, frame_len: usize) -> Self {
        assert!(
            frame_len > 0 && frame_len <= N,
            "frame length must fit the buffer"
        );

        Self {
            header,
            frame_len,
            buf: [0; N],
            len: 0,
        }
    }

    /// Adds one byte from the stream.
    ///
    /// When the byte completes a candidate frame, the function calls `decode` with the
    /// candidate. It returns the decoded frame, or `None` if no valid frame is complete.
    pub(crate) fn push<T>(
        &mut self,
        byte: u8,
        decode: impl FnOnce(&[u8]) -> Option<T>,
    ) -> Option<T> {
        if self.len == 0 && byte != self.header {
            return None;
        }

        self.append(byte);
        if self.len < self.frame_len {
            return None;
        }

        let frame = decode(self.candidate());
        if frame.is_some() {
            self.len = 0;
        } else {
            self.resync();
        }

        frame
    }

    /// Appends `byte` to the candidate.
    ///
    /// The caller checks that the candidate is not yet complete.
    fn append(&mut self, byte: u8) {
        let slot = self
            .buf
            .get_mut(self.len)
            .expect("len < frame_len <= N between calls to push()");
        *slot = byte;
        self.len = self
            .len
            .checked_add(1)
            .expect("len < N, so len + 1 does not overflow");
    }

    /// Returns the complete candidate frame.
    fn candidate(&self) -> &[u8] {
        self.buf
            .get(..self.frame_len)
            .expect("frame_len <= N: checked in new()")
    }

    /// Drops the first byte and moves the buffer to the next header byte.
    fn resync(&mut self) {
        let candidate = self
            .buf
            .get(..self.len)
            .expect("len == frame_len <= N: called with a full candidate");
        let next = candidate
            .iter()
            .enumerate()
            .skip(1)
            .find(|&(_, &b)| b == self.header)
            .map_or(self.len, |(index, _)| index);

        self.buf.copy_within(next..self.len, 0);
        self.len = self
            .len
            .checked_sub(next)
            .expect("next <= len: find() searches inside the candidate");
    }
}

#[cfg(test)]
mod tests {
    use super::FrameSync;

    /// Accepts a candidate when its last byte is `0xEE`.
    fn ends_with_marker(frame: &[u8]) -> Option<[u8; 3]> {
        (frame.last() == Some(&0xEE)).then(|| frame.try_into().expect("frame length is 3"))
    }

    /// Feeds `bytes` and collects all decoded frames.
    fn feed(bytes: &[u8]) -> std::vec::Vec<[u8; 3]> {
        let mut sync = FrameSync::<3>::new(0xAA, 3);

        bytes
            .iter()
            .filter_map(|&b| sync.push(b, ends_with_marker))
            .collect()
    }

    extern crate std;

    #[test]
    fn skips_garbage_before_header() {
        assert_eq!(feed(&[1, 2, 0xAA, 5, 0xEE]), [[0xAA, 5, 0xEE]]);
    }

    #[test]
    fn resyncs_on_header_byte_inside_bad_candidate() {
        assert_eq!(feed(&[0xAA, 0xAA, 7, 0xEE]), [[0xAA, 7, 0xEE]]);
    }

    #[test]
    fn decodes_back_to_back_frames() {
        assert_eq!(
            feed(&[0xAA, 1, 0xEE, 0xAA, 2, 0xEE]),
            [[0xAA, 1, 0xEE], [0xAA, 2, 0xEE]]
        );
    }
}
