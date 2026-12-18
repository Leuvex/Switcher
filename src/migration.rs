use crate::{rules::Rules, settings::Settings};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashMap},
    fs, io,
    path::Path,
};

const FILES: [&str; 3] = ["exceptions.txt", "blocked.txt", "autocorrect.txt"];
fn invalid(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg)
}
fn snapshot(source: &Path) -> io::Result<BTreeMap<&'static str, String>> {
    if !source.is_dir() {
        return Err(invalid("profile directory missing"));
    }
    let mut files = BTreeMap::new();
    for file in ARCHIVE_FILES {
        let path = source.join(file);
        let info = match fs::symlink_metadata(&path) {
            Ok(info) => info,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
        };
        if !info.is_file() || info.len() > LIMIT as u64 {
            return Err(invalid("invalid profile file or file larger than 16 MiB"));
        }
        files.insert(file, fs::read_to_string(path)?);
    }
    if files.is_empty() {
        return Err(invalid("no profile files"));
    }
    Ok(files)
}
const LIMIT: usize = 16 * 1024 * 1024;
pub const BACKUP_LIMIT: u64 = (6 * LIMIT + 65536) as u64;
const ARCHIVE_FILES: [&str; 6] = [
    "exceptions.txt",
    "blocked.txt",
    "autocorrect.txt",
    "settings.json",
    "preferences.json",
    "preview.json",
];
const MAGIC_V2: &[u8] = b"Switcher-Rust/profile/v2\0";
const MAGIC: &[u8] = b"Switcher-Rust/profile/v1\0";
pub fn archive(source: &Path, destination: &Path) -> io::Result<Vec<u8>> {
    let parent = destination
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    if parent.canonicalize()?.starts_with(source.canonicalize()?) {
        return Err(invalid("backup must be outside source"));
    }
    let files = snapshot(source)?;
    let mut bytes = MAGIC_V2.to_vec();
    for name in ARCHIVE_FILES {
        if let Some(data) = files.get(name) {
            bytes.extend((data.len() as u32).to_le_bytes());
            bytes.extend(data.as_bytes());
        } else {
            bytes.extend(u32::MAX.to_le_bytes());
        }
    }
    if snapshot(source)? != files {
        return Err(invalid("source changed during backup"));
    }
    Ok(bytes)
}
fn unpack(bytes: &[u8]) -> io::Result<BTreeMap<&'static str, String>> {
    let malformed = || invalid("invalid profile archive");
    let (mut input, count) = if let Some(rest) = bytes.strip_prefix(MAGIC_V2) {
        (rest, 6)
    } else {
        (bytes.strip_prefix(MAGIC).ok_or_else(malformed)?, 4)
    };
    let mut files = BTreeMap::new();
    for name in ARCHIVE_FILES.into_iter().take(count) {
        let len = u32::from_le_bytes(
            input
                .split_off(..4)
                .ok_or_else(malformed)?
                .try_into()
                .map_err(|_| malformed())?,
        );
        if len == u32::MAX {
            continue;
        }
        let len = len as usize;
        if len > LIMIT {
            return Err(malformed());
        }
        let data = input.split_off(..len).ok_or_else(malformed)?;
        files.insert(
            name,
            std::str::from_utf8(data)
                .map_err(|_| malformed())?
                .to_owned(),
        );
    }
    if !input.is_empty() || files.is_empty() {
        return Err(malformed());
    }
    Ok(files)
}
pub fn restore(bytes: &[u8], dest: &Path) -> io::Result<()> {
    let files = unpack(bytes)?;
    if dest.try_exists()? {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    let parent = dest
        .parent()
        .ok_or_else(|| invalid("missing restore parent"))?;
    let stage = parent.join(format!(".switcher-restore-{}", std::process::id()));
    fs::create_dir(&stage)?;
    let result = (|| {
        for (name, data) in &files {
            use std::io::Write;
            let mut file = fs::File::create_new(stage.join(name))?;
            file.write_all(data.as_bytes())?;
            file.sync_all()?;
        }
        if snapshot(&stage)? != files {
            return Err(invalid("restored profile mismatch"));
        }
        fs::rename(&stage, dest)
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(stage);
    }
    result
}
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Versions {
    active: String,
    previous: Option<String>,
}
fn version(root: &Path, id: &str) -> io::Result<BTreeMap<&'static str, String>> {
    if id.len() != 64 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(invalid("invalid profile version"));
    }
    let dir = root.join(id);
    if !fs::symlink_metadata(&dir)?.is_dir() {
        return Err(invalid("invalid profile directory"));
    }
    let files = snapshot(&dir)?;
    if fingerprint(&files) != id {
        return Err(invalid("profile contents changed"));
    }
    Ok(files)
}
fn versions(root: &Path) -> io::Result<Versions> {
    let file = root.join("switcher-profiles.json");
    let meta = fs::symlink_metadata(&file)?;
    if !meta.is_file() || meta.len() > 512 {
        return Err(invalid("invalid profile pointer"));
    }
    Ok(serde_json::from_slice(&fs::read(file)?)?)
}
fn update(
    root: &Path,
    select: impl FnOnce(Option<Versions>) -> io::Result<Versions>,
) -> io::Result<()> {
    let lock = root.join(".switcher-profiles.lock");
    let mut file = fs::File::create_new(&lock)?;
    let result = (|| {
        let old = match versions(root) {
            Ok(v) => Some(v),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(e),
        };
        let next = select(old)?;
        version(root, &next.active)?;
        serde_json::to_writer(&mut file, &next)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&lock, root.join("switcher-profiles.json"))
    })();
    if result.is_err() {
        let _ = fs::remove_file(lock);
    }
    result
}
pub fn rollback(root: &Path) -> io::Result<()> {
    update(root, |old| {
        let v = old.ok_or_else(|| invalid("profile store missing"))?;
        Ok(Versions {
            active: v.previous.ok_or_else(|| invalid("no previous profile"))?,
            previous: Some(v.active),
        })
    })
}
pub struct ProfileWatch {
    active: String,
    pending: Option<(Option<String>, std::time::Instant)>,
    warning: bool,
}
impl ProfileWatch {
    pub fn open(root: &Path) -> io::Result<(Self, Settings, Rules)> {
        let active = versions(root)?.active;
        let (settings, rules) = load_version(root, &active, "")?;
        Ok((
            Self {
                active,
                pending: None,
                warning: false,
            },
            settings,
            rules,
        ))
    }
    pub fn warning(&self) -> bool {
        self.warning
    }
    pub fn refresh(
        &mut self,
        root: &Path,
        now: std::time::Instant,
    ) -> Option<io::Result<(Settings, Rules)>> {
        let next = versions(root).ok().map(|v| v.active);
        if !self.warning && next.as_ref() == Some(&self.active) {
            self.pending = None;
            return None;
        }
        match &self.pending {
            Some((id, since)) if id == &next => {
                if now.saturating_duration_since(*since) < std::time::Duration::from_millis(400) {
                    return None;
                }
            }
            _ => {
                self.pending = Some((next, now));
                return None;
            }
        }
        self.pending = None;
        let result = next
            .ok_or_else(|| invalid("invalid profile pointer"))
            .and_then(|id| {
                let pair = load_version(root, &id, "")?;
                if versions(root)?.active != id {
                    return Err(invalid("profile changed during reload"));
                }
                self.active = id;
                Ok(pair)
            });
        self.warning = result.is_err();
        Some(result)
    }
}
pub fn load_active(root: &Path, app: &str) -> io::Result<(Settings, Rules)> {
    let v = versions(root)?;
    load_version(root, &v.active, app)
}
fn load_version(root: &Path, id: &str, app: &str) -> io::Result<(Settings, Rules)> {
    let files = version(root, id)?;
    let settings = Settings::parse(
        files
            .get("settings.json")
            .ok_or_else(|| invalid("missing settings"))?,
    )?;
    let mut rules = Rules::default();
    for file in FILES {
        if let Some(data) = files.get(file) {
            rules.parse(file, data, app)?
        }
    }
    Ok((settings, rules))
}
fn fingerprint(files: &BTreeMap<&'static str, String>) -> String {
    let mut hash = blake3::Hasher::new();
    for (name, data) in files {
        hash.update(name.as_bytes())
            .update(&(data.len() as u64).to_le_bytes())
            .update(data.as_bytes());
    }
    hash.finalize().to_string()
}
#[derive(Debug, PartialEq, serde::Serialize)]
pub struct Hotkey {
    pub vk: u8,
    pub modifiers: u8,
}
pub fn hotkey(text: &str) -> Option<Hotkey> {
    let mut modifiers = 0;
    let mut key = None;
    for raw in text.split('+').map(str::trim) {
        let name = raw.to_ascii_uppercase();
        let vk = match name.as_str() {
            "ALT" => {
                modifiers |= 1;
                continue;
            }
            "CTRL" | "CONTROL" => {
                modifiers |= 2;
                continue;
            }
            "SHIFT" => {
                modifiers |= 4;
                continue;
            }
            "WIN" => {
                modifiers |= 8;
                continue;
            }
            "PAUSE" => 0x13,
            "SCROLL" => 0x91,
            "APPS" => 0x5d,
            "INSERT" => 0x2d,
            "SPACE" => 0x20,
            "BACK" => 8,
            "TAB" => 9,
            "ENTER" | "RETURN" => 13,
            "ESCAPE" => 27,
            "END" => 35,
            "HOME" => 36,
            "LEFT" => 37,
            "UP" => 38,
            "RIGHT" => 39,
            "DOWN" => 40,
            "DELETE" => 46,
            _ => match name.as_bytes() {
                [c @ b'A'..=b'Z'] | [b'D', c @ b'0'..=b'9'] => *c,
                [b'F', ..] => {
                    0x6f + name[1..]
                        .parse::<u8>()
                        .ok()
                        .filter(|n| (1..=24).contains(n))?
                }
                _ => return None,
            },
        };
        if key.replace(vk).is_some() {
            return None;
        }
    }
    let vk = key?;
    if modifiers & 0xb == 0 && !matches!(vk, 0x13 | 0x91 | 0x5d | 0x2d | 0x70..=0x87) {
        return None;
    }
    Some(Hotkey { vk, modifiers })
}
pub struct Preview {
    original_id: String,
    files: BTreeMap<&'static str, String>,
    report: Value,
}
impl Preview {
    pub fn read(source: &Path) -> io::Result<Self> {
        let mut files = snapshot(source)?;
        if files.contains_key("preferences.json") || files.contains_key("preview.json") {
            return Err(invalid("use backup and restore for desktop settings"));
        }
        let original_id = fingerprint(&files);
        let mut settings =
            Settings::parse(files.get("settings.json").map_or("{}", String::as_str))?;
        let raw: Value = serde_json_lenient::from_str(
            files
                .get("settings.json")
                .map_or("{}", String::as_str)
                .trim_start_matches('\u{feff}'),
        )
        .map_err(|_| invalid("invalid source settings"))?;
        let defaults: Vec<_> = serde_json::to_value(&settings)?
            .as_object()
            .unwrap()
            .keys()
            .filter(|key| key.as_str() != "SettingsVersion" && raw.get(*key).is_none())
            .cloned()
            .collect();
        let original = settings.settings_version;
        settings.settings_version = 4;
        files.insert("settings.json", serde_json::to_string_pretty(&settings)?);
        let mut counts = BTreeMap::new();
        let mut entries = HashMap::new();
        let mut duplicates = 0;
        let mut conflicts = 0;
        for file in FILES {
            let Some(data) = files.get(file) else {
                continue;
            };
            Rules::default().parse(file, data, "")?;
            let mut n = 0;
            for row in data.trim_start_matches('\u{feff}').lines() {
                let line = row.trim();
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                let (body, app) = line.rsplit_once(" @").unwrap_or((line, ""));
                let (word, value) = body.split_once('=').unwrap_or((body, ""));
                let app = app.trim().to_lowercase();
                let key = (
                    file,
                    app.strip_suffix(".exe").unwrap_or(&app).to_owned(),
                    crate::norm(word.trim()),
                );
                if let Some(prev) = entries.insert(key, value.trim()) {
                    if prev == value.trim() || file == "exceptions.txt" {
                        duplicates += 1
                    } else if file == "autocorrect.txt" {
                        conflicts += 1
                    }
                }
                n += 1;
            }
            counts.insert(file, n);
        }
        Ok(Self {
            original_id,
            files,
            report: json!({
            "source_version":original,"target_version":4,"rules":counts,
            "duplicates":duplicates,"conflicts":conflicts,"logging":false,
            "logging_disabled":raw["LogActions"]==true,
            "defaults":defaults,"hotkey":hotkey(&settings.hotkey),
            "length_migrated":original<2 && raw["MinSpellFixLength"]==4
            }),
        })
    }
    fn unchanged(&self, source: &Path) -> io::Result<()> {
        if fingerprint(&snapshot(source)?) != self.original_id {
            return Err(invalid("source changed since preview"));
        }
        Ok(())
    }
    pub fn verify_archive(&self, bytes: &[u8]) -> io::Result<()> {
        if fingerprint(&unpack(bytes)?) != self.original_id {
            return Err(invalid("backup differs from preview"));
        }
        Ok(())
    }
    pub fn activate(&self, source: &Path, root: &Path) -> io::Result<()> {
        let root = root.canonicalize()?;
        if root.starts_with(source.canonicalize()?) {
            return Err(invalid("store must be outside source"));
        }
        update(&root, |old| {
            let id = fingerprint(&self.files);
            self.export(source, &root.join(&id))?;
            self.unchanged(source)?;
            if let Some(v) = old {
                if v.active == id {
                    return Ok(v);
                }
                version(&root, &v.active)?;
                Ok(Versions {
                    active: id,
                    previous: Some(v.active),
                })
            } else {
                Ok(Versions {
                    active: id,
                    previous: None,
                })
            }
        })
    }
    pub fn export(&self, source: &Path, dest: &Path) -> io::Result<()> {
        self.unchanged(source)?;
        if self.report["hotkey"].is_null() {
            return Err(invalid(
                "unsupported or unsafe hotkey; select a supported shortcut in the source copy",
            ));
        }
        if self.report["conflicts"] != 0 {
            return Err(invalid(
                "resolve conflicting autocorrections before importing",
            ));
        }
        let parent = dest
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."))
            .canonicalize()?;
        if parent.starts_with(source.canonicalize()?) {
            return Err(invalid("destination must be outside source"));
        }
        if dest.try_exists()? {
            if dest.is_dir() && snapshot(dest)? == self.files {
                return Ok(());
            }
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "destination exists with different contents",
            ));
        }
        let stage = parent.join(format!(".switcher-import-{}", std::process::id()));
        fs::create_dir(&stage)?;
        let result = (|| {
            for (name, data) in &self.files {
                fs::write(stage.join(name), data)?
            }
            if snapshot(&stage)? != self.files {
                return Err(invalid("profile validation failed"));
            }
            Settings::load(&stage)?;
            Rules::load(&stage, "")?;
            self.unchanged(source)?;
            fs::rename(&stage, dest)
        })();
        if result.is_err() {
            let _ = fs::remove_dir_all(stage);
        }
        result
    }
}
