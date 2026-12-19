use super::*;
use switcher::{rules::Rules, settings::Settings};
#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub(super) struct Preferences {
    #[serde(default = "legacy_language")]
    pub ui_language: String,
    pub disabled: bool,
    #[serde(default = "on")]
    pub use_ai: bool,
    #[serde(default = "on")]
    pub ai_context: bool,
    #[serde(default = "on")]
    pub learn_retyping: bool,
    #[serde(default = "on")]
    pub remember_undo: bool,
    #[serde(default)]
    pub dark: bool,
    #[serde(default)]
    pub check_all_apps: bool,
    #[serde(default)]
    pub shortcut: usize,
    #[serde(default)]
    pub beep: bool,
    #[serde(default)]
    pub sounds: sound::Options,
    #[serde(default)]
    pub devops: bool,
    #[serde(default)]
    pub fallback: bool,
    #[serde(default)]
    limits: Option<[usize; 2]>,
    apps: Vec<String>,
    #[serde(default)]
    removed_defaults: Vec<String>,
    rules: [Vec<String>; 3],
}
fn on() -> bool {
    true
}
fn legacy_language() -> String {
    "ru-RU".to_owned()
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            disabled: false,
            use_ai: true,
            ai_context: true,
            learn_retyping: true,
            remember_undo: true,
            dark: false,
            check_all_apps: false,
            shortcut: 0,
            beep: false,
            sounds: Default::default(),
            devops: false,
            fallback: false,
            limits: None,
            apps: Vec::new(),
            removed_defaults: Vec::new(),
            rules: Default::default(),
            ui_language: "auto".into(),
        }
    }
}
impl Preferences {
    pub fn load(dir: &std::path::Path) -> io::Result<Self> {
        let path = dir.join("preferences.json");
        if let Ok(meta) = fs::symlink_metadata(&path)
            && (!meta.is_file() || meta.len() > 16 * 1024 * 1024)
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        match fs::read(path) {
            Ok(data) => Ok(serde_json::from_slice(&data)?),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                let mut prefs = Self::default();
                if dir.join("preview.json").try_exists()? {
                    prefs.ui_language = legacy_language();
                }
                Ok(prefs)
            }
            Err(e) => Err(e),
        }
    }
    pub(super) fn save(&self, path: &std::path::Path, previous: &Self) -> io::Result<()> {
        use std::io::Write;
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        let mut file = fs::File::create_new(&tmp)?;
        let result = (|| {
            file.write_all(&serde_json::to_vec_pretty(self)?)?;
            file.sync_all()?;
            drop(file);
            if &Self::load(path.parent().ok_or(io::ErrorKind::InvalidInput)?)? != previous {
                return Err(io::Error::other("settings changed externally"));
            }
            fs::rename(&tmp, path)
        })();
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result
    }
    fn reset_learning(&mut self) {
        self.rules = Default::default();
    }
    fn editable_apps(&self) -> Vec<String> {
        let mut apps = self.apps.clone();
        for app in Settings::default().excluded_processes {
            if !Settings::protected_process(&app)
                && !self.removed_defaults.contains(&app)
                && !apps.iter().any(|item| item.eq_ignore_ascii_case(&app))
            {
                apps.push(app);
            }
        }
        apps
    }

    fn remove_app(&mut self, index: usize) {
        if index < self.apps.len() {
            self.apps.remove(index);
        } else if let Some(name) = self.editable_apps().get(index) {
            self.removed_defaults.push(name.clone());
        }
    }

    pub fn apply(&self, engine: &mut Engine, values: Options) {
        engine.settings.enabled = !self.disabled;
        engine.settings.beep = self.beep;
        engine.settings.check_all_apps = self.check_all_apps;
        engine.settings.use_ai = self.use_ai;
        engine.settings.ai_context = self.ai_context;
        engine.settings.learn_retyping = self.learn_retyping;
        engine.settings.remember_undo = self.remember_undo;
        engine.settings.toggle_hotkey_if_ignored = self.fallback;
        let [layout, spell] = self.limits.unwrap_or([2, 3]);
        engine.settings.min_word_length = layout.clamp(1, 64);
        engine.settings.min_spell_fix_length = spell.clamp(1, 64);
        engine.settings.excluded_processes = self.editable_apps();
        engine
            .settings
            .excluded_processes
            .extend(Settings::guard_defaults().excluded_processes);
        engine.personal = Rules::default();
        set_flags(engine, values);
        if self.devops {
            engine.personal.add_devops();
        }
        for row in &self.rules[0] {
            let (word, app) = split_scope(row);
            engine
                .personal
                .for_app_mut(app)
                .keep
                .insert(switcher::norm(word));
        }
        for row in &self.rules[1] {
            let (pair, app) = split_scope(row);
            let target = engine.personal.for_app_mut(app);
            if let Some((from, to)) = pair.split_once(" → ") {
                let key = switcher::norm(from);
                target.keep.remove(&key);
                target.replace.insert(key, to.to_owned());
            }
        }
        for row in &self.rules[2] {
            let (pair, app) = split_scope(row);
            let target = engine.personal.for_app_mut(app);
            if let Some((from, to)) = pair.split_once(" → ") {
                target.block(from, to);
            }
        }
    }
}
fn split_scope(row: &str) -> (&str, &str) {
    row.rsplit_once(" @").unwrap_or((row, ""))
}
fn fill_apps(h: HWND, control: i32) {
    use std::collections::BTreeSet;
    unsafe extern "system" fn collect(hwnd: HWND, param: isize) -> i32 {
        unsafe {
            if IsWindowVisible(hwnd) != 0 {
                let mut pid = 0;
                GetWindowThreadProcessId(hwnd, &mut pid);
                if pid != 0 && pid != std::process::id() {
                    (*(param as *mut BTreeSet<u32>)).insert(pid);
                }
            }
        }
        1
    }
    let draft = value(h, control);
    let mut ids = BTreeSet::<u32>::new();
    unsafe {
        EnumWindows(Some(collect), (&mut ids as *mut BTreeSet<u32>) as isize);
        SendDlgItemMessageW(h, control, CB_RESETCONTENT, 0, 0);
        for id in ids {
            if let Some(name) = system::app_name(id) {
                let text = wide(&name);
                if SendDlgItemMessageW(
                    h,
                    control,
                    CB_FINDSTRINGEXACT,
                    usize::MAX,
                    text.as_ptr() as isize,
                ) == -1
                {
                    SendDlgItemMessageW(h, control, CB_ADDSTRING, 0, text.as_ptr() as isize);
                }
            }
        }
    }
    label(h, control, &draft);
}
fn kind(h: HWND) -> usize {
    unsafe { SendDlgItemMessageW(h, 171, CB_GETCURSEL, 0, 0).clamp(0, 4) as usize }
}
fn list(h: HWND, id: i32, rows: &[String]) {
    unsafe {
        SendDlgItemMessageW(h, id, LB_RESETCONTENT, 0, 0);
        for row in rows {
            SendDlgItemMessageW(h, id, LB_ADDSTRING, 0, wide(row).as_ptr() as isize);
        }
    }
}
impl State {
    pub(super) fn change_language(&mut self, h: HWND) -> bool {
        let Some(current) = self.prefs.as_ref() else {
            return false;
        };
        let index = unsafe { SendDlgItemMessageW(h, 128, CB_GETCURSEL, 0, 0) };
        let Some(code) = i18n::choice(index as usize) else {
            return false;
        };
        if current.ui_language == code {
            return false;
        }
        let mut next = current.clone();
        next.ui_language = code.into();
        if next
            .save(&self.path.with_file_name("preferences.json"), current)
            .is_err()
        {
            i18n::fill(h, &current.ui_language);
            label(h, 113, tr("errors.save"));
            return false;
        }
        self.prefs = Some(next);
        i18n::select(code);
        unsafe {
            let app = SendDlgItemMessageW(h, 161, LB_GETCURSEL, 0, 0);
            let rule = learning::selected(h);
            let scroll = [161, 172].map(|id| SendDlgItemMessageW(h, id, LB_GETTOPINDEX, 0, 0));
            self.translate(h);
            self.refresh_lists(h);
            if app >= 0 {
                SendDlgItemMessageW(h, 161, LB_SETCURSEL, app as usize, 0);
            }
            if let Some((kind, index)) = rule {
                let count = SendDlgItemMessageW(h, 172, LB_GETCOUNT, 0, 0);
                for row in 0..count {
                    if SendDlgItemMessageW(h, 172, LB_GETITEMDATA, row as usize, 0)
                        == (1 + kind + 3 * index) as isize
                    {
                        SendDlgItemMessageW(h, 172, LB_SETCURSEL, row as usize, 0);
                        break;
                    }
                }
            }
            for (id, top) in [161, 172].into_iter().zip(scroll) {
                SendDlgItemMessageW(h, id, LB_SETTOPINDEX, top as usize, 0);
            }
        }
        self.selection(h);
        true
    }
    pub(super) fn translate(&self, h: HWND) {
        i18n::captions(h, 102);
        self.show_exclusions(h);
        appearance::tips(h);
        unsafe {
            let selected = SendDlgItemMessageW(h, 151, CB_GETCURSEL, 0, 0);
            SendDlgItemMessageW(h, 151, CB_RESETCONTENT, 0, 0);
            for (_, key) in PAUSE_OPTIONS {
                SendDlgItemMessageW(h, 151, CB_ADDSTRING, 0, wide(tr(key)).as_ptr() as isize);
            }
            SendDlgItemMessageW(
                h,
                151,
                CB_SETCURSEL,
                if selected < 0 { 1 } else { selected as usize },
                0,
            );
            label(
                h,
                142,
                tr(if self.until.is_some() {
                    "general.resume"
                } else {
                    "general.start_pause"
                }),
            );
        }
        unsafe {
            let tab_count = SendDlgItemMessageW(h, 150, TCM_GETITEMCOUNT, 0, 0) as usize;
            for (i, name) in [
                tr("tabs.general"),
                tr("tabs.applications"),
                tr("tabs.learning"),
            ]
            .iter()
            .enumerate()
            {
                let mut text = wide(name);
                let item = TCITEMW {
                    mask: TCIF_TEXT,
                    pszText: text.as_mut_ptr(),
                    ..Default::default()
                };
                SendDlgItemMessageW(
                    h,
                    150,
                    if i < tab_count {
                        TCM_SETITEMW
                    } else {
                        TCM_INSERTITEMW
                    },
                    i,
                    (&item as *const TCITEMW) as isize,
                );
            }

            let filter = kind(h);
            SendDlgItemMessageW(h, 171, CB_RESETCONTENT, 0, 0);
            for item in [
                tr("rules.personal"),
                tr("rules.replacements"),
                tr("rules.rejections"),
                tr("rules.mine"),
                tr("rules.builtins"),
            ] {
                SendDlgItemMessageW(h, 171, CB_ADDSTRING, 0, wide(item).as_ptr() as isize);
            }
            SendDlgItemMessageW(h, 171, CB_SETCURSEL, filter, 0);

            if let Some(prefs) = &self.prefs {
                i18n::fill(h, &prefs.ui_language);
                self.binding.fill(h, prefs.shortcut);
            }
        }
    }
    pub(super) fn init_pages(&self, h: HWND) {
        appearance::init(h);
        self.translate(h);
        appearance::apply(h, self.prefs.as_ref().is_some_and(|p| p.dark));
        unsafe {
            for id in [145, 146] {
                for n in 1..=64 {
                    SendDlgItemMessageW(
                        h,
                        id,
                        CB_ADDSTRING,
                        0,
                        wide(&n.to_string()).as_ptr() as isize,
                    );
                }
                EnableWindow(GetDlgItem(h, id), self.prefs.is_some().into());
            }
            SendDlgItemMessageW(h, 182, CB_LIMITTEXT, 128, 0);
            SendDlgItemMessageW(h, 163, CB_LIMITTEXT, 128, 0);
            for id in [174, 176] {
                SendDlgItemMessageW(h, id, EM_SETLIMITTEXT, 64, 0);
            }
            if self.prefs.is_none() {
                for id in [
                    139, 140, 144, 163, 164, 165, 174, 176, 177, 178, 182, 184, 185, 186,
                ] {
                    EnableWindow(GetDlgItem(h, id), 0);
                }
            }
        }
        self.page(h, 0);
    }
    pub(super) fn page(&self, h: HWND, index: usize) {
        if index > 0 && self.prefs.is_some() {
            fill_apps(h, if index == 1 { 163 } else { 182 });
        }
        self.show_page(h, index);
        self.refresh_lists(h);
    }
    pub(super) fn show_page(&self, h: HWND, index: usize) {
        appearance::dismiss(h);
        unsafe {
            SendDlgItemMessageW(h, 150, TCM_SETCURSEL, index, 0);
            for id in (120..=128)
                .chain([151, 134, 135])
                .chain(136..=149)
                .chain(160..=166)
                .chain(170..=179)
                .chain(182..=190)
                .chain(220..=224)
                .chain(230..=234)
            {
                let page = if id >= 220 {
                    0
                } else if id >= 170 {
                    2
                } else if id >= 160 {
                    1
                } else {
                    0
                };
                let visible = page == index
                    && (self.prefs.is_some() || !matches!(id, 166 | 220..=224 | 232))
                    && !(matches!(id, 175 | 176) && kind(h) == 0)
                    && !(id == 126 && self.profile.is_some())
                    && (!matches!(id, 127 | 128 | 134 | 136..=138) || self.prefs.is_some());
                let visible = visible && (switcher::engine::HAS_MODEL || !matches!(id, 220 | 221));
                let how = if visible { SW_SHOWNA } else { SW_HIDE };
                ShowWindow(GetDlgItem(h, id), how);
                let help = GetDlgItem(h, id + 400);
                if !help.is_null() {
                    ShowWindow(help, how);
                }
            }
            use windows_sys::Win32::Graphics::Gdi::*;
            RedrawWindow(
                h,
                null_mut(),
                null_mut(),
                RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN,
            );
        }
    }
    fn show_exclusions(&self, h: HWND) {
        let all = self.prefs.as_ref().is_some_and(|p| p.check_all_apps);
        label(
            h,
            160,
            tr(if all {
                "apps.all_notice"
            } else {
                "apps.description"
            }),
        );
        unsafe {
            CheckDlgButton(h, 166, all.into());
            for id in [161, 162, 163, 164] {
                EnableWindow(GetDlgItem(h, id), (!all && self.prefs.is_some()).into());
            }
        }
    }
    fn refresh_lists(&self, h: HWND) {
        self.show_exclusions(h);
        let Some(prefs) = &self.prefs else { return };
        let mut apps = prefs.editable_apps();
        apps.extend(
            Settings::guard_defaults()
                .excluded_processes
                .into_iter()
                .map(|app| tr("apps.protected").replace("{app}", &app)),
        );
        list(h, 161, &apps);
        self.refresh_rules(h);
    }
    pub(super) fn refresh_rules(&self, h: HWND) {
        let Some(prefs) = &self.prefs else { return };
        learning::render(h, kind(h), &prefs.rules, &self.builtins, &self.shared);
        self.selection(h);
    }

    pub(super) fn load_rule(&self, h: HWND) {
        let Some((k, i)) = learning::selected(h) else {
            return;
        };
        let Some(row) = self.prefs.as_ref().and_then(|p| p.rules[k].get(i)) else {
            return;
        };
        let (body, app) = split_scope(row);
        let (word, to) = body.split_once(" → ").unwrap_or((body, ""));
        label(h, 174, word);
        label(h, 176, to);
        label(h, 182, app);
    }

    pub(super) fn selection(&self, h: HWND) {
        let Some(prefs) = &self.prefs else { return };
        let selected = learning::selected(h).is_some_and(|(k, index)| index < prefs.rules[k].len());
        let filter = kind(h);
        unsafe {
            let app = SendDlgItemMessageW(h, 161, LB_GETCURSEL, 0, 0) as usize;
            EnableWindow(
                GetDlgItem(h, 165),
                (!prefs.check_all_apps && app < prefs.editable_apps().len()).into(),
            );
            EnableWindow(GetDlgItem(h, 178), selected.into());
            EnableWindow(GetDlgItem(h, 185), selected.into());
            EnableWindow(GetDlgItem(h, 177), (filter < 3).into());
            EnableWindow(
                GetDlgItem(h, 186),
                (filter != 4 && prefs.rules.iter().any(|r| !r.is_empty())).into(),
            );
            for id in [174, 176, 182] {
                EnableWindow(GetDlgItem(h, id), (filter < 3 || selected).into());
            }
        }
    }

    pub(super) fn flags_changed(&mut self) {
        if let Some(prefs) = &self.prefs {
            prefs.apply(&mut self.shared.current(), self.options);
        }
    }
    pub(super) fn change(&mut self, h: HWND, id: i32) {
        let Some(previous) = self.prefs.as_ref() else {
            return;
        };
        let mut next = previous.clone();
        let mut k = kind(h);
        let warn = |msg: &str| label(h, 113, msg);
        match id {
            145 | 146 => {
                let selected = unsafe { SendDlgItemMessageW(h, id, CB_GETCURSEL, 0, 0) };
                if !(0..64).contains(&selected) {
                    return;
                }
                next.limits.get_or_insert([2, 3])[(id - 145) as usize] = selected as usize + 1;
            }
            220 => next.use_ai = !next.use_ai,
            221 => next.ai_context = !next.ai_context,
            222 => next.learn_retyping = !next.learn_retyping,
            223 => next.remember_undo = !next.remember_undo,
            224 => next.dark = !next.dark,
            134 => next.fallback = !next.fallback,
            149 => next.devops = !next.devops,
            144 => next.beep = !next.beep,
            140 => next.disabled = !next.disabled,
            166 => next.check_all_apps = !next.check_all_apps,
            164 | 165 if next.check_all_apps => return,
            164 => {
                let text = value(h, 163).trim().to_lowercase();
                let name = text.strip_suffix(".exe").unwrap_or(&text).trim();
                if name.is_empty() || name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
                {
                    return warn(tr("apps.name"));
                }
                if Settings::protected_process(name)
                    || next
                        .editable_apps()
                        .iter()
                        .any(|x| x.to_lowercase() == name)
                {
                    return warn(tr("apps.duplicate"));
                }
                next.apps.push(name.to_owned());
            }
            165 => {
                let index = unsafe { SendDlgItemMessageW(h, 161, LB_GETCURSEL, 0, 0) } as usize;
                next.remove_app(index);
            }
            178 => {
                let Some((kind, index)) = learning::selected(h) else {
                    return;
                };
                if index >= next.rules[kind].len() {
                    return;
                }
                next.rules[kind].remove(index);
            }
            186 => next.reset_learning(),
            177 | 185 => {
                if id == 185 {
                    let Some((original, index)) = learning::selected(h) else {
                        return;
                    };
                    if index >= next.rules[original].len() {
                        return;
                    }
                    k = original;
                    next.rules[k].remove(index);
                } else if k >= 3 {
                    return;
                }

                let from = value(h, 174).trim().to_owned();
                let to = value(h, 176).trim().to_owned();
                let word = |s: &str| {
                    !s.is_empty()
                        && s.chars().all(|c| {
                            c.is_ascii_alphabetic() || matches!(c,'а'..='я'|'А'..='Я'|'ё'|'Ё')
                        })
                };
                let valid = |s: &str| {
                    word(s) || k == 2 && s.split_once(' ').is_some_and(|(a, b)| word(a) && word(b))
                };
                if k == 2
                    && (from.contains(' ') || to.contains(' '))
                    && switcher::norm(&from.replace(' ', ""))
                        != switcher::norm(&to.replace(' ', ""))
                {
                    return warn(tr("rules.spacing"));
                }
                if !valid(&from) || k != 0 && !valid(&to) {
                    return warn(tr("rules.letters"));
                }
                let key = switcher::norm(&from);
                if k != 0 && key == switcher::norm(&to) {
                    return warn(tr("rules.identical"));
                }
                let name = value(h, 182).trim().to_lowercase();
                let app = name.strip_suffix(".exe").unwrap_or(&name).trim();
                if !name.is_empty()
                    && (app.is_empty()
                        || app.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|', '@']))
                {
                    return warn(tr("rules.name"));
                }
                let mut row = if k == 0 {
                    from
                } else {
                    format!("{from} → {to}")
                };
                if !app.is_empty() {
                    row.push_str(" @");
                    row.push_str(app);
                }
                if k < 2
                    && next.rules[..2].iter().flatten().any(|s| {
                        let (body, scope) = split_scope(s);
                        scope == app && switcher::norm(body.split(" → ").next().unwrap()) == key
                    })
                    || next.rules[k]
                        .iter()
                        .any(|s| switcher::norm(s) == switcher::norm(&row))
                {
                    return warn(tr("rules.duplicate"));
                }
                next.rules[k].push(row);
            }
            _ => return,
        }
        if next
            .save(&self.path.with_file_name("preferences.json"), previous)
            .is_err()
        {
            self.sync(h);
            return warn(tr("errors.save"));
        }
        if matches!(id, 166 | 178 | 185 | 186 | 222 | 223 | 140) {
            self.rejections = Default::default();
            *self.shared.rejected.lock().unwrap() = Default::default();
        }
        if id == 224 {
            appearance::apply(h, next.dark);
        }
        self.enabled = !next.disabled;
        self.prefs = Some(next);
        self.flags_changed();
        self.sync(h);
        self.refresh_lists(h);
        if id == 164 {
            label(h, 163, "");
        }
        if matches!(id, 177 | 178 | 185 | 186) {
            label(h, 182, "");
            label(h, 174, "");
            label(h, 176, "");
        }
    }
}

#[derive(Default, Clone)]
pub(super) struct Rejections {
    counts: std::collections::HashMap<blake3::Hash, u8>,
    pending: Option<String>,
}

impl Rejections {
    fn record(&mut self, word: &str) {
        let key = blake3::hash(word.as_bytes());
        if self.counts.len() >= 512 && !self.counts.contains_key(&key) {
            self.counts.clear();
        }
        let count = self.counts.entry(key).or_default();
        *count = count.saturating_add(1);
        if *count == 3 {
            self.pending = Some(word.to_owned());
        }
    }
}

impl Preferences {
    fn feedback(&mut self, counts: &mut Rejections, from: &str, to: &str, retyped: bool) -> bool {
        if self.disabled || (retyped && !self.learn_retyping) || (!retyped && !self.remember_undo) {
            return false;
        }
        let mut changed = !retyped && self.reject(from, to);
        if self.learn_retyping {
            counts.record(from);
            if let Some(word) = counts.pending.take() {
                if word.contains(' ') {
                    changed |= self.reject(from, to);
                } else {
                    changed |= self.keep_word(&word);
                }
            }
        }
        changed
    }
    fn reject(&mut self, from: &str, to: &str) -> bool {
        let row = format!("{from} → {to}");
        if self.rules[2].iter().any(|r| switcher::norm(r) == row) {
            return false;
        }
        self.rules[2].push(row);
        true
    }
    fn keep_word(&mut self, word: &str) -> bool {
        if self.rules[..2].iter().flatten().any(|row| {
            let (body, scope) = split_scope(row);
            scope.is_empty() && switcher::norm(body.split(" → ").next().unwrap()) == word
        }) {
            return false;
        }
        self.rules[0].push(word.to_owned());
        true
    }
}

impl State {
    fn save_learning(&mut self, h: HWND, next: Preferences) -> io::Result<()> {
        let Some(previous) = &self.prefs else {
            return Ok(());
        };
        next.save(&self.path.with_file_name("preferences.json"), previous)?;
        self.prefs = Some(next);
        self.flags_changed();
        self.refresh_rules(h);
        Ok(())
    }

    pub(super) fn learn_undo(&mut self, h: HWND) -> io::Result<()> {
        let mut queued = std::mem::take(&mut self.shared.rejected.lock().unwrap().queue);
        if queued.is_empty() {
            return Ok(());
        }
        let Some(mut next) = self.prefs.clone() else {
            return Ok(());
        };
        let mut counts = self.rejections.clone();
        let mut changed = false;
        while let Some(item) = queued.pop_front() {
            changed |= next.feedback(&mut counts, &item.from, &item.to, item.retyped);
        }
        if changed {
            self.save_learning(h, next)?;
        }
        self.rejections = counts;
        Ok(())
    }
}
