use super::*;
use switcher::migration::{self, Preview};

const OPERATIONS: [(&str, &str, &str); 6] = [
    ("profiles.backup", "profiles.settings", "profiles.new"),
    ("profiles.restore", "profiles.file", "profiles.restored"),
    ("profiles.import", "profiles.source", "profiles.converted"),
    ("profiles.activate", "profiles.source", "profiles.existing"),
    ("profiles.rollback", "profiles.store", ""),
    ("profiles.open", "profiles.store", ""),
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
        error(tr("profiles.failed"));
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
                for id in [
                    128, 140, 144, 145, 146, 163, 164, 165, 174, 176, 177, 178, 182,
                ] {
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
unsafe extern "system" fn dialog(h: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    std::panic::catch_unwind(|| {
        appearance::handle(h, msg, wp, lp).unwrap_or_else(|| dispatch(h, msg, wp))
    })
    .unwrap_or_else(|_| {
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
            i18n::captions(h, 103);
            for (name, _, _) in OPERATIONS {
                SendDlgItemMessageW(h, 200, CB_ADDSTRING, 0, wide(tr(name)).as_ptr() as isize);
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
            label(h, 201, tr(source));
            label(h, 203, tr(dest));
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
                    0 => tr("profiles.backup_hint"),
                    1 => tr("profiles.restore_hint"),
                    3 => tr("profiles.activate_hint"),
                    4 => tr("profiles.rollback_hint"),
                    5 => tr("profiles.open_hint"),
                    _ => tr("profiles.import_hint"),
                },
            );
        } else if id == IDOK {
            if index >= 3
                && MessageBoxW(
                    h,
                    wide(&format!("{}?", tr(OPERATIONS[index].0))).as_ptr(),
                    w!("Switcher"),
                    MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION,
                ) != IDYES
            {
                return 1;
            }
            match apply(h, index) {
                Ok(()) => {
                    MessageBoxW(h, wide(tr("profiles.done")).as_ptr(), w!("Switcher"), MB_OK);
                    EndDialog(h, 1);
                }
                Err(err) => label(
                    h,
                    207,
                    match err.kind() {
                        io::ErrorKind::AlreadyExists => tr("profiles.exists"),
                        io::ErrorKind::InvalidInput => tr("profiles.path"),
                        io::ErrorKind::PermissionDenied => tr("profiles.access"),
                        _ => tr("profiles.invalid"),
                    },
                ),
            }
        } else {
            return 0;
        }
    }
    1
}
