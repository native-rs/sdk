//! `native-setup`: the installer program and the tool that packs setup files.
//!
//! ```text
//! native-setup pack --manifest app.json --payload folder --out App-Setup.exe [--program native-setup.exe] [--level 19]
//! App-Setup.exe [/silent] [/launch] [/dir=folder]
//! Companion-Setup.exe /check-legacy
//! Uninstall.exe [/silent]
//! ```

#![cfg_attr(windows, windows_subsystem = "windows")]

use native_setup::Manifest;
use std::path::PathBuf;

#[cfg(windows)]
mod legacy_companion;

fn option(arguments: &[String], name: &str) -> Option<PathBuf> {
    arguments
        .iter()
        .position(|a| a == name)
        .and_then(|i| arguments.get(i + 1))
        .map(PathBuf::from)
}

fn pack(arguments: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let need = |name| option(arguments, name).ok_or(format!("missing {name}"));
    let manifest: Manifest = serde_json::from_slice(&std::fs::read(need("--manifest")?)?)?;
    let program = match option(arguments, "--program") {
        Some(program) => program,
        None => std::env::current_exe()?,
    };
    let level = match option(arguments, "--level") {
        Some(level) => level.to_string_lossy().parse()?,
        None => 19,
    };
    native_setup::pack(
        &program,
        &need("--payload")?,
        &manifest,
        &need("--out")?,
        level,
    )?;
    Ok(())
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if arguments.first().is_some_and(|a| a == "pack") {
        if let Err(error) = pack(&arguments) {
            eprintln!("native-setup: {error}");
            std::process::exit(2);
        }
        return;
    }
    #[cfg(windows)]
    std::process::exit(setup(&arguments));
    #[cfg(not(windows))]
    {
        eprintln!("native-setup installs on Windows only; `pack` works everywhere.");
        std::process::exit(2);
    }
}

/// Exit codes: 0 done, 1 failed, 2 not a setup file.
#[cfg(windows)]
fn setup(arguments: &[String]) -> i32 {
    use native_setup::{Package, install, ui};
    let flag = |name: &str| arguments.iter().any(|a| a.eq_ignore_ascii_case(name));
    let value = |name: &str| {
        arguments
            .iter()
            .find_map(|a| {
                a.get(..name.len())
                    .filter(|p| p.eq_ignore_ascii_case(name))
                    .map(|_| &a[name.len()..])
            })
            .map(PathBuf::from)
    };
    // Inno Setup and NSIS spellings are accepted so existing callers keep working.
    let legacy_check = flag("/check-legacy");
    let silent = legacy_check || flag("/silent") || flag("/verysilent") || flag("/S");
    let Ok(own) = std::env::current_exe() else {
        return 2;
    };
    let mut package = match Package::open(&own) {
        Ok(Some(package)) => package,
        Ok(None) => return 2,
        Err(_) => {
            if !silent {
                ui::damaged_package();
            }
            return 2;
        }
    };
    if legacy_check {
        return if arguments.len() == 1 && !package.is_uninstaller() {
            legacy_companion::run(&package.manifest)
        } else {
            2
        };
    }
    let manifest = package.manifest.clone();

    if package.is_uninstaller() {
        let folder = match value("/from=") {
            Some(folder) => folder,
            None => {
                let Some(folder) = own.parent().map(PathBuf::from) else {
                    return 2;
                };
                return install::continue_from_copy(&own, &folder, arguments);
            }
        };
        let code = if silent {
            match install::uninstall(&manifest, &folder, |_| {}) {
                Ok(()) => 0,
                Err(error) => {
                    install::log(&manifest, &error);
                    1
                }
            }
        } else {
            ui::run(ui::Mode::Uninstall, package, folder.clone(), false)
        };
        // A failed cleanup hook may leave a partially changed or already missing ARP
        // entry. Retain the installed uninstaller so the owner can try again.
        let removed = code == 0 && install::installed_version(&manifest).is_none();
        install::clean_up_later(&own, &folder, removed);
        return code;
    }

    let folder = install::folder(&manifest, value("/dir=").filter(|d| d.is_absolute()));
    if silent {
        return match install::install(&mut package, &folder, |_| {}) {
            Ok(was_running) => {
                if was_running || flag("/launch") {
                    install::launch(&manifest, &folder);
                }
                0
            }
            Err(error) => {
                install::log(&manifest, &error);
                1
            }
        };
    }
    ui::run(ui::Mode::Install, package, folder, flag("/launch"))
}
