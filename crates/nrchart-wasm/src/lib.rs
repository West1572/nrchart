//! WebAssembly bindings for NRChart.

use js_sys::{Array, Error, Object, Reflect};
use nrchart_core::Diagnostic;
use wasm_bindgen::prelude::*;

#[wasm_bindgen(typescript_custom_section)]
const TYPES: &str = r#"
export interface RenderOptions { theme?: string }

export interface NrchartDiagnostic {
    line: number;
    column: number;
    message: string;
}

export interface NrchartError extends Error {
    diagnostics: NrchartDiagnostic[];
}
"#;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(typescript_type = "RenderOptions")]
    pub type Options;
}

/// Renders NRChart source as an SVG string.
///
/// @throws {NrchartError} If the source contains errors.
#[wasm_bindgen]
pub fn render(source: &str, options: Option<Options>) -> Result<String, JsValue> {
    let theme = match options {
        None => None,
        Some(options) => {
            let value = Reflect::get(&options, &"theme".into())?;
            if value.is_undefined() {
                None
            } else {
                Some(
                    value
                        .as_string()
                        .ok_or_else(|| Error::new("theme must be a string"))?,
                )
            }
        }
    };
    nrchart_core::render_with_options(source, &nrchart_core::RenderOptions { theme }).map_err(
        |diagnostics| {
            if let [error] = diagnostics.as_slice() {
                if error.line == 0 {
                    return Error::new(&error.message).into();
                }
            }
            match source_error(diagnostics) {
                Ok(error) => error.into(),
                Err(error) => error,
            }
        },
    )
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
