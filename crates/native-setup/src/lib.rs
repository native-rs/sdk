//! Package format of the native. installer.
//!
//! A setup file is the installer program followed by its payload:
//!
//! ```text
//! [program][zstd(files)][manifest JSON][payload len: u64][manifest len: u32][SHA-256][magic]
//! ```
//!
//! The SHA-256 covers the compressed files and the manifest. An uninstaller is the same program
//! with an empty payload and the list of installed files in its manifest.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Component, Path, PathBuf},
};

#[cfg(any(test, windows))]
mod arp_tx;
#[cfg(windows)]
mod legacy_companion;
#[cfg(windows)]
pub use legacy_companion::run as check_legacy_companion;
#[cfg(windows)]
pub mod install;
#[cfg(windows)]
mod mark;
#[cfg(any(test, windows))]
mod payload_tx;
#[cfg(windows)]
pub mod ui;
#[cfg(windows)]
mod win;

const MAGIC: &[u8; 8] = b"NATIVE\x01\0";
const FOOTER: u64 = 8 + 4 + 32 + 8;
const MAX_MANIFEST: u32 = 4 * 1024 * 1024;
const MAX_FILE: u64 = 2 * 1024 * 1024 * 1024;

/// What to install and how the installation is registered in Windows.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    /// Component id, e.g. `native.run`.
    pub id: String,
    /// Name shown in the window, e.g. `Run`.
    pub name: String,
    pub version: String,
    /// One sentence about the application.
    #[serde(default)]
    pub summary: String,
    /// Main program, relative to the install folder.
    pub exe: String,
    /// Install folder relative to `%LOCALAPPDATA%\Programs`.
    pub dir: String,
    /// Key under `HKCU\...\Uninstall`. Kept stable so upgrades replace earlier setups.
    pub arp: String,
    /// Name in "Installed apps" and in the Start menu.
    pub display: String,
    /// Arguments that register the application after its files are in place.
    #[serde(default)]
    pub register: Vec<String>,
    /// Arguments that undo the registration before other uninstall actions. If this
    /// command is set, removal requires the main program and a successful exit.
    #[serde(default)]
    pub unregister: Vec<String>,
    /// Files of earlier setups to delete from the install folder.
    #[serde(default)]
    pub obsolete: Vec<String>,
    /// The application finishes work it must not drop before it closes, such as moving files.
    /// Setup waits for it and never ends it by force; if it stays open, setup stops with an
    /// error and changes nothing.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub patient: bool,
    /// Registry values under `HKEY_CURRENT_USER`, e.g. a command in the folder menu.
    /// Written on install and deleted on uninstall.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub registry: Vec<Value>,
    /// Registry keys the application owns. Removed with everything below them on uninstall.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<String>,
    /// Links to the main program besides the one in the Start menu.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<Link>,
    /// Files the user changes, e.g. first settings. Written only where none exists yet and
    /// left in place by an update and by the uninstaller.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keep: Vec<String>,
    /// Further calls of the main program after `register`, each with its own undo.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub commands: Vec<Command>,
    /// Application id of the Start menu link, so that a pinned link and the running window
    /// share one taskbar button.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub aumid: String,
    /// Installed files. Filled in by the installer for the uninstaller.
    #[serde(default)]
    pub files: Vec<String>,
}

/// One call of the main program during setup.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Command {
    pub run: Vec<String>,
    /// Arguments that undo it before the files are removed.
    #[serde(default)]
    pub undo: Vec<String>,
    /// Only when the application is installed for the first time: a choice the user may have
    /// changed since, such as opening folders in the application, is not made again.
    #[serde(default)]
    pub first: bool,
    /// Setup goes on when it fails: the application works without it and offers it in its
    /// own settings.
    #[serde(default)]
    pub optional: bool,
}

/// One registry value. `{app}` in `value` stands for the install folder.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Value {
    /// Key below `HKEY_CURRENT_USER\Software`, written in full: `Software\Classes\...`.
    pub key: String,
    /// Value name. Empty for the default value of the key.
    #[serde(default)]
    pub name: String,
    pub value: String,
}

/// Where a link to the main program is placed.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    /// The "Send to" menu of a file.
    #[default]
    SendTo,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Link {
    pub place: Place,
    /// File name of the link without `.lnk`.
    pub name: String,
    /// Arguments passed to the main program.
    #[serde(default)]
    pub arguments: String,
}

/// A key of the current user that an application may write: below `Software`, never the root of a
/// shared branch.
fn registry_key(key: &str) -> bool {
    let parts: Vec<&str> = key.split('\\').collect();
    key.len() <= 512
        && parts.len() >= 3
        && parts[0].eq_ignore_ascii_case("Software")
        && parts
            .iter()
            .all(|p| !p.is_empty() && !p.chars().any(char::is_control))
}

/// A key removed as a whole belongs to one application: a class or a key of native.
fn owned_key(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    registry_key(key)
        && key.split('\\').count() >= 4
        && (lower.starts_with("software\\classes\\") || lower.starts_with("software\\native\\"))
}

impl Manifest {
    pub fn validate(&self) -> io::Result<()> {
        let plain = |s: &str| !s.is_empty() && s.len() <= 128 && !s.chars().any(char::is_control);
        let ok = plain(&self.id)
            && plain(&self.name)
            && plain(&self.version)
            && plain(&self.display)
            && plain(&self.arp)
            && !self.arp.contains(['\\', '/'])
            && self.summary.len() <= 512
            && relative(&self.exe).is_some()
            && relative(&self.dir).is_some()
            && self.registry.iter().all(|v| {
                registry_key(&v.key)
                    && v.name.len() <= 128
                    && v.value.len() <= 2048
                    && !v.name.chars().chain(v.value.chars()).any(char::is_control)
            })
            && self.keys.iter().all(|k| owned_key(k))
            && self.links.iter().all(|l| {
                plain(&l.name)
                    && !l
                        .name
                        .contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|'])
                    && !l.name.ends_with([' ', '.'])
                    && l.arguments.len() <= 512
                    && !l.arguments.chars().any(char::is_control)
            })
            && self.aumid.len() <= 128
            && !self.aumid.chars().any(|c| c.is_control() || c == ' ')
            && self.commands.iter().all(|c| {
                !c.run.is_empty()
                    && c.run
                        .iter()
                        .chain(&c.undo)
                        .all(|a| a.len() <= 512 && !a.chars().any(char::is_control))
            })
            && self
                .obsolete
                .iter()
                .chain(&self.files)
                .chain(&self.keep)
                .all(|f| relative(f).is_some());
        ok.then_some(())
            .ok_or_else(|| invalid("invalid setup manifest"))
    }
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

/// Accepts only a plain relative path that stays inside the install folder.
pub fn relative(path: &str) -> Option<PathBuf> {
    if path.is_empty() || path.len() > 512 || path.contains([':', '\0']) {
        return None;
    }
    let mut out = PathBuf::new();
    for part in path.split(['/', '\\']) {
        if part.is_empty() || part == "." || part == ".." || part.ends_with([' ', '.']) {
            return None;
        }
        out.push(part);
    }
    out.components()
        .all(|c| matches!(c, Component::Normal(_)))
        .then_some(out)
}

fn collect(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) -> io::Result<()> {
    let mut entries = std::fs::read_dir(dir)?.collect::<io::Result<Vec<_>>>()?;
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            collect(root, &path, out)?;
        } else {
            let name = path
                .strip_prefix(root)
                .ok()
                .and_then(|p| p.to_str())
                .map(|p| p.replace('\\', "/"))
                .filter(|p| relative(p).is_some())
                .ok_or_else(|| invalid("unsupported file name in the payload folder"))?;
            out.push((name, path));
        }
    }
    Ok(())
}

/// Writes `program` followed by the files of `folder` and `manifest` to `out`.
/// `level` is the zstd compression level, 19 for a release.
pub fn pack(
    program: &Path,
    folder: &Path,
    manifest: &Manifest,
    out: &Path,
    level: i32,
) -> io::Result<()> {
    manifest.validate()?;
    let mut files = vec![];
    collect(folder, folder, &mut files)?;
    if !files
        .iter()
        .any(|(name, _)| relative(name) == relative(&manifest.exe))
    {
        return Err(invalid(
            "the payload folder does not contain the main program",
        ));
    }
    let mut output = File::create(out)?;
    let mut source = File::open(program)?;
    if split(&mut source)?.is_some() {
        return Err(invalid("the installer program already carries a payload"));
    }
    let mut signature = [0u8; 2];
    source.seek(SeekFrom::Start(0))?;
    if source.read_exact(&mut signature).is_err() || &signature != b"MZ" {
        return Err(invalid(
            "the installer program is not a Windows program; pass --program",
        ));
    }
    source.seek(SeekFrom::Start(0))?;
    io::copy(&mut source, &mut output)?;
    let mut hashed = Hashed {
        inner: &mut output,
        hash: Sha256::new(),
        written: 0,
    };
    let mut encoder = zstd::stream::Encoder::new(&mut hashed, level)?;
    for (name, path) in &files {
        let mut file = File::open(path)?;
        let size = file.metadata()?.len();
        encoder.write_all(&(name.len() as u16).to_le_bytes())?;
        encoder.write_all(name.as_bytes())?;
        encoder.write_all(&size.to_le_bytes())?;
        if io::copy(&mut file, &mut encoder)? != size {
            return Err(invalid("a payload file changed while it was packed"));
        }
    }
    encoder.finish()?;
    let payload = hashed.written;
    finish(hashed, payload, manifest)
}

/// Writes `program` with `manifest` and no files: the uninstaller.
pub fn pack_uninstaller(
    program: &mut (impl Read + Seek),
    manifest: &Manifest,
    out: &Path,
) -> io::Result<()> {
    manifest.validate()?;
    let length = match split(program)? {
        Some(layout) => layout.program,
        None => program.seek(SeekFrom::End(0))?,
    };
    program.seek(SeekFrom::Start(0))?;
    let mut output = File::create(out)?;
    io::copy(&mut program.take(length), &mut output)?;
    let hashed = Hashed {
        inner: &mut output,
        hash: Sha256::new(),
        written: 0,
    };
    finish(hashed, 0, manifest)
}

fn finish(mut hashed: Hashed<&mut File>, payload: u64, manifest: &Manifest) -> io::Result<()> {
    let json = serde_json::to_vec(manifest).map_err(io::Error::other)?;
    if json.len() as u64 > u64::from(MAX_MANIFEST) {
        return Err(invalid("the setup manifest is too large"));
    }
    hashed.write_all(&json)?;
    let Hashed { inner, hash, .. } = hashed;
    inner.write_all(&payload.to_le_bytes())?;
    inner.write_all(&(json.len() as u32).to_le_bytes())?;
    inner.write_all(&hash.finalize())?;
    inner.write_all(MAGIC)?;
    inner.sync_all()
}

struct Hashed<W> {
    inner: W,
    hash: Sha256,
    written: u64,
}
impl<W: Write> Write for Hashed<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let n = self.inner.write(buf)?;
        self.hash.update(&buf[..n]);
        self.written += n as u64;
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

struct Layout {
    program: u64,
    payload: u64,
    manifest: u32,
    sha256: [u8; 32],
}

fn split(file: &mut (impl Read + Seek)) -> io::Result<Option<Layout>> {
    let end = file.seek(SeekFrom::End(0))?;
    if end < FOOTER {
        return Ok(None);
    }
    file.seek(SeekFrom::Start(end - FOOTER))?;
    let mut footer = [0u8; FOOTER as usize];
    file.read_exact(&mut footer)?;
    if &footer[44..] != MAGIC {
        return Ok(None);
    }
    let payload = u64::from_le_bytes(footer[..8].try_into().unwrap());
    let manifest = u32::from_le_bytes(footer[8..12].try_into().unwrap());
    let body = payload
        .checked_add(u64::from(manifest))
        .and_then(|n| n.checked_add(FOOTER))
        .filter(|n| *n <= end && manifest <= MAX_MANIFEST)
        .ok_or_else(|| invalid("damaged setup file"))?;
    Ok(Some(Layout {
        program: end - body,
        payload,
        manifest,
        sha256: footer[12..44].try_into().unwrap(),
    }))
}

/// A verified setup file.
pub struct Package {
    file: File,
    start: u64,
    payload: u64,
    pub manifest: Manifest,
}

impl Package {
    /// Opens a setup file and verifies its SHA-256. `None` when the file carries no payload.
    pub fn open(path: &Path) -> io::Result<Option<Self>> {
        let mut file = File::open(path)?;
        let Some(layout) = split(&mut file)? else {
            return Ok(None);
        };
        file.seek(SeekFrom::Start(layout.program))?;
        let mut hash = Sha256::new();
        io::copy(&mut (&mut file).take(layout.payload), &mut hash)?;
        let mut json = vec![0u8; layout.manifest as usize];
        file.read_exact(&mut json)?;
        hash.update(&json);
        if hash.finalize().as_slice() != layout.sha256 {
            return Err(invalid("damaged setup file"));
        }
        let manifest: Manifest =
            serde_json::from_slice(&json).map_err(|_| invalid("invalid setup manifest"))?;
        manifest.validate()?;
        Ok(Some(Self {
            file,
            start: layout.program,
            payload: layout.payload,
            manifest,
        }))
    }

    /// True for an uninstaller: the manifest without files to install.
    pub fn is_uninstaller(&self) -> bool {
        self.payload == 0
    }

    pub fn payload_size(&self) -> u64 {
        self.payload
    }

    /// The installer program without payload, used to write the uninstaller.
    pub fn program(&mut self) -> io::Result<impl Read + Seek + '_> {
        self.file.seek(SeekFrom::Start(0))?;
        Ok(&mut self.file)
    }

    /// Extracts every file into `folder` and returns their relative names.
    /// `progress` receives the share of the compressed payload read so far.
    pub fn extract(
        &mut self,
        folder: &Path,
        mut progress: impl FnMut(f32),
    ) -> io::Result<Vec<String>> {
        self.file.seek(SeekFrom::Start(self.start))?;
        let total = self.payload.max(1);
        let counted = Counted {
            inner: (&mut self.file).take(self.payload),
            read: 0,
        };
        let mut decoder = zstd::stream::Decoder::new(counted)?;
        let mut names = vec![];
        loop {
            let mut len = [0u8; 2];
            match decoder.read(&mut len[..1])? {
                0 => break,
                _ => decoder.read_exact(&mut len[1..])?,
            }
            let mut name = vec![0u8; u16::from_le_bytes(len) as usize];
            decoder.read_exact(&mut name)?;
            let name = String::from_utf8(name).map_err(|_| invalid("invalid file name"))?;
            let target = relative(&name).ok_or_else(|| invalid("invalid file name"))?;
            let mut size = [0u8; 8];
            decoder.read_exact(&mut size)?;
            let size = u64::from_le_bytes(size);
            if size > MAX_FILE || names.contains(&name) {
                return Err(invalid("invalid payload entry"));
            }
            let path = folder.join(target);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut out = File::create(&path)?;
            if io::copy(&mut (&mut decoder).take(size), &mut out)? != size {
                return Err(invalid("truncated payload"));
            }
            out.sync_all()?;
            names.push(name);
            progress(decoder.get_ref().get_ref().read as f32 / total as f32);
        }
        Ok(names)
    }
}

struct Counted<R> {
    inner: R,
    read: u64,
}
impl<R: Read> Read for Counted<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.read += n as u64;
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest() -> Manifest {
        Manifest {
            id: "native.run".into(),
            name: "Run".into(),
            version: "0.2.0".into(),
            summary: "Поиск приложений и команд".into(),
            exe: "Run.exe".into(),
            dir: "native\\Run Preview".into(),
            arp: "native.Run.Preview_is1".into(),
            display: "Run Preview".into(),
            register: vec!["--native-register".into()],
            ..Default::default()
        }
    }

    fn fixture() -> (tempfile::TempDir, PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let payload = tmp.path().join("payload");
        std::fs::create_dir_all(payload.join("licenses")).unwrap();
        std::fs::write(payload.join("Run.exe"), vec![7u8; 300_000]).unwrap();
        std::fs::write(payload.join("licenses/gpui.txt"), "Apache").unwrap();
        std::fs::write(tmp.path().join("program.exe"), b"MZ program").unwrap();
        let setup = tmp.path().join("Setup.exe");
        pack(
            &tmp.path().join("program.exe"),
            &payload,
            &manifest(),
            &setup,
            3,
        )
        .unwrap();
        (tmp, setup)
    }

    #[test]
    fn packed_files_round_trip() {
        let (tmp, setup) = fixture();
        let mut package = Package::open(&setup).unwrap().unwrap();
        assert_eq!(package.manifest, manifest());
        assert!(!package.is_uninstaller());
        let out = tmp.path().join("out");
        let mut seen = vec![];
        let names = package.extract(&out, |p| seen.push(p)).unwrap();
        assert_eq!(names, ["Run.exe", "licenses/gpui.txt"]);
        assert_eq!(
            std::fs::read(out.join("Run.exe")).unwrap(),
            vec![7u8; 300_000]
        );
        assert_eq!(
            std::fs::read(out.join("licenses/gpui.txt")).unwrap(),
            b"Apache"
        );
        assert!(seen.is_sorted() && seen.last().is_some_and(|p| *p <= 1.0));
    }

    #[test]
    fn uninstaller_keeps_the_program_and_the_file_list() {
        let (tmp, setup) = fixture();
        let mut package = Package::open(&setup).unwrap().unwrap();
        let mut installed = manifest();
        installed.files = vec!["Run.exe".into(), "licenses/gpui.txt".into()];
        let uninstall = tmp.path().join("Uninstall.exe");
        pack_uninstaller(&mut package.program().unwrap(), &installed, &uninstall).unwrap();
        let reopened = Package::open(&uninstall).unwrap().unwrap();
        assert!(reopened.is_uninstaller());
        assert_eq!(reopened.manifest, installed);
        assert!(
            std::fs::read(&uninstall)
                .unwrap()
                .starts_with(b"MZ program")
        );
        assert!(std::fs::metadata(&uninstall).unwrap().len() < 1024);
    }

    #[test]
    fn damaged_or_plain_files_are_not_packages() {
        let (tmp, setup) = fixture();
        assert!(
            Package::open(&tmp.path().join("program.exe"))
                .unwrap()
                .is_none()
        );
        let mut bytes = std::fs::read(&setup).unwrap();
        bytes[20] ^= 1;
        std::fs::write(&setup, &bytes).unwrap();
        assert!(Package::open(&setup).is_err());
        assert!(
            pack(
                &setup,
                &tmp.path().join("payload"),
                &manifest(),
                &tmp.path().join("x"),
                3
            )
            .is_err()
        );
    }

    #[test]
    fn only_a_windows_program_is_packed() {
        let (tmp, _) = fixture();
        let elf = tmp.path().join("elf");
        std::fs::write(&elf, b"\x7fELF").unwrap();
        assert!(
            pack(
                &elf,
                &tmp.path().join("payload"),
                &manifest(),
                &tmp.path().join("x"),
                3
            )
            .is_err()
        );
    }

    #[test]
    fn paths_stay_inside_the_install_folder() {
        for bad in [
            "",
            "..",
            "a/../b",
            "/a",
            "C:\\a",
            "a//b",
            "a\\",
            "a.",
            "a /b",
            "\\\\host\\x",
        ] {
            assert!(relative(bad).is_none(), "{bad}");
        }
        assert_eq!(
            relative("a\\b/c.txt"),
            Some(PathBuf::from("a").join("b").join("c.txt"))
        );
        let mut m = manifest();
        m.exe = "..\\Run.exe".into();
        assert!(m.validate().is_err());
        let mut m = manifest();
        m.arp = "a\\b".into();
        assert!(m.validate().is_err());
    }

    #[test]
    fn commands_and_kept_files_are_checked() {
        let mut m = manifest();
        m.keep = vec!["data\\settings.toml".into()];
        m.aumid = "native.Run".into();
        m.commands = vec![Command {
            run: vec!["--open-folders".into()],
            undo: vec!["--restore-folders".into()],
            first: true,
            optional: true,
        }];
        assert!(m.validate().is_ok());
        let json = serde_json::to_string(&m).unwrap();
        assert_eq!(serde_json::from_str::<Manifest>(&json).unwrap(), m);
        m.commands[0].run.clear();
        assert!(m.validate().is_err());
        let mut m = manifest();
        m.keep = vec!["..\\settings.toml".into()];
        assert!(m.validate().is_err());
        // An earlier setup program refuses fields it does not know, so a plain manifest has none.
        let plain = serde_json::to_string(&manifest()).unwrap();
        assert!(!plain.contains("keep") && !plain.contains("commands") && !plain.contains("aumid"));
    }

    #[test]
    fn registry_and_links_stay_in_the_application_s_own_places() {
        let value = |key: &str| Value {
            key: key.into(),
            name: String::new(),
            value: "\"{app}\\Run.exe\" \"%V\"".into(),
        };
        let mut m = manifest();
        m.registry = vec![
            value(r"Software\Classes\Directory\Background\shell\native.Run\command"),
            value(r"Software\Microsoft\Windows\CurrentVersion\Run"),
        ];
        m.keys = vec![r"Software\Classes\Directory\Background\shell\native.Run".into()];
        m.links = vec![Link {
            place: Place::SendTo,
            name: "Run Preview".into(),
            arguments: "--send-to".into(),
        }];
        assert!(m.validate().is_ok());
        // An installer program built before these fields rejects names it does not know.
        assert!(
            !serde_json::to_string(&manifest())
                .unwrap()
                .contains("registry")
        );
        let json = serde_json::to_string(&m).unwrap();
        assert!(json.contains(r#""place":"send_to""#));
        assert_eq!(serde_json::from_str::<Manifest>(&json).unwrap(), m);

        for key in [
            "Software",
            r"Software\Classes",
            r"SYSTEM\a\b",
            r"Software\\a\b",
        ] {
            let mut m = manifest();
            m.registry = vec![value(key)];
            assert!(m.validate().is_err(), "{key}");
        }
        for key in [
            r"Software\Classes\Directory",
            r"Software\Microsoft\Windows\CurrentVersion\Run",
            r"Software\Classes",
        ] {
            let mut m = manifest();
            m.keys = vec![key.into()];
            assert!(m.validate().is_err(), "{key}");
        }
        let mut m = manifest();
        m.links = vec![Link {
            name: r"..\Startup\x".into(),
            ..Default::default()
        }];
        assert!(m.validate().is_err());
    }

    #[test]
    fn the_payload_must_contain_the_main_program() {
        let (tmp, _) = fixture();
        let mut m = manifest();
        m.exe = "Other.exe".into();
        assert!(
            pack(
                &tmp.path().join("program.exe"),
                &tmp.path().join("payload"),
                &m,
                &tmp.path().join("x"),
                3
            )
            .is_err()
        );
    }
}
