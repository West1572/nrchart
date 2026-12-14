# NRChart

**Astrology as Code.** A declarative language for astrological charts, rendered to SVG — like Mermaid or PlantUML, but for natal charts.

````
```nrchart
natal "Example"
  Sun  23°15' Leo    h5
  Moon  4°02' Pisces h11 R
```
````

NRChart does **not** calculate ephemerides. You describe the chart (positions, houses, aspects, style); NRChart draws it. Positions can come from any source: Swiss Ephemeris, astro software, your own code.

> Status: early design. The language and API are not defined yet.

## Goals

- One core written in Rust, a pure function: `text → SVG`.
- Runs everywhere: browsers and Obsidian (WebAssembly), a single-binary CLI, Python, and any language via C ABI.
- An open, versioned language specification with conformance tests.

## Repository layout

| Path | Purpose |
|---|---|
| `crates/nrchart-core` | Parser, layout and SVG renderer (Rust) |
| `crates/nrchart-cli` | `nrchart` command-line tool |
| `crates/nrchart-wasm` | WebAssembly build → npm package |
| `crates/nrchart-py` | Python bindings → PyPI |
| `packages/obsidian` | Obsidian plugin |
| `packages/wordpress` | WordPress plugin |
| `packages/playground` | Online live editor |
| `spec/` | Language specification, grammar, conformance tests |
| `examples/` | Example charts |
| `docs/` | Documentation |

## CLI

Download the archive for your platform from [GitHub Releases](https://github.com/West1572/nrchart/releases), unpack it, and put the `nrchart` binary (`nrchart.exe` on Windows) in a directory on your PATH.

```sh
nrchart render examples/example.nrchart -o chart.svg
nrchart render - < examples/example.nrchart > chart.svg
nrchart check examples/example.nrchart
```

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option. Use it, fork it, embed it in commercial products.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
