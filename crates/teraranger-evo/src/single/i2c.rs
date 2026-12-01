//! Driver for the I2C interface of the single-pixel TeraRanger Evo models.
//!
//! The single-pixel Evo has the I2C commands of the Evo Mini, except `CHANGE_MODE`
//! ([`teraranger_evo_registers`]). This driver wraps [`EvoMiniI2c`] and leaves out
//! [`EvoMiniI2c::set_range_mode`]. The I2C interface uses 3.3 V logic at up to 400 kHz.
//!
//! This driver is not yet tested on a real sensor.

use embedded_hal::{delay::DelayNs, i2c::I2c};

use crate::mini::i2c::EvoMiniI2c;
pub use crate::mini::i2c::{DEFAULT_ADDRESS, WHO_AM_I_VALUE};
use crate::{Error, Reading};

/// Driver for one single-pixel TeraRanger Evo on an I2C bus.
pub struct EvoSingleI2c<I2C>(EvoMiniI2c<I2C>);

impl<I2C: I2c> EvoSingleI2c<I2C> {
    /// Creates a driver for the sensor at the 7-bit `address`.
    ///
    /// The function does not access the bus. Use [`DEFAULT_ADDRESS`] for a new sensor.
    pub const fn new(i2c: I2C, address: u8) -> Self {
        Self(EvoMiniI2c::new(i2c, address))
    }

    /// Reads the latest distance measurement. See [`EvoMiniI2c::read`].
    ///
    /// # Errors
    ///
    /// - [`Error::Io`] if an I2C transfer fails.
    /// - [`Error::Checksum`] if the CRC-8 of the response is not correct.
    pub fn read(&mut self, delay: &mut impl DelayNs) -> Result<Reading, Error<I2C::Error>> {
        self.0.read(delay)
    }

    /// Reads the identification byte of the device. A TeraRanger Evo sends
    /// [`WHO_AM_I_VALUE`].
    ///
    /// # Errors
    ///
    /// [`Error::Io`] if an I2C transfer fails.
    pub fn who_am_i(&mut self) -> Result<u8, Error<I2C::Error>> {
        self.0.who_am_i()
    }

    /// Changes the I2C address of the sensor. See [`EvoMiniI2c::set_address`].
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidAddress`] if `address` is not in `0x08..=0x77`.
    /// - [`Error::Io`] if the I2C transfer fails.
    pub fn set_address(&mut self, address: u8) -> Result<(), Error<I2C::Error>> {
        self.0.set_address(address)
    }

    /// Returns the 7-bit I2C address that the driver uses.
    #[must_use]
    pub const fn address(&self) -> u8 {
        self.0.address()
    }

    /// Returns the I2C bus.
    pub fn release(self) -> I2C {
        self.0.release()
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::{DEFAULT_ADDRESS, EvoSingleI2c};
    use crate::Reading;
    use crate::mini::i2c::tests::{MockI2c, NoDelay, response};

    #[test]
    fn reads_distance_and_identifies() {
        let bus = MockI2c {
            reads: std::vec![response(5321), std::vec![0xA1]],
            ..MockI2c::default()
        };
        let mut sensor = EvoSingleI2c::new(bus, DEFAULT_ADDRESS);

        assert_eq!(sensor.read(&mut NoDelay), Ok(Reading::Distance(5321)));
        assert_eq!(sensor.who_am_i(), Ok(0xA1));
        assert_eq!(
            sensor.release().writes,
            [(0x31, std::vec![0x00]), (0x31, std::vec![0x01])]
        );
    }
}
