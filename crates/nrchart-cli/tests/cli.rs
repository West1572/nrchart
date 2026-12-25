use std::{
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    process::{self, Command, Stdio},
    sync::atomic::{AtomicUsize, Ordering},
};

const EXAMPLE: &str = include_str!("../../../examples/example.nrchart");

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_nrchart"))
}

fn example_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/example.nrchart")
}

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        loop {
            let path = env::temp_dir().join(format!(
                "nrchart-cli-{}-{}",
                process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("cannot create test directory: {error}"),
            }
        }
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[cfg(any(unix, windows))]
#[test]
fn protects_redirected_input_and_hard_links() {
    let temp = TempDir::new();
    let input = temp.0.join("chart.nrchart");
    let link = temp.0.join("link");
    fs::write(&input, EXAMPLE).unwrap();
    fs::hard_link(&input, &link).unwrap();
    for path in [&input, &link] {
        let result = cli()
            .args(["render", "-", "-o"])
            .arg(path)
            .stdin(fs::File::open(&input).unwrap())
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(2));
        assert!(String::from_utf8_lossy(&result.stderr).contains("overwrite the input"));
        assert_eq!(fs::read(&input).unwrap(), EXAMPLE.as_bytes());
    }
}

#[test]
fn readme_lists_all_example_diagnostics() {
    let readme = include_str!("../../../README.md");
    let source = "chart\nSun 23:15\nMoon 360\nH1 15 Ari R";
    for d in nrchart_core::parse(source).unwrap_err() {
        let input = source.lines().nth(d.line - 1).unwrap();
        let row = format!(
            "| {} | `{input}` | {} | `{}` |",
            d.line, d.column, d.message
        );
        assert!(readme.contains(&row), "missing {row}");
    }
}

#[test]
fn refuses_to_overwrite_input() {
    let temp = TempDir::new();
    let input = temp.0.join("chart.nrchart");
    fs::write(&input, EXAMPLE).unwrap();
    fs::create_dir(temp.0.join("sub")).unwrap();
    let paths = [input.clone(), temp.0.join("sub/../chart.nrchart")];
    #[cfg(any(unix, windows))]
    let paths = {
        let link = temp.0.join("link");
        fs::hard_link(&input, &link).unwrap();
        paths.into_iter().chain([link])
    };
    for path in paths {
        let result = cli()
            .arg("render")
            .arg(&input)
            .arg("-o")
            .arg(path)
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(2));
        assert!(String::from_utf8_lossy(&result.stderr).contains("overwrite the input"));
        assert_eq!(fs::read(&input).unwrap(), EXAMPLE.as_bytes());
    }
}

#[test]
fn renders_example_to_file_with_either_output_flag() {
    let temp = TempDir::new();
    let output_path = temp.0.join("chart output.svg");
    let expected = nrchart_core::render(EXAMPLE).unwrap();

    let mut short = cli();
    short
        .arg("render")
        .arg(example_path())
        .arg("-o")
        .arg(&output_path);
    let mut long = cli();
    long.args(["render", "--output"])
        .arg(&output_path)
        .arg(example_path());

    for mut command in [short, long] {
        let output = command.output().unwrap();
        assert_eq!(output.status.code(), Some(0));
        assert!(output.stdout.is_empty());
        assert!(output.stderr.is_empty());
        assert_eq!(fs::read(&output_path).unwrap(), expected.as_bytes());
        fs::remove_file(&output_path).unwrap();
    }
}

#[test]
fn renders_stdin_to_stdout_byte_for_byte() {
    let mut child = cli()
        .args(["render", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(EXAMPLE.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stderr.is_empty());
    assert_eq!(
        output.stdout,
        nrchart_core::render(EXAMPLE).unwrap().as_bytes()
    );
}

#[test]
fn check_accepts_valid_input_without_output() {
    let output = cli().arg("check").arg(example_path()).output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stdout.is_empty());
    assert!(output.stderr.is_empty());
}

#[test]
fn invalid_source_reports_each_diagnostic_without_svg() {
    let temp = TempDir::new();
    let input = temp.0.join("invalid chart.nrchart");
    let svg = temp.0.join("chart.svg");
    fs::write(&input, "chart\n  Sunn 23:15 Leo\n  Mooon 4:02 Pisces").unwrap();
    let expected = format!(
        "{0}:2:3: error: unknown body 'Sunn'\n{0}:3:3: error: unknown body 'Mooon'\n",
        input.display()
    );

    for command in ["check", "render"] {
        let output = cli().arg(command).arg(&input).output().unwrap();
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stdout.is_empty());
        assert_eq!(output.stderr, expected.as_bytes());
    }

    let output = cli()
        .arg("render")
        .arg(&input)
        .arg("-o")
        .arg(&svg)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert_eq!(output.stderr, expected.as_bytes());
    assert!(!svg.exists());
}

#[test]
fn usage_errors_exit_two_and_point_to_help() {
    for args in [
        &["render", "--unknown"][..],
        &["render"],
        &["render", "example.nrchart", "-o"],
        &["check", "one.nrchart", "two.nrchart"],
        &["unknown"],
    ] {
        let output = cli().args(args).output().unwrap();
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty());
        let stderr = String::from_utf8(output.stderr).unwrap();
        let lines: Vec<_> = stderr.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].starts_with("error: "));
        assert_eq!(lines[1], "Try 'nrchart --help'.");
    }
}

#[test]
fn io_errors_exit_two_and_name_the_path() {
    let temp = TempDir::new();
    let missing = temp.0.join("missing.nrchart");
    let invalid_utf8 = temp.0.join("invalid-utf8.nrchart");
    fs::write(&invalid_utf8, [0xff]).unwrap();

    for path in [&missing, &invalid_utf8] {
        let output = cli().arg("check").arg(path).output().unwrap();
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        let expected = format!("error: cannot read {}: ", path.display());
        assert!(String::from_utf8(output.stderr)
            .unwrap()
            .starts_with(&expected));
    }

    let output = cli()
        .arg("render")
        .arg(example_path())
        .arg("-o")
        .arg(&temp.0)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    let expected = format!("error: cannot write {}: ", temp.0.display());
    assert!(String::from_utf8(output.stderr)
        .unwrap()
        .starts_with(&expected));
}

#[test]
fn prints_help_and_version_to_stdout() {
    for args in [
        &["--help"][..],
        &["-h"],
        &["help"],
        &["render", "--help"],
        &["check", "--help"],
    ] {
        let output = cli().args(args).output().unwrap();
        assert_eq!(output.status.code(), Some(0));
        assert!(output.stderr.is_empty());
        assert!(String::from_utf8(output.stdout)
            .unwrap()
            .starts_with("Usage: nrchart "));
    }

    for flag in ["--version", "-V"] {
        let output = cli().arg(flag).output().unwrap();
        assert_eq!(output.status.code(), Some(0));
        assert!(output.stderr.is_empty());
        assert_eq!(
            output.stdout,
            concat!("nrchart ", env!("CARGO_PKG_VERSION"), "\n").as_bytes()
        );
    }
}

#[test]
fn theme_selection_and_errors() {
    let temp = TempDir::new();
    let path = temp.0.join("theme.nrchart");
    let run = |args: &[&str]| cli().arg("render").arg(&path).args(args).output().unwrap();
    fs::write(&path, "chart").unwrap();
    assert_eq!(run(&[]).stdout, run(&["--theme", "neoregul"]).stdout);
    fs::write(&path, "settings\ntheme neoregul-light\nend\nchart").unwrap();
    assert!(String::from_utf8_lossy(&run(&[]).stdout).contains("#F0E9F6"));
    assert!(
        String::from_utf8_lossy(&run(&["--theme", "neoregul-gold"]).stdout).contains("#FFF8E1")
    );
    assert!(String::from_utf8_lossy(&run(&["--theme", "slate"]).stdout).contains("#20252C"));
    let bad = run(&["--theme", "pink"]);
    assert_eq!(bad.status.code(), Some(2));
    assert!(bad.stdout.is_empty());
    assert_eq!(
        String::from_utf8_lossy(&bad.stderr),
        "unknown theme 'pink'; expected neoregul, neoregul-light, neoregul-gold, classic, slate or ink\n"
    );
    fs::write(&path, "settings\ntheme pink\nend\nchart").unwrap();
    let bad = run(&["--theme", "ink"]);
    assert_eq!(bad.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&bad.stderr).contains(":2:7: error: unknown theme 'pink'"));
}
