# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0](https://github.com/sunsided/terabee-teraranger/releases/tag/v0.1.0) - 2026-12-01

### Added

- Add release-plz and tag-driven crates.io publishing
- Add contributing guide
- Add prek hooks and Copilot review instructions
- Add crate metadata, README badges and hero image
- Add fuzz targets and property tests for the frame decoders
- Add REUSE licensing metadata
- Add cargo-deny, Dependabot and typos configuration
- Add Codecov configuration
- Add CI workflows and align the Taskfile with them

### Changed

- Document why the TUI places the beyond-range marker on the last cell
- Fail loudly on broken decoder invariants
- Build the fuzz targets for the glibc target in CI
- Document the High-assurance profile in the contributing guide
- Enable the High-assurance lint profile
- Make the TUI display arithmetic saturate
- Move the sensor identification story to the end of the README
- Render mermaid diagrams in rustdoc
- rename project to Terabee TeraRanger in README
- *(mini)* add I2C range mode switching, document pixel layout
- add Evo Mini user manual and a datasheet license section
- describe the sensor, the driver, interfaces and the TUI
- add Taskfile with lint, test, docs, no_std and run tasks
- add host examples and a terminal UI for the Evo Mini
- add no_std drivers for TeraRanger Evo Mini and Evo 64px
- license under MIT OR Apache-2.0
- add Terabee TeraRanger Evo datasheets

### Removed

- Remove panic paths and implicit overflow from the decoders
