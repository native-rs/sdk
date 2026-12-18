//! Recover from a filesystem error during the payload swap, before Windows registration.
//! Previous files are moved (never truncated) onto the same volume; backups retain
//! their original relative names. This is not a crash-recovery or registry journal.
use std::{
    fs, io,
    path::{Path, PathBuf},
};

const STAGE: &str = ".native-update-work";

fn err(s: &str) -> io::Error {
    io::Error::other(s)
}

fn plain_meta(path: &Path) -> io::Result<Option<fs::Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            #[cfg(windows)]
            let linked = {
                use std::os::windows::fs::MetadataExt;
                meta.file_attributes() & 0x400 != 0
            };
            #[cfg(not(windows))]
            let linked = meta.file_type().is_symlink();
            if linked {
                Err(err("linked update path"))
            } else {
                Ok(Some(meta))
            }
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

pub(crate) struct Workspace {
    pub(crate) path: PathBuf,
    retain: bool,
}

impl Workspace {
    pub(crate) fn new(root: &Path) -> io::Result<Self> {
        if !plain_meta(root)?.is_some_and(|m| m.is_dir()) {
            return Err(err("not an installation directory"));
        }
        let path = root.join(STAGE);
        // Never empty or reuse another attempt's files.
        fs::create_dir(&path)?;
        Ok(Self {
            path,
            retain: false,
        })
    }

    pub(crate) fn keep_for_recovery(&mut self) {
        self.retain = true;
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        if !self.retain {
            let _ = fs::remove_dir_all(&self.path);
        }
    }
}

enum Undo {
    RestoreFile(PathBuf),
    RevertReplacement(PathBuf),
    RemoveFile(PathBuf),
    RestoreDir(PathBuf),
    RemoveDir(PathBuf),
}

struct Changes<'a> {
    root: &'a Path,
    backup: PathBuf,
    undo: Vec<Undo>,
}

impl Changes<'_> {
    fn checked(&self, rel: &Path) -> io::Result<PathBuf> {
        // Only paths produced by the package validator; reject collisions with
        // both generations of the installer's private workspace.
        let mut path = self.root.to_owned();
        for (i, c) in rel.components().enumerate() {
            let std::path::Component::Normal(c) = c else {
                return Err(err("invalid payload name"));
            };
            if i == 0
                && [STAGE, ".native-setup"]
                    .iter()
                    .any(|s| c.eq_ignore_ascii_case(s))
            {
                return Err(err("reserved payload name"));
            }
            path.push(c);
            plain_meta(&path)?;
        }
        if path == self.root {
            return Err(err("empty payload name"));
        }
        Ok(path)
    }

    fn remove_old(&mut self, rel: &Path) -> io::Result<()> {
        let path = self.checked(rel)?;
        match plain_meta(&path)? {
            None => Ok(()),
            Some(m) if m.is_file() => {
                let b = self.backup.join(rel);
                fs::create_dir_all(b.parent().unwrap())?;
                if b.try_exists()? {
                    return Err(err("duplicate backup path"));
                }
                fs::rename(&path, &b)?;
                self.undo.push(Undo::RestoreFile(rel.to_owned()));
                Ok(())
            }
            _ => Err(err("expected a regular file")),
        }
    }

    fn prune_empty(&mut self, rel: &Path) -> io::Result<()> {
        let mut parent = rel.parent();
        while let Some(p) = parent.filter(|p| !p.as_os_str().is_empty()) {
            let path = self.checked(p)?;
            match fs::remove_dir(&path) {
                Ok(()) => self.undo.push(Undo::RestoreDir(p.to_owned())),
                Err(e)
                    if e.kind() == io::ErrorKind::DirectoryNotEmpty
                        || e.kind() == io::ErrorKind::NotFound =>
                {
                    break;
                }
                Err(e) => return Err(e),
            }
            parent = p.parent();
        }
        Ok(())
    }

    fn parents(&mut self, rel: &Path) -> io::Result<()> {
        let mut parent = PathBuf::new();
        for c in rel.parent().into_iter().flat_map(Path::components) {
            parent.push(c);
            let dir = self.checked(&parent)?;
            match plain_meta(&dir)? {
                Some(m) if m.is_dir() => {}
                None => {
                    fs::create_dir(&dir)?;
                    self.undo.push(Undo::RemoveDir(parent.clone()));
                }
                _ => return Err(err("expected a directory")),
            }
        }
        Ok(())
    }

    fn rollback(&mut self) -> io::Result<()> {
        // Errors leave the private workspace in place. Don't drop recovery files
        // or call another removal pass if a file was locked during recovery.
        let mut first = None;
        for undo in self.undo.drain(..).rev() {
            let res = match undo {
                Undo::RemoveFile(p) => fs::remove_file(self.root.join(p)),
                Undo::RemoveDir(p) => fs::remove_dir(self.root.join(p)),
                Undo::RestoreDir(p) => fs::create_dir(self.root.join(p)),
                Undo::RevertReplacement(p) => fs::rename(self.backup.join(&p), self.root.join(p)),
                Undo::RestoreFile(p) => {
                    let dst = self.root.join(&p);
                    // Never overwrite something we could not remove.
                    match fs::symlink_metadata(&dst) {
                        Err(e) if e.kind() == io::ErrorKind::NotFound => {
                            fs::rename(self.backup.join(p), dst)
                        }
                        Err(e) => Err(e),
                        Ok(_) => Err(err("recovery destination occupied")),
                    }
                }
            };
            if let Err(e) = res {
                first.get_or_insert(e);
            }
        }
        first.map_or(Ok(()), Err)
    }
}

/// Apply just the pre-registration part of an install. Every replacement has
/// its explicit source; the uninstaller can be packed in isolation and swapped last.
#[cfg(test)]
fn apply(
    root: &Path,
    ws: &mut Workspace,
    stale: &[PathBuf],
    replace: &[(PathBuf, PathBuf)],
    publish: impl FnMut(&Path, &Path) -> io::Result<()>,
) -> io::Result<()> {
    apply_then(root, ws, stale, replace, publish, |_| Ok(()))
}

pub(crate) fn apply_then(
    root: &Path,
    ws: &mut Workspace,
    stale: &[PathBuf],
    replace: &[(PathBuf, PathBuf)],
    mut publish: impl FnMut(&Path, &Path) -> io::Result<()>,
    finalize: impl FnOnce(&mut Workspace) -> io::Result<()>,
) -> io::Result<()> {
    let mut tx = Changes {
        root,
        backup: ws.path.join("previous"),
        undo: vec![],
    };
    fs::create_dir(&tx.backup)?;
    let result = (|| {
        for p in stale {
            tx.remove_old(p)?;
            tx.prune_empty(p)?;
        }
        for (rel, src) in replace {
            tx.parents(rel)?;
            let target = tx.checked(rel)?;
            match plain_meta(&target)? {
                Some(m) if m.is_file() => {
                    let backup = tx.backup.join(rel);
                    fs::create_dir_all(backup.parent().unwrap())?;
                    if backup.try_exists()? {
                        return Err(err("duplicate payload path"));
                    }
                    // Snapshot before atomic rename-over: a locked destination stays intact.
                    // Hard links preserve metadata and cost no extra file data on NTFS.
                    if fs::hard_link(&target, &backup).is_err() {
                        fs::copy(&target, &backup)?;
                    }
                    publish(src, &target)?;
                    tx.undo.push(Undo::RevertReplacement(rel.clone()));
                }
                Some(_) => return Err(err("expected a regular file")),
                None => {
                    publish(src, &target)?;
                    tx.undo.push(Undo::RemoveFile(rel.clone()));
                }
            }
        }
        finalize(ws)
    })();
    match result {
        Err(original) => match tx.rollback() {
            Ok(()) => Err(original),
            Err(recovery) => {
                ws.keep_for_recovery();
                Err(err(&format!(
                    "{original}; recovery failed: {recovery}; backups: {}",
                    tx.backup.display()
                )))
            }
        },
        Ok(()) => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn tree(root: &Path) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
        fn walk(base: &Path, d: &Path, v: &mut BTreeMap<PathBuf, Option<Vec<u8>>>) {
            for e in fs::read_dir(d).unwrap() {
                let p = e.unwrap().path();
                let rel = p.strip_prefix(base).unwrap().to_owned();
                if rel.starts_with(STAGE) {
                    continue;
                }
                if p.is_dir() {
                    v.insert(rel, None);
                    walk(base, &p, v);
                } else {
                    v.insert(rel, Some(fs::read(&p).unwrap()));
                }
            }
        }
        let mut v = BTreeMap::new();
        walk(root, root, &mut v);
        v
    }

    fn set(root: &Path, p: &str, s: &[u8]) {
        let path = root.join(p);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, s).unwrap();
    }
    fn fixture(fail: Option<usize>) {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        for p in [
            "a.exe",
            "file_to_dir",
            "dir_to_file/sub/old.txt",
            "Uninstall.exe",
        ] {
            set(root, p, b"previous");
        }
        set(root, "prefs/config.txt", b"user settings");
        let before = tree(root);
        let mut work = Workspace::new(root).unwrap();
        let incoming = work.path.join("incoming");
        let mut rows = Vec::new();
        for p in [
            "a.exe",
            "file_to_dir/sub/new",
            "dir_to_file",
            "add/one",
            "Uninstall.exe",
        ] {
            set(&incoming, p, b"fresh");
            rows.push((p.into(), incoming.join(p)));
        }
        let mut calls = 0;
        let result = apply(
            root,
            &mut work,
            &["file_to_dir".into(), "dir_to_file/sub/old.txt".into()],
            &rows,
            |s, d| {
                let call = calls;
                calls += 1;
                if fail == Some(call) {
                    Err(err("forced write failure"))
                } else {
                    fs::rename(s, d)
                }
            },
        );
        drop(work);
        assert!(!root.join(STAGE).exists());
        if fail.is_some() {
            assert!(result.is_err());
            assert_eq!(before, tree(root));
        } else {
            result.unwrap();
            for (p, _) in rows {
                assert_eq!(fs::read(root.join(p)).unwrap(), b"fresh");
            }
            assert_eq!(
                fs::read(root.join("prefs/config.txt")).unwrap(),
                b"user settings"
            );
        }
    }

    #[test]
    fn restores_every_swap_failure_including_last_uninstaller() {
        for step in 0..5 {
            fixture(Some(step));
        }
        fixture(None);
    }

    #[test]
    fn refuses_shared_or_stale_workspace_without_clearing_it() {
        let tmp = tempfile::tempdir().unwrap();
        let ws = Workspace::new(tmp.path()).unwrap();
        set(&ws.path, "previous/config", b"precious");
        assert!(Workspace::new(tmp.path()).is_err());
        assert_eq!(
            fs::read(ws.path.join("previous/config")).unwrap(),
            b"precious"
        );
    }

    #[test]
    fn untracked_child_blocks_file_transition_without_data_loss() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        set(root, "sub/owned", b"old");
        set(root, "sub/unowned", b"user");
        let before = tree(root);
        let mut ws = Workspace::new(root).unwrap();
        set(&ws.path, "src", b"new");
        let src = ws.path.join("src");
        assert!(
            apply(
                root,
                &mut ws,
                &["sub/owned".into()],
                &[("sub".into(), src)],
                |s, d| fs::rename(s, d)
            )
            .is_err()
        );
        assert_eq!(before, tree(root));
    }

    #[test]
    fn preserves_recovery_bytes_if_rollback_is_blocked() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        set(root, "a", b"old");
        let mut ws = Workspace::new(root).unwrap();
        set(&ws.path, "src", b"new");
        let src = ws.path.join("src");
        let saved = ws.path.clone();
        let mut n = 0;
        let result = apply(
            root,
            &mut ws,
            &[],
            &[("a".into(), src.clone()), ("b".into(), src)],
            |s, d| {
                n += 1;
                if n == 1 {
                    fs::rename(s, d)
                } else {
                    fs::remove_file(root.join("a"))?;
                    fs::create_dir(root.join("a"))?;
                    fs::write(root.join("a/not-owned"), b"user")?;
                    Err(err("forced failure"))
                }
            },
        );
        assert!(result.unwrap_err().to_string().contains("recovery failed"));
        drop(ws);
        assert_eq!(fs::read(saved.join("previous/a")).unwrap(), b"old");
        assert_eq!(fs::read(root.join("a/not-owned")).unwrap(), b"user");
    }
}
