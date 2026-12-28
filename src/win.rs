use crate::config::Config;
use std::{
    env, io,
    ptr::{null, null_mut},
};
use windows_sys::{
    Win32::{
        Foundation::{CloseHandle, ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, HWND},
        Globalization::GetUserDefaultUILanguage,
        System::{
            Registry::*,
            Threading::{
                OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
            },
        },
        UI::WindowsAndMessaging::*,
    },
    core::{PCWSTR, w},
};

pub fn tr(en: &'static str, zh: &'static str) -> &'static str {
    if unsafe { GetUserDefaultUILanguage() } & 0x3ff == 4 {
        zh
    } else {
        en
    }
}

fn dialog(text: &str, flags: u32) -> i32 {
    let wide: Vec<_> = text.encode_utf16().chain([0]).collect();
    unsafe {
        MessageBoxW(
            null_mut(),
            wide.as_ptr(),
            w!("WinRust • Win+Tab"),
            flags | MB_SETFOREGROUND,
        )
    }
}

pub fn confirm(text: &str) -> bool {
    dialog(text, MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION) == IDYES
}

pub fn message(text: &str, error: bool) {
    dialog(
        text,
        MB_OK
            | if error {
                MB_ICONERROR
            } else {
                MB_ICONINFORMATION
            },
    );
}

fn pid(window: HWND) -> u32 {
    let mut id = 0;
    unsafe { GetWindowThreadProcessId(window, &mut id) };
    id
}

// WinRust topbar can own a second window named Shell_TrayWnd.
pub fn explorer_ready() -> bool {
    let shell = unsafe { GetShellWindow() };
    if shell.is_null() {
        return false;
    }
    let id = pid(shell);
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id) };
    if process.is_null() {
        return false;
    }
    let mut buf = [0u16; 32768];
    let mut len = buf.len() as u32;
    let ok = unsafe { QueryFullProcessImageNameW(process, 0, buf.as_mut_ptr(), &mut len) };
    unsafe { CloseHandle(process) };
    let Ok(root) = env::var("SystemRoot") else {
        return false;
    };
    if ok == 0
        || !String::from_utf16_lossy(&buf[..len as usize])
            .eq_ignore_ascii_case(&format!(r"{root}\explorer.exe"))
    {
        return false;
    }
    let mut tray = null_mut();
    for _ in 0..64 {
        tray = unsafe { FindWindowExW(null_mut(), tray, w!("Shell_TrayWnd"), null()) };
        if tray.is_null() {
            break;
        }
        if pid(tray) == id {
            return true;
        }
    }
    false
}

const REPLACE: PCWSTR = w!("ReplaceExplorer");
const NATIVE: PCWSTR = w!("NativeDesktop");

#[cfg(not(test))]
fn key_path() -> Vec<u16> {
    r"Software\rs-shell".encode_utf16().chain([0]).collect()
}

#[cfg(test)]
fn key_path() -> Vec<u16> {
    format!(r"Software\WinRust-WinTab-Test-{}", std::process::id())
        .encode_utf16()
        .chain([0])
        .collect()
}

fn check(code: u32) -> io::Result<()> {
    if code == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(code as i32))
    }
}

fn get(name: PCWSTR) -> io::Result<Option<u32>> {
    let mut value = 0u32;
    let mut size = size_of_val(&value) as u32;
    let code = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key_path().as_ptr(),
            name,
            RRF_RT_REG_DWORD,
            null_mut(),
            (&raw mut value).cast(),
            &mut size,
        )
    };
    if code == ERROR_FILE_NOT_FOUND {
        return Ok(None);
    }
    check(code)?;
    if size != size_of_val(&value) as u32 {
        return Err(io::Error::other("Invalid rs-shell DWORD size"));
    }
    Ok(Some(value))
}

pub fn read() -> io::Result<Config> {
    Ok(Config {
        replace: get(REPLACE)?,
        native: get(NATIVE)?,
    })
}

fn set(key: HKEY, name: PCWSTR, value: Option<u32>) -> io::Result<()> {
    if let Some(n) = value {
        check(unsafe { RegSetValueExW(key, name, 0, REG_DWORD, n.to_le_bytes().as_ptr(), 4) })
    } else {
        match unsafe { RegDeleteValueW(key, name) } {
            ERROR_FILE_NOT_FOUND => Ok(()),
            code => check(code),
        }
    }
}

pub fn apply(before: Config, after: Config) -> io::Result<()> {
    if before == after {
        return Ok(());
    }
    let mut key = null_mut();
    check(unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            key_path().as_ptr(),
            0,
            null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            null(),
            &mut key,
            null_mut(),
        )
    })?;
    let result = (|| {
        if before.replace != after.replace {
            set(key, REPLACE, after.replace)?;
        }
        if before.native != after.native
            && let Err(e) = set(key, NATIVE, after.native)
        {
            if before.replace != after.replace {
                set(key, REPLACE, before.replace)?;
            }
            return Err(e);
        }
        Ok(())
    })();
    unsafe { RegCloseKey(key) };
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Change, change, files::Paths};

    #[test]
    fn registry_round_trip_under_a_disposable_key() -> io::Result<()> {
        let dir = env::temp_dir().join(format!("wintab-reg-{}", std::process::id()));
        std::fs::create_dir(&dir)?;
        let paths = Paths::at(&dir, &dir);
        std::fs::create_dir_all(paths.state.parent().unwrap())?;
        let initial = read()?;
        assert_eq!(
            initial,
            Config {
                replace: None,
                native: None
            }
        );
        change(&paths, Change::Native)?;
        assert_eq!(
            read()?,
            Config {
                replace: Some(0),
                native: Some(1)
            }
        );
        let reset = Config {
            replace: Some(1),
            native: Some(1),
        };
        apply(read()?, reset)?;
        change(&paths, Change::Ensure)?;
        assert_eq!(read()?.replace, Some(0));
        change(&paths, Change::Grid)?;
        change(&paths, Change::Ensure)?;
        assert_eq!(
            read()?,
            Config {
                replace: Some(1),
                native: None
            }
        );
        change(&paths, Change::Restore)?;
        assert_eq!(read()?, initial);
        assert!(!paths.state.try_exists()?);
        check(unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, key_path().as_ptr()) })?;
        std::fs::remove_dir_all(dir)
    }
}
