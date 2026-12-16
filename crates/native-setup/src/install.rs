//! Installs, updates and removes one application for the current user.

use crate::{Link, Manifest, Package, Place, pack_uninstaller, relative, win};
use std::{
    io::Write,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

pub(crate) const UNINSTALLER: &str = "Uninstall.exe";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// What the installer is doing, for the progress line.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Copying(f32),
    Closing,
    Replacing,
    Registering,
    Removing,
}

fn local(variable: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(variable).unwrap_or_default())
}

/// Version registered by an earlier setup of the same application.
pub fn installed_version(manifest: &Manifest) -> Option<String> {
    win::reg_get(&manifest.arp, "DisplayVersion")
}

/// Folder to install into: the one given, the one already used, or the default.
pub fn folder(manifest: &Manifest, requested: Option<PathBuf>) -> PathBuf {
    requested
        .or_else(|| {
            win::reg_get(&manifest.arp, "InstallLocation")
                .map(PathBuf::from)
                .filter(|dir| dir.is_absolute() && dir.join(&manifest.exe).is_file())
        })
        .unwrap_or_else(|| {
            local("LOCALAPPDATA")
                .join("Programs")
                .join(relative(&manifest.dir).unwrap_or_default())
        })
}

fn link(manifest: &Manifest) -> PathBuf {
    local("APPDATA")
        .join(r"Microsoft\Windows\Start Menu\Programs\native.")
        .join(format!("{}.lnk", manifest.display))
}

fn extra_link(link: &Link) -> PathBuf {
    let place = match link.place {
        Place::SendTo => local("APPDATA").join(r"Microsoft\Windows\SendTo"),
    };
    place.join(format!("{}.lnk", link.name))
}

pub fn log(manifest: &Manifest, line: &str) {
    let dir = local("LOCALAPPDATA").join(r"native\setup");
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join(format!("{}.log", manifest.id)))
    {
        let _ = writeln!(file, "{} {}  {line}", manifest.name, manifest.version);
    }
}

fn replace(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut result = std::fs::rename(from, to);
    // An antivirus scan or a program that is still exiting holds the file for a moment.
    for _ in 0..10 {
        if result.is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(300));
        result = std::fs::rename(from, to);
    }
    result
}

/// What the earlier version installed, or the name of another application that owns the folder.
fn previous(folder: &Path, id: &str) -> Result<Manifest, String> {
    match Package::open(&folder.join(UNINSTALLER)) {
        Ok(Some(package)) if package.manifest.id != id => Err(package.manifest.name),
        Ok(Some(package)) => Ok(package.manifest),
        _ => Ok(Manifest::default()),
    }
}

fn remove_file_and_empty_parents(folder: &Path, name: &str) {
    let Some(path) = relative(name).map(|p| folder.join(p)) else {
        return;
    };
    let _ = std::fs::remove_file(&path);
    let mut parent = path.parent();
    while let Some(dir) = parent.filter(|d| *d != folder && d.starts_with(folder)) {
        if std::fs::remove_dir(dir).is_err() {
            break;
        }
        parent = dir.parent();
    }
}

fn run(program: &Path, arguments: &[String]) -> bool {
    arguments.is_empty()
        || Command::new(program)
            .args(arguments)
            .current_dir(program.parent().unwrap_or(Path::new(".")))
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .is_ok_and(|s| s.success())
}

/// Preflight only the files setup will touch. Never infer ownership of a
/// running process from its directory. A live image denies write access.
/// Ambiguous access, links and busy files all defer; never signal or kill.
/// This is not a lock across the replacement; replace() must still handle races.
fn available(folder: &Path, file: &str) -> bool {
    use std::io::ErrorKind;
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    const REPARSE: u32 = 0x400;
    let Some(relative) = relative(file) else {
        return false;
    };
    let mut path = folder.to_owned();
    for part in &relative {
        path.push(part);
        match std::fs::symlink_metadata(&path) {
            Ok(m) if m.file_attributes() & REPARSE == 0 => (),
            Err(e) if e.kind() == ErrorKind::NotFound => return true,
            _ => return false,
        }
    }
    std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .share_mode(0)
        .open(path)
        .is_ok()
}

/// Installs or updates. Retains the old return type; there is no automatic
/// restart because setup no longer closes applications.
pub fn install(
    package: &mut Package,
    folder: &Path,
    mut progress: impl FnMut(Step),
) -> Result<bool, String> {
    let manifest = package.manifest.clone();
    let name = &manifest.name;
    let disk = |_| format!("Не удалось записать файлы в {}", folder.display());
    std::fs::create_dir_all(folder).map_err(disk)?;
    let earlier = previous(folder, &manifest.id)
        .map_err(|other| format!("В этой папке уже установлен {other}. Выбери другую папку."))?;
    // Only clean the fresh staging directory owned by this invocation.
    let staging = tempfile::Builder::new()
        .prefix(".native-setup-")
        .tempdir_in(folder)
        .map_err(disk)?;
    progress(Step::Copying(0.));
    let files = package
        .extract(staging.path(), |share| progress(Step::Copying(share)))
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::InvalidData => {
                "Файл установки повреждён. Скачай его заново.".into()
            }
            _ => disk(e),
        })?;

    let same_file = |a: &str, b: &str| {
        a.replace('\\', "/").to_lowercase() == b.replace('\\', "/").to_lowercase()
    };
    let user_file = |file: &str| manifest.keep.iter().any(|k| same_file(k, file));
    progress(Step::Closing);
    if !earlier
        .files
        .iter()
        .chain(&manifest.obsolete)
        .chain(&files)
        .filter(|f| !user_file(f))
        .all(|f| available(folder, f))
        || !available(folder, &manifest.exe)
        || !available(folder, UNINSTALLER)
    {
        return Err(format!(
            "Закрой {name} и дождись завершения работы. Затем повтори установку."
        ));
    }

    progress(Step::Replacing);
    // Windows folders ignore case, and a file of the earlier version may now be a folder
    // or the other way round, so the earlier files go first.
    let kept = |name: &str| {
        let name = name.replace('\\', "/").to_lowercase();
        files.iter().any(|f| f.to_lowercase() == name)
    };
    for stale in earlier
        .files
        .iter()
        .chain(&manifest.obsolete)
        .filter(|f| !kept(f) && !user_file(f))
    {
        remove_file_and_empty_parents(folder, stale);
    }
    for file in &files {
        let relative = relative(file).ok_or("Файл установки повреждён. Скачай его заново.")?;
        let target = folder.join(&relative);
        if user_file(file) && target.exists() {
            continue;
        }
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(disk)?;
        }
        replace(&staging.path().join(&relative), &target)
            .map_err(|_| format!("Не удалось заменить {file}. Закрой {name} и повтори."))?;
    }
    drop(staging);

    let mut installed = manifest.clone();
    installed.files = files.into_iter().filter(|f| !user_file(f)).collect();
    let uninstaller = folder.join(UNINSTALLER);
    let program = package.program().map_err(disk)?;
    let mut program = program;
    pack_uninstaller(&mut program, &installed, &uninstaller).map_err(disk)?;

    let first = installed_version(&manifest).is_none();
    progress(Step::Registering);
    let exe = folder.join(relative(&manifest.exe).unwrap_or_default());
    let arp = &manifest.arp;
    let size = installed
        .files
        .iter()
        .filter_map(|f| std::fs::metadata(folder.join(relative(f)?)).ok())
        .map(|m| m.len())
        .sum::<u64>();
    let written = win::reg_set(arp, "DisplayName", &manifest.display)
        && win::reg_set(arp, "DisplayVersion", &manifest.version)
        && win::reg_set(arp, "Publisher", "native.")
        && win::reg_set(arp, "DisplayIcon", &exe.to_string_lossy())
        && win::reg_set(arp, "InstallLocation", &folder.to_string_lossy())
        && win::reg_set(
            arp,
            "UninstallString",
            &format!("\"{}\"", uninstaller.display()),
        )
        && win::reg_set(
            arp,
            "QuietUninstallString",
            &format!("\"{}\" /silent", uninstaller.display()),
        )
        && win::reg_set_number(arp, "NoModify", 1)
        && win::reg_set_number(arp, "NoRepair", 1)
        && win::reg_set_number(
            arp,
            "EstimatedSize",
            (size / 1024).min(u64::from(u32::MAX)) as u32,
        );
    if !written {
        return Err("Не удалось записать сведения об установке в реестр.".into());
    }
    let link = link(&manifest);
    if let Some(parent) = link.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Err(error) = win::shortcut(&link, &exe, "", &manifest.aumid) {
        log(&manifest, &format!("no Start menu link: {error}"));
    }
    // Shell entries of the earlier version that this one renamed or dropped: the new uninstaller
    // would not know them.
    for stale in earlier.links.iter().filter(|l| !manifest.links.contains(l)) {
        let _ = std::fs::remove_file(extra_link(stale));
    }
    // The registry ignores case in every script, not only in Latin.
    let same = |a: &str, b: &str| a.to_lowercase() == b.to_lowercase();
    for stale in &earlier.registry {
        if !manifest
            .registry
            .iter()
            .any(|v| same(&v.key, &stale.key) && same(&v.name, &stale.name))
        {
            win::user_delete_value(&stale.key, &stale.name);
        }
    }
    for stale in &earlier.keys {
        // A key inside one this version still owns stays: the application may keep data there.
        let kept = |k: &String| {
            let (k, stale) = (k.to_lowercase(), stale.to_lowercase());
            stale
                .strip_prefix(&k)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('\\'))
        };
        if !manifest.keys.iter().any(kept) {
            win::user_delete_key(stale);
        }
    }
    for extra in &manifest.links {
        let link = extra_link(extra);
        if let Some(parent) = link.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Err(error) = win::shortcut(&link, &exe, &extra.arguments, "") {
            log(&manifest, &format!("no link {}: {error}", extra.name));
        }
    }
    let app = folder.to_string_lossy();
    for value in &manifest.registry {
        if !win::user_set(&value.key, &value.name, &value.value.replace("{app}", &app)) {
            return Err(format!(
                "{name} установлен, но не смог записать свои настройки в реестр."
            ));
        }
    }
    if !run(&exe, &manifest.register) {
        return Err(format!(
            "{name} установлен, но не смог зарегистрироваться в native."
        ));
    }
    for command in manifest.commands.iter().filter(|c| first || !c.first) {
        if run(&exe, &command.run) {
            continue;
        }
        if command.optional {
            log(&manifest, &format!("{} failed", command.run.join(" ")));
        } else {
            if first {
                // The next attempt is a first installation again and repeats these commands.
                win::reg_delete(arp);
            }
            return Err(format!(
                "{name} установлен, но не смог подключиться к Windows."
            ));
        }
    }
    Ok(false)
}

/// Removes the application. Settings of the user stay.
pub fn uninstall(
    manifest: &Manifest,
    folder: &Path,
    mut progress: impl FnMut(Step),
) -> Result<(), String> {
    let exe = folder.join(relative(&manifest.exe).unwrap_or_default());
    progress(Step::Closing);
    // App-specific cleanup may run only after the app and its helpers are idle.
    if !available(folder, &manifest.exe) || !manifest.files.iter().all(|f| available(folder, f)) {
        return Err(format!(
            "{} ещё не закончил работу. Дождись её окончания и повтори удаление.",
            manifest.name
        ));
    }
    // The main program is still available to restore its OS integrations. Treat that
    // hook as a prerequisite, before any best-effort undo or SDK-owned removal.
    if !manifest.unregister.is_empty() {
        if !exe.is_file() {
            return Err(format!(
                "Восстанови {} установщиком и повтори удаление.",
                manifest.name
            ));
        }
        if !run(&exe, &manifest.unregister) {
            return Err(format!(
                "Не удалось отключить интеграции {}. Установщик не удалил файлы. Повтори удаление.",
                manifest.name
            ));
        }
    }
    if exe.is_file() {
        for command in manifest.commands.iter().rev() {
            let _ = run(&exe, &command.undo);
        }
    }
    progress(Step::Removing);
    if exe.is_file() && std::fs::remove_file(&exe).is_err() {
        return Err(format!("Закрой {} и повтори удаление.", manifest.name));
    }
    for file in &manifest.files {
        remove_file_and_empty_parents(folder, file);
    }
    let link = link(manifest);
    let _ = std::fs::remove_file(&link);
    if let Some(group) = link.parent() {
        let _ = std::fs::remove_dir(group);
    }
    for extra in &manifest.links {
        let _ = std::fs::remove_file(extra_link(extra));
    }
    for value in &manifest.registry {
        win::user_delete_value(&value.key, &value.name);
    }
    for key in &manifest.keys {
        win::user_delete_key(key);
    }
    win::reg_delete(&manifest.arp);
    Ok(())
}

/// Starts the installed application.
pub fn launch(manifest: &Manifest, folder: &Path) {
    let exe = folder.join(relative(&manifest.exe).unwrap_or_default());
    let _ = Command::new(&exe).current_dir(folder).spawn();
}

/// The uninstaller works from a copy in the temp folder, because the folder of a running
/// program cannot be removed. Waits for the copy and returns its exit code.
pub fn continue_from_copy(own: &Path, folder: &Path, arguments: &[String]) -> i32 {
    let copy = std::env::temp_dir().join(format!("native-uninstall-{}.exe", std::process::id()));
    if std::fs::copy(own, &copy).is_err() {
        return 1;
    }
    Command::new(&copy)
        .args(arguments)
        .arg(format!("/from={}", folder.display()))
        .status()
        .ok()
        .and_then(|status| status.code())
        .unwrap_or(1)
}

/// Deletes the temp copy once both uninstaller processes have exited and, after a removal,
/// the uninstaller with its folder. The folder stays when it still holds files of the user.
pub fn clean_up_later(own: &Path, folder: &Path, removed: bool) {
    let mut script = String::from("/C ping -n 3 127.0.0.1 >nul");
    if removed {
        script += &format!(
            " & del /q \"{}\" & rmdir \"{}\"",
            folder.join(UNINSTALLER).display(),
            folder.display()
        );
    }
    if own.starts_with(std::env::temp_dir()) {
        script += &format!(" & del /q \"{}\"", own.display());
    }
    let _ = Command::new("cmd")
        .raw_arg(script)
        .current_dir(std::env::temp_dir())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}
