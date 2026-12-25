# nrchart-cli

The command-line tool of [NRChart](https://github.com/West1572/nrchart), Astrology as Code. Write a chart in plain text and render it as a standalone SVG. You supply the positions: NRChart draws them and never calculates ephemerides or houses.

![Natal chart in the default theme](https://raw.githubusercontent.com/West1572/nrchart/v0.7.0/assets/houses.svg)

## Install

```sh
cargo install nrchart-cli
```

This installs the `nrchart` command. Prebuilt archives are on [GitHub Releases](https://github.com/West1572/nrchart/releases).

## Use

Save this as `chart.nrchart`:

```nrchart
chart "Example"
  Sun 23:15 Leo
  Moon 4:02 Pisces
  Saturn 23:15 Sagittarius R
aspects A
  mode auto
end
```

```sh
nrchart check chart.nrchart
nrchart render chart.nrchart -o chart.svg
nrchart render chart.nrchart --theme neoregul-light -o light.svg
```

`check` validates silently on success. `render` writes to stdout without `-o`. Use `-` as the input to read stdin. Errors go to stderr as `file:line:column: error: message`.

`--theme` overrides the theme in the document. Choose `neoregul` (dark, default), `neoregul-light`, `neoregul-gold`, `classic`, `slate` or `ink`.

Read the [language guide](https://github.com/West1572/nrchart/blob/v0.7.0/README.md#language-guide-for-v05) or the [specification](https://github.com/West1572/nrchart/blob/v0.7.0/spec/v0.5.md). To draw charts from Rust, use [nrchart-core](https://crates.io/crates/nrchart-core).

## License and trademarks

Licensed under either [MIT](https://github.com/West1572/nrchart/blob/v0.7.0/LICENSE-MIT) or [Apache-2.0](https://github.com/West1572/nrchart/blob/v0.7.0/LICENSE-APACHE), at your option.

"NeoRegul" and the NeoRegul logo (lion and sun) are trademarks of their owner. They are not covered by the MIT or Apache-2.0 licence and may not be used, copied or modified without written permission.
