use std::{fs, path::Path};

#[test]
fn readme_gallery_matches_rendered_sources() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let readme = include_str!("../../../README.md");
    let mut images = std::collections::BTreeSet::new();
    for link in readme.split("](assets/").skip(1) {
        let path = link.split_once(')').expect("unclosed asset link").0;
        if let Some(name) = path.strip_suffix(".svg") {
            images.insert(name);
        }
    }
    for theme in ["neoregul-light", "neoregul-gold", "classic", "slate", "ink"] {
        assert!(images.contains(format!("houses-{theme}").as_str()));
    }
    assert!(images.contains("houses"));
    assert!(images.contains("example"));
    assert!(images.contains("synastry"));
    for name in images {
        let theme = name.strip_prefix("houses-");
        let chart = if theme.is_some() { "houses" } else { name };
        let input = format!("examples/{chart}.nrchart");
        let output = format!("assets/{name}.svg");
        let source = fs::read_to_string(root.join(&input)).unwrap();
        let expected = fs::read(root.join(&output)).unwrap();
        let options = nrchart_core::RenderOptions::with_theme(theme.map(str::to_owned));
        let actual = nrchart_core::render_with_options(&source, &options)
            .expect("gallery source must render");
        let flag = theme.map_or_else(String::new, |t| format!(" --theme {t}"));
        assert!(
            actual.as_bytes() == expected,
            "regenerate with cargo run -p nrchart-cli -- render {input}{flag} -o {output}"
        );
    }
}

#[test]
fn every_example_renders() {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    for entry in fs::read_dir(examples).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|ext| ext == "nrchart") {
            let source = fs::read_to_string(&path).unwrap();
            nrchart_core::render(&source)
                .unwrap_or_else(|errors| panic!("{}: {errors:?}", path.display()));
        }
    }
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
        without_final_newline(&block).replace("\r\n", "\n"),
        without_final_newline(example).replace("\r\n", "\n")
    );
}
