//! Installs, updates and removes one application for the current user.

use crate::{Link, Manifest, Package, Place, pack_uninstaller, relative, win};
use std::{
    io::Write,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

const STAGING: &str = ".native-setup";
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

/// A live installation is identified by its uninstaller, not by an EXE filename.
fn previous(folder: &Path, manifest: &Manifest, registered: bool) -> Result<Manifest, String> {
    let own = folder.join(UNINSTALLER);
    match std::fs::symlink_metadata(&own) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && !registered => Ok(Manifest::default()),
        Ok(meta) if meta.is_file() => match Package::open(&own) {
            Ok(Some(p)) if p.is_uninstaller() && p.manifest.id == manifest.id && p.manifest.arp.eq_ignore_ascii_case(&manifest.arp) => Ok(p.manifest),
            _ => Err("Не удалось подтвердить, что прежняя установка принадлежит этому приложению. Файлы не изменены.".into()),
        },
        _ => Err("Не удалось проверить прежнюю установку. Файлы не изменены.".into()),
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

/// Installs or updates. Returns true when the application was running and has been closed.
pub fn install(
    package: &mut Package,
    folder: &Path,
    mut progress: impl FnMut(Step),
) -> Result<bool, String> {
    let manifest = package.manifest.clone();
    let name = &manifest.name;
    let disk = |_| format!("Не удалось записать файлы в {}", folder.display());
    let open_arp = || {
        win::ExistingArp::find(&manifest.arp)
            .map_err(|e| format!("Не удалось открыть сведения о прежней установке: {e}"))
    };
    // A missing/unreadable display version is not proof of a first install. In
    // particular, don't create an alternate folder for an existing registration.
    if !folder.is_dir() && open_arp()?.is_some() {
        return Err("Не найдена папка прежней установки. Файлы не изменены.".into());
    }
    std::fs::create_dir_all(folder).map_err(disk)?;
    let mut existing_arp = open_arp()?;
    let first = existing_arp.is_none();
    #[cfg(target_pointer_width = "64")]
    let (earlier, legacy) = match previous(folder, &manifest, !first) {
        Ok(m) => (m, None),
        Err(message) if !first => {
            let import =
                crate::legacy_companion::Import::open(&manifest, folder).map_err(|_| message)?;
            (import.prior(), Some(import))
        }
        Err(message) => return Err(message),
    };
    #[cfg(not(target_pointer_width = "64"))]
    let earlier = previous(folder, &manifest, !first)?;
    let mut work = crate::payload_tx::Workspace::new(folder)
        .map_err(|e| format!("Не удалось открыть рабочую папку обновления: {e}"))?;
    if first && !earlier.id.is_empty() {
        return Err("Не найдены сведения о прежней установке. Файлы не изменены.".into());
    }
    let staging = work.path.join("incoming");
    progress(Step::Copying(0.));
    let files = package
        .extract(&staging, |share| progress(Step::Copying(share)))
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::InvalidData => {
                "Файл установки повреждён. Скачай его заново.".into()
            }
            _ => disk(e),
        })?;

    let key = |name: &str| name.replace('\\', "/").to_lowercase();
    let names = |rows: &[String]| {
        rows.iter()
            .map(|f| key(f))
            .collect::<std::collections::HashSet<_>>()
    };
    let next_files = names(&files);
    let old_files = names(&earlier.files);
    let keep = names(&manifest.keep);
    let user_file = |file: &str| keep.contains(&key(file));
    let payload_name = |name: &str| {
        let rel = relative(name).ok_or("Недопустимое имя в пакете установки.")?;
        if rel
            .components()
            .next()
            .is_some_and(|c| c.as_os_str().eq_ignore_ascii_case(UNINSTALLER))
        {
            return Err("Служебное имя в пакете установки.");
        }
        Ok(rel)
    };
    // Only delete files the previous uninstaller actually owned. An obsolete name
    // by itself cannot identify a user's file at the same path.
    let stale = earlier
        .files
        .iter()
        .filter(|f| !next_files.contains(&key(f)) && !user_file(f))
        .map(|f| payload_name(f))
        .collect::<Result<Vec<_>, _>>()?;
    let mut replacements = Vec::new();
    for file in &files {
        let rel = payload_name(file)?;
        let target = folder.join(&rel);
        if target.is_file() {
            if user_file(file) {
                continue;
            }
            if !old_files.contains(&key(file)) {
                return Err(format!(
                    "В папке уже есть посторонний файл {file}. Установка остановлена."
                ));
            }
        }
        replacements.push((rel.clone(), staging.join(rel)));
    }
    let mut installed = manifest.clone();
    #[cfg(target_pointer_width = "64")]
    if let Some(import) = legacy.as_ref() {
        import.preserve_user_routes(&mut installed);
    }
    installed.files = files.into_iter().filter(|f| !user_file(f)).collect();
    let uninstaller = folder.join(UNINSTALLER);
    let next_uninstaller = work.path.join("pending-uninstaller");
    pack_uninstaller(
        &mut package.program().map_err(disk)?,
        &installed,
        &next_uninstaller,
    )
    .map_err(disk)?;
    replacements.push((PathBuf::from(UNINSTALLER), next_uninstaller));
    progress(Step::Closing);
    let patient = manifest.patient || earlier.patient;
    #[cfg(target_pointer_width = "64")]
    let patient = patient || legacy.is_some();
    let was_running = match win::close_programs(folder, patient) {
        Ok(closed) => !closed.is_empty(),
        Err(_) => {
            return Err(format!(
                "{name} ещё не закончил работу. Дождись её окончания и повтори установку."
            ));
        }
    };

    progress(Step::Replacing);
    let exe = folder.join(relative(&manifest.exe).unwrap_or_default());
    let arp = &manifest.arp;
    let values = || {
        use crate::arp_tx::Raw;
        let size = installed
            .files
            .iter()
            .filter_map(|f| std::fs::metadata(folder.join(relative(f)?)).ok())
            .map(|m| m.len())
            .sum::<u64>();
        vec![
            ("DisplayName", Raw::text(&manifest.display)),
            ("DisplayVersion", Raw::text(&manifest.version)),
            ("Publisher", Raw::text("native.")),
            ("DisplayIcon", Raw::text(&exe.to_string_lossy())),
            ("InstallLocation", Raw::text(&folder.to_string_lossy())),
            (
                "UninstallString",
                Raw::text(&format!("\"{}\"", uninstaller.display())),
            ),
            (
                "QuietUninstallString",
                Raw::text(&format!("\"{}\" /silent", uninstaller.display())),
            ),
            ("NoModify", Raw::number(1)),
            ("NoRepair", Raw::number(1)),
            (
                "EstimatedSize",
                Raw::number((size / 1024).min(u64::from(u32::MAX)) as u32),
            ),
        ]
    };
    crate::payload_tx::apply_then(folder, &mut work, &stale, &replacements, replace,|workspace|{
        if let Some(key)=existing_arp.as_mut() {
            progress(Step::Registering);
            #[cfg(target_pointer_width = "64")]
            if let Some(import) = legacy.as_ref() {
                import.before_registration(&workspace.path.join("previous"), key)?;
            }
            let result=crate::arp_tx::publish(key,&values(),|before|{
                let mut file=std::fs::File::create_new(workspace.path.join("arp-before.json"))?;
                serde_json::to_writer(&mut file,before).map_err(std::io::Error::other)?;
                file.sync_all()
            });
            if let Err(failure)=result {
                if failure.recovery_incomplete {
                    workspace.keep_for_recovery();
                    return Err(std::io::Error::other(format!("Регистрацию не удалось полностью восстановить; прежние значения сохранены в {}: {}",workspace.path.display(),failure.error)));
                }
                return Err(failure.error);
            }
        }
        Ok(())
    }).map_err(|e| format!("Не удалось обновить {name}: {e}"))?;
    if existing_arp.is_none() {
        // Fresh install is not covered by the existing-key transaction.
        progress(Step::Registering);
        if !values().iter().all(|(k, v)| win::reg_set_raw(arp, k, v)) {
            return Err("Не удалось записать сведения об установке в реестр.".into());
        }
    }
    // The historical Start menu shortcut addresses the same binary. A migration is not
    // permission to replace a user's shortcut or to re-enable their integrations.
    #[cfg(target_pointer_width = "64")]
    if legacy.is_some() {
        work.finished();
        return Ok(was_running);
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
    work.finished();
    Ok(was_running)
}

/// Removes the application. Settings of the user stay.
pub fn uninstall(
    manifest: &Manifest,
    folder: &Path,
    mut progress: impl FnMut(Step),
) -> Result<(), String> {
    let exe = folder.join(relative(&manifest.exe).unwrap_or_default());
    progress(Step::Closing);
    if win::close_programs(folder, manifest.patient).is_err() {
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
    if exe.is_file() && replace(&exe, &exe.with_extension("exe.removed")).is_err() {
        return Err(format!("Закрой {} и повтори удаление.", manifest.name));
    }
    let _ = std::fs::remove_file(exe.with_extension("exe.removed"));
    for file in &manifest.files {
        remove_file_and_empty_parents(folder, file);
    }
    let _ = std::fs::remove_dir_all(folder.join(STAGING));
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
