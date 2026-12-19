use std::{borrow::Cow, fs, io, path::Path};
pub struct Package<'a> {
    root: Option<&'a Path>,
    meta: serde_json::Value,
}
impl<'a> Package<'a> {
    pub fn open(root: &'a Path) -> io::Result<Self> {
        let bytes = fs::read(root.join("manifest.json"))?;
        if let Some(name) = root.file_name().and_then(|s| s.to_str())
            && name.len() == 64
            && name != blake3::hash(&bytes).to_string()
        {
            return Err(io::Error::other("manifest hash mismatch"));
        }
        let meta: serde_json::Value = serde_json::from_slice(&bytes)?;
        if meta["format"] != 2 {
            return Err(io::Error::other("unsupported dictionary format"));
        }
        Ok(Self {
            root: Some(root),
            meta,
        })
    }
    pub(crate) fn bundled() -> io::Result<Self> {
        let meta: serde_json::Value =
            serde_json::from_slice(include_bytes!(concat!(env!("OUT_DIR"), "/manifest.json")))?;
        if meta["format"] != 2 {
            return Err(io::Error::other("unsupported dictionary format"));
        }
        Ok(Self { root: None, meta })
    }
    pub(crate) fn read(&self, name: &str) -> io::Result<Cow<'static, [u8]>> {
        let data = if let Some(root) = self.root {
            Cow::Owned(fs::read(root.join(name))?)
        } else {
            macro_rules! resource {
                ($file:literal) => {
                    Cow::Borrowed(&include_bytes!(concat!(env!("OUT_DIR"), "/", $file))[..])
                };
            }
            match name {
                "words.txt" => resource!("words.txt"),
                "forms.txt" => resource!("forms.txt"),
                "lex.fst" => resource!("lex.fst"),
                "search.bin" => resource!("search.bin"),
                "whitelist.txt" => resource!("whitelist.txt"),
                "autocorrect.txt" => resource!("autocorrect.txt"),
                _ => return Err(io::ErrorKind::NotFound.into()),
            }
        };
        if self.meta["files"][name] != blake3::hash(&data).to_string() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("dictionary checksum mismatch: {name}"),
            ));
        }
        Ok(data)
    }
}
pub(crate) fn pointer(root: &Path, name: &str) -> io::Result<std::path::PathBuf> {
    let id = fs::read_to_string(root.join(name))?;
    if id.len() != 64 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(io::Error::other("invalid package id"));
    }
    Ok(root.join(id))
}
pub fn active(root: &Path) -> io::Result<std::path::PathBuf> {
    match pointer(root, "current") {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(root.to_owned()),
        result => result,
    }
}
