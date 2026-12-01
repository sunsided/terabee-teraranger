//! Checksum of the Terabee protocol.

/// Calculates the CRC-8/SMBUS checksum of `data`.
///
/// Parameters: polynomial `0x07`, initial value `0x00`, no reflection, no final XOR. The Evo
/// sensors use it for I²C distance responses, serial commands, ACK replies and Evo Mini range
/// frames.
#[must_use]
pub fn crc8(data: &[u8]) -> u8 {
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

#[cfg(test)]
mod tests {
    use super::crc8;

    #[test]
    fn crc8_matches_smbus_check_value() {
        assert_eq!(crc8(b"123456789"), 0xF4);
    }
}
