//! Cross-platform clipboard helper.

/// Attempt to copy text to the system clipboard.
/// Returns Ok(true) if succeeded, Ok(false) if clipboard is unavailable.
pub fn set_clipboard(text: &str) -> bool {
    #[cfg(target_os = "windows")]
    {
        return win32_set_clipboard(text);
    }

    #[cfg(not(target_os = "windows"))]
    {
        return linux_set_clipboard(text);
    }
}

#[cfg(target_os = "windows")]
fn win32_set_clipboard(text: &str) -> bool {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::GlobalUnlock;
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
    };
    use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GMEM_MOVEABLE};

    let wide: Vec<u16> = OsStr::new(text)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return false;
        }
        EmptyClipboard();

        let bytes_len = wide.len() * std::mem::size_of::<u16>();
        let handle = GlobalAlloc(GMEM_MOVEABLE, bytes_len);
        if handle.is_null() {
            CloseClipboard();
            return false;
        }

        let ptr = GlobalLock(handle) as *mut u16;
        if ptr.is_null() {
            CloseClipboard();
            return false;
        }

        std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
        GlobalUnlock(handle);

        const CF_UNICODETEXT: u32 = 13;
        SetClipboardData(CF_UNICODETEXT, handle);
        CloseClipboard();
        true
    }
}

#[cfg(not(target_os = "windows"))]
fn linux_set_clipboard(text: &str) -> bool {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let has_wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
    let has_x11 = std::env::var_os("DISPLAY").is_some();

    if !has_wayland && !has_x11 {
        return false;
    }

    if has_wayland {
        if let Ok(mut child) = Command::new("wl-copy")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(text.as_bytes());
            }
            return child.wait().is_ok();
        }
    }

    if has_x11 {
        if let Ok(mut child) = Command::new("xclip")
            .args(["-selection", "clipboard"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(text.as_bytes());
            }
            return true;
        }
    }

    false
}
