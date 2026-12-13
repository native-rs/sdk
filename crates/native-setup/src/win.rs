//! The few Windows calls the installer needs: registry, Start menu link, running processes.

use std::{
    ffi::OsStr,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
};
use windows::{
    Win32::{
        Foundation::{CloseHandle, HANDLE, HWND, LPARAM, WPARAM},
        Storage::EnhancedStorage::PKEY_AppUserModel_ID,
        System::Com::StructuredStorage::PROPVARIANT,
        System::{
            Com::{
                CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
                IPersistFile,
            },
            Diagnostics::ToolHelp::{
                CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
                TH32CS_SNAPPROCESS,
            },
            Registry::{
                HKEY_CURRENT_USER, REG_DWORD, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW,
                RegDeleteKeyW, RegDeleteTreeW, RegGetValueW, RegSetKeyValueW,
            },
            Threading::{
                GetCurrentProcessId, OpenProcess, PROCESS_NAME_WIN32,
                PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
                QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject,
            },
        },
        UI::Shell::PropertiesSystem::IPropertyStore,
        UI::{
            Shell::{IShellLinkW, ShellLink},
            WindowsAndMessaging::{EnumWindows, GetWindowThreadProcessId, PostMessageW, WM_CLOSE},
        },
    },
    core::{BOOL, Interface, PCWSTR, PWSTR},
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

struct Owned(HANDLE);
impl Drop for Owned {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

fn image(process: HANDLE) -> Option<PathBuf> {
    let mut buffer = vec![0u16; 32768];
    let mut len = buffer.len() as u32;
    unsafe {
        QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut len,
        )
    }
    .ok()?;
    Some(std::ffi::OsString::from_wide(&buffer[..len as usize]).into())
}

fn inside(path: &Path, folder: &Path) -> bool {
    let lower = |p: &Path| p.to_string_lossy().to_lowercase().replace('/', "\\");
    let (path, folder) = (lower(path), lower(folder));
    path.strip_prefix(folder.trim_end_matches('\\'))
        .is_some_and(|rest| rest.starts_with('\\'))
}

unsafe extern "system" fn close_window(window: HWND, pid: LPARAM) -> BOOL {
    let mut owner = 0u32;
    unsafe {
        GetWindowThreadProcessId(window, Some(&mut owner));
        if owner == pid.0 as u32 {
            let _ = PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }
    true.into()
}

/// Closes every program running from `folder`: asks its windows first, then ends the process.
/// Returns the programs that were running.
/// Closes the programs of `folder`. A `patient` application is never ended by force: the path
/// of the one that stayed open is the error.
pub fn close_programs(folder: &Path, patient: bool) -> Result<Vec<PathBuf>, PathBuf> {
    let mut closed = vec![];
    let Ok(snapshot) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else {
        return Ok(closed);
    };
    let snapshot = Owned(snapshot);
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    let mut running = vec![];
    let mut more = unsafe { Process32FirstW(snapshot.0, &mut entry) }.is_ok();
    while more {
        let pid = entry.th32ProcessID;
        if pid != unsafe { GetCurrentProcessId() }
            && let Ok(process) = unsafe {
                OpenProcess(
                    PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE | PROCESS_SYNCHRONIZE,
                    false,
                    pid,
                )
            }
        {
            let process = Owned(process);
            // The uninstaller in the folder waits for its temp copy, which is this process.
            if let Some(path) = image(process.0).filter(|p| {
                inside(p, folder)
                    && !p
                        .file_name()
                        .is_some_and(|name| name.eq_ignore_ascii_case(crate::install::UNINSTALLER))
            }) {
                let _ = unsafe { EnumWindows(Some(close_window), LPARAM(pid as isize)) };
                running.push((process, path));
            }
        }
        more = unsafe { Process32NextW(snapshot.0, &mut entry) }.is_ok();
    }
    for (process, path) in running {
        unsafe {
            if patient {
                // It is finishing work that cannot be resumed. Ending it would lose that work.
                if WaitForSingleObject(process.0, 60_000).0 != 0 {
                    return Err(path);
                }
            // A tray program without windows ignores WM_CLOSE, so do not wait long.
            } else if WaitForSingleObject(process.0, 4000).0 != 0 {
                let _ = TerminateProcess(process.0, 1);
                WaitForSingleObject(process.0, 3000);
            }
        }
        closed.push(path);
    }
    Ok(closed)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_programs_below_the_folder_match() {
        let folder = Path::new(r"C:\Users\a\AppData\Local\Programs\native\Run Preview");
        assert!(inside(
            Path::new(r"c:\users\A\appdata\local\programs\native\run preview\Run.exe"),
            folder
        ));
        assert!(!inside(
            Path::new(r"C:\Users\a\AppData\Local\Programs\native\Run Preview 2\Run.exe"),
            folder
        ));
        assert!(!inside(folder, folder));
    }
}
