//! Checksums of the Terabee serial protocol.

/// Calculates the CRC-8/SMBUS checksum of `data`.
///
/// Parameters: polynomial `0x07`, initial value `0x00`, no reflection, no final XOR. The
/// sensors use it for commands, ACK replies and Evo Mini range frames.
pub(crate) fn crc8(data: &[u8]) -> u8 {
    data.iter().fold(0, |crc, &byte| {
        (0..8).fold(crc ^ byte, |c, _| {
            if c & 0x80 == 0 {
                c << 1
            } else {
                (c << 1) ^ 0x07
            }
        })
    })
}

/// Calculates the CRC-32/MPEG-2 checksum of `data`.
///
/// Parameters: polynomial `0x04C1_1DB7`, initial value `0xFFFF_FFFF`, no reflection, no
/// final XOR. The Evo 64px uses it for its range frames.
pub(crate) fn crc32_mpeg2(data: &[u8]) -> u32 {
    data.iter().fold(u32::MAX, |crc, &byte| {
        (0..8).fold(crc ^ (u32::from(byte) << 24), |c, _| {
            if c & 0x8000_0000 == 0 {
                c << 1
            } else {
                (c << 1) ^ 0x04C1_1DB7
            }
        })
    })
}

#[cfg(test)]
mod tests {
    extern crate std;

    use proptest::prelude::*;

    use super::{crc8, crc32_mpeg2};

    /// Standard check input of the CRC catalogue.
    const CHECK_INPUT: &[u8] = b"123456789";

    #[test]
    fn crc8_matches_smbus_check_value() {
        assert_eq!(crc8(CHECK_INPUT), 0xF4);
    }

    #[test]
    fn crc32_matches_mpeg2_check_value() {
        assert_eq!(crc32_mpeg2(CHECK_INPUT), 0x0376_E6E7);
    }

    proptest! {
        /// Appending the CRC-8 to any message gives a zero residue.
        #[test]
        fn crc8_residue_is_zero(data in proptest::collection::vec(any::<u8>(), 0..256)) {
            let mut framed = data.clone();
            framed.push(crc8(&data));

            prop_assert_eq!(crc8(&framed), 0);
        }

        /// Appending the big-endian CRC-32/MPEG-2 to any message gives a zero residue.
        #[test]
        fn crc32_residue_is_zero(data in proptest::collection::vec(any::<u8>(), 0..512)) {
            let mut framed = data.clone();
            framed.extend(crc32_mpeg2(&data).to_be_bytes());

            prop_assert_eq!(crc32_mpeg2(&framed), 0);
        }
    }
}
