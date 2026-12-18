use std::{io, mem::size_of, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE, HWND},
    Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation},
    System::Threading::{
        OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    },
    UI::WindowsAndMessaging::GetClassNameW,
};
pub(super) struct Owned(pub(super) HANDLE);
impl Drop for Owned {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
type Logon = (u32, i32);

#[derive(Clone, Copy)]
pub(super) enum Access {
    Standard,
    High(Logon),
}

fn access(token: HANDLE) -> Option<Access> {
    use windows_sys::Win32::Security::{
        IsWellKnownSid, TOKEN_MANDATORY_LABEL, TOKEN_STATISTICS, TokenIntegrityLevel,
        TokenStatistics, WinHighLabelSid,
    };
    #[repr(C)]
    #[derive(Default)]
    struct Label {
        header: TOKEN_MANDATORY_LABEL,
        sid: [u32; 17],
    }
    let mut elevation = TOKEN_ELEVATION::default();
    let mut written = 0;
    // The label SID points into the caller-owned buffer until the integrity check completes.
    unsafe {
        if GetTokenInformation(
            token,
            TokenElevation,
            (&raw mut elevation).cast(),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut written,
        ) == 0
        {
            return None;
        }
        if elevation.TokenIsElevated == 0 {
            return Some(Access::Standard);
        }
        let mut label = Label::default();
        if GetTokenInformation(
            token,
            TokenIntegrityLevel,
            (&raw mut label).cast(),
            size_of::<Label>() as u32,
            &mut written,
        ) == 0
            || IsWellKnownSid(label.header.Label.Sid, WinHighLabelSid) == 0
        {
            return None;
        }
        let mut stats = TOKEN_STATISTICS::default();
        if GetTokenInformation(
            token,
            TokenStatistics,
            (&raw mut stats).cast(),
            size_of::<TOKEN_STATISTICS>() as u32,
            &mut written,
        ) == 0
        {
            return None;
        }
        let id = stats.AuthenticationId;
        Some(Access::High((id.LowPart, id.HighPart)))
    }
}

pub(super) fn own_logon() -> Option<Logon> {
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let mut token = null_mut();
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
        return None;
    }
    let token = Owned(token);
    match access(token.0)? {
        Access::High(id) => Some(id),
        Access::Standard => None,
    }
}

fn permitted(rights: Option<Access>, own: Option<Logon>) -> bool {
    match rights {
        Some(Access::Standard) => true,
        Some(Access::High(id)) => own == Some(id),
        None => false,
    }
}

pub(super) fn allowed_app(pid: u32) -> Option<String> {
    let (name, rights) = process(pid);
    let name = name?;
    let grant = if matches!(rights, Some(Access::High(_))) {
        own_logon()
    } else {
        None
    };
    permitted(rights, grant).then_some(name)
}
pub(super) fn process(pid: u32) -> (Option<String>, Option<Access>) {
    // All writable buffers remain live through the synchronous Win32 calls.
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return (None, None);
        }
        let handle = Owned(h);
        let mut path = [0u16; 1024];
        let mut len = path.len() as u32;
        let name = (QueryFullProcessImageNameW(handle.0, 0, path.as_mut_ptr(), &mut len) != 0)
            .then(|| {
                let filename = path[..len as usize]
                    .rsplit(|&c| c == 92)
                    .next()
                    .unwrap_or_default();
                String::from_utf16_lossy(filename)
            });
        let mut token = null_mut();
        if OpenProcessToken(handle.0, TOKEN_QUERY, &mut token) == 0 {
            return (name, None);
        }
        let token = Owned(token);
        (name, access(token.0))
    }
}
pub(super) fn class(window: HWND) -> Option<String> {
    if window.is_null() {
        return None;
    }
    let mut buffer = [0u16; 256];
    let n = unsafe { GetClassNameW(window, buffer.as_mut_ptr(), buffer.len() as i32) };
    (n > 0).then(|| String::from_utf16_lossy(&buffer[..n as usize]))
}
pub(super) fn mutex_exists(name: &str) -> io::Result<bool> {
    use windows_sys::Win32::{
        Foundation::ERROR_FILE_NOT_FOUND,
        System::Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE},
    };
    let wide: Vec<_> = name.encode_utf16().chain([0]).collect();
    let handle = unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, wide.as_ptr()) };
    if !handle.is_null() {
        drop(Owned(handle));
        return Ok(true);
    }
    let error = io::Error::last_os_error();
    if error.raw_os_error() == Some(ERROR_FILE_NOT_FOUND as i32) {
        Ok(false)
    } else {
        Err(error)
    }
}
pub fn legacy_running() -> io::Result<bool> {
    mutex_exists(r"Local\Switcher_SingleInstance")
}

pub(super) fn parent_pipe() -> bool {
    use std::os::windows::{ffi::OsStrExt, io::AsRawHandle};
    use windows_sys::Win32::System::Pipes::GetNamedPipeServerProcessId;
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let mut pid = 0;
    // stdout is borrowed from the runtime. Only the process handle belongs to us.
    unsafe {
        if GetNamedPipeServerProcessId(io::stdout().as_raw_handle(), &mut pid) == 0 || pid == 0 {
            return false;
        }
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return false;
        }
        let handle = Owned(handle);
        let mut path = [0u16; 32768];
        let mut len = path.len() as u32;
        QueryFullProcessImageNameW(handle.0, 0, path.as_mut_ptr(), &mut len) != 0
            && exe
                .as_os_str()
                .encode_wide()
                .eq(path[..len as usize].iter().copied())
    }
}
