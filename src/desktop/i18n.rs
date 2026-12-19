use super::{
    catalog::{self, Catalog},
    *,
};
use std::{
    cell::Cell,
    collections::BTreeMap,
    io::Read,
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::Path,
    sync::OnceLock,
};
use windows_sys::Win32::{
    Globalization::{GetUserDefaultUILanguage, LCIDToLocaleName},
    Storage::FileSystem::{FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT},
};

const MAX_BYTES: u64 = 64 * 1024;
const MAX_LANGUAGES: usize = 32;
static LANGUAGES: OnceLock<Vec<Catalog>> = OnceLock::new();
thread_local! { static CURRENT: Cell<usize> = const { Cell::new(0) }; }

fn read_file(path: &Path, base: &Catalog) -> Option<Catalog> {
    let file = fs::File::options()
        .read(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
        .ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file()
        || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
        || meta.len() > MAX_BYTES
    {
        return None;
    }
    let mut text = String::new();
    if file.take(MAX_BYTES + 1).read_to_string(&mut text).ok()? as u64 > MAX_BYTES {
        return None;
    }
    let item = Catalog::parse(&text, path.file_stem()?.to_str()?).ok()?;
    item.check(base, false).ok()?;
    Some(item)
}

fn load(folder: Option<&Path>) -> Vec<Catalog> {
    let mut items = Vec::from(catalog::bundled().expect("validated by build.rs"));
    let Some(folder) = folder else { return items };
    if !folder
        .symlink_metadata()
        .is_ok_and(|m| m.is_dir() && m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0)
    {
        return items;
    }
    let Ok(entries) = folder.read_dir() else {
        return items;
    };
    let mut paths = BTreeMap::new();
    for entry in entries.flatten().take(512) {
        let path = entry.path();
        if !path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("toml"))
        {
            continue;
        }
        let Some(tag) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        if items.iter().any(|c| c.code.eq_ignore_ascii_case(tag)) {
            continue;
        }
        paths
            .entry(tag.to_ascii_lowercase())
            .and_modify(|v| *v = None)
            .or_insert(Some(path));
    }
    for path in paths.into_values().flatten().take(MAX_LANGUAGES) {
        if let Some(item) = read_file(&path, &items[1]) {
            items.push(item);
        }
    }
    items
}

fn languages() -> &'static [Catalog] {
    LANGUAGES.get_or_init(|| {
        let folder = std::env::current_exe()
            .ok()
            .and_then(|p| Some(p.parent()?.join("Languages")));
        load(folder.as_deref())
    })
}

fn windows_language() -> String {
    let mut buffer = [0u16; 85];
    let n = unsafe {
        LCIDToLocaleName(
            GetUserDefaultUILanguage() as u32,
            buffer.as_mut_ptr(),
            buffer.len() as i32,
            0,
        )
    };
    String::from_utf16_lossy(&buffer[..(n.max(1) - 1) as usize])
}

fn resolve(items: &[Catalog], choice: &str, system: &str) -> usize {
    let auto = choice == "auto";
    let wanted = if auto { system } else { choice };
    items
        .iter()
        .position(|c| c.code.eq_ignore_ascii_case(wanted))
        .unwrap_or_else(|| {
            if auto
                && wanted
                    .split('-')
                    .next()
                    .is_some_and(|s| s.eq_ignore_ascii_case("ru"))
            {
                0
            } else {
                1
            }
        })
}

pub(super) fn select(choice: &str) {
    CURRENT.set(resolve(languages(), choice, &windows_language()));
}

pub(super) fn tr(key: &'static str) -> &'static str {
    lookup(languages(), CURRENT.get(), key)
}

fn lookup<'a>(items: &'a [Catalog], index: usize, key: &'static str) -> &'a str {
    items[index]
        .strings
        .get(key)
        .or_else(|| items[1].strings.get(key))
        .map_or(key, String::as_str)
}

pub(super) fn choice(index: usize) -> Option<&'static str> {
    if index == 0 {
        Some("auto")
    } else {
        languages().get(index - 1).map(|c| c.code.as_str())
    }
}

pub(super) fn fill(h: HWND, code: &str) {
    unsafe {
        SendDlgItemMessageW(h, 128, CB_RESETCONTENT, 0, 0);
        let names =
            std::iter::once(tr("general.auto")).chain(languages().iter().map(|c| c.name.as_str()));
        for name in names {
            SendDlgItemMessageW(h, 128, CB_ADDSTRING, 0, wide(name).as_ptr() as isize);
        }
        let index = if code == "auto" {
            0
        } else if languages()[CURRENT.get()].code.eq_ignore_ascii_case(code) {
            CURRENT.get() + 1
        } else {
            SendDlgItemMessageW(
                h,
                128,
                CB_ADDSTRING,
                0,
                wide(tr("general.unavailable")).as_ptr() as isize,
            ) as usize
        };
        SendDlgItemMessageW(h, 128, CB_SETCURSEL, index, 0);
    }
}
pub(super) fn captions(h: HWND, dialog: u16) {
    let (title, labels): (&str, &[(i32, &str)]) = match dialog {
        102 => (
            "general.title",
            &[
                (220, "general.ai"),
                (221, "general.context"),
                (222, "general.retype"),
                (223, "general.undo"),
                (224, "general.dark"),
                (230, "general.switching"),
                (231, "general.correction"),
                (232, "general.learning"),
                (233, "general.controls"),
                (234, "general.interface"),
                (140, "general.enabled"),
                (138, "general.startup"),
                (120, "general.layout"),
                (147, "general.min_layout"),
                (121, "general.spelling"),
                (148, "general.min_spelling"),
                (134, "general.fallback"),
                (123, "general.case"),
                (124, "general.sentence"),
                (122, "general.spacing"),
                (125, "general.deep"),
                (126, "general.it"),
                (144, "general.beep"),
                (139, "general.sounds"),
                (136, "general.shortcut"),
                (141, "general.pause"),
                (135, "general.more"),
                (149, "general.devops"),
                (143, "general.profiles"),
                (160, "apps.description"),
                (166, "apps.all"),
                (162, "apps.choose"),
                (164, "buttons.add"),
                (165, "buttons.remove"),
                (170, "rules.filter"),
                (183, "rules.search"),
                (187, "rules.type"),
                (188, "rules.rule"),
                (189, "rules.where"),
                (173, "rules.word"),
                (175, "rules.replacement"),
                (179, "rules.program"),
                (177, "buttons.add"),
                (185, "buttons.save"),
                (178, "buttons.remove"),
                (186, "rules.reset"),
                (IDCANCEL, "buttons.close"),
                (127, "general.language"),
            ],
        ),
        103 => (
            "profiles.title",
            &[
                (208, "profiles.action"),
                (205, "profiles.backup_file"),
                (IDOK, "profiles.run"),
                (IDCANCEL, "buttons.cancel"),
            ],
        ),
        104 => (
            "sounds.title",
            &[
                (300, "sounds.enabled"),
                (308, "sounds.correction"),
                (303, "sounds.preview"),
                (309, "sounds.layout"),
                (304, "sounds.preview"),
                (310, "sounds.volume"),
                (IDOK, "buttons.ok"),
                (IDCANCEL, "buttons.cancel"),
            ],
        ),
        _ => return,
    };
    unsafe {
        SetWindowTextW(h, wide(tr(title)).as_ptr());
    }
    for &(id, key) in labels {
        let text = tr(key);
        if let Some(example) = match key {
            "general.layout" => Some("examples.layout"),
            "general.spelling" => Some("examples.spelling"),
            "general.case" => Some("examples.case"),
            "general.spacing" => Some("examples.spacing"),
            _ => None,
        } {
            label(h, id, &text.replace("{example}", tr(example)));
        } else {
            label(h, id, text);
        }
    }
}
