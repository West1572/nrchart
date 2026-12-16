//! `nrchart` command-line tool.

use std::{
    env,
    ffi::{OsStr, OsString},
    fs,
    io::{self, Read, Write},
    path::Path,
    process::ExitCode,
};

const RENDER_USAGE: &str =
    "Usage: nrchart render <INPUT> [--theme <NAME>] [-o <OUTPUT> | --output <OUTPUT>]";
const CHECK_USAGE: &str = "Usage: nrchart check <INPUT>";
const INPUT_HELP: &str = "Use - as INPUT to read from stdin.";

enum Command<'a> {
    Help(Option<&'a str>),
    Version,
    Run { input: &'a Path, action: Action<'a> },
}

enum Action<'a> {
    Check,
    Render {
        output: Option<&'a Path>,
        theme: Option<String>,
    },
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
    let mut theme = None;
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
        } else if command == "render" && arg == "--theme" {
            if theme.is_some() {
                return Err("theme specified more than once".into());
            }
            let value = args
                .next()
                .filter(|v| !is_flag(v))
                .ok_or("missing value after --theme")?;
            theme = Some(value.to_str().ok_or("invalid theme name")?.to_owned());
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
        Action::Render { output, theme }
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

#[cfg(unix)]
fn file_id(file: &fs::File) -> io::Result<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    let metadata = file.metadata()?;
    Ok((metadata.dev(), metadata.ino()))
}

#[cfg(windows)]
fn file_id(file: &fs::File) -> io::Result<(u64, [u8; 16])> {
    use std::os::windows::io::{AsRawHandle, RawHandle};

    // FILE_ID_INFO includes the full file index on both NTFS and ReFS.
    #[repr(C)]
    struct FileIdInfo {
        volume: u64,
        index: [u8; 16],
    }
    const FILE_ID_INFO: i32 = 18;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetFileInformationByHandleEx(
            file: RawHandle,
            class: i32,
            info: *mut FileIdInfo,
            size: u32,
        ) -> i32;
    }
    let mut info = FileIdInfo {
        volume: 0,
        index: [0; 16],
    };
    // SAFETY: the file stays open and the writable buffer matches the class and size.
    let ok = unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle(),
            FILE_ID_INFO,
            &mut info,
            std::mem::size_of::<FileIdInfo>() as u32,
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok((info.volume, info.index))
}

#[cfg(unix)]
fn redirected_input() -> io::Result<Option<fs::File>> {
    use std::os::fd::AsFd;
    let file = fs::File::from(io::stdin().as_fd().try_clone_to_owned()?);
    Ok(file.metadata()?.is_file().then_some(file))
}

#[cfg(windows)]
fn redirected_input() -> io::Result<Option<fs::File>> {
    use std::os::windows::io::{AsHandle, AsRawHandle, RawHandle};
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetFileType(handle: RawHandle) -> u32;
    }
    let stdin = io::stdin();
    // SAFETY: stdin owns the handle throughout the call.
    match unsafe { GetFileType(stdin.as_raw_handle()) } {
        1 => Ok(Some(fs::File::from(
            stdin.as_handle().try_clone_to_owned()?,
        ))),
        _ => Ok(None),
    }
}

fn write_svg(input: Option<&fs::File>, path: &Path, svg: &str) -> io::Result<()> {
    #[cfg(any(unix, windows))]
    let redirected;
    #[cfg(any(unix, windows))]
    let input = match input {
        Some(file) => Some(file),
        None => {
            redirected = redirected_input()?;
            redirected.as_ref()
        }
    };
    // Check the same handle we truncate, even if a path changes during rendering.
    let mut output = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .create_new(cfg!(not(any(unix, windows))) && input.is_some())
        .truncate(false)
        .open(path)?;
    #[cfg(any(unix, windows))]
    if let Some(input) = input {
        if file_id(input)? == file_id(&output)? {
            return Err(io::Error::other("output would overwrite the input file"));
        }
    }
    output.set_len(0)?;
    output.write_all(svg.as_bytes())
}

fn run(input: &Path, action: Action<'_>) -> ExitCode {
    let mut source = String::new();
    let mut input_file = None;
    let input_name = if input.as_os_str() == "-" {
        if let Err(error) = io::stdin().read_to_string(&mut source) {
            return io_error("read", "<stdin>", error);
        }
        "<stdin>".into()
    } else {
        let path = input.to_string_lossy();
        let mut file = match fs::File::open(input) {
            Ok(file) => file,
            Err(error) => return io_error("read", &path, error),
        };
        if let Err(error) = file.read_to_string(&mut source) {
            return io_error("read", &path, error);
        }
        input_file = Some(file);
        path
    };

    let result = match action {
        Action::Check => nrchart_core::parse(&source).map(|_| ExitCode::SUCCESS),
        Action::Render { output, theme } => {
            nrchart_core::render_with_options(&source, &nrchart_core::RenderOptions { theme }).map(
                |svg| match output {
                    Some(path) => match write_svg(input_file.as_ref(), path, &svg) {
                        Ok(()) => ExitCode::SUCCESS,
                        Err(error) => io_error("write", &path.to_string_lossy(), error),
                    },
                    None => write_stdout(&svg),
                },
            )
        }
    };

    match result {
        Ok(status) => status,
        Err(diagnostics) => {
            for diagnostic in diagnostics {
                if diagnostic.line == 0 {
                    eprintln!("{diagnostic}");
                    return ExitCode::from(2);
                }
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
