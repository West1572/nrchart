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

#[test]
fn readme_code_block_matches_example_source() {
    let readme = include_str!("../../../README.md");
    let example = include_str!("../../../examples/example.nrchart");
    let mut lines = readme.split_inclusive('\n');
    lines
        .find(|line| matches!(*line, "```nrchart\n" | "```nrchart\r\n"))
        .expect("README must contain an nrchart code block");
    let mut block = String::new();
    loop {
        let line = lines.next().expect("missing closing fence in README");
        if matches!(line, "```\n" | "```\r\n" | "```") {
            break;
        }
        block.push_str(line);
    }

    fn without_final_newline(text: &str) -> &str {
        text.strip_suffix("\r\n")
            .or_else(|| text.strip_suffix('\n'))
            .unwrap_or(text)
    }
    assert_eq!(
        without_final_newline(&block),
        without_final_newline(example)
    );
}
