//! `nrchart` command-line tool.

use std::{
    env,
    ffi::{OsStr, OsString},
    fs,
    io::{self, Read, Write},
    path::Path,
    process::ExitCode,
};

const RENDER_USAGE: &str = "Usage: nrchart render <INPUT> [-o <OUTPUT> | --output <OUTPUT>]";
const CHECK_USAGE: &str = "Usage: nrchart check <INPUT>";
const INPUT_HELP: &str = "Use - as INPUT to read from stdin.";

enum Command<'a> {
    Help(Option<&'a str>),
    Version,
    Run { input: &'a Path, action: Action<'a> },
}

enum Action<'a> {
    Check,
    Render { output: Option<&'a Path> },
}

fn parse_args(args: &[OsString]) -> Result<Command<'_>, String> {
    let Some((command, args)) = args.split_first() else {
        return Err("missing command".into());
    };

    let usage = match command.to_str() {
        Some("--help" | "-h" | "help") if args.is_empty() => return Ok(Command::Help(None)),
        Some("--version" | "-V") if args.is_empty() => return Ok(Command::Version),
        Some("--help" | "-h" | "help" | "--version" | "-V") => {
            return Err(format!("unexpected argument {:?}", args[0]));
        }
        Some("render") => RENDER_USAGE,
        Some("check") => CHECK_USAGE,
        _ => return Err(format!("unknown command {command:?}")),
    };
    if let [flag] = args {
        if flag == "--help" || flag == "-h" {
            return Ok(Command::Help(Some(usage)));
        }
    }

    let mut input = None;
    let mut output = None;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        if command == "render" && (arg == "-o" || arg == "--output") {
            if output.is_some() {
                return Err("output specified more than once".into());
            }
            let value = args
                .next()
                .filter(|value| !is_flag(value))
                .ok_or_else(|| format!("missing value after {arg:?}"))?;
            output = Some(Path::new(value));
        } else if is_flag(arg) {
            return Err(format!("unknown flag {arg:?}"));
        } else if input.is_some() {
            return Err(format!("unexpected argument {arg:?}"));
        } else {
            input = Some(Path::new(arg));
        }
    }

    let input = input.ok_or("missing INPUT")?;
    let action = if command == "render" {
        Action::Render { output }
    } else {
        Action::Check
    };
    Ok(Command::Run { input, action })
}

fn is_flag(arg: &OsStr) -> bool {
    arg != "-" && arg.as_encoded_bytes().starts_with(b"-")
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    match parse_args(&args) {
        Ok(Command::Help(usage)) => {
            let help = match usage {
                Some(RENDER_USAGE) => format!(
                    "{RENDER_USAGE}\nWrites SVG to stdout unless an output file is specified.\n{INPUT_HELP}\n"
                ),
                Some(usage) => format!("{usage}\n{INPUT_HELP}\n"),
                None => format!(
                    "{RENDER_USAGE}\n{CHECK_USAGE}\n       nrchart --help | --version\n{INPUT_HELP}\n"
                ),
            };
            write_stdout(&help)
        }
        Ok(Command::Version) => write_stdout(concat!("nrchart ", env!("CARGO_PKG_VERSION"), "\n")),
        Ok(Command::Run { input, action }) => run(input, action),
        Err(message) => {
            eprintln!("error: {message}\nTry 'nrchart --help'.");
            ExitCode::from(2)
        }
    }
}

fn same_file(input: &Path, output: &Path) -> bool {
    if input == output {
        return true;
    }
    #[cfg(unix)]
    if let (Ok(a), Ok(b)) = (input.metadata(), output.metadata()) {
        use std::os::unix::fs::MetadataExt;
        // Canonical paths alone miss hard links.
        return (a.dev(), a.ino()) == (b.dev(), b.ino());
    }
    matches!((input.canonicalize(), output.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

fn run(input: &Path, action: Action<'_>) -> ExitCode {
    let mut source = String::new();
    let input_name = if input.as_os_str() == "-" {
        if let Err(error) = io::stdin().read_to_string(&mut source) {
            return io_error("read", "<stdin>", error);
        }
        "<stdin>".into()
    } else {
        if let Action::Render {
            output: Some(output),
        } = action
        {
            if same_file(input, output) {
                eprintln!(
                    "error: output would overwrite the input file '{}'",
                    input.display()
                );
                return ExitCode::from(2);
            }
        }
        let path = input.to_string_lossy();
        match fs::read_to_string(input) {
            Ok(text) => source = text,
            Err(error) => return io_error("read", &path, error),
        }
        path
    };

    let result = match action {
        Action::Check => nrchart_core::parse(&source).map(|_| ExitCode::SUCCESS),
        Action::Render { output } => nrchart_core::render(&source).map(|svg| match output {
            Some(path) => match fs::write(path, svg.as_bytes()) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => io_error("write", &path.to_string_lossy(), error),
            },
            None => write_stdout(&svg),
        }),
    };

    match result {
        Ok(status) => status,
        Err(diagnostics) => {
            for diagnostic in diagnostics {
                eprintln!(
                    "{input_name}:{}:{}: error: {}",
                    diagnostic.line, diagnostic.column, diagnostic.message
                );
            }
            ExitCode::from(1)
        }
    }
}

fn write_stdout(text: &str) -> ExitCode {
    let mut stdout = io::stdout().lock();
    match stdout
        .write_all(text.as_bytes())
        .and_then(|_| stdout.flush())
    {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => io_error("write", "<stdout>", error),
    }
}

fn io_error(operation: &str, path: &str, error: io::Error) -> ExitCode {
    eprintln!("error: cannot {operation} {path}: {error}");
    ExitCode::from(2)
}
