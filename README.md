# NRChart

**Astrology as Code.** NRChart renders natal charts from plain text to standalone SVG.

```nrchart
%% NRChart v0.2 example: zodiac wheel with planets in signs
natal "Example"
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

  LUN -OPP- MER
  MER -SQR- MAR
  MAR -SXT- URA
  SUN -TRI- PLU
  VEN -TRI- NEP
```

![Example natal chart](assets/example.svg)

Supply positions from astrology software or your own calculations. NRChart draws a cosmogram without houses and keeps pointers at the exact longitudes even when crowded glyphs spread apart.

## What's new in v0.2

- Mix three-letter codes and full names, including the lunar nodes and Lilith. Place each node separately.
- Replace degree and minute marks with colons (`23:15 Leo`). Only the last component may have a fraction, as in `10:23:44.3 Leo`. Omit the sign for absolute longitude (`143.25`).
- Declare aspects by code or angle (`Moon -SQR- LIL` or `Moon -90- LIL`). NRChart draws the aspects you specify without calculating or checking angles.

## CLI

Download the archive for your platform from [GitHub Releases](https://github.com/West1572/nrchart/releases), unpack it, and put the `nrchart` binary (`nrchart.exe` on Windows) in a directory on your PATH.

```sh
nrchart render examples/example.nrchart -o chart.svg
nrchart render - < examples/example.nrchart > chart.svg
nrchart check examples/example.nrchart
```

## Browser

Extract the `wasm` archive from [GitHub Releases](https://github.com/West1572/nrchart/releases), or build it from the repository root with wasm-pack.

```sh
wasm-pack build crates/nrchart-wasm --release --target web --out-dir pkg
```

Serve the directory containing `pkg/` over HTTP. For a build from source, `pkg/` is under `crates/nrchart-wasm/`. Put this code in a JavaScript module alongside `pkg/`.

```js
import init, { render } from './pkg/nrchart_wasm.js';

await init();
const source = 'natal "Example"\n  Sun 23:15 Leo';
const svg = render(source);
```

For invalid source, `render` throws an error whose `diagnostics` array contains a `message` and 1-based `line` and `column` for each diagnostic.

## Language reference

See the [v0.2 language specification](https://github.com/West1572/nrchart/blob/main/spec/v0.2.md) for syntax and rendering rules and the [conformance suite](https://github.com/West1572/nrchart/tree/main/spec/conformance) for inputs and expected SVGs.

## Repository layout

| Path | Purpose |
|---|---|
| `crates/nrchart-core` | Parser, layout, and SVG renderer (Rust) |
| `crates/nrchart-cli` | `nrchart` command-line tool |
| `crates/nrchart-wasm` | WebAssembly package for JavaScript |
| `crates/nrchart-py` | Python bindings (planned) |
| `packages/obsidian` | Obsidian plugin (planned) |
| `packages/wordpress` | WordPress plugin (planned) |
| `packages/playground` | Online live editor (planned) |
| `spec/` | Language specification and conformance suite |
| `examples/` | Example charts |
| `assets/` | Rendered README example |

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option. The licence does not cover the [trademarks](#trademarks).

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.

## Trademarks

"NeoRegul" and the NeoRegul logo (lion and sun) are trademarks of their owner. They are not covered by the MIT or Apache-2.0 licence and may not be used, copied or modified without written permission. Forks and derived works must remove the logo (for example by using another theme).
