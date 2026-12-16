//! NRChart core — Astrology as Code.
//!
//! Pure function: NRChart source text → SVG. No I/O, network, clock or
//! ephemeris calculations: positions come from the source text.
//!
//! Pipeline: `parse → resolve → layout → svg`.

#![warn(missing_docs)]

mod aspects;
mod diagnostic;
mod exact;
#[doc(hidden)]
pub mod glyphs;
mod layout;
mod model;
mod parser;

pub use diagnostic::Diagnostic;
pub use model::{Aspect, AspectKind, Body, BodyRef, Chart, Longitude, Placement, Sign, Wheel};
pub use model::{
    DisplaySwitches, EffectiveDisplay, Filter, Houses, Labels, Layer, Mode, Orientation, Point,
    Settings,
};
pub use parser::parse;

#[doc(hidden)]
pub mod geometry;
mod render;
mod theme;

pub use render::{render, render_chart, render_with_options, RenderOptions};
