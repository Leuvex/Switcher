use serde::{Deserialize, Serialize};
use std::{fs, io, path::Path};
const PROTECTED: &str = "WindowsTerminal cmd powershell pwsh conhost mintty alacritty wezterm-gui mstsc vmware VirtualBoxVM";
const CREATIVE: &str =
    "3dsmax maya houdini houdinifx Photoshop AfterFX ZBrush UnrealEditor Resolve";
fn names(s: &str) -> Vec<String> {
    s.split_whitespace().map(str::to_owned).collect()
}
#[derive(Clone, Deserialize, Serialize, Debug)]
#[serde(default, rename_all = "PascalCase")]
pub struct Settings {
    pub settings_version: u32,
    pub enabled: bool,
    pub auto_switch_layout: bool,
    pub auto_fix_spelling: bool,
    pub use_ai: bool,
    pub ai_context: bool,
    pub learn_retyping: bool,
    pub remember_undo: bool,
    pub fix_case: bool,
    pub fix_spaces: bool,
    pub capitalize_sentences: bool,
    pub min_word_length: usize,
    pub min_spell_fix_length: usize,
    #[serde(skip)]
    pub check_all_apps: bool,
    pub excluded_processes: Vec<String>,
    pub excluded_window_classes: Vec<String>,
    pub hotkey: String,
    pub beep: bool,
    pub toggle_hotkey_if_ignored: bool,
}
impl Default for Settings {
    fn default() -> Self {
        let mut apps =
            names("Code devenv rider64 idea64 sublime_text notepad++ Unity UnityHub blender");
        apps.extend(names(PROTECTED));
        apps.extend(names(CREATIVE));
        Self {
            settings_version: 0,
            enabled: true,
            auto_switch_layout: true,
            auto_fix_spelling: true,
            use_ai: true,
            ai_context: true,
            learn_retyping: true,
            remember_undo: true,
            fix_case: true,
            fix_spaces: true,
            capitalize_sentences: true,
            min_word_length: 2,
            min_spell_fix_length: 3,
            check_all_apps: false,
            excluded_processes: apps,
            excluded_window_classes: names(
                "UnityWndClass UnrealWindow SDL_app GLFW30 Valve001 SysListView32 SysTreeView32",
            ),
            hotkey: "Pause".into(),
            beep: false,
            toggle_hotkey_if_ignored: false,
        }
    }
}
impl Settings {
    pub fn protected_process(app: &str) -> bool {
        PROTECTED
            .split_whitespace()
            .any(|name| name.eq_ignore_ascii_case(app))
    }
    pub fn guard_defaults() -> Self {
        Self {
            excluded_processes: names(PROTECTED),
            ..Self::default()
        }
    }
    pub fn load(dir: &Path) -> io::Result<Self> {
        match fs::read_to_string(dir.join("settings.json")) {
            Ok(s) => Self::parse(&s),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e),
        }
    }
    pub(crate) fn parse(data: &str) -> io::Result<Self> {
        let mut s: Self = serde_json_lenient::from_str(data.trim_start_matches('\u{feff}'))
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        if s.settings_version > 4
            || !(1..=64).contains(&s.min_word_length)
            || !(1..=64).contains(&s.min_spell_fix_length)
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "unsupported settings version or word length",
            ));
        }
        if s.settings_version < 2 && s.min_spell_fix_length == 4 {
            s.min_spell_fix_length = 3
        }
        if s.settings_version < 3 {
            for app in names(CREATIVE) {
                if !s
                    .excluded_processes
                    .iter()
                    .any(|x| x.eq_ignore_ascii_case(&app))
                {
                    s.excluded_processes.push(app)
                }
            }
        }
        Ok(s)
    }
    pub fn allows_target(&self, app: &str, classes: &[&str]) -> bool {
        !app.trim().is_empty()
            && !classes.is_empty()
            && classes.iter().all(|s| !s.trim().is_empty())
            && self.allows(app, classes)
    }
    pub fn allows(&self, app: &str, classes: &[&str]) -> bool {
        if self.check_all_apps {
            return self.enabled;
        }
        let name = app.to_lowercase();
        let name = name.strip_suffix(".exe").unwrap_or(&name);
        self.enabled
            && !self.excluded_processes.iter().any(|x| {
                let x = x.to_lowercase();
                x.strip_suffix(".exe").unwrap_or(&x) == name
            })
            && !classes.iter().any(|c| {
                self.excluded_window_classes
                    .iter()
                    .any(|x| x.eq_ignore_ascii_case(c))
            })
    }
}
