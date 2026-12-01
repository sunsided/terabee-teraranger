//! Typed map of the Terabee TeraRanger Evo I²C interface.
//!
//! The Evo sensors have no register file. Each I²C transfer starts with a command byte, and
//! some commands have a response that the host reads in a second transfer. This crate models
//! each command as a [`hardware_registers`] register: the command byte is the register
//! address.
//!
//! The commands apply to the Evo Mini (Evo Mini user manual, section 6) and to the
//! single-pixel Evo models: 3 m, 15 m, 40 m, 60 m and 600 Hz (TeraRanger Evo user manual,
//! firmware 1.0.0). The Evo 64px has no I²C interface.
//!
//! | Type | Command | Size | Access | Sensors |
//! |------|---------|------|--------|---------|
//! | [`Distance`] | [`RegisterAddress::TriggerReading`] (`0x00`) | 3 bytes | read | all |
//! | [`WhoAmI`] | [`RegisterAddress::WhoAmI`] (`0x01`) | 1 byte | read | all |
//! | [`RangeMode`] | [`RegisterAddress::ChangeMode`] (`0x02`) | 1 byte | write | Evo Mini |
//! | [`BaseAddress`] | [`RegisterAddress::ChangeBaseAddr`] (`0xA2`) | 1 byte | write | all |
//!
//! A read is two transfers: write the command byte, then read the response. For
//! [`Distance`], wait [`RESPONSE_DELAY_US`] between them. The manual does not document a
//! repeated-start write-read.
//!
//! The I²C interface uses 3.3 V logic at up to 400 kHz. On the Evo Mini it supports only the
//! 1 pixel mode.
#![no_std]
#![forbid(unsafe_code)]

mod crc;
mod registers;

pub use crc::crc8;
pub use registers::{BaseAddress, ChecksumError, Distance, RangeMode, WhoAmI};

/// Exports the `hardware-registers` traits and types that the registers implement.
pub mod prelude {
    pub use hardware_registers::i2c::{DeviceAddress7, I2CRegister};
    pub use hardware_registers::register_address::RegisterAddress8;
    pub use hardware_registers::sizes::{Bytes, R1};
    pub use hardware_registers::{
        FromBits, HardwareRegister, ReadableRegister, Register, ToBits, TryFromBits,
        WritableHardwareRegister, WritableRegister,
    };
}

/// Factory default 7-bit I²C address of the sensor.
pub const DEFAULT_DEVICE_ADDRESS: u8 = 0x31;

/// Time between the [`RegisterAddress::TriggerReading`] command and the read of its response,
/// in microseconds.
pub const RESPONSE_DELAY_US: u32 = 500;

/// Command bytes of the I²C interface (Evo Mini user manual, table 15; Evo user manual, I2C
/// commands).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RegisterAddress {
    /// `TRIGGER READING`: read the latest distance. See [`Distance`].
    TriggerReading,
    /// `WHO_AM_I`: identify the device. See [`WhoAmI`].
    WhoAmI,
    /// `CHANGE_MODE`: select the range mode. Evo Mini only. See [`RangeMode`].
    ChangeMode,
    /// `CHANGE_BASE_ADDR`: change the I²C address. See [`BaseAddress`].
    ChangeBaseAddr,
}

impl RegisterAddress {
    /// Returns the command byte.
    #[must_use]
    pub const fn addr(self) -> u8 {
        match self {
            Self::TriggerReading => 0x00,
            Self::WhoAmI => 0x01,
            Self::ChangeMode => 0x02,
            Self::ChangeBaseAddr => 0xA2,
        }
    }

    /// Returns the command for a command byte, or `None` for an unknown byte.
    #[must_use]
    pub const fn from_addr(addr: u8) -> Option<Self> {
        match addr {
            0x00 => Some(Self::TriggerReading),
            0x01 => Some(Self::WhoAmI),
            0x02 => Some(Self::ChangeMode),
            0xA2 => Some(Self::ChangeBaseAddr),
            _ => None,
        }
    }
}

impl From<RegisterAddress> for u8 {
    fn from(value: RegisterAddress) -> Self {
        value.addr()
    }
}

#[cfg(test)]
mod tests {
    use super::RegisterAddress;

    #[test]
    fn command_bytes_round_trip() {
        for command in [
            RegisterAddress::TriggerReading,
            RegisterAddress::WhoAmI,
            RegisterAddress::ChangeMode,
            RegisterAddress::ChangeBaseAddr,
        ] {
            assert_eq!(RegisterAddress::from_addr(command.addr()), Some(command));
        }

        assert_eq!(RegisterAddress::from_addr(0x03), None);
    }
}
