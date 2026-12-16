# NRChart

**Astrology as Code.** Write a chart in plain text and render it as a standalone SVG, much like a diagram in Mermaid or PlantUML. Use it to keep charts alongside your notes, illustrate articles or add a chart preview to an app. You supply positions from your own calculations or astrology software. NRChart never calculates ephemerides or houses.

| [Cosmogram with aspects](examples/example.nrchart) | [Natal chart with houses](examples/houses.nrchart) | [Minor aspects](examples/minor-aspects.nrchart) |
|:---:|:---:|:---:|
| ![Cosmogram with five aspects](assets/example.svg) | ![House cusps and highlighted axes](assets/houses.svg) | ![Semi-sextile and quincunx](assets/minor-aspects.svg) |

<!-- Regenerate from the repository root:
cargo run -p nrchart-cli -- render examples/example.nrchart -o assets/example.svg
cargo run -p nrchart-cli -- render examples/positions.nrchart -o assets/positions.svg
cargo run -p nrchart-cli -- render examples/houses.nrchart -o assets/houses.svg
cargo run -p nrchart-cli -- render examples/minor-aspects.nrchart -o assets/minor-aspects.svg
-->

## Quick start

Download a CLI archive for your platform from [GitHub Releases](https://github.com/West1572/nrchart/releases), unpack it and put `nrchart` (`nrchart.exe` on Windows) on your PATH. From the unpacked directory, run `nrchart check examples/example.nrchart`, then `nrchart render examples/example.nrchart -o chart.svg`. Open **chart.svg** in your browser.

For a browser app, unpack the wasm release ZIP and serve its npm package (`pkg/`) over HTTP alongside your [JavaScript module](#javascript-api). To try the [local demo](crates/nrchart-wasm/demo/index.html) from a checkout, run `wasm-pack build crates/nrchart-wasm --release --target web --out-dir pkg` at the repository root, then `python3 -m http.server --directory crates/nrchart-wasm`. Open <http://localhost:8000/demo/>.

## What's new in v0.3

[NRChart v0.3](spec/v0.3.md) adds [house cusps](spec/v0.3.md#32-houses) and axes, two minor aspects and glyphs on aspect lines. Declared aspects now have to fall within their allowed orbs. Try **Houses**, **Cosmogram** or **Minor aspects** in the [local demo](crates/nrchart-wasm/demo/index.html). For the previous release, see [v0.2](spec/v0.2.md). Follow the [milestones](https://github.com/West1572/nrchart/milestones) for upcoming work.

## Language guide

### A complete cosmogram

Save this as a UTF-8 `.nrchart` file. Without houses, the wheel starts at 0° Aries on the left. Read increasing longitude counterclockwise.

```nrchart
%% NRChart example: zodiac wheel with planets in signs
chart "Example"
  SUN      23:15 Leo
  LUN       4:02 Pisces
  MER       1:30 Virgo R
  VEN      17:48 Cancer
  MAR      29:59 Scorpio
  JUP       8:00 Gemini
  SAT      12:34 Capricorn R
  URA       3:17 Aquarius
  Neptune  20:05 Pis
  Pluto    265.67

aspects A
  LUN -OPP- MER
  MER -SQR- MAR
  MAR -SXT- URA
  SUN -TRI- PLU
  VEN -TRI- NEP
end
```

![The example cosmogram with body pointers and major aspects](assets/example.svg)

### Header, comments and positions

Start with `chart`. On its own it renders an empty wheel. An optional double-quoted title becomes the SVG `<title>` for accessibility and stays off the drawing. Use one declaration per line. Blank lines and indentation are optional. A comment starts with `%%` outside the title and ends at the line break.

```nrchart
%% Positions from a chart calculator
chart "Three placements"
  Sun 23:15 Leo
  Moon 334.03
  Mercury 1:30:12.5 Vir R  %% retrograde
```

![Sun in Leo, Moon in Pisces and retrograde Mercury in Virgo](assets/positions.svg)

- **Within a sign**, write `D[:M[:S]] SIGN`. For example, `23:15 Leo` means 23 degrees and 15 minutes into Leo. Use colons in place of degree and minute marks. Degrees must be in [0, 30), minutes and seconds in [0, 60). Only the last component may have a fraction. Colons require a sign.
- **Absolute longitude** is a number in [0, 360) without a sign. Leo starts at 120°, so `143.25` and `23:15 Leo` place a body at the same point.
- **Retrograde** bodies take a trailing `R`. Labels show whole minutes, truncated. Pointers keep the exact positions even when nearby glyphs spread apart.

Use full sign names or their first three letters, starting with Aries at 0° and advancing 30° per sign. The order is Aries, Taurus, Gemini, Cancer, Leo, Virgo, Libra, Scorpio, Sagittarius, Capricorn, Aquarius, Pisces.

### Bodies

Use codes and names interchangeably. Keywords, names, codes and `R` ignore case. Place each body at most once, so `Moon` and `LUN` cannot have separate placements. Supply each lunar node independently. For Black Moon Lilith, supply the mean or true position you want drawn.

| Code | Name | Code | Name |
|---|---|---|---|
| SUN | Sun | SAT | Saturn |
| LUN | Moon | URA | Uranus |
| MER | Mercury | NEP | Neptune |
| VEN | Venus | PLU | Pluto |
| MAR | Mars | NOD | NorthNode |
| JUP | Jupiter | SND | SouthNode |
| | | LIL | Lilith |

### Houses and axes

Add six cusps in order from H1 through H6, once each, or omit them all. Use either position format without `R`. Body and angle lines may appear between cusps.

Starting at H1, the cusps must make exactly one counterclockwise turn, with a positive gap between neighbours including H12 and H1. In this example the longitude wraps through 0° between H3 and H4. NRChart derives H7 through H12 by adding 180° to each supplied cusp. It ignores supplied opposite values.

```nrchart
chart "Natal chart with houses"
  H1 259
  H2 313
  H3 341
  H4 23
  H5 48
  H6 68

  SUN 22:15 Leo
  LUN 4:02 Pisces
  MER 24:10 Leo R
  VEN 17:48 Cancer
  MAR 29:59 Scorpio
  JUP 10:23 Taurus
  SAT 23:15 Sagittarius R
  URA 3:17 Aquarius
  NEP 20:05 Pis
  PLU 29:59 Taurus

aspects A
  SUN -CNJ- MER
  LUN -SQR- PLU
  SUN -TRI- SAT
  MAR -OPP- PLU
  MAR -SXT- URA
end
```

![Natal chart with Ascendant on the left and Midheaven marked by a circle](assets/houses.svg)

The wheel rotates to put H1 at nine o’clock. The red Asc–Dsc axis runs from H1 to H7 with an arrow at the Ascendant. The blue MC–IC axis runs from H10 to H4 with a circle at the Midheaven. Superscripts show whole degrees within the sign.

### Aspects and orbs

Declare manual aspects inside an `aspects A` block closed by `end`. Put spaces around the operator and none inside it. A code and its angle are equivalent, so `Sun -SQR- Moon` means the same as `Sun -90- Moon`. Both bodies must be distinct and placed in the chart. Declare each pair only once in either order.

| Aspect | Code | Angle | Orb | Colour |
|---|---|---:|---:|---|
| Conjunction | CNJ | 0° | ±10° | Green dot |
| Sextile | SXT | 60° | ±10° | Green |
| Square | SQR | 90° | ±10° | Red |
| Trine | TRI | 120° | ±10° | Green |
| Opposition | OPP | 180° | ±10° | Red |
| Semi-sextile | SSX | 30° | ±3° | Violet |
| Quincunx (inconjunct) | QNX | 150° | ±3° | Violet |

The orb is the maximum difference between the shorter angular separation and the listed angle. The five major aspects allow 10° either way. The two minor aspects allow 3°. Here the Sun and Moon are 33° apart across 0° Aries, exactly at the semi-sextile limit.

```nrchart
chart "Minor aspects"
  Sun 358
  Moon 31
  Venus 148
aspects A
  Sun -SSX- Moon
  Sun -150- Venus
end
```

![Sun forming a semi-sextile with the Moon and a quincunx with Venus](assets/minor-aspects.svg)

A conjunction appears as a dot halfway along the shorter arc. Every other aspect joins the exact longitudes with a line, a dot at each end and a matching glyph in a gap at the midpoint. The gap and glyph move together to the nearest clear point along the line only if they overlap an earlier glyph gap or an axis marker.

### Themes

Set `theme <name>` in a `settings` block before the chart. Choose `neoregul` (default, transparent margins), `iris` (light lilac), `eclipse` (dark plum), `classic` (four element colours), `slate` (graphite) or `ink` (black and white).

```nrchart
settings
  theme iris
end
chart
  Sun 23:15 Leo
```

Override the document with `nrchart render chart.nrchart --theme ink` or `render(source, { theme: 'ink' })`. The document must still contain a valid theme if it specifies one. Unknown overrides give a plain error without a source location.

### Reading errors

The CLI reports errors on stderr as `file:line:column: error: message`. Lines and columns start at 1 and columns count Unicode characters. An invalid chart produces no SVG. For example, with `chart` on line 1 and no indentation, these lines give the following diagnostics.

| Line | Input | Column | Message |
|---:|---|---:|---|
| 2 | `Sun 23:15` | 10 | `expected sign` |
| 3 | `Moon 360` | 6 | `longitude 360 is out of range [0, 360)` |
| 4 | `H1 15 Ari R` | 11 | `a house cusp cannot be retrograde` |

## CLI reference

| Command | Behaviour |
|---|---|
| `nrchart check INPUT` | Validate silently on success. |
| `nrchart render INPUT [--theme NAME]` | Write SVG to stdout. Add `-o OUTPUT` or `--output OUTPUT` to write a file. |
| `nrchart help` | Show usage. Also accepts `-h` or `--help`, including after `check` or `render`. |
| `nrchart --version` | Print the version. Short form is `-V`. |

Use `-` as INPUT for stdin. Exit code **0** means success, **1** means chart errors and **2** means invalid arguments or an I/O error. Rendering refuses to overwrite the input file.

## JavaScript API

In a browser module beside `pkg/`, import `init, { render, version }` from `'./pkg/nrchart_wasm.js'` and call `await init()` once before using the package.

- `render(source: string, options?: { theme?: string }): string` returns the SVG synchronously. Try `const svg = render('chart "Example"\n  Sun 23:15 Leo')`.
- Invalid source throws an `Error` with a `diagnostics` array. The package declares `NrchartError` and `NrchartDiagnostic` for TypeScript. Each diagnostic has numeric `line` and `column` fields and a string `message`.
- `version(): string` returns the package version.

## Repository layout

| Path | Contents |
|---|---|
| [crates/nrchart-core](crates/nrchart-core) | Rust parser, layout and SVG renderer |
| [crates/nrchart-cli](crates/nrchart-cli) | Command-line interface |
| [crates/nrchart-wasm](crates/nrchart-wasm) | Browser bindings and demo |
| [spec](spec) | Language versions and [conformance fixtures](spec/conformance) |
| [examples](examples) and [assets](assets) | Gallery sources and rendered SVGs |

## Contributing

For language changes, update the specification first. Include tests and regenerate affected gallery images with the CLI. Before submitting a pull request, run `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` and `cargo build -p nrchart-wasm --target wasm32-unknown-unknown --release`.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option. The licence does not cover the [trademarks](#trademarks).

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.

## Trademarks

"NeoRegul" and the NeoRegul logo (lion and sun) are trademarks of their owner. They are not covered by the MIT or Apache-2.0 licence and may not be used, copied or modified without written permission.
