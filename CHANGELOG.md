# Changelog

All notable changes to NRChart will be documented in this file.

The format is based on [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/).
NRChart adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.4.0] - 2026-12-16

### Added

- A `settings` block for title, theme, canvas, orientation (`orient`), display switches and global `kinds` and `orb` defaults.
- Named charts with `as ID … end` and aspect layers with `mode manual|auto|off`, `kinds` and decimal orbs up to 15°. Automatic mode finds matching aspects.
- Independent `ASC` and `MC` with or without houses, plus `house-system`, `node` and `lilith` metadata in the SVG `<desc>`.
- Six themes (`neoregul`, `iris`, `eclipse`, `classic`, `slate`, `ink`) with CLI `--theme` and wasm `render(source, { theme })` overrides.
- Package `homepage` metadata, a demo theme selector and presets, and the complete v0.4 conformance suite.

### Changed

- **Breaking** — replace `natal` with `chart` and move inline aspects into an `aspects A … end` layer. Numeric and code operators both remain valid.
- **Breaking** — supply H1–H6 for houses. H7–H12 are derived even if supplied.
- **Breaking** — 0° Aries now sits at 9 o'clock by default, even with houses. Use `orient asc` for the previous view.
- **Breaking** — all themes drop the NeoRegul logo and centre overlay. Aspect glyphs stay at the chord midpoint unless they collide.
- **Breaking** — Rust callers must handle the `Result` from `render_chart`. Add `settings` and `layers` to `Chart` literals and `id` to `Placement` and `Aspect` literals. Start with `Wheel::default()` and set public fields because the wheel now holds private position data. Use `Aspect::source_line()` for an optional line number (automatic aspects have `line` 0).

### Fixed

- Prevent the CLI from overwriting its input through a Windows hard link.
- Compare cusp order and orb limits exactly, validate manually constructed models before rendering and draw opposite cusps on a single axis.

## [0.3.0] - 2026-12-16

### Added

- Optional house cusps (`H1` through `H12`) with cusp labels and highlighted axes. Supply all twelve in order to place the Ascendant at 9 o'clock.
- Semi-sextile (`SSX`, 30°) and quincunx (`QNX`, 150°) aspects with violet lines.
- Glyphs on aspect lines that stay clear of the centre logo and leave house axes and cusps unbroken. Conjunctions remain green dots.
- v0.3 language specification, conformance suite, illustrated guide and browser demo examples.

### Changed

- **Breaking** — declared aspects outside their allowed orbs now fail validation. The maximum deviation is 10° for major aspects and 3° for minor aspects, inclusive.
- **Breaking** — Rust callers constructing a `Wheel` must supply `houses` (use `None` for a cosmogram). Exhaustive matches on `AspectKind` must handle both new minor aspects.
- Lilith now uses a filled glyph.

### Fixed

- **Breaking** — `nrchart render` refuses to overwrite its input, even through a link to the same file, and exits with code 2.
- Truncate display minutes from the source digits so positions just below a minute boundary keep the correct label.
- Preserve empty quoted titles in SVG.
- Report malformed aspect operators once, improve position diagnostics and continue checking the line after unsupported degree or minute marks. Failed placements no longer reserve a body.

## [0.2.0] - 2026-12-15

### Added

- NRChart v0.2 language specification.
- Three-letter body codes.
- NorthNode, SouthNode and Lilith with original glyphs.
- In-sign positions with seconds (`D:M:S`) and decimal fractions on the last component.
- Explicit aspects by code or angle.
- Aspect lines in classic colours (red for squares and oppositions, green for sextiles and trines) and green dots for conjunctions.
- A layered cosmogram layout with an aspect circle and the NeoRegul logo on a centre disc.
- Conformance suite v0.2 with example inputs and expected SVGs.
- `NOTICE` and a trademark note for the NeoRegul name and logo.

### Changed

- **Breaking** — positions no longer accept `°`, `'` or `′`. Write `23:15 Leo` instead of `23°15' Leo`.
- **Breaking** — the chart model now stores a list of wheels and explicit aspects. v0.2 supports one wheel.
- Adjusted the layout radii to fit body glyphs and labels between the degree scale and the aspect circle.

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

[Unreleased]: https://github.com/West1572/nrchart/compare/v0.4.0...HEAD
[0.4.0]: https://github.com/West1572/nrchart/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/West1572/nrchart/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/West1572/nrchart/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/West1572/nrchart/releases/tag/v0.1.0
