# Terabee TeraRanger

[![crates.io](https://img.shields.io/crates/v/teraranger-evo.svg)](https://crates.io/crates/teraranger-evo)
[![docs.rs](https://img.shields.io/docsrs/teraranger-evo)](https://docs.rs/teraranger-evo)
[![CI](https://github.com/sunsided/terabee-teraranger/actions/workflows/ci.yml/badge.svg)](https://github.com/sunsided/terabee-teraranger/actions/workflows/ci.yml)
[![codecov](https://codecov.io/gh/sunsided/terabee-teraranger/graph/badge.svg)](https://codecov.io/gh/sunsided/terabee-teraranger)
[![MSRV](https://img.shields.io/crates/msrv/teraranger-evo)](https://crates.io/crates/teraranger-evo)
[![License](https://img.shields.io/crates/l/teraranger-evo)](https://github.com/sunsided/terabee-teraranger#license)
[![unsafe forbidden](https://img.shields.io/badge/unsafe-forbidden-success.svg)](https://github.com/rust-secure-code/safety-dance/)

![TeraRanger Evo: Rust driver crate](https://raw.githubusercontent.com/sunsided/terabee-teraranger/main/docs/teraranger.jpg)

`no_std` Rust drivers and a terminal UI for the Terabee TeraRanger Evo Mini, the single-pixel
Evo models and the Evo 64px infrared time-of-flight distance sensors. The crate is `teraranger-evo`; see
[Rust driver](#rust-driver-teraranger-evo).

The project started as the identification of an unknown USB device; see
[Identifying the sensor](#identifying-the-sensor).

<!-- START doctoc generated TOC please keep comment here to allow auto update -->
<!-- DON'T EDIT THIS SECTION, INSTEAD RE-RUN doctoc TO UPDATE -->

- [About the sensor](#about-the-sensor)
- [Rust driver: `teraranger-evo`](#rust-driver-teraranger-evo)
  - [Examples](#examples)
  - [Interfaces and direct connection](#interfaces-and-direct-connection)
  - [Serial port access on Linux](#serial-port-access-on-linux)
- [Identifying the sensor](#identifying-the-sensor)
  - [How it was identified](#how-it-was-identified)
- [License](#license)

<!-- END doctoc -->

## About the sensor

- Infrared time-of-flight ranging, up to about 3.3 m.
- Single-pixel or multi-pixel output, short- and long-range modes.
- Serial protocol with CRC-8-checked commands.

## Rust driver: `teraranger-evo`

No Rust driver existed (crates.io and GitHub, December 2026), so this repository holds one.

- `no_std`, no allocation, no `unsafe`. Dependencies: `embedded-io`, `embedded-hal`,
  `teraranger-evo-registers`.
- `mini::EvoMini`: Evo Mini over a serial link, 1, 2 or 2x2 pixels, short or long range,
  mode change while streaming. `mini::Config` gives the specified range, accuracy and update
  rate of each mode. Tested on hardware (USB backboard).
- `mini::i2c::EvoMiniI2c`: Evo Mini over I2C (1 pixel mode, short or long range). Not yet
  tested on hardware.
- [`teraranger-evo-registers`](https://crates.io/crates/teraranger-evo-registers):
  the Evo Mini I²C commands as typed
  [`hardware-registers`](https://crates.io/crates/hardware-registers) registers. `mini::i2c`
  builds on it.
- `single::EvoSingle` and `single::i2c::EvoSingleI2c`: single-pixel Evo models (3 m, 15 m,
  40 m, 60 m, 600 Hz) over a serial link or I2C. They send the Evo Mini 1 pixel frame, so the
  serial driver is tested against an Evo Mini; not yet on a single-pixel Evo.
- `px64::EvoPx64`: Evo 64px over USB or UART, 8x8 pixels, optional ambient values. Not yet
  tested on hardware.

### Examples

```sh
cargo run --example evo_mini -- /dev/ttyACM0      # print frames
cargo run --example evo_mini_tui -- /dev/ttyACM0  # terminal UI
cargo run --example evo_single -- /dev/ttyACM0    # single-pixel Evo distances
cargo run --example evo_64px -- /dev/ttyACM0      # print 8x8 frames
```

`evo_mini_tui` shows each pixel on a bar over the full range of the mode (object marker,
±σ noise band, dead zone below 3 cm), the pixels in their spatial layout colored by
distance, a 10 s history chart, and the measured update rate and noise next to the datasheet
values. Keys: `p` pixel mode, `r` range mode, `c` clear history, `q` quit.

![evo_mini_tui: a hand moves in front of the sensor, 1 px long range](https://raw.githubusercontent.com/sunsided/terabee-teraranger/main/docs/evo-mini-tui.png)

### Interfaces and direct connection

The drivers do not depend on USB. The serial drivers take any `embedded-io` byte stream, the
I2C driver takes any `embedded-hal` I2C bus. All three backboard interfaces work from a
microcontroller:

| Interface | Driver | Link settings |
|-----------|--------|---------------|
| USB backboard (CDC-ACM) | `EvoMini`, `EvoSingle`, `EvoPx64` (`Interface::Usb`) | host serial port |
| UART | `EvoMini`, `EvoSingle` | 3.3 V logic, 115200 8N1 |
| UART | `EvoPx64` (`Interface::Uart`) | 3.3 V logic, 3000000 8N1 |
| I2C | `EvoMiniI2c`, `EvoSingleI2c` | 3.3 V logic, up to 400 kHz, address `0x31` |

The I2C/UART backboards are documented: Hirose DF13 host connector with Tx, Rx, SDA, SCL,
5 V and GND (see `docs/datasheets/`). The board-to-board connector between the sensor head
and its backboard is **not** documented. Its pinout has to be traced on a backboard
(continuity from the DF13 or USB pins to the mezzanine pads) before a direct connection.
The drivers need no change for that: only the wiring changes.

The protocol details (commands, frame layouts, CRC-8/SMBUS, CRC-32/MPEG-2, special values)
come from Terabee's MIT-licensed
[`terabee_api`](https://github.com/Terabee/terabee_api) and
[`sample_codes`](https://github.com/Terabee/sample_codes) repositories
(Copyright (c) 2018, 2021 Terabee).

### Serial port access on Linux

The port appeared as `root:root 0600`. ModemManager can also probe CDC-ACM ports with AT
commands. This udev rule fixes both for the shared ST VID:PID `0483:5740`:

```sh
echo 'SUBSYSTEM=="tty", ATTRS{idVendor}=="0483", ATTRS{idProduct}=="5740", MODE="0660", GROUP="dialout", TAG+="uaccess", ENV{ID_MM_DEVICE_IGNORE}="1"' \
  | sudo tee /etc/udev/rules.d/70-teraranger.rules
sudo udevadm control --reload && sudo udevadm trigger --subsystem-match=tty
```

## Identifying the sensor

The device is a **Terabee TeraRanger Evo Mini**, an infrared time-of-flight
distance sensor, connected through its USB backboard.

| Field                     | Value                                   |
|---------------------------|-----------------------------------------|
| USB VID:PID               | `0483:5740` (STMicroelectronics generic Virtual COM Port) |
| Manufacturer              | Terabee                                 |
| Product                   | TeraRanger Evo Mini                     |
| Serial number             | `3588379A3437`                          |
| Firmware (`bcdDevice`)    | 2.00                                    |
| USB speed / max power     | Full speed, 100 mA                      |
| Interface                 | USB CDC-ACM (virtual serial port)       |
| Device node               | `/dev/ttyACM0`                          |

The VID:PID alone does not identify the product: `0483:5740` is ST's stock ID
for STM32 USB CDC devices and is shared by many products. The USB string
descriptors name the actual device.

### How it was identified

1. Compare `lsusb` output before and after plugging in. The only new entry:

   ```text
   Bus 003 Device 092: ID 0483:5740 STMicroelectronics Virtual COM Port
   ```

2. Read the device descriptors:

   ```sh
   lsusb -v -d 0483:5740
   ```

3. Check the kernel log:

   ```text
   usb 3-4.2.4.2: New USB device found, idVendor=0483, idProduct=5740, bcdDevice= 2.00
   usb 3-4.2.4.2: Product: TeraRanger Evo Mini
   usb 3-4.2.4.2: Manufacturer: Terabee
   usb 3-4.2.4.2: SerialNumber: 3588379A3437
   cdc_acm 3-4.2.4.2:1.0: ttyACM0: USB ACM device
   ```

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](https://github.com/sunsided/terabee-teraranger/blob/main/LICENSE-APACHE))
- MIT license ([LICENSE-MIT](https://github.com/sunsided/terabee-teraranger/blob/main/LICENSE-MIT))

at your option.

The code in [`examples/`](https://github.com/sunsided/terabee-teraranger/tree/main/crates/teraranger-evo/examples) is
dedicated to the public domain under [CC0-1.0](https://github.com/sunsided/terabee-teraranger/blob/main/LICENSES/CC0-1.0.txt):
copy it into anything. The documents in
[`docs/datasheets/`](https://github.com/sunsided/terabee-teraranger/tree/main/docs/datasheets)
are Terabee's copyright and are not covered by this license.
[`REUSE.toml`](https://github.com/sunsided/terabee-teraranger/blob/main/REUSE.toml) records
the license of every file.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion
in this work by you, as defined in the Apache-2.0 license, shall be dual licensed as above,
without any additional terms or conditions.
