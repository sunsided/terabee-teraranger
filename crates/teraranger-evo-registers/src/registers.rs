//! The four commands of the I²C interface as typed registers.

use core::fmt;

use crate::prelude::{
    Bytes, DeviceAddress7, FromBits, HardwareRegister, I2CRegister, R1, Register, RegisterAddress8,
    ToBits, TryFromBits, WritableHardwareRegister,
};
use crate::{DEFAULT_DEVICE_ADDRESS, RegisterAddress, crc8};

/// Implements the address, size and default device address of a register.
macro_rules! register {
    ($type:ty, $size:ty, $backing:ty, $command:expr) => {
        impl HardwareRegister<$size> for $type {}

        impl Register<RegisterAddress8, $size> for $type {
            const REGISTER_ADDRESS: RegisterAddress8 = RegisterAddress8::new($command.addr());
            type Backing = $backing;
        }

        impl I2CRegister<DeviceAddress7, RegisterAddress8, $size> for $type {
            const DEFAULT_DEVICE_ADDRESS: DeviceAddress7 =
                DeviceAddress7::new(DEFAULT_DEVICE_ADDRESS);
        }
    };
}

/// Response to [`RegisterAddress::TriggerReading`] (`0x00`): the latest distance measurement.
///
/// The sensor sends 3 bytes: the distance as a big-endian `u16`, then the CRC-8 of these 2
/// bytes. [`TryFromBits`] checks the CRC. The raw values [`Distance::TOO_CLOSE`],
/// [`Distance::INVALID`] and [`Distance::TOO_FAR`] are not distances.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Distance(u16);

impl Distance {
    /// Raw value when the target is closer than the minimum range.
    pub const TOO_CLOSE: u16 = 0x0000;

    /// Raw value when the sensor cannot measure, for example in too much ambient light.
    pub const INVALID: u16 = 0x0001;

    /// Raw value when no target is in range.
    pub const TOO_FAR: u16 = 0xFFFF;

    /// Creates a value from a raw `u16`, special values included.
    #[must_use]
    pub const fn new(raw: u16) -> Self {
        Self(raw)
    }

    /// Returns the raw value, special values included.
    #[must_use]
    pub const fn raw(self) -> u16 {
        self.0
    }

    /// Returns the distance in millimeters, or `None` for a special value.
    #[must_use]
    pub const fn millimeters(self) -> Option<u16> {
        match self.0 {
            Self::TOO_CLOSE | Self::INVALID | Self::TOO_FAR => None,
            mm => Some(mm),
        }
    }

    /// Returns the 3 response bytes that the sensor sends for this value, CRC-8 included.
    ///
    /// Use it to simulate a sensor in tests.
    #[must_use]
    pub fn to_response(self) -> [u8; 3] {
        let [high, low] = self.0.to_be_bytes();

        [high, low, crc8(&[high, low])]
    }
}

impl TryFromBits<[u8; 3]> for Distance {
    type Error = ChecksumError;

    fn try_from_bits_ref(value: &[u8; 3]) -> Result<Self, Self::Error> {
        let [high, low, received] = *value;
        let expected = crc8(&[high, low]);
        if received != expected {
            return Err(ChecksumError { expected, received });
        }

        Ok(Self(u16::from_be_bytes([high, low])))
    }
}

register!(Distance, Bytes<3>, [u8; 3], RegisterAddress::TriggerReading);

/// The CRC-8 of a [`Distance`] response does not match its data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChecksumError {
    /// CRC-8 of the 2 received data bytes.
    pub expected: u8,
    /// CRC-8 byte that the sensor sent.
    pub received: u8,
}

impl fmt::Display for ChecksumError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "CRC-8 mismatch: expected {:#04x}, received {:#04x}",
            self.expected, self.received
        )
    }
}

impl core::error::Error for ChecksumError {}

/// Response to [`RegisterAddress::WhoAmI`] (`0x01`): the identification byte.
///
/// The Evo Mini and the single-pixel Evo models send the same byte, so it identifies a
/// TeraRanger Evo, but not the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WhoAmI(u8);

impl WhoAmI {
    /// Identification byte of a TeraRanger Evo.
    pub const TERARANGER_EVO: u8 = 0xA1;

    /// Returns the identification byte.
    #[must_use]
    pub const fn value(self) -> u8 {
        self.0
    }

    /// Tells if the device identifies as a TeraRanger Evo.
    #[must_use]
    pub const fn is_teraranger_evo(self) -> bool {
        self.0 == Self::TERARANGER_EVO
    }
}

impl FromBits<u8> for WhoAmI {
    fn from_bits_ref(value: &u8) -> Self {
        Self(*value)
    }
}

register!(WhoAmI, R1, u8, RegisterAddress::WhoAmI);

/// Value of [`RegisterAddress::ChangeMode`] (`0x02`): the measurement range of an Evo Mini.
///
/// The single-pixel Evo models do not have this command. The sensor returns to
/// [`RangeMode::Long`] at power on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum RangeMode {
    /// 0.03 m to 1.35 m, with a higher update rate and accuracy.
    Short,
    /// 0.03 m to 3.3 m.
    #[default]
    Long,
}

impl RangeMode {
    /// Returns the mode code that follows the command byte (`0x01` short, `0x03` long).
    ///
    /// The serial range mode command uses the same code.
    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            Self::Short => 0x01,
            Self::Long => 0x03,
        }
    }
}

impl ToBits for RangeMode {
    type Target = u8;

    fn to_bits(&self) -> Self::Target {
        self.code()
    }
}

impl WritableHardwareRegister<R1> for RangeMode {}

register!(RangeMode, R1, u8, RegisterAddress::ChangeMode);

/// Value of [`RegisterAddress::ChangeBaseAddr`] (`0xA2`): a new 7-bit I²C address.
///
/// The sensor keeps the new address after power off. The address is in `0x08..=0x77`, the
/// range for general use; the other addresses are reserved by the I²C specification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BaseAddress(u8);

impl BaseAddress {
    /// Creates a base address, or returns `None` if `address` is not in `0x08..=0x77`.
    #[must_use]
    pub const fn new(address: u8) -> Option<Self> {
        match address {
            0x08..=0x77 => Some(Self(address)),
            _ => None,
        }
    }

    /// Returns the 7-bit address.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

impl ToBits for BaseAddress {
    type Target = u8;

    fn to_bits(&self) -> Self::Target {
        self.0
    }
}

impl WritableHardwareRegister<R1> for BaseAddress {}

register!(BaseAddress, R1, u8, RegisterAddress::ChangeBaseAddr);

#[cfg(test)]
mod tests {
    extern crate std;

    use hardware_registers::sizes::RegisterSizeInformation;
    use proptest::prelude::*;

    use super::{BaseAddress, ChecksumError, Distance, RangeMode, WhoAmI};
    use crate::prelude::{
        DeviceAddress7, FromBits, I2CRegister, ReadableRegister, Register, RegisterAddress8,
        ToBits, TryFromBits, WritableRegister,
    };

    /// Compile-time check: each register has the access its command allows.
    fn assert_access() {
        fn readable<T: ReadableRegister<RegisterAddress8, S>, S: RegisterSizeInformation>() {}
        fn writable<T: WritableRegister<RegisterAddress8, S>, S: RegisterSizeInformation>() {}

        readable::<Distance, crate::prelude::Bytes<3>>();
        readable::<WhoAmI, crate::prelude::R1>();
        writable::<RangeMode, crate::prelude::R1>();
        writable::<BaseAddress, crate::prelude::R1>();
    }

    #[test]
    fn registers_have_the_documented_addresses() {
        assert_access();

        assert_eq!(*<Distance as Register<_, _>>::REGISTER_ADDRESS, 0x00);
        assert_eq!(*<WhoAmI as Register<_, _>>::REGISTER_ADDRESS, 0x01);
        assert_eq!(*<RangeMode as Register<_, _>>::REGISTER_ADDRESS, 0x02);
        assert_eq!(*<BaseAddress as Register<_, _>>::REGISTER_ADDRESS, 0xA2);
        assert_eq!(
            <Distance as I2CRegister<DeviceAddress7, _, _>>::DEFAULT_DEVICE_ADDRESS,
            DeviceAddress7::new(0x31)
        );
    }

    #[test]
    fn distance_decodes_special_values() {
        let decode = |raw: u16| Distance::try_from_bits(Distance::new(raw).to_response());

        assert_eq!(decode(1821).map(Distance::millimeters), Ok(Some(1821)));
        assert_eq!(decode(0x0000).map(Distance::millimeters), Ok(None));
        assert_eq!(decode(0x0001).map(Distance::millimeters), Ok(None));
        assert_eq!(decode(0xFFFF).map(Distance::millimeters), Ok(None));
    }

    #[test]
    fn distance_rejects_bad_crc() {
        let [high, low, crc] = Distance::new(1821).to_response();

        assert_eq!(
            Distance::try_from_bits([high, low, crc ^ 0x01]),
            Err(ChecksumError {
                expected: crc,
                received: crc ^ 0x01
            })
        );
    }

    #[test]
    fn who_am_i_identifies_teraranger_evo() {
        assert!(
            WhoAmI::from_bits(0xA1).is_teraranger_evo(),
            "0xA1 is a TeraRanger Evo"
        );
        assert!(
            !WhoAmI::from_bits(0x42).is_teraranger_evo(),
            "0x42 is not a TeraRanger Evo"
        );
    }

    #[test]
    fn write_values_encode_per_manual() {
        assert_eq!(RangeMode::Short.to_bits(), 0x01);
        assert_eq!(RangeMode::Long.to_bits(), 0x03);
        assert_eq!(BaseAddress::new(0x42).map(|a| a.to_bits()), Some(0x42));
        assert_eq!(BaseAddress::new(0x07), None);
        assert_eq!(BaseAddress::new(0x78), None);
    }

    proptest! {
        /// Every distance survives the response encoding, and every single-bit error in the
        /// response fails the CRC check.
        #[test]
        fn distance_response_round_trips(raw in any::<u16>(), bit in 0..24_usize) {
            let response = Distance::new(raw).to_response();
            prop_assert_eq!(Distance::try_from_bits(response), Ok(Distance::new(raw)));

            let mut corrupted = response;
            corrupted[bit / 8] ^= 1 << (bit % 8);
            prop_assert!(Distance::try_from_bits(corrupted).is_err(), "a single-bit error must fail the CRC");
        }
    }
}
