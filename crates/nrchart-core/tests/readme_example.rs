use std::{fs, path::Path};

#[test]
fn readme_example_matches_rendered_svg() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let source = fs::read_to_string(root.join("examples/example.nrchart")).unwrap();
    let expected = fs::read(root.join("assets/example.svg")).unwrap();
    let actual = nrchart_core::render(&source).expect("README example must render");

    assert!(
        actual.as_bytes() == expected,
        "regenerate with cargo run -p nrchart-cli -- render examples/example.nrchart -o assets/example.svg"
    );
}
