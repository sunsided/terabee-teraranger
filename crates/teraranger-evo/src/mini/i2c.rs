//! Driver for the I2C interface of the TeraRanger Evo Mini.
//!
//! The I2C interface uses 3.3 V logic at up to 400 kHz. It supports only the 1 pixel mode, in
//! short and long range. The sensor has 10 kΩ pull-up resistors on SDA and SCL: do not add more
//! on the same bus. The sensor measures continuously. A read gives the latest measurement.
//!
//! The command bytes and response formats come from the
//! [`teraranger_evo_registers`] crate (Evo Mini user manual, section 6). This driver is
//! not yet tested on a real sensor.

use embedded_hal::{delay::DelayNs, i2c::I2c};
use teraranger_evo_registers::prelude::{FromBits, ToBits, TryFromBits};
use teraranger_evo_registers::{BaseAddress, Distance, RESPONSE_DELAY_US, RegisterAddress, WhoAmI};

use super::RangeMode;
use crate::{Error, Reading};

/// Factory default 7-bit I2C address of the sensor.
pub const DEFAULT_ADDRESS: u8 = teraranger_evo_registers::DEFAULT_DEVICE_ADDRESS;

/// Response of an Evo Mini to `WHO_AM_I`.
pub const WHO_AM_I_VALUE: u8 = WhoAmI::TERARANGER_EVO;

/// Driver for one TeraRanger Evo Mini on an I2C bus.
pub struct EvoMiniI2c<I2C> {
    /// I2C bus with the sensor.
    i2c: I2C,
    /// 7-bit I2C address of the sensor.
    address: u8,
}

impl<I2C: I2c> EvoMiniI2c<I2C> {
    /// Creates a driver for the sensor at the 7-bit `address`.
    ///
    /// The function does not access the bus. Use [`DEFAULT_ADDRESS`] for a new sensor.
    pub const fn new(i2c: I2C, address: u8) -> Self {
        Self { i2c, address }
    }

    /// Reads the latest distance measurement.
    ///
    /// The function sends `TRIGGER READING`, waits 500 µs with `delay`, then reads the
    /// response: a big-endian `u16` in millimeters and its CRC-8.
    ///
    /// # Errors
    ///
    /// - [`Error::Io`] if an I2C transfer fails.
    /// - [`Error::Checksum`] if the CRC-8 of the response is not correct.
    pub fn read(&mut self, delay: &mut impl DelayNs) -> Result<Reading, Error<I2C::Error>> {
        self.i2c
            .write(self.address, &[RegisterAddress::TriggerReading.addr()])
            .map_err(Error::Io)?;
        delay.delay_us(RESPONSE_DELAY_US);

        let mut response = [0; 3];
        self.i2c
            .read(self.address, &mut response)
            .map_err(Error::Io)?;

        let distance = Distance::try_from_bits(response).map_err(|_| Error::Checksum)?;

        Ok(Reading::from_raw(distance.raw(), Distance::TOO_FAR))
    }

    /// Reads the identification byte of the device.
    ///
    /// An Evo Mini sends [`WHO_AM_I_VALUE`].
    ///
    /// # Errors
    ///
    /// [`Error::Io`] if an I2C transfer fails.
    pub fn who_am_i(&mut self) -> Result<u8, Error<I2C::Error>> {
        self.i2c
            .write(self.address, &[RegisterAddress::WhoAmI.addr()])
            .map_err(Error::Io)?;

        let mut response = [0];
        self.i2c
            .read(self.address, &mut response)
            .map_err(Error::Io)?;
        let [byte] = response;

        Ok(WhoAmI::from_bits(byte).value())
    }

    /// Changes the range mode.
    ///
    /// The sensor returns to [`RangeMode::Long`] at power on.
    ///
    /// # Errors
    ///
    /// [`Error::Io`] if the I2C transfer fails.
    pub fn set_range_mode(&mut self, range_mode: RangeMode) -> Result<(), Error<I2C::Error>> {
        self.i2c
            .write(
                self.address,
                &[
                    RegisterAddress::ChangeMode.addr(),
                    teraranger_evo_registers::RangeMode::from(range_mode).to_bits(),
                ],
            )
            .map_err(Error::Io)
    }

    /// Changes the I2C address of the sensor to the 7-bit `address`.
    ///
    /// The sensor keeps the new address after power off. The driver uses the new address for
    /// all next transfers.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidAddress`] if `address` is not in `0x08..=0x77`. The function then
    ///   does not access the bus.
    /// - [`Error::Io`] if the I2C transfer fails.
    pub fn set_address(&mut self, address: u8) -> Result<(), Error<I2C::Error>> {
        let base_address = BaseAddress::new(address).ok_or(Error::InvalidAddress)?;
        self.i2c
            .write(
                self.address,
                &[
                    RegisterAddress::ChangeBaseAddr.addr(),
                    base_address.to_bits(),
                ],
            )
            .map_err(Error::Io)?;
        self.address = address;

        Ok(())
    }

    /// Returns the 7-bit I2C address that the driver uses.
    #[must_use]
    pub const fn address(&self) -> u8 {
        self.address
    }

    /// Returns the I2C bus.
    pub fn release(self) -> I2C {
        self.i2c
    }
}

#[cfg(test)]
pub(crate) mod tests {
    extern crate std;

    use std::vec::Vec;

    use embedded_hal::i2c::{ErrorKind, ErrorType, I2c, Operation};

    use super::{DEFAULT_ADDRESS, EvoMiniI2c};
    use crate::mini::RangeMode;
    use crate::{Error, Reading, crc::crc8};

    /// I2C bus mock. It records writes and answers reads from a queue.
    #[derive(Debug, Default)]
    pub(crate) struct MockI2c {
        /// Address and bytes of each write.
        pub(crate) writes: Vec<(u8, Vec<u8>)>,
        /// Responses for the next reads, in order.
        pub(crate) reads: Vec<Vec<u8>>,
    }

    impl ErrorType for MockI2c {
        type Error = ErrorKind;
    }

    impl I2c for MockI2c {
        fn transaction(
            &mut self,
            address: u8,
            operations: &mut [Operation<'_>],
        ) -> Result<(), Self::Error> {
            for operation in operations {
                match operation {
                    Operation::Write(bytes) => self.writes.push((address, bytes.to_vec())),
                    Operation::Read(buffer) => {
                        let response = self.reads.remove(0);
                        buffer.copy_from_slice(&response);
                    }
                }
            }

            Ok(())
        }
    }

    /// Delay mock that does not wait.
    pub(crate) struct NoDelay;

    impl embedded_hal::delay::DelayNs for NoDelay {
        fn delay_ns(&mut self, _ns: u32) {}
    }

    /// Builds a distance response for `raw`.
    pub(crate) fn response(raw: u16) -> Vec<u8> {
        let [high, low] = raw.to_be_bytes();
        std::vec![high, low, crc8(&[high, low])]
    }

    #[test]
    fn read_triggers_then_decodes() {
        let bus = MockI2c {
            reads: std::vec![response(1821), response(0xFFFF)],
            ..MockI2c::default()
        };
        let mut sensor = EvoMiniI2c::new(bus, DEFAULT_ADDRESS);

        assert_eq!(sensor.read(&mut NoDelay), Ok(Reading::Distance(1821)));
        assert_eq!(sensor.read(&mut NoDelay), Ok(Reading::TooFar));
        assert_eq!(
            sensor.release().writes,
            [(0x31, std::vec![0x00]), (0x31, std::vec![0x00])]
        );
    }

    #[test]
    fn read_rejects_bad_crc() {
        let bus = MockI2c {
            reads: std::vec![std::vec![0x07, 0x1D, 0x00]],
            ..MockI2c::default()
        };
        let mut sensor = EvoMiniI2c::new(bus, DEFAULT_ADDRESS);

        assert_eq!(sensor.read(&mut NoDelay), Err(Error::Checksum));
    }

    #[test]
    fn set_range_mode_sends_mode_code() {
        let mut sensor = EvoMiniI2c::new(MockI2c::default(), DEFAULT_ADDRESS);

        assert_eq!(sensor.set_range_mode(RangeMode::Short), Ok(()));
        assert_eq!(sensor.set_range_mode(RangeMode::Long), Ok(()));
        assert_eq!(
            sensor.release().writes,
            [(0x31, std::vec![0x02, 0x01]), (0x31, std::vec![0x02, 0x03])]
        );
    }

    #[test]
    fn set_address_validates_then_switches() {
        let mut sensor = EvoMiniI2c::new(MockI2c::default(), DEFAULT_ADDRESS);

        assert_eq!(sensor.set_address(0x80), Err(Error::InvalidAddress));
        assert_eq!(sensor.set_address(0x42), Ok(()));
        assert_eq!(sensor.address(), 0x42);
        assert_eq!(sensor.release().writes, [(0x31, std::vec![0xA2, 0x42])]);
    }
}
