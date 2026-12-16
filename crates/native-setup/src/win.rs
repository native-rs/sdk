//! The few Windows calls the installer needs: registry and Start menu link.

use std::{ffi::OsStr, os::windows::ffi::OsStrExt, path::Path};
use windows::{
    Win32::{
        Storage::EnhancedStorage::PKEY_AppUserModel_ID,
        System::Com::StructuredStorage::PROPVARIANT,
        System::{
            Com::{
                CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
                IPersistFile,
            },
            Registry::{
                HKEY_CURRENT_USER, REG_DWORD, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW,
                RegDeleteKeyW, RegDeleteTreeW, RegGetValueW, RegSetKeyValueW,
            },
        },
        UI::Shell::PropertiesSystem::IPropertyStore,
        UI::Shell::{IShellLinkW, ShellLink},
    },
    core::{Interface, PCWSTR},
};

fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
    text.as_ref().encode_wide().chain([0]).collect()
}

fn uninstall_key(arp: &str) -> Vec<u16> {
    wide(format!(
        r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{arp}"
    ))
}

pub fn reg_set(arp: &str, name: &str, value: &str) -> bool {
    let data = wide(value);
    // Both strings end in NUL and `data` holds exactly the bytes passed as its size.
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            PCWSTR(uninstall_key(arp).as_ptr()),
            PCWSTR(wide(name).as_ptr()),
            REG_SZ.0,
            Some(data.as_ptr().cast()),
            (data.len() * 2) as u32,
        )
    }
    .is_ok()
}

pub fn reg_set_number(arp: &str, name: &str, value: u32) -> bool {
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            PCWSTR(uninstall_key(arp).as_ptr()),
            PCWSTR(wide(name).as_ptr()),
            REG_DWORD.0,
            Some(std::ptr::from_ref(&value).cast()),
            4,
        )
    }
    .is_ok()
}

pub fn reg_get(arp: &str, name: &str) -> Option<String> {
    let mut buffer = vec![0u16; 4096];
    let mut size = (buffer.len() * 2) as u32;
    // The buffer has room for `size` bytes.
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(uninstall_key(arp).as_ptr()),
            PCWSTR(wide(name).as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut size),
        )
    }
    .ok()
    .ok()?;
    let units = buffer.get(..(size as usize / 2))?;
    String::from_utf16(units.strip_suffix(&[0])?)
        .ok()
        .filter(|s| !s.is_empty())
}

pub fn reg_delete(arp: &str) {
    let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(uninstall_key(arp).as_ptr())) };
}

/// Writes a string value of the current user. An empty `name` is the default value of the key.
pub fn user_set(key: &str, name: &str, value: &str) -> bool {
    let data = wide(value);
    // Both strings end in NUL and `data` holds exactly the bytes passed as its size.
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            PCWSTR(wide(key).as_ptr()),
            PCWSTR(wide(name).as_ptr()),
            REG_SZ.0,
            Some(data.as_ptr().cast()),
            (data.len() * 2) as u32,
        )
    }
    .is_ok()
}

pub fn user_delete_value(key: &str, name: &str) {
    let _ = unsafe {
        RegDeleteKeyValueW(
            HKEY_CURRENT_USER,
            PCWSTR(wide(key).as_ptr()),
            PCWSTR(wide(name).as_ptr()),
        )
    };
}

/// Removes a key of the current user with everything below it.
pub fn user_delete_key(key: &str) {
    unsafe {
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(wide(key).as_ptr()));
        let _ = RegDeleteKeyW(HKEY_CURRENT_USER, PCWSTR(wide(key).as_ptr()));
    }
}

/// Creates or replaces a link to `target`.
pub fn shortcut(
    link: &Path,
    target: &Path,
    arguments: &str,
    aumid: &str,
) -> windows::core::Result<()> {
    unsafe {
        // Already initialised on this thread is fine.
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        shell.SetPath(PCWSTR(wide(target).as_ptr()))?;
        if !arguments.is_empty() {
            shell.SetArguments(PCWSTR(wide(arguments).as_ptr()))?;
        }
        if let Some(folder) = target.parent() {
            shell.SetWorkingDirectory(PCWSTR(wide(folder).as_ptr()))?;
        }
        if !aumid.is_empty() {
            let properties = shell.cast::<IPropertyStore>()?;
            properties.SetValue(&PKEY_AppUserModel_ID, &PROPVARIANT::from(aumid))?;
            properties.Commit()?;
        }
        shell
            .cast::<IPersistFile>()?
            .Save(PCWSTR(wide(link).as_ptr()), true)
    }
}
