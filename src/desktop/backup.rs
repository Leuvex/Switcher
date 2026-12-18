use std::{
    fs,
    io::{self, Read, Write},
    path::Path,
    ptr::{null, null_mut},
};
use switcher::migration::{BACKUP_LIMIT, archive, restore};
use windows_sys::Win32::{Foundation::LocalFree, Security::Cryptography::*};

const MAGIC: &[u8] = b"SWBACKUP2\0";
fn dpapi(data: &mut [u8], encrypt: bool) -> io::Result<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: data
            .len()
            .try_into()
            .map_err(|_| io::ErrorKind::InvalidData)?,
        pbData: data.as_mut_ptr(),
    };
    let mut tag = *b"Switcher-Rust/profile/v1";
    let entropy = CRYPT_INTEGER_BLOB {
        cbData: tag.len() as u32,
        pbData: tag.as_mut_ptr(),
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    // DPAPI allocates the result with LocalAlloc. Both input buffers live until the call returns.
    unsafe {
        let ok = if encrypt {
            CryptProtectData(
                &input,
                null(),
                &entropy,
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        } else {
            CryptUnprotectData(
                &input,
                null_mut(),
                &entropy,
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        if output.pbData.is_null() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let result = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        LocalFree(output.pbData.cast());
        Ok(result)
    }
}
pub fn backup(source: &Path, dest: &Path) -> io::Result<()> {
    let mut original = archive(source, dest)?;
    let mut sealed = dpapi(&mut original, true)?;
    if dpapi(&mut sealed, false)? != original {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut file = fs::File::create_new(dest)?;
    let result = (|| {
        file.write_all(MAGIC)?;
        file.write_all(blake3::hash(&sealed).as_bytes())?;
        file.write_all(&sealed)?;
        file.sync_all()
    })();
    drop(file);
    if result.is_err() {
        let _ = fs::remove_file(dest);
    }
    result
}
fn read_backup(source: &Path) -> io::Result<Vec<u8>> {
    let mut data = Vec::new();
    fs::File::open(source)?
        .take(BACKUP_LIMIT + 1)
        .read_to_end(&mut data)?;
    if data.len() as u64 > BACKUP_LIMIT || data.is_empty() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    if data.starts_with(MAGIC) {
        let payload = &mut data[MAGIC.len()..];
        let (digest, sealed) = payload
            .split_at_mut_checked(32)
            .ok_or(io::ErrorKind::InvalidData)?;
        if digest != blake3::hash(sealed).as_bytes() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        dpapi(sealed, false)
    } else {
        let plain = dpapi(&mut data, false)?;
        if !plain.starts_with(b"Switcher-Rust/profile/v1\0") {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(plain)
    }
}
pub fn recover(source: &Path, dest: &Path) -> io::Result<()> {
    restore(&read_backup(source)?, dest)
}
pub fn migrate(
    preview: &switcher::migration::Preview,
    source: &Path,
    store: &Path,
    file: &Path,
) -> io::Result<()> {
    let parent = file
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .canonicalize()?;
    let root = store.canonicalize()?;
    if !root.is_dir() || parent.starts_with(&root) || root.starts_with(source.canonicalize()?) {
        return Err(io::Error::other(
            "use separate source, store and backup paths",
        ));
    }
    backup(source, file)?;
    preview.verify_archive(&read_backup(file)?)?;
    preview.activate(source, &root)
}
