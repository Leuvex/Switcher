use super::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey,
};

const CHOICES: [&str; 9] = [
    "Pause",
    "Scroll",
    "F6",
    "F8",
    "F9",
    "Ctrl+F8",
    "Ctrl+F9",
    "Alt+F9",
    "hotkey.disabled",
];
const FIRST: i32 = 512;

#[derive(Default)]
pub(super) struct Binding {
    active: Option<(i32, usize)>,
}

impl Binding {
    pub(super) fn fill(&self, h: HWND, selection: usize) {
        unsafe {
            SendDlgItemMessageW(h, 137, CB_RESETCONTENT, 0, 0);
            for (index, name) in CHOICES.into_iter().enumerate() {
                let name = if index + 1 == CHOICES.len() {
                    tr(name)
                } else {
                    name
                };
                SendDlgItemMessageW(h, 137, CB_ADDSTRING, 0, wide(name).as_ptr() as isize);
            }
            SendDlgItemMessageW(h, 137, CB_SETCURSEL, selection.min(CHOICES.len() - 1), 0);
        }
    }
    pub(super) fn accepts(&self, id: usize) -> bool {
        self.active.is_some_and(|(active, _)| active as usize == id)
    }
    pub(super) fn clear(&mut self, h: HWND) {
        self.bind(h, CHOICES.len() - 1);
    }
    pub(super) fn bind(&mut self, h: HWND, index: usize) -> bool {
        self.change(
            index,
            |id, mods, key| unsafe { RegisterHotKey(h, id, mods, key) != 0 },
            |id| unsafe { UnregisterHotKey(h, id) != 0 },
        )
    }
    fn change(
        &mut self,
        index: usize,
        register: impl FnOnce(i32, u32, u32) -> bool,
        mut unregister: impl FnMut(i32) -> bool,
    ) -> bool {
        if self.active.is_some_and(|(_, i)| i == index) {
            return true;
        }
        let Some(name) = CHOICES.get(index) else {
            return false;
        };
        let next = if index == CHOICES.len() - 1 {
            None
        } else {
            let Some(key) = switcher::migration::hotkey(name) else {
                return false;
            };
            let id = FIRST + index as i32;
            if !register(
                id,
                MOD_NOREPEAT | u32::from(key.modifiers),
                u32::from(key.vk),
            ) {
                return false;
            }
            Some((id, index))
        };
        if let Some((id, _)) = self.active
            && !unregister(id)
        {
            if let Some((new, _)) = next {
                unregister(new);
            }
            return false;
        }
        self.active = next;
        true
    }
}

impl State {
    pub(super) fn sync_binding(&mut self, h: HWND) {
        let Some(prefs) = &self.prefs else { return };
        if !self.active() {
            self.binding.clear(h);
        } else if !self.binding.bind(h, prefs.shortcut) {
            label(h, 113, tr("hotkey.busy"));
        }
    }
    pub(super) fn change_binding(&mut self, h: HWND) {
        let Some(prefs) = &self.prefs else { return };
        let old = prefs.shortcut;
        let index = unsafe { SendDlgItemMessageW(h, 137, CB_GETCURSEL, 0, 0) } as usize;
        if old == index {
            return;
        }
        let mut next = prefs.clone();
        next.shortcut = index;
        let warning = if !self.binding.bind(h, index) {
            tr("hotkey.unavailable")
        } else if next
            .save(&self.path.with_file_name("preferences.json"), prefs)
            .is_err()
        {
            self.binding.clear(h);
            self.sync_binding(h);
            tr("hotkey.save")
        } else {
            self.prefs = Some(next);
            self.sync(h);
            return;
        };
        unsafe {
            SendDlgItemMessageW(h, 137, CB_SETCURSEL, old, 0);
        }
        label(h, 113, warning);
    }
}
