//! NRChart core — Astrology as Code.
//!
//! Pure function: NRChart source text → SVG. No I/O, network, clock or
//! ephemeris calculations: positions come from the source text.
//!
//! Pipeline: `parse → AST → validate → layout → svg`.
