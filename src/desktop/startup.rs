use super::*;
use std::{
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::Path,
};
use windows::{
    Win32::{
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
            CoUninitialize, IPersistFile, STGM_READ,
        },
        UI::Shell::{IShellLinkW, ShellLink},
    },
    core::{Interface, PCWSTR},
};

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}

fn from_wide(data: &[u16]) -> PathBuf {
    std::ffi::OsString::from_wide(&data[..data.iter().position(|c| *c == 0).unwrap_or(data.len())])
        .into()
}

pub(super) fn shortcut() -> io::Result<PathBuf> {
    let mut path = [0u16; 260];
    if unsafe {
        SHGetFolderPathW(
            null_mut(),
            CSIDL_STARTUP as i32,
            null_mut(),
            0,
            path.as_mut_ptr(),
        )
    } != 0
        || path[0] == 0
    {
        return Err(io::Error::other("Startup folder unavailable"));
    }
    Ok(from_wide(&path).join("Switcher.lnk"))
}

fn with_link<T>(f: impl FnOnce(IShellLinkW, IPersistFile) -> io::Result<T>) -> io::Result<T> {
    // Balance S_OK and S_FALSE, and drop the shell interfaces before leaving the apartment.
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(io::Error::other)?;
        let _apartment = Apartment;
        let link: IShellLinkW =
            CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(io::Error::other)?;
        let file = link.cast().map_err(io::Error::other)?;
        f(link, file)
    }
}

fn path_arg(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain([0]).collect()
}

fn state(path: &Path, exe: &Path) -> io::Result<bool> {
    if !path.try_exists()? {
        return Ok(false);
    }
    if !fs::symlink_metadata(path)?.is_file() {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    with_link(|link, file| unsafe {
        file.Load(PCWSTR(path_arg(path).as_ptr()), STGM_READ)
            .map_err(io::Error::other)?;
        let mut target = vec![0; 32768];
        let mut args = vec![0; 32768];
        link.GetPath(&mut target, null_mut(), 0)
            .map_err(io::Error::other)?;
        link.GetArguments(&mut args).map_err(io::Error::other)?;
        if args[0] != 0 || from_wide(&target).canonicalize()? != exe.canonicalize()? {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        Ok(true)
    })
}

fn toggle(path: &Path, exe: &Path) -> io::Result<bool> {
    if state(path, exe)? {
        fs::remove_file(path)?;
        return Ok(false);
    }
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let dir = exe.parent().ok_or(io::ErrorKind::InvalidInput)?;
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)?;
    let result = with_link(|link, file| unsafe {
        link.SetPath(PCWSTR(path_arg(exe).as_ptr()))
            .map_err(io::Error::other)?;
        link.SetWorkingDirectory(PCWSTR(path_arg(dir).as_ptr()))
            .map_err(io::Error::other)?;
        file.Save(PCWSTR(path_arg(&tmp).as_ptr()), false)
            .map_err(io::Error::other)
    })
    .and_then(|_| fs::hard_link(&tmp, path));
    let _ = fs::remove_file(tmp);
    result?;
    state(path, exe)
}

pub(super) fn current() -> io::Result<bool> {
    state(&shortcut()?, &std::env::current_exe()?)
}
pub(super) fn change() -> io::Result<bool> {
    toggle(&shortcut()?, &std::env::current_exe()?)
}
