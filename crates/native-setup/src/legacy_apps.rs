//! Historical Flow and Clip install authorizations. Do not infer identity from filenames.
use super::*;
use windows::{
    Win32::{
        Foundation::RPC_E_CHANGED_MODE,
        System::{
            Com::{
                CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
                CoUninitialize, IPersistFile, STGM_READ,
            },
            Registry::{KEY_READ, RegQueryInfoKeyW},
        },
        UI::Shell::{FOLDERID_SendTo, IShellLinkW, SLGP_RAWPATH, ShellLink},
    },
    core::Interface,
};

// Exact inventories from two independent installations per historical public EXE on Windows x64.
// Flow: https://github.com/native-rs/flow/actions/runs/50991702931
// Clip: https://github.com/native-rs/clip/actions/runs/50991925557
pub(super) const ROWS: &[Known] = &[
    Known {
        id: "native.flow",
        dir: "native/Flow Preview",
        exe: "Flow.exe",
        arp: "native.Flow.Preview_is1",
        display: "Flow Preview",
        from: "0.3.0",
        to: &["0.3.8"],
        register: &["--native-register"],
        unregister: &["--native-unregister"],
        files: &[
            (
                "Flow.exe",
                30051328,
                "885bd30f146af92b2051d03b8df925821fa9cb3167cdfa5fee21285c6fbae15b",
            ),
            (
                "gpui-apache.txt",
                10768,
                "752daf2fb234ca4a1fa372c073fe127f44b7b90fd2529ae44273a64f9d53da7a",
            ),
            (
                "Uninstall.exe",
                133622,
                "1d3190c7247e9b9452092583e1c1e8e6a98e38256b2688cd70df0a4a3135f5c4",
            ),
        ],
    },
    Known {
        id: "native.clip",
        dir: "native/Clip Preview",
        exe: "Buffer.exe",
        arp: "native.Clip.Preview_is1",
        display: "Clip Preview",
        from: "0.9.0",
        to: &["0.9.9", "0.9.10", "0.9.11", "0.9.12"],
        register: &["--native-register"],
        unregister: &["--native-unregister"],
        files: &[
            (
                "Buffer.exe",
                30808064,
                "2978a3cc14c0812c53bb604b2bf27735d4f24583fe619c4405a3949cb4cb4731",
            ),
            (
                "gpui-apache.txt",
                10768,
                "752daf2fb234ca4a1fa372c073fe127f44b7b90fd2529ae44273a64f9d53da7a",
            ),
            (
                "Uninstall.exe",
                123678,
                "8fd09dbfe1fed3728937a659c24da406638582b98be0ddea30c5be513ca0fd84",
            ),
        ],
    },
    Known {
        id: "native.clip",
        dir: "native/Clip Preview",
        exe: "Buffer.exe",
        arp: "native.Clip.Preview_is1",
        display: "Clip Preview",
        from: "0.9.1",
        to: &["0.9.9", "0.9.10", "0.9.11", "0.9.12"],
        register: &["--native-register"],
        unregister: &["--native-unregister"],
        files: &[
            (
                "Buffer.exe",
                16701440,
                "fbbd85d9092840a8fedf5fa43daa4f5e27ab29a1857945b6a6e4746e3d5685f9",
            ),
            (
                "gpui-apache.txt",
                10990,
                "79effc462cb6155d6582ad3da0a961ce15a6860a341fed8431e328f8deb90004",
            ),
            (
                "Uninstall.exe",
                54728,
                "b6f2bd68025f136b3073398e1a0caac7853232f9b0b0260e53d7d554e9f985cf",
            ),
        ],
    },
];

pub(super) fn only_audited_actions(legacy: &Known, manifest: &Manifest) -> bool {
    if legacy.id != "native.flow" {
        return manifest.keys.is_empty()
            && manifest.registry.is_empty()
            && manifest.links.is_empty()
            && manifest.obsolete.is_empty();
    }
    let expected = audited_flow_manifest();
    manifest.patient
        && manifest.keys == expected.keys
        && manifest.registry == expected.registry
        && manifest.links == expected.links
        && manifest.obsolete == expected.obsolete
}
fn audited_flow_manifest() -> Manifest {
    const ROOT: &str = r"Software\Classes\Directory\Background\shell\native.Flow.Preview";
    Manifest {
        keys: vec![ROOT.into()],
        links: vec![crate::Link {
            place: crate::Place::SendTo,
            name: "Flow Preview".into(),
            arguments: "--send-to".into(),
        }],
        obsolete: vec!["WebView2Loader.dll".into()],
        registry: vec![
            crate::Value {
                key: ROOT.into(),
                name: String::new(),
                value: "Вставить через Flow".into(),
            },
            crate::Value {
                key: ROOT.into(),
                name: "Icon".into(),
                value: r"{app}\Flow.exe".into(),
            },
            crate::Value {
                key: format!(r"{ROOT}\command"),
                name: String::new(),
                value: r#""{app}\Flow.exe" --paste-here "%V\.""#.into(),
            },
        ],
        patient: true,
        ..Manifest::default()
    }
}

// Keep modified or deleted optional shell routes out of the new uninstall receipt.
// Import already leaves shell integration alone on disk. A successful update is
// not an invitation to erase someone else's custom Send To target or menu later.
#[cfg(target_pointer_width = "64")]
pub(super) fn preserve_user_routes(known: &Known, dir: &Path, installed: &mut Manifest) {
    if known.id != "native.flow" {
        return;
    }
    debug_assert_eq!(known.from, "0.3.0");
    let exe = dir.join(known.exe);
    if !original_send_to(&exe).unwrap_or(false) {
        installed.links.clear();
    }
    if !original_menu(dir, &installed.registry).unwrap_or(false) {
        installed.registry.clear();
        installed.keys.clear();
    }
}

fn current_key(path: &str) -> io::Result<Key> {
    let path = wide(path);
    let mut h = HKEY::default();
    status(unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(path.as_ptr()),
            Some(REG_OPTION_OPEN_LINK.0),
            KEY_READ | KEY_WOW64_64KEY,
            &mut h,
        )
    })?;
    Ok(Key(h))
}
fn key_shape(k: &Key, children: u32, values: u32) -> io::Result<bool> {
    let mut child_count = 0;
    let mut value_count = 0;
    status(unsafe {
        RegQueryInfoKeyW(
            k.0,
            None,
            None,
            None,
            Some(&mut child_count),
            None,
            None,
            Some(&mut value_count),
            None,
            None,
            None,
            None,
        )
    })?;
    Ok(child_count == children && value_count == values)
}
fn original_menu(dir: &Path, rows: &[crate::Value]) -> io::Result<bool> {
    // Entire subtree is removed by uninstall. Verify child/value counts as well
    // as all three source values; unknown additions are NEVER owned by us.
    for (i, v) in rows.iter().enumerate() {
        let k = current_key(&v.key)?;
        if !key_shape(&k, if i < 2 { 1 } else { 0 }, if i < 2 { 2 } else { 1 })? {
            return Ok(false);
        }
        let expected = wide(v.value.replace("{app}", &dir.to_string_lossy()));
        if k.text(&v.name)?.as_deref() != Some(expected.as_slice()) {
            return Ok(false);
        }
    }
    Ok(rows.len() == 3)
}
fn original_send_to(exe: &Path) -> io::Result<bool> {
    let root = unsafe { SHGetKnownFolderPath(&FOLDERID_SendTo, KF_FLAG_DONT_VERIFY, None) }
        .map_err(io::Error::other)?;
    if root.0.is_null() {
        return Err(invalid());
    }
    let path = PathBuf::from(unsafe { OsString::from_wide(root.as_wide()) });
    unsafe { CoTaskMemFree(Some(root.0.cast())) };
    let _dirs = directory_chain(&path)?.ok_or_else(invalid)?;
    let link = path.join("Flow Preview.lnk");
    // Parse a plain, bounded local shortcut without invoking Resolve or its
    // target. A share that prohibits replacement covers this read.
    let f = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ.0)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(&link)?;
    let meta = f.metadata()?;
    if !meta.is_file()
        || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0
        || meta.len() > 64 * 1024
    {
        return Ok(false);
    }
    let initialized = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    if initialized.is_err() && initialized != RPC_E_CHANGED_MODE {
        return Ok(false);
    }
    struct ComGuard(bool);
    impl Drop for ComGuard {
        fn drop(&mut self) {
            if self.0 {
                unsafe { CoUninitialize() }
            }
        }
    }
    let _com = ComGuard(initialized.is_ok());
    let shell: IShellLinkW = unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) }
        .map_err(io::Error::other)?;
    let persist: IPersistFile = shell.cast().map_err(io::Error::other)?;
    let file = wide(link);
    unsafe { persist.Load(PCWSTR(file.as_ptr()), STGM_READ) }.map_err(io::Error::other)?;
    let mut target = vec![0u16; 32768];
    let mut args = [0u16; 1024];
    unsafe { shell.GetPath(&mut target, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32) }
        .map_err(io::Error::other)?;
    unsafe { shell.GetArguments(&mut args) }.map_err(io::Error::other)?;
    let tn = target.iter().position(|v| *v == 0).ok_or_else(invalid)?;
    let an = args.iter().position(|v| *v == 0).ok_or_else(invalid)?;
    let target = OsString::from_wide(&target[..tn]);
    let args = OsString::from_wide(&args[..an]);
    Ok(target == exe.as_os_str() && args == OsStr::new("--send-to"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn allowlist_keeps_only_the_three_sampled_versions_and_exact_controls() {
        assert_eq!(ROWS.len(), 3);
        assert!(
            ROWS.iter().all(
                |r| r.files.len() == 3 && r.files.iter().any(|(n, _, _)| *n == "Uninstall.exe")
            )
        );
        let flow = ROWS.iter().find(|r| r.id == "native.flow").unwrap();
        assert_eq!(flow.from, "0.3.0");
        assert_eq!(flow.to, &["0.3.8"]);
        let shape = audited_flow_manifest();
        assert!(only_audited_actions(flow, &shape));
        for mutate in [0, 1, 2, 3, 4, 5] {
            let mut s = shape.clone();
            match mutate {
                0 => s.registry[2].value.push_str(" changed"),
                1 => s.links[0].name.push('x'),
                2 => s.keys.clear(),
                3 => s.obsolete.push("other.txt".into()),
                4 => s.patient = false,
                _ => s.registry.reverse(),
            }
            assert!(!only_audited_actions(flow, &s));
        }
        let clip = ROWS
            .iter()
            .filter(|r| r.id == "native.clip")
            .collect::<Vec<_>>();
        assert_eq!(
            clip.iter().map(|r| r.from).collect::<Vec<_>>(),
            ["0.9.0", "0.9.1"]
        );
        assert!(
            clip.iter()
                .all(|r| r.to == ["0.9.9", "0.9.10", "0.9.11", "0.9.12"]
                    && only_audited_actions(r, &Manifest::default())
                    && !only_audited_actions(r, &shape))
        );
    }
}
