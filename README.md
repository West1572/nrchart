# NRChart

**Astrology as Code.** NRChart renders natal charts from plain text to standalone SVG.

```nrchart
%% NRChart v0.1 example: zodiac wheel with planets in signs
natal "Example"
  Sun      23°15' Leo
  Moon      4°02' Pisces
  Mercury   1°30' Virgo R
  Venus    17°48' Cancer
  Mars     29°59' Scorpio
  Jupiter   8°00' Gemini
  Saturn   12°34' Capricorn R
  Uranus    3°17' Aquarius
  Neptune  20:05  Pis
  Pluto    265.67
```

![Natal chart rendered from the example above](assets/example.svg)

NRChart v0.1 draws the zodiac wheel and the planetary positions and retrograde markers you provide. It spreads crowded glyphs while their pointers retain the exact longitudes. Supply positions from astrology software or your own calculations. v0.1 omits ephemeris calculations, houses, and aspects.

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

See the [v0.1 language specification](https://github.com/West1572/nrchart/blob/main/spec/v0.1.md) for syntax and rendering rules and the [conformance suite](https://github.com/West1572/nrchart/tree/main/spec/conformance) for inputs and expected SVGs.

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
