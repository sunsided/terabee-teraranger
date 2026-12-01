# teraranger-evo-registers

[![crates.io](https://img.shields.io/crates/v/teraranger-evo-registers.svg)](https://crates.io/crates/teraranger-evo-registers)
[![docs.rs](https://img.shields.io/docsrs/teraranger-evo-registers)](https://docs.rs/teraranger-evo-registers)
[![MSRV](https://img.shields.io/crates/msrv/teraranger-evo-registers)](https://crates.io/crates/teraranger-evo-registers)
[![License](https://img.shields.io/crates/l/teraranger-evo-registers)](https://github.com/sunsided/terabee-teraranger#license)
[![unsafe forbidden](https://img.shields.io/badge/unsafe-forbidden-success.svg)](https://github.com/rust-secure-code/safety-dance/)

A typed map of the Terabee TeraRanger Evo I²C interface, built on
[`hardware-registers`](https://crates.io/crates/hardware-registers). `no_std`, no allocation,
no `unsafe`.

The Evo sensors have no register file: each I²C transfer starts with a command byte. This
crate models each command as a register whose address is the command byte. The commands apply
to the Evo Mini (Evo Mini user manual, section 6) and to the single-pixel Evo models: 3 m,
15 m, 40 m, 60 m and 600 Hz. The Evo 64px has no I²C interface.

| Type | Command | Size | Access | Content |
|------|---------|------|--------|---------|
| `Distance` | `0x00` TRIGGER READING | 3 bytes | read | distance in mm (big-endian) and its CRC-8 |
| `WhoAmI` | `0x01` WHO_AM_I | 1 byte | read | `0xA1` for every TeraRanger Evo |
| `RangeMode` | `0x02` CHANGE_MODE | 1 byte | write | Evo Mini only: `0x01` short range, `0x03` long range |
| `BaseAddress` | `0xA2` CHANGE_BASE_ADDR | 1 byte | write | new 7-bit address, kept after power off |

The default device address is `0x31`. To read a distance, write the command byte, wait 500 µs
(`RESPONSE_DELAY_US`), then read 3 bytes in a separate transfer. On the Evo Mini, the I²C
interface supports only the 1 pixel mode.

The driver crate [`teraranger-evo`](https://crates.io/crates/teraranger-evo) uses these types
in its `mini::i2c` and `single::i2c` modules.

## License

Licensed under either of MIT or Apache-2.0, at your option. See the
[repository](https://github.com/sunsided/terabee-teraranger#license) for details.
