//! Exact compatibility evidence for specific historical native. NSIS products.
//! A read-only probe is not permission to migrate. The guarded transaction below is separate.

use crate::Manifest;
use sha2::{Digest, Sha256};
use std::{
    ffi::{OsStr, OsString},
    fs::{File, OpenOptions},
    io::{self, Read},
    os::windows::io::AsRawHandle,
    os::windows::{
        ffi::{OsStrExt, OsStringExt},
        fs::{MetadataExt, OpenOptionsExt},
    },
    path::{Component, Path, PathBuf, Prefix},
};
use windows::{
    Win32::{
        Foundation::{ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, HANDLE, WIN32_ERROR},
        Storage::FileSystem::{
            BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS,
            FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ,
            FILE_SHARE_WRITE, GetFileInformationByHandle,
        },
        System::{
            Com::CoTaskMemFree,
            Registry::{
                HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_WOW64_64KEY, REG_OPTION_OPEN_LINK,
                REG_SZ, REG_VALUE_TYPE, RegCloseKey, RegOpenKeyExW, RegQueryValueExW,
            },
        },
        UI::Shell::{FOLDERID_LocalAppData, KF_FLAG_DONT_VERIFY, SHGetKnownFolderPath},
    },
    core::PCWSTR,
};

// These exact installed payloads, not merely their filenames, were captured from the
// SHA-pinned native-rs/path, native-rs/run and native-rs/hub release assets on disposable Windows.
type Fingerprint = (&'static str, u64, &'static str);
struct Known {
    id: &'static str,
    dir: &'static str,
    exe: &'static str,
    arp: &'static str,
    display: &'static str,
    from: &'static str,
    to: &'static [&'static str],
    register: &'static [&'static str],
    unregister: &'static [&'static str],
    files: &'static [Fingerprint],
}

include!("legacy_companion_fingerprints.rs");
#[path = "legacy_apps.rs"]
mod legacy_apps;

const ARP_BASE: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";

fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain([0]).collect()
}
fn status(status: WIN32_ERROR) -> io::Result<()> {
    if status.0 == 0 {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(status.0 as i32))
    }
}
fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "unverified legacy installation")
}

struct Key(HKEY);
impl Key {
    fn open(arp: &str) -> io::Result<Option<Self>> {
        let path = wide(format!(r"{ARP_BASE}\{arp}"));
        let mut h = HKEY::default();
        let result = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(path.as_ptr()),
                Some(REG_OPTION_OPEN_LINK.0),
                KEY_QUERY_VALUE | KEY_WOW64_64KEY,
                &mut h,
            )
        };
        if result == ERROR_FILE_NOT_FOUND || result == ERROR_PATH_NOT_FOUND {
            return Ok(None);
        }
        status(result)?;
        Ok(Some(Self(h)))
    }

    fn text(&self, name: &str) -> io::Result<Option<Vec<u16>>> {
        let name = wide(name);
        let mut buf = [0u16; 4096];
        let mut size = (buf.len() * 2) as u32;
        let mut kind = REG_VALUE_TYPE::default();
        let result = unsafe {
            RegQueryValueExW(
                self.0,
                PCWSTR(name.as_ptr()),
                None,
                Some(&mut kind),
                Some(buf.as_mut_ptr().cast()),
                Some(&mut size),
            )
        };
        if result == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        status(result)?;
        if kind != REG_SZ || !size.is_multiple_of(2) || size as usize > buf.len() * 2 {
            return Err(invalid());
        }
        let text = &buf[..size as usize / 2];
        if text.last() != Some(&0) || text[..text.len() - 1].contains(&0) {
            return Err(invalid());
        }
        Ok(Some(text.to_vec()))
    }

    fn matches(&self, known: &Known, dir: &Path) -> io::Result<bool> {
        let exe = dir.join(known.exe);
        let mut quoted_uninstaller = OsString::from("\"");
        quoted_uninstaller.push(dir.join("Uninstall.exe"));
        quoted_uninstaller.push("\"");
        for (name, expected) in [
            ("DisplayVersion", OsStr::new(known.from)),
            ("DisplayName", OsStr::new(known.display)),
            ("Publisher", OsStr::new("native.")),
            ("InstallLocation", dir.as_os_str()),
            ("DisplayIcon", exe.as_os_str()),
            ("UninstallString", quoted_uninstaller.as_os_str()),
        ] {
            if self.text(name)?.as_deref() != Some(&wide(expected)) {
                return Ok(false);
            }
        }
        Ok(self.text("QuietUninstallString")?.is_none())
    }
}
impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}

fn local_app_data() -> io::Result<PathBuf> {
    let path = unsafe { SHGetKnownFolderPath(&FOLDERID_LocalAppData, KF_FLAG_DONT_VERIFY, None) }
        .map_err(io::Error::other)?;
    if path.0.is_null() {
        return Err(invalid());
    }
    let dir = PathBuf::from(unsafe { OsString::from_wide(path.as_wide()) });
    unsafe { CoTaskMemFree(Some(path.0.cast())) };
    Ok(dir)
}

// Do not resolve a directory link, an alternate root or a device path on the
// strength of registration strings. Hold ordinary directory handles until the
// scan ends (share read/write, not delete) and reopen the same registry row
// before reporting. This does not grant durable permission for a later write.
fn directory_chain(dir: &Path) -> io::Result<Option<Vec<File>>> {
    let mut parts = dir.components();
    let Some(Component::Prefix(prefix)) = parts.next() else {
        return Err(invalid());
    };
    if !matches!(prefix.kind(), Prefix::Disk(_)) || parts.next() != Some(Component::RootDir) {
        return Err(invalid());
    }
    let mut current = PathBuf::from(prefix.as_os_str());
    current.push(r"\");
    let mut guards = Vec::new();
    for suffix in std::iter::once(None).chain(parts.map(Some)) {
        if let Some(part) = suffix {
            let Component::Normal(name) = part else {
                return Err(invalid());
            };
            current.push(name);
        }
        let entry = OpenOptions::new()
            .access_mode(FILE_READ_ATTRIBUTES.0)
            .share_mode((FILE_SHARE_READ | FILE_SHARE_WRITE).0)
            .custom_flags((FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS).0)
            .open(&current);
        let entry = match entry {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            other => other?,
        };
        let info = entry.metadata()?;
        if !info.is_dir() || info.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
            return Err(invalid());
        }
        guards.push(entry);
    }
    Ok(Some(guards))
}

fn read_fingerprint(
    dir: &Path,
    &(name, length, digest): &Fingerprint,
    allow_rename: bool,
) -> io::Result<File> {
    let mut file = OpenOptions::new()
        .read(true)
        .share_mode(if allow_rename {
            (FILE_SHARE_READ | FILE_SHARE_DELETE).0
        } else {
            FILE_SHARE_READ.0
        })
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(dir.join(name))?;
    let info = file.metadata()?;
    if !info.is_file()
        || info.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0
        || info.len() != length
    {
        return Err(invalid());
    }
    let mut identity = BY_HANDLE_FILE_INFORMATION::default();
    unsafe { GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut identity) }
        .map_err(io::Error::other)?;
    if identity.nNumberOfLinks != 1 {
        return Err(invalid());
    }
    let mut sha = Sha256::new();
    if io::copy(&mut (&mut file).take(length + 1), &mut sha)? != length
        || format!("{:x}", sha.finalize()) != digest
    {
        return Err(invalid());
    }
    Ok(file)
}

#[repr(i32)]
enum Verdict {
    Exact = 0,
    NotApplicable = 2,
    Absent = 3,
    Blocked = 4,
}

fn check(known: &Known) -> io::Result<Verdict> {
    let mut dir = local_app_data()?;
    // The fingerprint table and Windows Known Folder are the only path inputs.
    for part in std::iter::once("Programs").chain(known.dir.split('/')) {
        dir.push(part);
    }
    let registered = Key::open(known.arp)?;
    let directories = directory_chain(&dir)?;
    match (registered, directories) {
        (None, None) => Ok(Verdict::Absent),
        (Some(key), Some(_directories)) if key.matches(known, &dir)? => {
            let _files = known
                .files
                .iter()
                .map(|f| read_fingerprint(&dir, f, false))
                .collect::<io::Result<Vec<_>>>()?;
            if !Key::open(known.arp)?
                .is_some_and(|second| second.matches(known, &dir).unwrap_or(false))
            {
                return Ok(Verdict::Blocked);
            }
            Ok(Verdict::Exact)
        }
        _ => Ok(Verdict::Blocked),
    }
}

fn select(manifest: &Manifest) -> io::Result<Option<&'static Known>> {
    let dir = manifest.dir.replace('\\', "/");
    let mut families = KNOWN.iter().chain(legacy_apps::ROWS).filter(|row| {
        manifest.id == row.id
            && manifest.arp == row.arp
            && manifest.exe == row.exe
            && dir == row.dir
            && manifest.display == row.display
    });
    let Some(first) = families.next() else {
        return Ok(None);
    };
    // Historical Hub packages share the same installation identity, but never the same
    // payload. Disambiguate by the typed ARP version; every fingerprint, path and the
    // live ARP handle will be checked again inside the chosen transaction as usual.
    let Some(second) = families.next() else {
        return Ok(Some(first));
    };
    let Some(key) = Key::open(first.arp)? else {
        return Ok(Some(first));
    };
    let version = key.text("DisplayVersion")?.ok_or_else(invalid)?;
    std::iter::once(first)
        .chain(std::iter::once(second))
        .chain(families)
        .find(|row| wide(row.from) == version)
        .map(Some)
        .ok_or_else(invalid)
}

pub fn run(manifest: &Manifest) -> i32 {
    let verdict = match select(manifest) {
        Ok(Some(legacy)) => check(legacy).unwrap_or(Verdict::Blocked),
        Ok(None) => Verdict::NotApplicable,
        Err(_) => Verdict::Blocked,
    };
    verdict as i32
}

#[cfg(all(test, target_pointer_width = "64"))]
#[test]
fn historical_run_allows_only_audited_release_targets() {
    let run = KNOWN.iter().find(|row| row.id == "native.run").unwrap();
    assert_eq!(run.to, ["0.2.2", "0.2.3", "0.2.4"]);
    for companion in KNOWN.iter().filter(|row| row.id != "native.run") {
        assert!(!companion.to.contains(&"0.2.3"));
        assert!(!companion.to.contains(&"0.2.4"));
    }
}

// Use the original verified open file, not a second lookup by path. DELETE is
// the access already required by the existing rename; this is only an access
// check against outstanding sharing restrictions, with no disposition flags.
#[cfg(target_pointer_width = "64")]
fn probe_legacy_hub_uninstaller(verified: &File) -> io::Result<()> {
    use std::os::windows::io::{FromRawHandle, OwnedHandle};
    use windows::Win32::Storage::FileSystem::{DELETE, ReOpenFile};

    let probe = unsafe {
        ReOpenFile(
            HANDLE(verified.as_raw_handle()),
            DELETE.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            Default::default(),
        )
    }
    .map_err(io::Error::other)?;
    // No rename/delete operation is issued. Do not retain delete access.
    drop(unsafe { OwnedHandle::from_raw_handle(probe.0) });
    Ok(())
}

#[cfg(all(test, target_pointer_width = "64"))]
#[test]
fn legacy_hub_uninstaller_probe_observes_sharing_without_modifying_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Uninstall.exe");
    std::fs::write(&path, b"preserve").unwrap();
    let verified = File::open(&path).unwrap();
    let blocker = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ.0)
        .open(&path)
        .unwrap();
    assert!(probe_legacy_hub_uninstaller(&verified).is_err());
    drop(blocker);
    probe_legacy_hub_uninstaller(&verified).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"preserve");
}

#[cfg(target_pointer_width = "64")]
pub(crate) struct Import {
    known: &'static Known,
    dir: PathBuf,
    _directories: Vec<File>,
    _originals: Vec<File>,
}

#[cfg(target_pointer_width = "64")]
impl Import {
    // A very narrow first path. No guessing product identities, other install locations,
    // settings, integration hooks, arbitrary old installers, or legacy versions.
    pub(crate) fn open(manifest: &Manifest, folder: &Path) -> io::Result<Self> {
        let known = select(manifest)?.ok_or_else(invalid)?;
        if !known.to.contains(&manifest.version.as_str())
            || !manifest.commands.is_empty()
            || manifest.register != known.register
            || manifest.unregister != known.unregister
            || !manifest.keep.is_empty()
            || !legacy_apps::only_audited_actions(known, manifest)
            || !manifest.files.is_empty()
            || !manifest.aumid.is_empty()
        {
            return Err(invalid());
        }
        let mut dir = local_app_data()?.join("Programs");
        for part in known.dir.split('/') {
            dir.push(part);
        }
        if dir != folder {
            return Err(invalid());
        }
        let dirs = directory_chain(&dir)?.ok_or_else(invalid)?;
        let key = Key::open(known.arp)?.ok_or_else(invalid)?;
        if !key.matches(known, &dir)? {
            return Err(invalid());
        }
        let originals = known
            .files
            .iter()
            .map(|f| read_fingerprint(&dir, f, true))
            .collect::<io::Result<Vec<_>>>()?;
        if (known.id == "native.hub" && matches!(manifest.version.as_str(), "0.6.14" | "0.6.15"))
            || matches!(known.id, "native.flow" | "native.clip")
        {
            let index = known
                .files
                .iter()
                .position(|(name, _, _)| *name == "Uninstall.exe")
                .ok_or_else(invalid)?;
            probe_legacy_hub_uninstaller(&originals[index])?;
        }
        Ok(Self {
            known,
            dir,
            _directories: dirs,
            _originals: originals,
        })
    }

    pub(crate) fn preserve_user_routes(&self, installed: &mut Manifest) {
        legacy_apps::preserve_user_routes(self.known, &self.dir, installed);
    }

    pub(crate) fn prior(&self) -> Manifest {
        Manifest {
            id: self.known.id.to_owned(),
            arp: self.known.arp.to_owned(),
            files: self
                .known
                .files
                .iter()
                .filter(|(n, _, _)| *n != "Uninstall.exe")
                .map(|(n, _, _)| n.to_string())
                .collect(),
            ..Manifest::default()
        }
    }

    pub(crate) fn before_registration(
        &self,
        backup: &Path,
        row: &mut crate::win::ExistingArp,
    ) -> io::Result<()> {
        // Check the bytes actually displaced by this transaction: if any ownership
        // assumption has ceased to hold, return an error *inside* the rollback boundary.
        // No other previous filename, including a user's colliding license/notice, is ours.
        if std::fs::read_dir(backup)?
            .collect::<io::Result<Vec<_>>>()?
            .len()
            != self.known.files.len()
        {
            return Err(invalid());
        }
        for f in self.known.files {
            drop(read_fingerprint(backup, f, true)?);
        }
        // Verify the typed values on the same live handle used to publish the next
        // entry, rather than trusting an earlier string lookup or executing its command.
        use crate::arp_tx::{Raw, Values};
        let exe = self.dir.join(self.known.exe);
        let un = self.dir.join("Uninstall.exe");
        for (n, v) in [
            ("DisplayVersion", self.known.from.to_owned()),
            ("DisplayName", self.known.display.to_owned()),
            ("Publisher", "native.".to_owned()),
            ("InstallLocation", self.dir.to_string_lossy().to_string()),
            ("DisplayIcon", exe.to_string_lossy().to_string()),
            ("UninstallString", format!("\"{}\"", un.display())),
        ] {
            if row.get(n)? != Some(Raw::text(&v)) {
                return Err(invalid());
            }
        }
        let key = Key::open(self.known.arp)?.ok_or_else(invalid)?;
        if row.get("QuietUninstallString")?.is_some() || !key.matches(self.known, &self.dir)? {
            return Err(invalid());
        }
        Ok(())
    }
}

#[test]
fn hub_0615_migration_is_limited_to_four_original_nsis_installations() {
    let targets: Vec<_> = KNOWN
        .iter()
        .filter(|row| row.to.contains(&"0.6.15"))
        .collect();
    assert_eq!(targets.len(), 4);
    let from: Vec<_> = targets.iter().map(|row| row.from).collect();
    assert_eq!(from, ["0.6.0", "0.6.1", "0.6.2", "0.6.3"]);
    for row in targets {
        assert_eq!(row.id, "native.hub");
        assert_eq!(row.arp, "native.Hub.Preview_is1");
        assert_eq!(row.dir, "native/Hub Preview");
        assert_eq!(row.exe, "Hub.exe");
        assert_eq!(
            row.to,
            [
                "0.6.9", "0.6.10", "0.6.11", "0.6.12", "0.6.13", "0.6.14", "0.6.15"
            ]
        );
        assert!(row.files.iter().any(|f| f.0 == "Hub.exe"));
        assert!(row.files.iter().any(|f| f.0 == "Uninstall.exe"));
    }
    assert!(KNOWN.iter().all(|row| !row.to.contains(&"0.6.16")));
}
