# Changelog

All notable changes to NRChart will be documented in this file.

The format is based on [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/).
NRChart adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Fixed

- Lengthen multi-chart axis marks and keep their labels clear of marks and each other.
- Keep neighboring single-chart retrograde markers on a common side and draw multi-chart retrograde markers all together or omit them for the entire ring.

## [0.8.1] - 2026-12-28

### Fixed

- Draw axis and house labels at their natural width in dense and compact charts. Reserve room for raised degrees, the zodiac band, arrows and the canvas edges.
- Report out-of-range chart numbers with the setting's origin when `ChartBuilder::build` validates the chart.

## [0.8.0] - 2026-12-28

### Added

- Language v0.6 adds `density dense|compact`, `legend on|off`, per-chart `number 1|2|3|4`, `cusp-degrees`, `retrograde`, `degrees`, and settings-only `aspect-numbers`. Unnumbered charts receive the lowest free numbers in source order; explicit accents override number-based theme colours.
- `Theme::owned` returns an owned built-in theme for customization without a struct literal.

### Changed

- **Breaking** — several charts use a fixed dense wheel by default. Each chart colours its houses, axes, planets and identifiers with its accent; house numbers sit inside their sectors, axis labels share one outer spread, and the canvas no longer grows with ring width. Chart order remains outermost first.
- `density compact` selects the 512-unit wheel with a 444-unit zodiac; `density dense` selects 768/692. `canvas` only scales the result. The legend sits below the wheel and extends only the canvas. A legacy single chart remains byte-identical unless it explicitly selects a density.
- Multi-chart cusp degrees, planet degrees and aspect endpoint numbers default off, and retrograde markers default off with four charts. Without degree text, R shares the planet's collision footprint on the nearest side that fits inside the ring, and spreading leaves more space. Crowded drawings spread planets with exact pointers, then hide retrograde markers and conflicting house numbers before allowing minimal residual overlap; valid input always renders deterministically.
- **Breaking** — configuration structs and `Switch` are non-exhaustive. Construct them with `Default` or builders and then read or assign their fields; custom themes can start from `Theme::owned`.

### Fixed

- Aspect glyphs search the full available chord for a clear position instead of falling back to a known collision at the midpoint.

## [0.7.1] - 2026-12-26

### Fixed

- Stop drawing an extra house label such as `X` or `IV` beside `MC`, `IC`, `Asc` or `Dsc` when the axis and the cusp are the same point but their supplied positions differ by floating-point error. Positions up to 0.000000001° apart now count as one, also across 0° Aries.

## [0.7.0] - 2026-12-25

### Added

- The `nrchart-core` and `nrchart-cli` packages are available on crates.io starting with 0.7.0. Install the command with `cargo install nrchart-cli` or add the library with `cargo add nrchart-core`.
- Draw with your own theme in Rust. The `theme` module exposes `Theme`, `Chord`, the built-in theme constants and lookup by name with `theme::builtin`. Pass any `Theme` to `render_chart_with_theme`.
- The `neoregul-light` theme, a light counterpart of the new default.
- Theme fields `house_frame`, which keeps one frame size for a single wheel with and without houses, and `document_accents`, which lets a theme ignore chart `accent` lines.

### Changed

- **Breaking** — the default theme `neoregul` is now dark violet with an opaque background and the Inter font. A single wheel without houses has side 768 instead of 600 (674 with `labels off`) and the wheel itself keeps its size and position. Use `theme neoregul-gold` or `--theme neoregul-gold` for the previous default, byte for byte, with transparent margins.
- Unknown theme errors list the new names. The words `iris` and `eclipse` are now allowed as chart IDs.

### Removed

- **Breaking** — the `iris` and `eclipse` themes are now unknown and give an error. Use `neoregul-light` in place of `iris` and `neoregul` in place of `eclipse`.

## [0.6.0] - 2026-12-19

### Added

- Build charts in Rust with `ChartBuilder` and typed declarations for settings, wheels and aspect layers in the `builder` module. Use `Longitude::decimal` or `Longitude::in_sign` for exact positions. Structured validation errors identify the affected parts and carry caller-supplied origins.

### Changed

- The DSL parser now uses the public builder. The language stays at v0.5. Single-chart SVG output is unchanged except for the glyph order correction below.
- Ring numbers share a direction when space permits. Nearby aspect endpoints list each contributing ring once per cluster. Two diverging chords at the same longitude also show their own numbers when both fit.
- **Breaking** — `Longitude` no longer implements `Copy`. Borrow it with `&placement.longitude` or use `placement.longitude.clone()` for an owned value.
- **Breaking** — `render_chart` checks edited manual aspects even in disabled layers. Use existing bodies in layer order, remove duplicate pairs and check the layer mode and orbs. Keep one layer per wheel or unordered wheel pair. For `Orientation::Asc`, select a wheel with ASC or H1, or clear the setting.
- **Breaking** — model errors without a source line now use `(0, 0)`. Check for line zero before indexing source text and show those errors without a location. Manual aspects retain their source lines when available.

### Fixed

- Editing a placement's body or longitude now updates automatic aspects, orb checks and exact tie-breaking on the next render.
- Order glyphs by exact longitude so equivalent positions written in different forms produce the same drawing.
- Report every unknown chart ID in repeated `orient asc` settings. Diagnose invalid axis, house and node values such as `ASC -abc R` without mistaking them for aspects. Report forbidden retrograde markers and missing houses as well.

## [0.5.0] - 2026-12-16

### Added

- One to four charts per drawing, outermost first. Use `chart … as ID … end` for each chart when combining several.
- Manual and automatic aspect layers between charts. In `aspects A and B`, the left body belongs to A and the right to B. Both may have the same name, as in `SUN -0- SUN`.
- Per-chart `accent`, legend `label`, `ref` in the SVG `<desc>` and display switches. Use `orient asc ID` to align the drawing to a particular chart.
- Rings with a shared zodiac scale and aspect circle. Ring numbers and accents identify charts in the legend and at chord ends. Identical chords merge across layers.
- Synastry and transits examples and demo presets, and the v0.5 conformance suite.

### Changed

- **Breaking** — Rust callers must use `Point::longitude()` and `Point::set_longitude()` in place of the public field. `Orientation::Asc` now takes a zero-based wheel index instead of an optional name.
- **Breaking** — `render_chart` resolves the title and aspects from the current model. Edit `settings.title` or the sole wheel's title and update `layers` to change the drawing. `Chart::title` and `Chart::aspects` are parse-time snapshots.
- A second chart when using the short form now reports `the short form is allowed only for a single chart`.

### Fixed

- **Breaking** — the CLI refuses to overwrite a file supplied through redirected standard input, even through a hard link. Use a separate output file.
- Report forbidden retrograde markers even on invalid positions, identify equal consecutive cusps and detect duplicate aspect pairs before checking orbs.
- Preserve fractional minutes in suggested corrections, reject bare carriage returns in quoted text and tokenise long lines in linear time.
- Validate canvas size, orbs and layer wheel indices in `render_chart` and report model errors without source locations.
- Keep conjunction dots visible over chord gaps, break ties in glyph spreading by exact longitude and assign unique aspect IDs across layers.
- Use each theme's error colour in the demo and check the wasm TypeScript contract in CI.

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

[Unreleased]: https://github.com/West1572/nrchart/compare/v0.8.0...HEAD
[0.8.0]: https://github.com/West1572/nrchart/compare/v0.7.1...v0.8.0
[0.7.1]: https://github.com/West1572/nrchart/compare/v0.7.0...v0.7.1
[0.7.0]: https://github.com/West1572/nrchart/compare/v0.6.0...v0.7.0
[0.6.0]: https://github.com/West1572/nrchart/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/West1572/nrchart/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/West1572/nrchart/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/West1572/nrchart/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/West1572/nrchart/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/West1572/nrchart/releases/tag/v0.1.0
