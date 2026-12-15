//! Tiny child process for Windows SDK end-to-end tests, not an installer component.
use std::{env, fs::OpenOptions, io::Write as _, path::Path, process::ExitCode};

fn main() -> ExitCode {
    let mut args = env::args();
    let hook = args.nth(1);
    if args.next().is_some() {
        return ExitCode::from(2);
    }
    let (entry, code) = match hook.as_deref() {
        Some("--register-sample") => return ExitCode::SUCCESS,
        Some("--unregister-sample") => (
            "unregister",
            if Path::new("allow-unregister").is_file() {
                0
            } else {
                42
            },
        ),
        Some("--undo-sample") => ("undo", 0),
        _ => return ExitCode::from(2),
    };
    match OpenOptions::new()
        .create(true)
        .append(true)
        .open("uninstall-actions.txt")
        .and_then(|mut log| writeln!(log, "{entry}"))
    {
        Ok(()) => ExitCode::from(code),
        Err(_) => ExitCode::from(3),
    }
}
