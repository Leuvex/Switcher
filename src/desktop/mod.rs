use watch::Options;
mod backup;
mod hotkey;
mod learning;
mod preferences;
mod profiles;
mod sound;
mod startup;
mod system;
mod watch;
use std::{
    cell::RefCell,
    fs, io,
    path::PathBuf,
    ptr::null_mut,
    time::{Duration, Instant},
};
use switcher::engine::Engine;
use windows_sys::{
    Win32::{
        Foundation::*,
        System::{
            LibraryLoader::GetModuleHandleW, SystemInformation::GetLocalTime,
            Threading::CreateMutexW,
        },
        UI::{
            Controls::*,
            HiDpi::*,
            Input::KeyboardAndMouse::{EnableWindow, SetFocus},
            Shell::*,
            WindowsAndMessaging::*,
        },
    },
    core::w,
};

const TRAY: u32 = WM_APP + 1;
const OPEN: i32 = 132;
const PAUSE: i32 = 130;
const EXIT: i32 = 131;
const HOUR: i32 = 133;
const TITLE: &str = "Switcher — настройки";
const PROGRAM_DIR: i32 = 191;
const SETTINGS_DIR: i32 = 192;
const RESTART: i32 = 193;
const WATCH: usize = 4;
struct SharedEngine {
    rejected: std::sync::Mutex<Option<(String, String)>>,
    sounds: std::sync::Mutex<sound::Options>,
    engine: std::sync::Mutex<Engine>,
}
impl SharedEngine {
    fn current(&self) -> std::sync::MutexGuard<'_, Engine> {
        self.engine.lock().expect("engine lock poisoned")
    }
    fn set_profile(&self, settings: switcher::settings::Settings, rules: switcher::rules::Rules) {
        let mut engine = self.current();
        engine.settings = settings;
        engine.personal = rules;
        engine.deep = false;
    }
}
struct State {
    rejections: preferences::Rejections,
    binding: hotkey::Binding,
    builtins: std::cell::OnceCell<Vec<(String, String)>>,
    prefs: Option<preferences::Preferences>,
    system: Option<system::Session>,
    conflict: Option<&'static str>,
    suspended: bool,
    profile: Option<switcher::migration::ProfileWatch>,
    shared: std::sync::Arc<SharedEngine>,
    watch: Option<watch::Watch>,
    enabled: bool,
    options: Options,
    previous: bool,
    path: PathBuf,
    until: Option<Instant>,
    clock: String,
    installed: bool,
    restart: u32,
}
thread_local! {static STATE:RefCell<Option<State>>=const{RefCell::new(None)};}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn label(hwnd: HWND, id: i32, s: &str) {
    unsafe {
        SetDlgItemTextW(hwnd, id, wide(s).as_ptr());
    }
}
fn value(hwnd: HWND, id: i32) -> String {
    let mut text = [0u16; 4096];
    let len = unsafe { GetDlgItemTextW(hwnd, id, text.as_mut_ptr(), text.len() as i32) };
    String::from_utf16_lossy(&text[..len as usize])
}
fn show(hwnd: HWND) {
    unsafe {
        ShowWindow(hwnd, SW_RESTORE);
        SetForegroundWindow(hwnd);
        SetFocus(GetDlgItem(hwnd, 150));
    }
}
fn error(s: &str) {
    unsafe {
        MessageBoxW(null_mut(), wide(s).as_ptr(), w!("Switcher"), MB_ICONERROR);
    }
}
fn flags(s: &switcher::settings::Settings) -> Options {
    [
        s.auto_switch_layout,
        s.auto_fix_spelling,
        s.fix_spaces,
        s.fix_case,
        s.capitalize_sentences,
        false,
        false,
    ]
    .into()
}
fn set_flags(engine: &mut Engine, values: Options) {
    let s = &mut engine.settings;
    [
        s.auto_switch_layout,
        s.auto_fix_spelling,
        s.fix_spaces,
        s.fix_case,
        s.capitalize_sentences,
        engine.deep,
        _,
    ] = values.controls();
    engine.personal.keep.clear();
    if values.it {
        engine.personal.add_it();
    }
}
fn icon(hwnd: HWND, cmd: u32, tip: &str, paused: bool) -> bool {
    let resource = if paused { 202usize } else { 201usize };
    let image = unsafe { LoadIconW(GetModuleHandleW(null_mut()), resource as _) };
    if cmd != NIM_DELETE {
        unsafe {
            SendMessageW(hwnd, WM_SETICON, ICON_SMALL as usize, image as isize);
            SendMessageW(hwnd, WM_SETICON, ICON_BIG as usize, image as isize);
        }
    }
    // NOTIFYICONDATAW is packed on x86, so populate the UTF-16 buffer before moving it.
    let mut tooltip = [0u16; 128];
    for (dest, c) in tooltip[..127].iter_mut().zip(tip.encode_utf16()) {
        *dest = c;
    }
    let item = NOTIFYICONDATAW {
        szTip: tooltip,
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: TRAY,
        hIcon: image,
        ..Default::default()
    };
    unsafe { Shell_NotifyIconW(cmd, &item) != 0 }
}
fn conflict_message(running: Option<bool>) -> Option<&'static str> {
    match running {
        Some(false) => None,
        Some(true) => Some("Исправления приостановлены. Закройте другую версию Switcher."),
        None => Some(
            "Исправления приостановлены. Не удалось проверить, запущена ли другая версия Switcher.",
        ),
    }
}

impl State {
    fn active(&self) -> bool {
        self.enabled
            && !self.suspended
            && self.until.is_none()
            && self.system.is_some()
            && self.conflict.is_none()
    }

    fn refresh(&mut self, h: HWND, now: Instant) {
        let conflict = conflict_message(system::legacy_running().ok());
        if self.conflict != conflict {
            self.conflict = conflict;
            self.sync(h);
        }
        if self.system.as_ref().is_some_and(system::Session::finished) {
            self.system = None;
            self.sync(h);
            label(
                h,
                113,
                "Обработчик ввода остановлен. Перезапустите Switcher.",
            );
        }
        if let Some(profile) = self.profile.as_mut()
            && let Some(result) = profile.refresh(&self.path, now)
        {
            if let Ok((settings, rules)) = result {
                self.options = flags(&settings);
                self.enabled = settings.enabled;
                self.shared.set_profile(settings, rules);
            }
            self.sync(h);
            return;
        }
        if let Some(watch) = self.watch.as_mut()
            && let Some(result) = watch.refresh(&self.path, now)
        {
            if let Ok(values) = result {
                self.options = values;
                self.flags_changed();
            }
            self.sync(h)
        }
    }
    fn sync(&mut self, h: HWND) {
        let paused = self.until.is_some();
        if let Some(session) = &self.system {
            session.update(self.active());
        }
        unsafe {
            EnableWindow(GetDlgItem(h, 149), self.prefs.is_some().into());
            CheckDlgButton(h, 149, self.prefs.as_ref().is_some_and(|p| p.devops).into());
            CheckDlgButton(h, 140, self.enabled.into());
            let settings = self.shared.current().settings.clone();
            for (id, len) in [
                (145, settings.min_word_length),
                (146, settings.min_spell_fix_length),
            ] {
                SendDlgItemMessageW(h, id, CB_SETCURSEL, len - 1, 0);
            }
            CheckDlgButton(h, 134, settings.toggle_hotkey_if_ignored.into());
            EnableWindow(
                GetDlgItem(h, 134),
                (self.enabled && !paused && self.options.layout && self.prefs.is_some()).into(),
            );
            CheckDlgButton(h, 144, settings.beep.into());
            EnableWindow(GetDlgItem(h, 142), paused.into());
        }
        let status = if self.system.is_none() {
            "Не удалось запустить обработчик ввода. Закройте другие экземпляры Switcher.".into()
        } else if self.enabled
            && let Some(message) = self.conflict
        {
            message.into()
        } else if paused {
            format!("Проверка приостановлена до {}.", self.clock)
        } else if self.profile.as_ref().is_some_and(|p| p.warning()) {
            "Не удалось обновить профиль. Используется прежняя версия.".into()
        } else if !self.enabled && self.prefs.is_some() {
            "Switcher выключен.".into()
        } else if !self.enabled {
            "В этом профиле проверка отключена.".into()
        } else if self.watch.is_none() {
            "Профиль открыт для чтения.".into()
        } else if self.watch.as_ref().is_some_and(|watch| watch.warning) {
            "Проверьте preview.json. Настройки в окне сохранены в памяти.".into()
        } else if self.previous {
            "Загружена предыдущая версия словаря.".into()
        } else if self.options.deep && self.options.spelling {
            "Сложные опечатки: возможны лишние замены.".into()
        } else {
            "Проверка текста включена.".into()
        };
        label(h, 113, &status);
        for (i, b) in self.options.controls().into_iter().enumerate() {
            unsafe {
                CheckDlgButton(h, 120 + i as i32, u32::from(b));
            }
        }
        for id in [IDOK, 120, 121, 122, 123, 124, 125, 126] {
            let enabled = self.enabled
                && !paused
                && (id == IDOK || self.watch.is_some())
                && (id != 125 || self.options.spelling);
            unsafe {
                EnableWindow(GetDlgItem(h, id), enabled.into());
            }
        }
        let tip = if !self.enabled || self.system.is_none() {
            "Switcher: выключен".into()
        } else if let Some(message) = self.conflict {
            format!("Switcher: {message}")
        } else if paused {
            format!("Switcher: пауза до {}", self.clock)
        } else {
            "Switcher: проверка текста".into()
        };
        let paused = !self.active();
        self.installed =
            (self.installed && icon(h, NIM_MODIFY, &tip, paused)) || icon(h, NIM_ADD, &tip, paused);
        if !self.installed {
            label(
                h,
                113,
                "Значок трея недоступен. Для выхода нажмите «Выход».",
            );
        }
        unsafe {
            EnableWindow(GetDlgItem(h, 137), (self.enabled && !paused).into());
            self.sync_binding(h);
            EnableWindow(GetDlgItem(h, IDCANCEL), self.installed.into());
        }
    }
    fn pause(&mut self, h: HWND, minutes: u32) {
        unsafe {
            KillTimer(h, 1);
        }
        self.until = None;
        if minutes != 0 {
            if unsafe { SetTimer(h, 1, minutes * 60_000, None) } == 0 {
                label(h, 113, "Таймер недоступен. Проверка остаётся включённой.");
                return;
            }
            self.until = Some(Instant::now() + Duration::from_secs(minutes as u64 * 60));
            let mut now = SYSTEMTIME::default();
            unsafe {
                GetLocalTime(&mut now);
            }
            let end = (now.wHour as u32 * 60 + now.wMinute as u32 + minutes) % 1440;
            self.clock = format!("{:02}:{:02}", end / 60, end % 60);
        }
        self.sync(h);
    }
    fn command(&mut self, h: HWND, id: i32) {
        match id {
            OPEN => {
                self.page(h, 0);
                show(h);
            }
            IDCANCEL => {
                if self.installed {
                    unsafe {
                        ShowWindow(h, SW_HIDE);
                    }
                }
            }
            EXIT | RESTART => {
                self.system.take();
                unsafe { PostQuitMessage(if id == RESTART { RESTART } else { 0 }) }
            }
            134 | 140 | 144 | 149 | 164 | 165 | 177 | 178 | 185 | 186 => self.change(h, id),
            142 => self.pause(h, 0),
            PAUSE => self.pause(h, 15),
            HOUR => self.pause(h, 60),
            _ if self.until.is_some() || !self.enabled => (),
            120..=126 => {
                let values = Options::from(std::array::from_fn(|i| unsafe {
                    IsDlgButtonChecked(h, 120 + i as i32) == BST_CHECKED
                }));
                let Some(watch) = self.watch.as_mut() else {
                    self.sync(h);
                    return;
                };
                if watch.save(&self.path, values).is_err() {
                    self.sync(h);
                    label(
                        h,
                        113,
                        "Изменение отменено. Проверьте preview.json и права на запись.",
                    );
                    return;
                }
                self.options = values;
                self.flags_changed();
                self.sync(h);
            }
            _ => (),
        }
    }
}
fn tray_menu(paused: bool, enabled: Option<bool>) -> HMENU {
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return menu;
        }
        AppendMenuW(menu, MF_STRING, OPEN as usize, w!("&Настройки…"));
        if let Some(on) = enabled {
            AppendMenuW(
                menu,
                if on { MF_CHECKED } else { MF_STRING },
                140,
                w!("&Включено"),
            );
        }
        if paused {
            AppendMenuW(menu, MF_STRING, 142, w!("Возо&бновить"));
        } else {
            let flags = if enabled == Some(false) {
                MF_GRAYED
            } else {
                MF_STRING
            };
            AppendMenuW(menu, flags, PAUSE as usize, w!("&Пауза на 15 минут"));
        }
        AppendMenuW(menu, MF_SEPARATOR, 0, null_mut());
        AppendMenuW(menu, MF_STRING, EXIT as usize, w!("В&ыход"));
        menu
    }
}
fn tools_menu() -> HMENU {
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return menu;
        }
        AppendMenuW(
            menu,
            MF_STRING,
            PROGRAM_DIR as usize,
            w!("Открыть папку програ&ммы"),
        );
        AppendMenuW(
            menu,
            MF_STRING,
            SETTINGS_DIR as usize,
            w!("Открыть папку нас&троек"),
        );
        AppendMenuW(
            menu,
            MF_STRING,
            RESTART as usize,
            w!("П&ерезапустить Switcher"),
        );
        menu
    }
}
fn popup(h: HWND, menu: HMENU, p: POINT) {
    if menu.is_null() {
        return;
    }
    unsafe {
        SetForegroundWindow(h);
        let id = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            p.x,
            p.y,
            0,
            h,
            null_mut(),
        );
        DestroyMenu(menu);
        PostMessageW(h, WM_NULL, 0, 0);
        if id > 0 {
            PostMessageW(h, WM_COMMAND, id as usize, 0);
        }
    }
}
unsafe extern "system" fn dialog(h: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    std::panic::catch_unwind(|| dispatch(h, msg, wp, lp)).unwrap_or_else(|_| {
        unsafe { PostQuitMessage(1) };
        0
    })
}
fn dispatch(h: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    if msg == WM_COMMAND && (wp == PROGRAM_DIR as usize || wp == SETTINGS_DIR as usize) {
        let dir = if wp == PROGRAM_DIR as usize {
            std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(PathBuf::from))
        } else {
            STATE.with_borrow(|s| {
                let s = s.as_ref()?;
                if s.profile.is_some() {
                    Some(s.path.clone())
                } else {
                    s.path.parent().map(PathBuf::from)
                }
            })
        };
        if let Some(path) = dir.filter(|p| p.is_dir()) {
            use std::os::windows::ffi::OsStrExt;
            let path: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
            if unsafe {
                ShellExecuteW(
                    h,
                    w!("open"),
                    path.as_ptr(),
                    null_mut(),
                    null_mut(),
                    SW_SHOWNORMAL,
                ) as isize
            } > 32
            {
                return 1;
            }
        }
        error("Не удалось открыть папку.");
        return 1;
    }
    if msg == WM_COMMAND && wp == 138 {
        if STATE.with_borrow(|s| s.as_ref().is_some_and(|s| s.prefs.is_some())) {
            let result = startup::change();
            unsafe {
                CheckDlgButton(
                    h,
                    138,
                    result
                        .as_ref()
                        .copied()
                        .unwrap_or_else(|_| startup::current().unwrap_or(false))
                        .into(),
                );
            }
            if result.is_err() {
                error(
                    "Не удалось изменить автозапуск. Проверьте ярлык Switcher в папке автозагрузки.",
                );
            }
        }
        return 1;
    }
    if msg == WM_TIMER && wp == WATCH {
        let result = STATE.with(|slot| {
            slot.try_borrow_mut()
                .ok()?
                .as_mut()
                .map(|s| s.learn_undo(h))
        });
        match result {
            Some(Ok(Some(word))) => {
                let question = wide(&format!(
                    "Вы трижды отменили исправление слова «{word}». Добавить его в личные слова для всех программ?"
                ));
                if unsafe {
                    MessageBoxW(
                        h,
                        question.as_ptr(),
                        w!("Личные слова"),
                        MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION,
                    )
                } == IDYES
                    && STATE.with_borrow_mut(|s| {
                        s.as_mut()
                            .is_some_and(|s| s.confirm_word(h, &word).is_err())
                    })
                {
                    error("Не удалось сохранить личное слово.");
                }
            }
            Some(Err(_)) => error("Замена отменена, но сохранить правило не удалось."),
            _ => (),
        }
    }
    if msg == WM_COMMAND && wp == 186 && !learning::confirm_reset(h) {
        return 1;
    }
    if msg == WM_COMMAND && wp == 139 {
        sound::show(h);
        return 1;
    }
    if msg == WM_COMMAND && wp == 143 {
        profiles::show(h);
        return 1;
    }
    if msg == WM_COMMAND && wp == 135 {
        let mut rect = RECT::default();
        if unsafe { GetWindowRect(GetDlgItem(h, 135), &mut rect) } != 0 {
            popup(
                h,
                tools_menu(),
                POINT {
                    x: rect.left,
                    y: rect.bottom,
                },
            );
        }
        return 1;
    }
    if msg == TRAY && matches!(lp as u32, WM_RBUTTONUP | WM_CONTEXTMENU) {
        let paused = STATE.with_borrow(|s| s.as_ref().is_some_and(|s| s.until.is_some()));
        let controls =
            STATE.with_borrow(|s| s.as_ref().and_then(|s| s.prefs.as_ref().map(|_| s.enabled)));
        let mut p = POINT::default();
        if unsafe { GetCursorPos(&mut p) } != 0 {
            popup(h, tray_menu(paused, controls), p);
        }
        return 1;
    }
    STATE.with(|slot| {
        let Ok(mut guard) = slot.try_borrow_mut() else {
            return 0;
        };
        let Some(s) = guard.as_mut() else { return 0 };
        match msg {
            WM_INITDIALOG => {
                unsafe {
                    EnableThemeDialogTexture(h, ETDT_ENABLE | ETDT_USETABTEXTURE);
                }
                s.init_pages(h);
                if s.prefs.is_some() {
                    s.binding
                        .fill(h, s.prefs.as_ref().map_or(0, |p| p.shortcut));
                    let state = startup::current();
                    unsafe {
                        EnableWindow(GetDlgItem(h, 138), state.is_ok().into());
                        CheckDlgButton(h, 138, state.unwrap_or(false).into());
                    }
                }
                unsafe {
                    if s.watch.is_none() {
                        ShowWindow(GetDlgItem(h, 126), SW_HIDE);
                    }
                    if SetTimer(h, WATCH, 400, None) == 0 {
                        PostQuitMessage(1);
                    }
                }
                s.sync(h);
                // Do not let the hidden dialog take keyboard focus on startup.
                return 0;
            }
            WM_NOTIFY
                if wp == 150
                    && lp != 0
                    && unsafe { (*(lp as *const NMHDR)).code == TCN_SELCHANGE } =>
            {
                s.page(
                    h,
                    unsafe { SendDlgItemMessageW(h, 150, TCM_GETCURSEL, 0, 0) } as usize,
                );
            }
            WM_HOTKEY if s.binding.accepts(wp) => {
                if let Some(session) = &s.system {
                    session.manual((lp as usize >> 16) as u16);
                }
            }
            WM_COMMAND => {
                let id = (wp & 0xffff) as i32;
                if id == 137 && wp >> 16 == CBN_SELCHANGE as usize {
                    s.change_binding(h);
                    return 1;
                }
                if matches!(id, 145 | 146) && wp >> 16 == CBN_SELCHANGE as usize {
                    s.change(h, id);
                    return 1;
                }
                if id == 184 && wp >> 16 == EN_CHANGE as usize {
                    s.refresh_rules(h);
                    return 1;
                }
                if id == 171 && wp >> 16 == CBN_SELCHANGE as usize {
                    for field in [174, 176, 182] {
                        label(h, field, "");
                    }
                    s.page(h, 2);
                    return 1;
                }
                if matches!(id, 161 | 172) && wp >> 16 == LBN_SELCHANGE as usize {
                    if id == 172 {
                        s.load_rule(h);
                    }
                    s.selection(h);
                    return 1;
                }
                if wp >> 16 == 0 {
                    s.command(h, id)
                }
            }
            WM_POWERBROADCAST | WM_INPUTLANGCHANGE | WM_DISPLAYCHANGE => {
                if msg == WM_POWERBROADCAST {
                    match wp as u32 {
                        PBT_APMSUSPEND => s.suspended = true,
                        PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMESUSPEND | PBT_APMRESUMECRITICAL => {
                            s.suspended = false
                        }
                        _ => return 0,
                    }
                }
                s.sync_binding(h);
                if let Some(session) = &s.system {
                    session.update(s.active());
                }
                return isize::from(msg == WM_POWERBROADCAST);
            }
            WM_CLOSE => s.command(h, if s.installed { IDCANCEL } else { EXIT }),
            WM_TIMER if wp == 1 && s.until.is_some_and(|until| Instant::now() >= until) => {
                s.pause(h, 0)
            }
            WM_TIMER if wp == WATCH => s.refresh(h, Instant::now()),
            TRAY if matches!(lp as u32, WM_LBUTTONUP | WM_LBUTTONDBLCLK | NIN_SELECT) => {
                s.command(h, OPEN)
            }
            _ if msg == s.restart && msg != 0 => {
                s.installed = false;
                s.sync(h);
                if !s.installed {
                    show(h)
                }
            }
            _ => return 0,
        }
        1
    })
}
fn settings_dir() -> Result<PathBuf, &'static str> {
    if cfg!(feature = "portable") {
        let exe = std::env::current_exe().map_err(|_| "Не удалось определить путь к программе.")?;
        return Ok(exe
            .parent()
            .ok_or("Не найдена папка программы.")?
            .join("Settings"));
    }
    Ok(
        PathBuf::from(std::env::var_os("APPDATA").ok_or("Не найдена папка AppData.")?)
            .join("Switcher-Rust"),
    )
}

fn start(store: Option<PathBuf>) -> Result<bool, String> {
    let settings = settings_dir()?;
    let packages = settings.join("dictionaries");
    let mut engine = if packages
        .join("current")
        .try_exists()
        .map_err(|_| "Нет доступа к словарям.")?
    {
        Engine::open(&packages).map_err(|_| "Не удалось проверить текущий и предыдущий словари.")?
    } else {
        Engine::bundled().map_err(|_| "Не удалось проверить встроенные словари.")?
    };
    let dir = store.clone().unwrap_or(settings);
    let path = if store.is_some() {
        dir.clone()
    } else {
        dir.join("preview.json")
    };
    let mut profile = None;
    let (watch, options) = if store.is_some() {
        let (observer, settings, rules) = switcher::migration::ProfileWatch::open(&dir).map_err(
            |_| "Не удалось открыть профиль. Проверьте путь и целостность выбранной версии.",
        )?;
        profile = Some(observer);
        engine.settings = settings;
        engine.personal = rules;
        let options = flags(&engine.settings);
        (None, options)
    } else {
        fs::create_dir_all(&dir)
            .map_err(|_| "Не удалось создать папку настроек. Проверьте права на запись.")?;
        let mut defaults = flags(&engine.settings);
        defaults.it = true;
        let (watch, options) = watch::Watch::open(&path, defaults);
        (Some(watch), options)
    };
    let prefs = if store.is_none() {
        let prefs = preferences::Preferences::load(&dir)
            .map_err(|_| "Не удалось прочитать preferences.json. Проверьте настройки Switcher.")?;
        prefs.apply(&mut engine, options);
        Some(prefs)
    } else {
        None
    };
    let enabled = engine.settings.enabled;
    let restart = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
    let previous = engine.using_previous;

    let shared = std::sync::Arc::new(SharedEngine {
        rejected: Default::default(),
        sounds: prefs.as_ref().map(|p| p.sounds).unwrap_or_default().into(),
        engine: engine.into(),
    });
    let system = Some(
        system::Session::open(shared.clone())
            .map_err(|_| "Не удалось запустить обработчик ввода.")?,
    );
    STATE.set(Some(State {
        rejections: Default::default(),
        binding: Default::default(),
        builtins: Default::default(),
        prefs,
        system,
        conflict: conflict_message(system::legacy_running().ok()),
        suspended: false,
        profile,
        shared,
        enabled,
        watch,
        options,
        previous,
        path,
        until: None,
        clock: String::new(),
        installed: false,
        restart,
    }));
    let h = unsafe {
        CreateDialogParamW(
            GetModuleHandleW(null_mut()),
            102usize as _,
            null_mut(),
            Some(dialog),
            0,
        )
    };
    if h.is_null() {
        return Err(format!(
            "Не удалось открыть окно Switcher: {}",
            io::Error::last_os_error()
        ));
    }
    let run = || {
        if STATE.with_borrow(|s| s.as_ref().is_some_and(|s| !s.installed)) {
            show(h);
        }
        let mut m = MSG::default();
        loop {
            let code = unsafe { GetMessageW(&mut m, null_mut(), 0, 0) };
            if code <= 0 {
                break if code == 0 && (m.wParam == 0 || m.wParam == RESTART as usize) {
                    Ok(m.wParam == RESTART as usize)
                } else {
                    Err("Ошибка обработки сообщений Windows.".into())
                };
            }
            unsafe {
                if IsDialogMessageW(h, &m) == 0 {
                    TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            }
        }
    };
    let result = run();
    icon(h, NIM_DELETE, "", false);
    unsafe {
        DestroyWindow(h);
    }
    STATE.set(None);
    result
}
pub fn run() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() == 1 && args[0] == "--caret-child" {
        std::process::exit(system::uia::child());
    }
    if args.len() == 1 && args[0] == "--field-child" {
        std::process::exit(system::guard::child(
            &switcher::settings::Settings::guard_defaults(),
        ));
    }
    let store = match args.as_slice() {
        [] => None,
        [flag] if flag == "--system" => None,
        [flag, path] if flag == "--profile-store" => Some(PathBuf::from(path)),
        [system, flag, path] if system == "--system" && flag == "--profile-store" => {
            Some(PathBuf::from(path))
        }
        _ => {
            error("Неизвестные параметры запуска.");
            return;
        }
    };
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let name = w!("Local\\SwitcherRust.Desktop");
        let lock = CreateMutexW(null_mut(), 0, name);
        if lock.is_null() {
            error("Не удалось запустить Switcher.");
            return;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if store.is_some() {
                CloseHandle(lock);
                error("Сначала завершите Switcher через меню трея, затем откройте профиль.");
                return;
            }
            let other = FindWindowW(null_mut(), wide(TITLE).as_ptr());
            if !other.is_null() {
                ShowWindow(other, SW_RESTORE);
                SetForegroundWindow(other);
            }
            CloseHandle(lock);
            return;
        }
        InitCommonControlsEx(&INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_TAB_CLASSES | ICC_BAR_CLASSES,
        });
        let result = start(store);
        CloseHandle(lock);
        match result {
            Ok(true) => {
                if std::env::current_exe()
                    .and_then(|exe| std::process::Command::new(exe).args(args).spawn())
                    .is_err()
                {
                    error("Не удалось перезапустить Switcher. Откройте программу вручную.");
                }
            }
            Ok(false) => (),
            Err(e) => error(&e),
        }
    }
}
