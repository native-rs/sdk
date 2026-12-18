//! Windows-only proof of the transaction boundary for *synthetic* legacy data.
//! There is no product entry point here, no real Installed Apps key and no child process.
use super::{ExistingArp, status, wide};
use crate::{
    arp_tx::{self, Raw, Values},
    payload_tx::{self, Workspace},
};
use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::{self, Write},
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::{Component, Path, PathBuf},
};
use windows::{
    Win32::Foundation::ERROR_NO_MORE_ITEMS,
    Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_CREATE_KEY_DISPOSITION,
        REG_CREATED_NEW_KEY, REG_OPTION_VOLATILE, RegCreateKeyExW, RegDeleteKeyW, RegEnumValueW,
    },
    core::{PCWSTR, PWSTR},
};

// All fixtures are arbitrary bytes, including files named EXE or LNK. They cannot run.
const LEGACY_FILES: &[(&str, &[u8])] = &[
    ("native.json", b"legacy synthetic native manifest"),
    ("Uninstall.exe", b"legacy inert uninstaller bytes"),
    ("gpui-apache.txt", b"same notice"),
    ("rustyfiles.txt", b"another same notice"),
    ("THIRD_PARTY_NOTICES.md", b"same third-party notice"),
    ("legacy-test-only/helper.txt", b"stale owned fixture file"),
];
const NEW_FILES: &[(&str, &[u8])] = &[
    ("native.json", b"updated synthetic native manifest"),
    ("gpui-apache.txt", b"same notice"),
    ("rustyfiles.txt", b"another same notice"),
    ("THIRD_PARTY_NOTICES.md", b"same third-party notice"),
    ("new-test-only/proof.txt", b"new owned fixture file"),
    ("Uninstall.exe", b"new inert SDK uninstaller bytes"),
];

type Arp = Vec<(&'static str, Raw)>;
type Snapshot = (BTreeMap<PathBuf, Option<Vec<u8>>>, BTreeMap<String, Raw>);
fn err(message: &str) -> io::Error {
    io::Error::other(message)
}
fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    fs::create_dir_all(path.parent().unwrap())?;
    fs::write(path, bytes)
}
fn raw_binary(bytes: &[u8]) -> Raw {
    Raw {
        kind: 3,
        bytes: bytes.to_vec(),
    }
}

struct TestKey {
    values: ExistingArp,
    name: Vec<u16>,
}
impl TestKey {
    fn create(temp: &Path) -> Self {
        let name = wide(format!(
            r"Software\native.SetupQAMigration.{}.{}",
            std::process::id(),
            temp.file_name().unwrap().to_string_lossy()
        ));
        let mut h = HKEY::default();
        let mut d = REG_CREATE_KEY_DISPOSITION::default();
        status(
            unsafe {
                RegCreateKeyExW(
                    HKEY_CURRENT_USER,
                    PCWSTR(name.as_ptr()),
                    None,
                    PCWSTR::null(),
                    REG_OPTION_VOLATILE,
                    KEY_QUERY_VALUE | KEY_SET_VALUE,
                    None,
                    &mut h,
                    Some(&mut d),
                )
            }
            .0,
        )
        .unwrap();
        let values = ExistingArp(h);
        assert_eq!(
            d, REG_CREATED_NEW_KEY,
            "never mutate an existing registry key"
        );
        Self { values, name }
    }
}
impl Drop for TestKey {
    fn drop(&mut self) {
        unsafe {
            let _ = RegDeleteKeyW(HKEY_CURRENT_USER, PCWSTR(self.name.as_ptr()));
        }
    }
}

struct Fixture {
    temp: tempfile::TempDir,
    root: PathBuf,
    id: &'static str,
    exe: String,
    old: Arp,
    new: Arp,
    key: TestKey,
}
impl Fixture {
    fn new(id: &'static str) -> Self {
        assert_eq!(
            std::env::var("RUNNER_ENVIRONMENT").as_deref(),
            Ok("github-hosted")
        );
        assert_eq!(std::env::var("GITHUB_ACTIONS").as_deref(), Ok("true"));
        let temp = tempfile::tempdir().unwrap();
        let root = temp
            .path()
            .join("Programs")
            .join("native")
            .join("apps")
            .join(id);
        let exe = format!("{id}.exe");
        // Literal value on the fixed synthetic path, never used as a command or path input.
        let uninstall = format!("\"{}\"", root.join("Uninstall.exe").display());
        let old = vec![
            ("Component", Raw::text(&format!("native.{id}"))),
            ("DisplayVersion", Raw::text("0.1.0")),
            ("InstallLocation", Raw::text(&root.to_string_lossy())),
            ("UninstallString", Raw::text(&uninstall)),
            ("EstimatedSize", raw_binary(&[0x09, 0x00, 0xff, 0x01])),
            ("ForeignValue", raw_binary(&[0xbe, 0x00, 0xef])),
        ];
        let new = vec![
            ("DisplayVersion", Raw::text("0.1.1")),
            ("EstimatedSize", Raw::number(42)),
            (
                "QuietUninstallString",
                Raw::text(&format!("{uninstall} /silent")),
            ),
            ("NoModify", Raw::number(1)),
            ("NoRepair", Raw::number(1)),
        ];
        let mut key = TestKey::create(temp.path());
        for (n, v) in &old {
            key.values.put(n, v).unwrap();
        }
        for (n, b) in LEGACY_FILES {
            write(&root.join(n), b).unwrap();
        }
        write(&root.join(&exe), b"previous inert application bytes").unwrap();
        write(
            &root.join("user.prefs"),
            b"keep in install directory\0binary",
        )
        .unwrap();
        write(
            &temp.path().join("user-settings/Preferences.bin"),
            b"\xffpersonal\0data",
        )
        .unwrap();
        write(
            &temp.path().join("start-menu/Companion.lnk"),
            b"unchanged synthetic shortcut",
        )
        .unwrap();
        write(
            &temp.path().join("foreign/Uninstall.exe"),
            b"untrusted bytes must stay untouched",
        )
        .unwrap();
        Self {
            temp,
            root,
            id,
            exe,
            old,
            new,
            key,
        }
    }

    fn snapshot(&mut self) -> Snapshot {
        fn walk(root: &Path, dir: &Path, rows: &mut BTreeMap<PathBuf, Option<Vec<u8>>>) {
            for entry in fs::read_dir(dir).unwrap() {
                let file = entry.unwrap();
                let path = file.path();
                let rel = path.strip_prefix(root).unwrap().to_owned();
                if file.file_type().unwrap().is_dir() {
                    rows.insert(rel, None);
                    walk(root, &path, rows);
                } else {
                    rows.insert(rel, Some(fs::read(&path).unwrap()));
                }
            }
        }
        let root = self.temp.path();
        let mut rows = BTreeMap::new();
        walk(root, root, &mut rows);
        let mut arp = BTreeMap::new();
        let mut name = vec![0u16; 16_384];
        for i in 0.. {
            let mut size = name.len() as u32;
            let result = unsafe {
                RegEnumValueW(
                    self.key.values.0,
                    i,
                    Some(PWSTR(name.as_mut_ptr())),
                    &mut size,
                    None,
                    None,
                    None,
                    None,
                )
            };
            if result == ERROR_NO_MORE_ITEMS {
                break;
            }
            status(result.0).unwrap();
            let key = String::from_utf16(&name[..size as usize]).unwrap();
            let value = self.key.values.get(&key).unwrap().unwrap();
            arp.insert(key, value);
        }
        (rows, arp)
    }

    fn expected_success(&self, mut before: Snapshot) -> Snapshot {
        let prefix = self.root.strip_prefix(self.temp.path()).unwrap();
        for (n, b) in NEW_FILES {
            before.0.insert(prefix.join(n), Some(b.to_vec()));
        }
        before.0.insert(
            prefix.join(&self.exe),
            Some(b"new inert application bytes".to_vec()),
        );
        before.0.remove(&prefix.join("legacy-test-only/helper.txt"));
        before.0.remove(&prefix.join("legacy-test-only"));
        before.0.insert(prefix.join("new-test-only"), None);
        for (n, v) in &self.new {
            before.1.insert((*n).to_owned(), v.clone());
        }
        before
    }

    // This is synthetic preflight, not a bypass of the independently verified real
    // old-package read-only gate. Unknown input stops before allocating a workspace.
    fn admit(
        &mut self,
        destination: &Path,
        component: &str,
        extra: Option<&Path>,
    ) -> io::Result<()> {
        if destination != self.root || component != self.id {
            return Err(err("synthetic destination or identity not owned"));
        }
        for (k, old) in &self.old {
            if self.key.values.get(k)?.as_ref() != Some(old) {
                return Err(err("synthetic registration changed"));
            }
        }
        let owned = LEGACY_FILES.iter().copied().chain(std::iter::once((
            self.exe.as_str(),
            b"previous inert application bytes".as_slice(),
        )));
        for (name, data) in owned {
            let path = self.root.join(name);
            let meta = fs::symlink_metadata(&path)?;
            if !meta.is_file() || meta.file_attributes() & 0x400 != 0 || fs::read(path)? != data {
                return Err(err("synthetic owned bytes changed"));
            }
        }
        if let Some(rel) = extra {
            if rel.components().any(|c| !matches!(c, Component::Normal(_)))
                || self.root.join(rel).try_exists()?
            {
                return Err(err("synthetic update conflicts with a non-owned path"));
            }
            // No extension of the reviewed fixture inventory.
            return Err(err("unexpected extra synthetic payload"));
        }
        Ok(())
    }

    fn run(
        &mut self,
        dest: &Path,
        component: &str,
        extra: Option<&Path>,
        fault: Fault,
    ) -> io::Result<()> {
        self.admit(dest, component, extra)?;
        let mut workspace = Workspace::new(&self.root)?;
        let stage = workspace.path.join("incoming");
        let mut replacements = Vec::new();
        // Install application before other payload and keep the uninstaller last.
        for (name, data) in
            std::iter::once((self.exe.as_str(), b"new inert application bytes".as_slice()))
                .chain(NEW_FILES.iter().copied())
        {
            let path = stage.join(name);
            write(&path, data)?;
            replacements.push((PathBuf::from(name), path));
        }
        let mut publications = 0;
        payload_tx::apply_then(
            &self.root,
            &mut workspace,
            &["legacy-test-only/helper.txt".into()],
            &replacements,
            |from, to| {
                let current = publications;
                publications += 1;
                if fault == Fault::FileBefore(current) {
                    return Err(err("injected-file-before"));
                }
                fs::rename(from, to)
            },
            |work| {
                if fault == Fault::AfterFiles {
                    return Err(err("injected-after-all-files"));
                }
                // Validate register is really the last stage, not simulated ahead of file writes.
                assert_eq!(
                    fs::read(self.root.join(&self.exe))?,
                    b"new inert application bytes"
                );
                assert_eq!(
                    fs::read(self.root.join("Uninstall.exe"))?,
                    b"new inert SDK uninstaller bytes"
                );
                let mut writer = FaultWriter {
                    values: &mut self.key.values,
                    fault,
                    reads: 0,
                    writes: 0,
                };
                arp_tx::publish(&mut writer, &self.new, |snapshot| {
                    if fault == Fault::BeforeJournal {
                        return Err(err("injected-before-journal"));
                    }
                    let mut journal = File::create(work.path.join("arp-before.json"))?;
                    serde_json::to_writer(&mut journal, snapshot)?;
                    journal.flush()?;
                    journal.sync_all()?;
                    if fault == Fault::AfterJournal {
                        return Err(err("injected-after-journal-sync"));
                    }
                    Ok(())
                })
                .map_err(|failure| {
                    if failure.recovery_incomplete {
                        work.keep_for_recovery();
                    }
                    assert!(
                        !failure.recovery_incomplete,
                        "primary fault did not permit a full registry rollback"
                    );
                    failure.error
                })
            },
        )
    }

    fn update(&mut self, fault: Fault) -> io::Result<()> {
        self.run(&self.root.clone(), self.id, None, fault)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Fault {
    None,
    FileBefore(usize),
    AfterFiles,
    BeforeJournal,
    AfterJournal,
    Read(usize),
    WriteBefore(usize),
    WriteAfter(usize),
}
impl Fault {
    fn expected(self) -> &'static str {
        match self {
            Self::FileBefore(_) => "injected-file-before",
            Self::AfterFiles => "injected-after-all-files",
            Self::BeforeJournal => "injected-before-journal",
            Self::AfterJournal => "injected-after-journal-sync",
            Self::Read(_) => "injected-registry-read",
            Self::WriteBefore(_) => "injected-registry-write-before",
            Self::WriteAfter(_) => "injected-registry-write-after",
            Self::None => unreachable!(),
        }
    }
}
struct FaultWriter<'a> {
    values: &'a mut ExistingArp,
    fault: Fault,
    reads: usize,
    writes: usize,
}
impl Values for FaultWriter<'_> {
    fn get(&mut self, key: &str) -> io::Result<Option<Raw>> {
        let step = self.reads;
        self.reads += 1;
        if self.fault == Fault::Read(step) {
            return Err(err(self.fault.expected()));
        }
        self.values.get(key)
    }
    fn put(&mut self, key: &str, value: &Raw) -> io::Result<()> {
        let step = self.writes;
        self.writes += 1;
        if self.fault == Fault::WriteBefore(step) {
            return Err(err(self.fault.expected()));
        }
        self.values.put(key, value)?;
        if self.fault == Fault::WriteAfter(step) {
            return Err(err(self.fault.expected()));
        }
        Ok(())
    }
    fn delete_value(&mut self, key: &str) -> io::Result<()> {
        self.values.delete_value(key)
    }
}

#[test]
#[ignore = "only on the disposable hosted migration QA runner"]
fn every_synthetic_migration_fault_restores_exact_prior_profile_and_can_retry() {
    let mut verified = 0;
    for id in ["peek", "find", "disk"] {
        let model = Fixture::new(id);
        let count = model.new.len();
        drop(model);
        let faults = (0..NEW_FILES.len() + 1)
            .map(Fault::FileBefore)
            .chain([Fault::AfterFiles, Fault::BeforeJournal, Fault::AfterJournal])
            .chain((0..count * 2).map(Fault::Read))
            .chain((0..count).flat_map(|i| [Fault::WriteBefore(i), Fault::WriteAfter(i)]));
        for fault in faults {
            let mut f = Fixture::new(id);
            let before = f.snapshot();
            let error = f.update(fault).expect_err("fault must be observed");
            assert_eq!(error.to_string(), fault.expected(), "{id} {fault:?}");
            assert_eq!(f.snapshot(), before, "{id} {fault:?}: rollback");
            f.update(Fault::None).unwrap();
            assert_eq!(
                f.snapshot(),
                f.expected_success(before),
                "{id} {fault:?}: retry"
            );
            println!("SYNTHETIC_MIGRATION_OK {id} {fault:?} prior_exact=true retry=true");
            verified += 1;
        }
    }
    assert_eq!(verified, 90);
}

#[test]
#[ignore = "only on the disposable hosted migration QA runner"]
fn actual_locked_uninstaller_rolls_back_without_either_uninstaller_running() {
    for id in ["peek", "find", "disk"] {
        let mut f = Fixture::new(id);
        let before = f.snapshot();
        // An open ordinary file is readable but not shared for rename/delete on Windows.
        let guard = OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(f.root.join("Uninstall.exe"))
            .unwrap();
        let error = f
            .update(Fault::None)
            .expect_err("the OS must refuse the rename");
        assert!(
            matches!(error.raw_os_error(), Some(5 | 32 | 33)),
            "unexpected OS error: {error:?}"
        );
        assert_eq!(f.snapshot(), before);
        drop(guard);
        f.update(Fault::None).unwrap();
        assert_eq!(f.snapshot(), f.expected_success(before));
        println!(
            "SYNTHETIC_MIGRATION_COUNT {id}: actual-locked-uninstaller rollback_exact=true retry=true"
        );
    }
}

#[test]
#[ignore = "only on the disposable hosted migration QA runner"]
fn wrong_identity_paths_registry_or_bytes_are_left_untouched() {
    let mut f = Fixture::new("peek");
    let dst = f.root.clone();
    let foreign = f.temp.path().join("foreign");
    let before = f.snapshot();
    assert!(f.run(&foreign, "peek", None, Fault::None).is_err());
    assert!(f.run(&dst, "disk", None, Fault::None).is_err());
    for name in ["../user-settings/Preferences.bin", "user.prefs"] {
        assert!(
            f.run(&dst, "peek", Some(Path::new(name)), Fault::None)
                .is_err()
        );
    }
    assert_eq!(f.snapshot(), before);

    f.key.values.delete_value("DisplayVersion").unwrap();
    let missing = f.snapshot();
    assert!(f.update(Fault::None).is_err());
    assert_eq!(f.snapshot(), missing);
    f.key
        .values
        .put("DisplayVersion", &Raw::text("0.1.0"))
        .unwrap();

    let foreign_command = Raw::text(&format!(
        "\"{}\" -DoNotRun",
        foreign.join("Uninstall.exe").display()
    ));
    f.key
        .values
        .put("UninstallString", &foreign_command)
        .unwrap();
    let changed = f.snapshot();
    assert!(f.update(Fault::None).is_err());
    assert_eq!(f.snapshot(), changed);
    f.key.values.put("UninstallString", &f.old[3].1).unwrap();

    let file = f.root.join("Uninstall.exe");
    fs::write(&file, b"wrong bytes at the expected uninstaller path").unwrap();
    let changed = f.snapshot();
    assert!(f.update(Fault::None).is_err());
    assert_eq!(f.snapshot(), changed);
    fs::write(file, b"legacy inert uninstaller bytes").unwrap();
    write(
        &dst.join(".native-update-work/recovery.keep"),
        b"foreign journal cannot be deleted",
    )
    .unwrap();
    let busy = f.snapshot();
    assert!(f.update(Fault::None).is_err());
    assert_eq!(f.snapshot(), busy);
    println!(
        "SYNTHETIC_MIGRATION_NEGATIVE wrong-owner=pass traversal=pass existing-user-file=pass missing-registration=pass foreign-command=pass changed-legacy-bytes=pass busy-workspace=pass"
    );
}
