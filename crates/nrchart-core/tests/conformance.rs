use nrchart_core::{parse, render};
use std::env;
use std::fmt::Write;
use std::fs;
use std::path::Path;

#[test]
fn conformance() {
    let suite = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/conformance/v0.2");
    let bless = env::var("NRCHART_BLESS").as_deref() == Ok("1");
    let mut failures = Vec::new();

    for directory in ["valid", "invalid"] {
        let path = suite.join(directory);
        let invalid = directory == "invalid";
        let entries = fs::read_dir(&path).and_then(|entries| {
            entries
                .map(|entry| entry.map(|entry| entry.path()))
                .collect::<Result<Vec<_>, _>>()
        });
        let mut entries = match entries {
            Ok(entries) => entries,
            Err(error) => {
                failures.push(format!("{directory}: {error}"));
                continue;
            }
        };
        entries.sort();

        for path in entries {
            if let Err(error) = check_file(&path, invalid, bless) {
                failures.push(format!(
                    "{directory}/{}: {error}",
                    path.file_name().unwrap().to_string_lossy()
                ));
            }
        }
    }

    assert!(
        failures.is_empty(),
        "{} conformance failure(s):\n\n{}",
        failures.len(),
        failures.join("\n\n")
    );
}

fn check_file(path: &Path, invalid: bool, bless: bool) -> Result<(), String> {
    if !path.is_file() {
        return Err("expected a regular file".into());
    }
    let reference_extension = if invalid { "errors" } else { "svg" };
    match path.extension().and_then(|extension| extension.to_str()) {
        Some("nrchart") => {}
        Some(extension) if extension == reference_extension => {
            return if path.with_extension("nrchart").is_file() {
                Ok(())
            } else {
                Err("missing matching .nrchart file".into())
            };
        }
        _ => return Err("unexpected file extension".into()),
    }

    let source = fs::read_to_string(path).map_err(|error| error.to_string())?;
    let actual = if invalid {
        let diagnostics = parse(&source).err().ok_or("expected parsing to fail")?;
        format_diagnostics(&diagnostics)
    } else {
        render(&source).map_err(|diagnostics| {
            format!(
                "expected rendering to succeed, got:\n{}",
                format_diagnostics(&diagnostics)
            )
        })?
    };

    let expected_path = path.with_extension(reference_extension);
    if bless {
        return fs::write(&expected_path, actual)
            .map_err(|error| format!("cannot write {}: {error}", expected_path.display()));
    }

    let expected = fs::read(&expected_path)
        .map_err(|error| format!("cannot read {}: {error}", expected_path.display()))?;
    if expected != actual.as_bytes() {
        let diff = if invalid {
            diagnostic_diff(&expected, &actual)
        } else {
            svg_diff(&expected, actual.as_bytes())
        };
        return Err(diff);
    }
    Ok(())
}

fn svg_diff(expected: &[u8], actual: &[u8]) -> String {
    let offset = expected
        .iter()
        .zip(actual)
        .position(|(before, after)| before != after)
        .unwrap_or(expected.len().min(actual.len()));
    let line = expected[..offset].split(|&byte| byte == b'\n').count();
    let describe_byte = |bytes: &[u8]| {
        bytes
            .get(offset)
            .map_or_else(|| "end of file".to_owned(), |byte| format!("0x{byte:02x}"))
    };
    format!(
        "SVG differs on line {line} at byte offset {offset} (zero-based): expected {}, got {}",
        describe_byte(expected),
        describe_byte(actual)
    )
}

fn format_diagnostics(diagnostics: &[nrchart_core::Diagnostic]) -> String {
    let mut output = String::new();
    for diagnostic in diagnostics {
        writeln!(output, "{diagnostic}").expect("writing to a String cannot fail");
    }
    output
}

fn diagnostic_diff(expected: &[u8], actual: &str) -> String {
    let mut diff = String::from("diagnostics differ\n--- expected\n+++ actual\n");
    let mut expected = expected.split_inclusive(|&byte| byte == b'\n');
    let mut actual = actual.as_bytes().split_inclusive(|&byte| byte == b'\n');
    let mut row = 1;
    loop {
        let before = expected.next();
        let after = actual.next();
        if before.is_none() && after.is_none() {
            break;
        }
        if before != after {
            if let Some(line) = before {
                writeln!(diff, "-{row}: {:?}", String::from_utf8_lossy(line)).unwrap();
            }
            if let Some(line) = after {
                writeln!(diff, "+{row}: {:?}", String::from_utf8_lossy(line)).unwrap();
            }
        }
        row += 1;
    }
    diff
}

#[test]
fn valid_houses() {
    let suite = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/conformance/v0.3/valid");
    for entry in fs::read_dir(suite).unwrap() {
        let path = entry.unwrap().path();
        if path
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("house-")
        {
            check_file(&path, false, false).unwrap();
        }
    }
}

#[test]
fn invalid_houses() {
    let suite = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/conformance/v0.3/invalid");
    for entry in fs::read_dir(suite).unwrap() {
        let path = entry.unwrap().path();
        if path
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("house-")
        {
            check_file(&path, true, false).unwrap();
        }
    }
}

#[test]
fn seven_aspects() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../spec/conformance/v0.3/valid/seven-aspects.nrchart");
    check_file(
        &path,
        false,
        env::var("NRCHART_BLESS").as_deref() == Ok("1"),
    )
    .unwrap();
}
