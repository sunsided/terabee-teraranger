//! Range value of one sensor pixel.

/// Range value of one sensor pixel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reading {
    /// Distance to the target in millimeters.
    Distance(u16),
    /// The target is closer than the minimum range of the sensor.
    TooClose,
    /// No target is in the maximum range of the sensor.
    TooFar,
    /// The sensor could not measure this pixel.
    Invalid,
}

impl Reading {
    /// Decodes a raw range value from the sensor.
    ///
    /// The raw values `0` and `1` are special for all sensors. `too_far` is the special value
    /// of the sensor for "no target in range".
    pub(crate) const fn from_raw(raw: u16, too_far: u16) -> Self {
        match raw {
            0 => Self::TooClose,
            1 => Self::Invalid,
            r if r == too_far => Self::TooFar,
            mm => Self::Distance(mm),
        }
    }

    /// Returns the distance in millimeters, or `None` for a special value.
    #[must_use]
    pub const fn millimeters(self) -> Option<u16> {
        match self {
            Self::Distance(mm) => Some(mm),
            Self::TooClose | Self::TooFar | Self::Invalid => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Reading;

    #[test]
    fn special_values_decode() {
        assert_eq!(Reading::from_raw(0, 0xFFFF), Reading::TooClose);
        assert_eq!(Reading::from_raw(1, 0xFFFF), Reading::Invalid);
        assert_eq!(Reading::from_raw(0xFFFF, 0xFFFF), Reading::TooFar);
        assert_eq!(Reading::from_raw(1234, 0xFFFF), Reading::Distance(1234));
    }
}
