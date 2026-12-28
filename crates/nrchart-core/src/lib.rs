//! NRChart core — Astrology as Code.
//!
//! Build charts with [`ChartBuilder`] or [`parse`] and draw them with [`render_chart`]. No I/O, network, clock or
//! ephemeris calculations: positions come from the caller.
//!
//! Pipeline: `declarations → build → resolve → layout → svg`.

#![warn(missing_docs)]

mod aspects;
pub mod builder;
mod diagnostic;
mod exact;
#[doc(hidden)]
pub mod glyphs;
mod layout;
mod model;
mod parser;
#[cfg(test)]
mod parser_tests;
mod validation;

pub use builder::ChartBuilder;
pub use diagnostic::Diagnostic;
pub use model::{Aspect, AspectKind, Body, BodyRef, Chart, Longitude, Placement, Sign, Wheel};
pub use model::{
    Density, DisplaySwitches, EffectiveDisplay, Filter, Houses, Labels, Layer, Mode, Orientation,
    Point, Settings,
};
pub use parser::parse;

#[doc(hidden)]
pub mod geometry;
mod render;
pub mod theme;

pub use render::{
    render, render_chart, render_chart_with_theme, render_with_options, RenderOptions,
};
pub use theme::Theme;

// Compile the README examples as doctests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;
