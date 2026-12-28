# nrchart-core

The library behind [NRChart](https://github.com/West1572/nrchart), Astrology as Code. It turns a chart written in plain text, or built in Rust, into a standalone SVG. You supply the positions: NRChart draws them and never calculates ephemerides or houses. No dependencies, files, network or clock.

![Natal chart in the default theme](https://raw.githubusercontent.com/West1572/nrchart/v0.8.1/assets/houses.svg)

```sh
cargo add nrchart-core
```

## Draw a chart

```rust
let source = r#"
chart "Example"
  Sun 23:15 Leo
  Moon 4:02 Pisces
  Saturn 23:15 Sagittarius R
aspects A
  mode auto
end
"#;
let svg = nrchart_core::render(source).unwrap();
assert!(svg.starts_with("<svg"));
```

Errors are a list of `Diagnostic` values with line, column and message. See the [language specification](https://github.com/West1572/nrchart/blob/v0.8.1/spec/v0.6.md), or use `ChartBuilder` to build a chart without text.

## Themes

Built-in themes are `neoregul` (dark, default), `neoregul-light`, `neoregul-gold`, `classic`, `slate` and `ink`. Choose one with `theme NAME` in the document's `settings` block, or pass your own:

```rust
use nrchart_core::{parse, render_chart_with_theme, theme::Theme};

let mut mine = Theme::owned("neoregul-light").unwrap();
mine.disc = "#FFFCF6";
mine.glyph_gap = "#FFFCF6";

let chart = parse("chart\n  Sun 23:15 Leo").unwrap();
let svg = render_chart_with_theme(&chart, &mine).unwrap();
assert!(svg.contains("#FFFCF6"));
```

## License and trademarks

Licensed under either [MIT](https://github.com/West1572/nrchart/blob/v0.8.1/LICENSE-MIT) or [Apache-2.0](https://github.com/West1572/nrchart/blob/v0.8.1/LICENSE-APACHE), at your option.

"NeoRegul" and the NeoRegul logo (lion and sun) are trademarks of their owner. They are not covered by the MIT or Apache-2.0 licence and may not be used, copied or modified without written permission.
