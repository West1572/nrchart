//! WebAssembly bindings for NRChart.

use js_sys::{Array, Error, Object, Reflect};
use nrchart_core::Diagnostic;
use wasm_bindgen::prelude::*;

#[wasm_bindgen(typescript_custom_section)]
const TYPES: &str = r#"
export interface NrchartDiagnostic {
    line: number;
    column: number;
    message: string;
}

export interface NrchartError extends Error {
    diagnostics: NrchartDiagnostic[];
}
"#;

/// Renders NRChart source as an SVG string.
///
/// @throws {NrchartError} If the source contains errors.
#[wasm_bindgen]
pub fn render(source: &str) -> Result<String, JsValue> {
    nrchart_core::render(source).map_err(|diagnostics| match source_error(diagnostics) {
        Ok(error) => error.into(),
        Err(error) => error,
    })
}

/// Returns the NRChart package version.
#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_owned()
}

fn source_error(diagnostics: Vec<Diagnostic>) -> Result<Error, JsValue> {
    let count = diagnostics.len();
    let noun = if count == 1 { "error" } else { "errors" };
    let mut message = format!("NRChart: {count} {noun} in source");
    if let Some(first) = diagnostics.first() {
        message.push_str(&format!(": {first}"));
    }

    let entries = Array::new();
    for diagnostic in diagnostics {
        let entry = Object::new();
        Reflect::set(&entry, &"line".into(), &(diagnostic.line as f64).into())?;
        Reflect::set(&entry, &"column".into(), &(diagnostic.column as f64).into())?;
        Reflect::set(&entry, &"message".into(), &diagnostic.message.into())?;
        entries.push(&entry);
    }

    let error = Error::new(&message);
    Reflect::set(&error, &"diagnostics".into(), &entries)?;
    Ok(error)
}
