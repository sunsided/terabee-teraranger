# Terabee datasheets

Third-party documents by Terabee. They are **not** covered by the license of this
repository (MIT OR Apache-2.0). Copyright © Terabee, all rights reserved. They are kept here
as a reference for the driver and are excluded from the published crate.

| File | Content | Source |
|------|---------|--------|
| `teraranger-evo-mini-specification-sheet.pdf` | Evo Mini specifications, performance matrix (range, accuracy, update rate per mode), interfaces (2019) | <https://acroname.com/sites/default/files/assets/teraranger-evo-mini-specsheet.pdf> |
| `teraranger-evo-64px-user-manual.pdf` | Evo 64px with USB and UART backboard: DF13 pinout, UART/USB parameters, commands, frame format, CRC (2018) | <https://www.generationrobots.com/media/teraranger/TeraRanger-Evo-64px-user-manual.pdf> |
| `teraranger-evo-64px-specification-sheet.pdf` | Evo 64px specifications | <https://www.generationrobots.com/media/teraranger/TeraRanger-Evo-64px-Specification-sheet-2-1.pdf> |
| `teraranger-evo-user-manual-fw1.0.0.pdf` | Single-pixel Evo (3m/60m family) with USB and I2C/UART backboard: DF13 pinout, I2C protocol (address `0x31`, `TRIGGER READING`, `WHO_AM_I`, `CHANGE_BASE_ADDR`), UART protocol | <https://acroname.com/sites/default/files/assets/teraranger_evo_user_manual_-_firmware_1.0.0.pdf> |

Downloaded 2026-12-01.

## Missing

- **TeraRanger Evo Mini user manual** (UART/I2C command tables for the Mini).
  Mouser blocks automated downloads:
  <https://www.mouser.com/pdfDocs/TeraRanger-Evo-Mini-User-Manual.pdf>
- **Sensor head to backboard connector.** None of these documents give the pinout or the part
  number of the board-to-board connector between the sensor head and its backboard. Only the
  backboard's Hirose DF13 host connector is documented.
