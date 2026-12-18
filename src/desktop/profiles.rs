use super::*;
use switcher::migration::{self, Preview};

const OPERATIONS: [(&str, &str, &str); 6] = [
    (
        "Создать резервную копию",
        "Папка настроек",
        "Новый файл .swbackup",
    ),
    (
        "Восстановить копию",
        "Файл .swbackup",
        "Новая папка для восстановленных файлов",
    ),
    (
        "Импортировать профиль Switcher",
        "Папка исходного профиля",
        "Новая папка для преобразованного профиля",
    ),
    (
        "Добавить версию и активировать",
        "Папка исходного профиля",
        "Существующая папка хранилища",
    ),
    ("Вернуть предыдущую версию", "Папка хранилища", ""),
    ("Открыть профиль до выхода", "Папка хранилища", ""),
];

pub(super) fn show(owner: HWND) {
    // The modal dialog runs on the owner thread without borrowing STATE across messages.
    let result = unsafe {
        DialogBoxParamW(
            GetModuleHandleW(null_mut()),
            103usize as _,
            owner,
            Some(dialog),
            0,
        )
    };
    if result == -1 {
        error("Не удалось открыть управление профилями.");
    }
}
fn select(h: HWND) -> Option<usize> {
    let index = unsafe { SendDlgItemMessageW(h, 200, CB_GETCURSEL, 0, 0) } as usize;
    OPERATIONS.get(index).map(|_| index)
}
fn path(h: HWND, id: i32) -> io::Result<PathBuf> {
    let text = value(h, id);
    let path = PathBuf::from(text.trim());
    if !path.is_absolute() || text.encode_utf16().count() >= 4095 {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    Ok(path)
}
fn apply(h: HWND, index: usize) -> io::Result<()> {
    let source = path(h, 202)?;
    let destination = || path(h, 204);
    match index {
        0 => backup::backup(&source, &destination()?),
        1 => backup::recover(&source, &destination()?),
        2 => Preview::read(&source)?.export(&source, &destination()?),
        3 => backup::migrate(
            &Preview::read(&source)?,
            &source,
            &destination()?,
            &path(h, 206)?,
        ),
        4 => migration::rollback(&source),
        5 => {
            let (observer, settings, rules) = migration::ProfileWatch::open(&source)?;
            STATE.with_borrow_mut(|state| {
                let state = state.as_mut().ok_or(io::ErrorKind::NotConnected)?;
                state.path = source;
                state.profile = Some(observer);
                state.prefs = None;
                state.watch = None;
                state.options = flags(&settings);
                state.enabled = settings.enabled;
                state.shared.set_profile(settings, rules);
                let owner = unsafe { GetParent(h) };
                for id in [140, 144, 145, 146, 163, 164, 165, 174, 176, 177, 178, 182] {
                    unsafe {
                        EnableWindow(GetDlgItem(owner, id), 0);
                    }
                }
                state.page(owner, 0);
                for id in [161, 172] {
                    unsafe {
                        SendDlgItemMessageW(owner, id, LB_RESETCONTENT, 0, 0);
                    }
                }
                state.sync(owner);
                Ok(())
            })
        }
        _ => Err(io::ErrorKind::InvalidInput.into()),
    }
}
unsafe extern "system" fn dialog(h: HWND, msg: u32, wp: usize, _: isize) -> isize {
    std::panic::catch_unwind(|| dispatch(h, msg, wp)).unwrap_or_else(|_| {
        unsafe {
            EndDialog(h, -1);
        }
        1
    })
}
fn dispatch(h: HWND, msg: u32, wp: usize) -> isize {
    let id = (wp & 0xffff) as i32;
    // The controls are owned by this dialog. CB_ADDSTRING copies the temporary UTF-16 text.
    unsafe {
        if msg == WM_INITDIALOG {
            for (name, _, _) in OPERATIONS {
                SendDlgItemMessageW(h, 200, CB_ADDSTRING, 0, wide(name).as_ptr() as isize);
            }
            SendDlgItemMessageW(h, 200, CB_SETCURSEL, 0, 0);
            for field in [202, 204, 206] {
                SendDlgItemMessageW(h, field, EM_SETLIMITTEXT, 4094, 0);
            }
            if let Ok(dir) = settings_dir() {
                label(h, 202, &dir.to_string_lossy());
            }
        } else if msg == WM_CLOSE || (msg == WM_COMMAND && id == IDCANCEL) {
            EndDialog(h, 0);
            return 1;
        } else if msg != WM_COMMAND {
            return 0;
        }
        let Some(index) = select(h) else { return 0 };
        if msg == WM_INITDIALOG || (id == 200 && wp >> 16 == CBN_SELCHANGE as usize) {
            let (_, source, dest) = OPERATIONS[index];
            label(h, 201, source);
            label(h, 203, dest);
            if msg != WM_INITDIALOG {
                for field in [202, 204, 206] {
                    label(h, field, "");
                }
            }
            for field in 203..=206 {
                ShowWindow(
                    GetDlgItem(h, field),
                    if (field < 205 && !dest.is_empty()) || index == 3 {
                        SW_SHOWNA
                    } else {
                        SW_HIDE
                    },
                );
            }
            label(
                h,
                207,
                match index {
                    0 => {
                        "Копию можно открыть только в этой учётной записи Windows. Сохраните её вне папки настроек."
                    }
                    1 => {
                        "Файлы будут извлечены отдельно. Текущие настройки останутся без изменений."
                    }
                    3 => {
                        "Перед активацией создаётся копия исходного профиля. Укажите файл вне хранилища и исходной папки."
                    }
                    4 => "Будут поменяны местами текущая и предыдущая версии в хранилище.",
                    5 => {
                        "Правила начнут действовать сразу. Для возврата к своим настройкам перезапустите Switcher."
                    }
                    _ => {
                        "Используйте папку с settings.json или файлами правил. Исходные файлы сохранятся."
                    }
                },
            );
        } else if id == IDOK {
            if index >= 3
                && MessageBoxW(
                    h,
                    wide(&format!("{}?", OPERATIONS[index].0)).as_ptr(),
                    w!("Switcher"),
                    MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION,
                ) != IDYES
            {
                return 1;
            }
            match apply(h, index) {
                Ok(()) => {
                    MessageBoxW(h, w!("Операция выполнена."), w!("Switcher"), MB_OK);
                    EndDialog(h, 1);
                }
                Err(err) => label(
                    h,
                    207,
                    match err.kind() {
                        io::ErrorKind::AlreadyExists => {
                            "Файл или папка уже существует. Укажите новое имя."
                        }
                        io::ErrorKind::InvalidInput => "Укажите полные пути в каждом поле.",
                        io::ErrorKind::PermissionDenied => "Нет доступа к файлу или папке.",
                        _ => {
                            "Не удалось выполнить операцию. Проверьте пути, формат и целостность профиля."
                        }
                    },
                ),
            }
        } else {
            return 0;
        }
    }
    1
}
