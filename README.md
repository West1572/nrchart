# NRChart

**Astrology as Code.** Write a chart in plain text and render it as a standalone SVG, much like a diagram in Mermaid or PlantUML. Use it to keep charts alongside your notes, illustrate articles or add a chart preview to an app. You supply positions from your own calculations or astrology software. NRChart never calculates ephemerides or houses.

[Project home](https://neoregul.com) · [Language specification](spec/v0.6.md) · [Releases](https://github.com/West1572/nrchart/releases)

## Status and roadmap

Download the [v0.8.1 release](https://github.com/West1572/nrchart/releases/tag/v0.8.1) for the CLI and WebAssembly package. The v0.6 language adds dense and compact multi-chart wheels, stable chart numbers and finer display controls. Legacy single-chart output remains unchanged by default.

## Gallery

Compare the same [chart with houses](examples/houses.nrchart) in all six themes.

| NeoRegul (default) | NeoRegul Light | NeoRegul Gold |
|:---:|:---:|:---:|
| ![NeoRegul](assets/houses.svg) | ![NeoRegul Light](assets/houses-neoregul-light.svg) | ![NeoRegul Gold](assets/houses-neoregul-gold.svg) |
| **Classic** | **Slate** | **Ink** |
| ![Classic](assets/houses-classic.svg) | ![Slate](assets/houses-slate.svg) | ![Ink](assets/houses-ink.svg) |

[Synastry](examples/synastry.nrchart) shows Anna on the outer ring and Ben on the inner ring, each with a separate house grid.

![Two rings with aspects within and between Anna’s and Ben’s charts](assets/synastry.svg)

<!-- Regenerate from the repository root:
for name in example positions houses minor-aspects synastry; do
  cargo run -p nrchart-cli -- render examples/$name.nrchart -o assets/$name.svg
done
for theme in neoregul-light neoregul-gold classic slate ink; do
  cargo run -p nrchart-cli -- render examples/houses.nrchart --theme $theme -o assets/houses-$theme.svg
done
-->

## Quick start

Download a CLI archive for your platform from [GitHub Releases](https://github.com/West1572/nrchart/releases), unpack it and put `nrchart` (`nrchart.exe` on Windows) on your PATH. From the unpacked directory, run `nrchart check examples/example.nrchart`, then `nrchart render examples/example.nrchart -o chart.svg`. Open **chart.svg** in your browser.

With Rust installed, `cargo install nrchart-cli` builds and installs the same `nrchart` command. To draw charts from a Rust application, run `cargo add nrchart-core` and see the [Rust API](#rust-api-and-architecture).

For a browser app, unpack the wasm release ZIP and serve its browser files (`pkg/`) over HTTP alongside your [JavaScript module](#javascript-api). To try the [local demo](crates/nrchart-wasm/demo/index.html) from a checkout, run `wasm-pack build crates/nrchart-wasm --release --target web --out-dir pkg` at the repository root, then `python3 -m http.server --directory crates/nrchart-wasm`. Open <http://localhost:8000/demo/>.

## Language guide for v0.6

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
  LUN -180- MER
  MER -90- MAR
  MAR -60- URA
  SUN -120- PLU
  VEN -120- NEP
end
```

![The example cosmogram with body pointers and major aspects](assets/example.svg)

### Header, comments and positions

A document contains optional `settings`, one to four charts and then any aspect layers. For a single chart, the short form `chart` has the implicit ID `A` and ends at the layer or end of file. A chart can be empty. A single chart’s quoted title supplies the default SVG `<title>`.

Use one declaration per line. Blank lines and indentation are optional. A comment starts with `%%` outside quoted text and ends at the line break.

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

### Settings and named charts

Use the full form to give a chart a local ID. Close it with `end` before the aspect layer. IDs start with an ASCII letter and may contain letters, digits and underscores. They ignore case and exclude reserved keywords.

```nrchart
settings
  title "Evening sky"
  canvas 900
  orient asc Sky
  angles off
  asc-dsc on
  kinds major
  orb all 6
end

chart "Positions" as Sky
  ASC 17 Leo
  MC 5 Tau
  node true
  lilith mean
  SUN 10
  LUN 134
  VEN 40
end

aspects Sky
  mode auto
  kinds 30 120
  orb 120 4.5
end
```

The settings title overrides the chart title. A positive integer `canvas` sets the SVG width and scales its height proportionally. Omit it for automatic sizing. `density dense` selects a 768-unit wheel with a 692-unit zodiac; `density compact` selects 512/444. Without a density, one chart keeps its legacy drawing and several charts use dense. A single chart with a density keeps the legacy single-chart colours, full axes, outer house labels and quadratic pointers, but uses the selected dimensions and fitted outer labels. Without an explicit `number` it has no ring-number circle or legend. `legend off` removes the legend below a numbered dense or compact wheel without moving the wheel. Each setting may appear once per scope, with a separate key for each orb target.

All display switches default to `on`. Use `houses off` to hide the grid, or `angles off` to hide both axes. Individual `asc-dsc` and `mc-ic` switches override `angles` in either order. Here only the Ascendant axis is visible. Use `labels off` to hide degrees, minutes and axis and cusp text while keeping glyphs, markers and retrograde indicators. `cusp-degrees off` removes only cusp superscripts; `retrograde off` removes only R markers. `degrees off` removes planet degrees and minutes and puts R two units from the glyph in the same collision footprint, trying the closest side that fits inside the ring or hiding R as a last resort. These switches can be set globally or per chart. Cusp and planet degrees default off for multiple charts, and R defaults off with four. `labels off` still hides degrees even with `degrees on`. Settings-only `aspect-numbers off` hides chart numbers at aspect endpoints while preserving dots; it defaults off for multiple charts and has no effect on one. Visibility leaves validation and rotation unchanged.

### Several charts

Give each chart a unique ID and close it with `end`. The first chart occupies the outside ring. Each later chart sits one ring closer to the centre. Ring width changes with chart count, but the outer wheel does not. In this shortened version of [natal and transits](examples/transits.nrchart), the natal Ascendant sets the rotation for both rings.

An optional chart directive `number 1`, `number 2`, `number 3` or `number 4` fixes its badge and default `layer1`–`layer4` colour independently of radial order. Unnumbered charts receive the lowest free numbers in source order. Duplicate numbers are errors. An explicit `accent` overrides the number-based colour.

```nrchart
settings
  orient asc NATAL
end
chart "Transits" as TRANSIT
  SUN 22:30.3 Ari
end
chart "Natal" as NATAL
  ASC 17:20.4 Leo
  SUN 22:15.7 Leo
end
aspects TRANSIT and NATAL
  mode auto
end
```

| Syntax | Effect |
|---|---|
| `orient asc` or `orient asc B` in settings | Put the first chart’s Ascendant or B’s at the left. Only the selected chart can supply the fallback H1. |
| `aspects A` | Compare bodies within A. |
| `aspects A and B` | Read the left body from A and the right from B. In auto mode compare every A body with every B body, including Sun with Sun. |
| `accent #905300` in a chart | Override the theme’s ring colour with six hexadecimal digits. |
| `label "Ben"` in a chart | Replace the chart title in the legend. Use settings `title` for the whole drawing. |
| `ref "record-42"` in a chart | Store an external identifier in the SVG description. Use the local ID for layer references. |
| `labels off` in a chart | Hide position text on this ring. Chart display switches override settings for houses, axes and labels. |

Each chart and each unordered pair gets at most one layer, even with `mode off`. In `aspects A and B`, the line `SUN -120- LUN` joins A’s Sun to B’s Moon. Reversing the body names compares A’s Moon with B’s Sun. Set `kinds` and `orb` inside a layer to override its defaults.

Match the numbers and accent swatches at chord ends to the legend, which remains visible with `labels off`. Numbers distinguish rings even in Ink. Aspects of the same kind at the same two exact longitudes share a chord in either direction. Each end lists its contributing rings. A conjunction combines both lists at one dot.

### Houses and axes

Add six cusps in order from H1 through H6, once each, or omit them all. Use either position format without `R`. Body and angle lines may appear between cusps.

Starting at H1, the cusps must make exactly one counterclockwise turn, with a positive gap between neighbours including H12 and H1. In this example the longitude wraps through 0° between H3 and H4. NRChart derives H7 through H12 by adding 180° to each supplied cusp. It ignores supplied opposite values.

```nrchart
settings
  orient asc
end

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
  SUN -0- MER
  LUN -90- PLU
  SUN -120- SAT
  MAR -180- PLU
  MAR -60- URA
end
```

![Natal chart with Ascendant on the left and Midheaven marked by a circle](assets/houses.svg)

By default (`orient aries`), 0° Aries stays on the left even with houses. Here `orient asc` puts the Ascendant on the left. The optional ID selects the chart. This rotation requires an explicit ASC or H1.

The Asc–Dsc arrow defaults to H1 and the MC–IC circle to H10. Set either angle independently with a position such as `ASC 17 Leo` or `MC 5 Tau`, even without houses. Explicit angles leave the cusps in place. Opposite endpoints are 180° away.

Add optional labels inside the chart with `house-system "Whole Sign"`, `node mean` or `node true`, and `lilith mean` or `lilith osculating`. They appear only in the SVG `<desc>`. Supply the actual positions separately, including any numeric Lilith placement.

### Aspects and orbs

Omit the layer for no aspects. A layer applies its policies to every line, regardless of order.

- `mode manual` (default) validates all pairs and draws selected kinds in source order. `mode off` still validates them and hides the layer.
- `mode auto` takes no manual lines. It checks each pair of placed bodies, choosing the closest allowed angle within orb and the smaller angle on a tie. Axes and cusps never participate.
- `kinds all` (default), `kinds major` or a list such as `kinds 0 90 120` selects which aspects to draw. The layer list replaces the global selection.
- Orbs range from 0 to 15 degrees inclusive. For each kind, start with the table default, then apply global `orb all`, global kind, layer `orb all` and layer kind in that order. In the named example, the trine allows 4.5° and the semi-sextile allows 6°.

Declare manual aspects inside an `aspects A` block closed by `end`. Put spaces around the operator and none inside it. For example, `Sun -90- Moon` declares a square. Both bodies must be distinct and placed in the chart. Declare each pair only once in either order.

| Aspect | Code | Angle | Orb | Default theme |
|---|---|---:|---:|---|
| Conjunction | CNJ | 0° | ±10° | Green dot |
| Sextile | SXT | 60° | ±10° | Green |
| Square | SQR | 90° | ±10° | Light red |
| Trine | TRI | 120° | ±10° | Green |
| Opposition | OPP | 180° | ±10° | Light red |
| Semi-sextile | SSX | 30° | ±3° | Violet |
| Quincunx (inconjunct) | QNX | 150° | ±3° | Violet |

The orb is the maximum difference between the shorter angular separation and the listed angle. By default the five major aspects allow 10° either way. The two minor aspects allow 3°. Here the Sun and Moon are 33° apart across 0° Aries, exactly at the semi-sextile limit.

```nrchart
chart "Minor aspects"
  Sun 358
  Moon 31
  Venus 148
aspects A
  Sun -30- Moon
  Sun -150- Venus
end
```

![Sun forming a semi-sextile with the Moon and a quincunx with Venus](assets/minor-aspects.svg)

A conjunction appears as a dot halfway along the shorter arc. Every other aspect joins the exact longitudes with a line, a dot at each end and a matching glyph in a gap at the midpoint. The gap and glyph move together to the nearest clear point along the line only if they overlap an earlier glyph gap or an axis marker.

### Themes

Set `theme <name>` in a `settings` block before the chart. Choose `neoregul` (default, dark violet), `neoregul-light` (white), `neoregul-gold` (cream disc, transparent margins), `classic` (four element colours), `slate` (graphite) or `ink` (black and white).

```nrchart
settings
  theme neoregul-light
end
chart
  Sun 23:15 Leo
```

In `neoregul` and `neoregul-light` a single wheel keeps the same frame with and without houses, so charts shown side by side match in size. `labels off` gives a tighter frame.

Override the document with `nrchart render chart.nrchart --theme ink` or `render(source, { theme: 'ink' })`. The document must still contain a valid theme if it specifies one. Unknown overrides give a plain error without a source location.

### Reading errors

The CLI reports errors on stderr as `file:line:column: error: message`. Lines and columns start at 1 and columns count Unicode characters. An invalid chart produces no SVG. For example, with `chart` on line 1 and no indentation, these lines give the following diagnostics.

| Line | Input | Column | Message |
|---:|---|---:|---|
| 2 | `Sun 23:15` | 10 | `expected sign` |
| 3 | `Moon 360` | 6 | `longitude 360 is out of range [0, 360)` |
| 4 | `H1 15 Ari R` | 11 | `a house cusp cannot be retrograde` |
| 4 | `H1 15 Ari R` | 1 | `missing houses H2, H3, H4, H5, H6` |

| Problem | Example diagnostic |
|---|---|
| Fifth ring | `at most four charts are allowed` |
| Unnamed chart among several | `the short form is allowed only for a single chart` |
| Chart after a layer | `charts must precede aspect layers` |
| Reused ID | `duplicate chart 'A' (first defined on line 1)` |
| Missing chart reference | `unknown chart 'X'` |
| Same chart on both sides | `aspect layer names chart 'A' twice` |
| Reversed layer after A and B | `duplicate aspect layer for 'A' and 'B' (first defined on line 6)` |
| Short colour such as `#fff` | `expected accent colour #RRGGBB` |
| Unquoted `label` or `ref` | `expected quoted text` |

## Migrating from v0.3

1. Replace the `natal` header with `chart` and keep the quoted title and placements.
2. Move inline aspects below the chart into `aspects A` and close the layer with `end`. For a named chart, close the chart first and use its ID in place of `A`.
3. Keep H1–H6 in order and remove H7–H12. Their positions are derived even if supplied.
4. To keep the Ascendant on the left, add the `settings` block from the houses example. Without an explicit ASC, this uses H1.
5. Regenerate saved images. The centre logo is gone and aspect glyphs can shift to avoid collisions.

## CLI reference

| Command | Behaviour |
|---|---|
| `nrchart check INPUT` | Validate silently on success. |
| `nrchart render INPUT [--theme NAME]` | Write SVG to stdout. Add `-o OUTPUT` or `--output OUTPUT` to write a file. |
| `nrchart help` | Show usage. Also accepts `-h` or `--help`, including after `check` or `render`. |
| `nrchart --version` | Print the version. Short form is `-V`. |

Use `-` as INPUT for stdin. Exit code **0** means success, **1** means chart errors and **2** means invalid arguments or an I/O error. Rendering refuses to overwrite the input file.

## Rust API and architecture

Use `ChartBuilder` to construct a chart directly. The DSL adapter behind `parse` reads tokens and calls the same public builder. The builder validates declarations, derives opposite cusps and missing axes, and resolves aspect layers. `render_chart` takes the resulting `Chart` through layout and SVG generation. See the [API reference](https://docs.rs/nrchart-core) for all types and functions.

```rust
use nrchart_core::{builder::Origin, render_chart, Body, ChartBuilder, Longitude};

let mut drawing = ChartBuilder::new();
drawing.wheel(None, Some("Example".into()), Origin(1))
    .place(Body::Sun, Longitude::decimal("143.25").unwrap(), false, Origin(2));
let chart = drawing.build().unwrap();
let svg = render_chart(&chart).unwrap();
```

Choose an `Origin` for each declaration to locate errors in your own input. `build()` returns all validation errors together. Each error identifies the affected part of the declaration and has a structured kind. For exact positions use `Longitude::decimal` or `Longitude::in_sign`. Borrow or clone a longitude when reading it from a placement by index.

`render_chart` uses the theme named in the chart settings. Pass a `Theme` to `render_chart_with_theme` to use another one, either a built-in constant from the `theme` module, a theme found by name with `theme::builtin`, or your own.

```rust
use nrchart_core::{parse, render_chart_with_theme, theme::{self, Theme}};

let mut mine = Theme::owned("neoregul-light").unwrap();
mine.disc = "#FFFCF6";
mine.glyph_gap = "#FFFCF6";

let chart = parse("chart\n  Sun 23:15 Leo").unwrap();
let slate = theme::builtin("slate").unwrap();
let built_in = render_chart_with_theme(&chart, slate).unwrap();
let custom = render_chart_with_theme(&chart, &mine).unwrap();
```

The given theme replaces the document theme. `Theme::owned` clones any built-in by name so new fields keep their defaults and public fields can be customized. Set `document_accents = false` to ignore `accent` lines, or `house_frame = true` to keep one legacy frame size with and without houses. Colours are written to the SVG as given, so `var(--name)` works in inline SVG. They are not escaped: never pass untrusted text.

The public API is `parse`, the `render*` functions, the `builder` and `theme` modules, the chart model types and `Diagnostic`. Items marked `#[doc(hidden)]`, such as `geometry`, are not part of it. Before 1.0, minor versions may contain incompatible changes, marked **Breaking** in the [changelog](CHANGELOG.md).

## JavaScript API

In a browser module beside `pkg/`, import `init, { render, version }` from `'./pkg/nrchart_wasm.js'` and call `await init()` once before using the package.

- `render(source: string, options?: { theme?: string }): string` returns the SVG synchronously. Try `const svg = render('chart "Example"\n  Sun 23:15 Leo')`.
- Invalid source throws an `Error` with a `diagnostics` array. The package declares `NrchartError` and `NrchartDiagnostic` for TypeScript. Each diagnostic has numeric `line` and `column` fields and a string `message`.
- `version(): string` returns the package version.

## Repository layout

| Path | Contents |
|---|---|
| [crates/nrchart-core](crates/nrchart-core) | Chart builder, DSL adapter, layout and SVG renderer |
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
