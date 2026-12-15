# Changelog

All notable changes to NRChart will be documented in this file.

The format is based on [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/).
NRChart adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Three-letter body codes, NorthNode, SouthNode and Lilith.
- In-sign positions with seconds (`D:M:S`) and decimal fractions on the last component.
- Explicit aspects by code or angle.
- A layered cosmogram layout with an aspect circle and the NeoRegul logo on a centre disc.

### Changed

- **Breaking** — positions no longer accept `°`, `'` or `′`. Write `23:15 Leo` instead of `23°15' Leo`.
- Body glyphs and labels now occupy a ring between the degree scale and the aspect circle.

## [0.1.0] - 2026-12-14

### Added

- NRChart v0.1 language specification.
- Parser with line and column diagnostics.
- SVG renderer with the neoregul theme and original zodiac and planet glyphs.
- Collision spreading for crowded planet glyphs.
- Deterministic SVG output across platforms.
- `nrchart` CLI with `render` and `check` commands.
- WebAssembly package for browser use.
- Conformance suite with example inputs and expected SVGs.

[Unreleased]: https://github.com/West1572/nrchart/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/West1572/nrchart/releases/tag/v0.1.0
