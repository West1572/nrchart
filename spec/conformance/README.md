# NRChart conformance suite

This suite defines the language contract every NRChart implementation must pass.
The harness runs [v0.4](../v0.4.md), [v0.5](../v0.5.md) and [v0.6](../v0.6.md).
The v0.4 cases preserve single-chart output. The v0.5 cases cover one to four
rings, all six themes, layer policies, display overrides and diagnostics. The
v0.6 cases add density, stable chart numbers and the new display controls.
The harness also compares the full and short forms of the same chart byte for byte.
The v0.2 and v0.3 suites remain as history.
The v0.1 suite remains available in the `v0.1.0` tag.

- `<version>/valid/<name>.nrchart` contains valid UTF-8 source. Its matching
  `<name>.svg` contains the expected standalone SVG.
- `<version>/invalid/<name>.nrchart` contains UTF-8 source that violates the
  language rules. Its matching `<name>.errors` lists the expected diagnostics in
  source order.

Each diagnostic uses the format `line:column: message`. Line and column numbers
start at 1. Columns count Unicode characters, with a tab counting as one
character. Each diagnostic ends in LF, including the last one. Source accepts LF
and CRLF, and the fixtures include dedicated CRLF and UTF-8 BOM cases.
Git preserves fixture bytes on all platforms.

Run the suite from the repository root. The test compares SVGs and diagnostics
byte for byte and fails if a reference file is missing.

```sh
cargo test -p nrchart-core --test conformance
```

With `NRCHART_BLESS=1`, the test creates or updates reference files from the
current renderer and parser.

```sh
NRCHART_BLESS=1 cargo test -p nrchart-core --test conformance
```

Review all blessed output against the specification before committing, including
a visual review of new or changed SVGs. Rerun the suite without the environment
variable to verify the references.

To add a case, put a kebab-case `<name>.nrchart` file in the appropriate
directory. Run the bless command to generate its matching `<name>.svg` or
`<name>.errors`, review the output, and include both files. The test discovers
files automatically.
