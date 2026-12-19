use super::*;
use switcher::engine::Action;
use windows_sys::Win32::Media::Audio::{
    PlaySoundW, SND_ALIAS, SND_ASYNC, SND_MEMORY, SND_NODEFAULT, SND_SYSTEM,
};

const CLIPS: [(&str, &[u8]); 8] = [
    (
        "sounds.velvet",
        include_bytes!("../../assets/sounds/01-Velvet.wav"),
    ),
    (
        "sounds.glass",
        include_bytes!("../../assets/sounds/02-Glass.wav"),
    ),
    (
        "sounds.bamboo",
        include_bytes!("../../assets/sounds/03-Bamboo.wav"),
    ),
    (
        "sounds.drop",
        include_bytes!("../../assets/sounds/04-Drop.wav"),
    ),
    (
        "sounds.switch",
        include_bytes!("../../assets/sounds/05-Switch.wav"),
    ),
    (
        "sounds.key",
        include_bytes!("../../assets/sounds/06-Key.wav"),
    ),
    (
        "sounds.silk",
        include_bytes!("../../assets/sounds/07-Silk.wav"),
    ),
    (
        "sounds.pulse",
        include_bytes!("../../assets/sounds/08-Pulse.wav"),
    ),
];
const SYSTEM: u8 = 9;
const TBM_GETPOS: u32 = WM_USER;

#[derive(Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(super) struct Options {
    correction: u8,
    layout: u8,
    volume: u8,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            correction: 1,
            layout: 5,
            volume: 40,
        }
    }
}

impl Options {
    fn selection(self, action: Action) -> u8 {
        match action {
            Action::Switch | Action::SwitchPair | Action::FixAndSwitch => self.layout,
            Action::Keep => 0,
            _ => self.correction,
        }
    }

    pub(super) fn notify(self, action: Action) {
        let id = self.selection(action);
        if playable(id, self.volume) {
            let _ = std::thread::Builder::new()
                .name("sound".into())
                .spawn(move || play(id, self.volume));
        }
    }
}

fn scaled(clip: &[u8], volume: u8) -> Vec<u8> {
    let mut data = clip.to_vec();
    // All bundled WAVs have a 44-byte header followed by signed PCM16 samples.
    for bytes in data[44..].as_chunks_mut::<2>().0 {
        let sample = i16::from_le_bytes(*bytes);
        let value = i32::from(sample) * i32::from(volume.min(100)) / 100;
        bytes.copy_from_slice(&(value as i16).to_le_bytes());
    }
    data
}

fn playable(id: u8, volume: u8) -> bool {
    id == SYSTEM || (1..SYSTEM).contains(&id) && volume > 0
}

fn play(id: u8, volume: u8) -> bool {
    if !playable(id, volume) {
        return false;
    }
    // WinMM borrows SND_MEMORY until playback ends. Starting the next cue stops the
    // previous one. Keep the old buffer on failure, when it may still be playing.
    static CURRENT: std::sync::Mutex<Vec<u8>> = std::sync::Mutex::new(Vec::new());
    let mut current = CURRENT.lock().expect("sound buffer lock poisoned");
    let data;
    let (source, kind) = if id == SYSTEM {
        data = Vec::new();
        (w!(".Default"), SND_ALIAS | SND_SYSTEM)
    } else {
        data = scaled(CLIPS[usize::from(id - 1)].1, volume);
        (data.as_ptr().cast(), SND_MEMORY)
    };
    if unsafe { PlaySoundW(source, null_mut(), kind | SND_ASYNC | SND_NODEFAULT) } == 0 {
        return false;
    }
    *current = data;
    true
}

pub(super) fn show(owner: HWND) {
    if unsafe {
        DialogBoxParamW(
            GetModuleHandleW(null_mut()),
            104usize as _,
            owner,
            Some(dialog),
            0,
        )
    } == -1
    {
        error(tr("sounds.failed"));
    }
}

unsafe extern "system" fn dialog(h: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    std::panic::catch_unwind(|| {
        appearance::handle(h, msg, wp, lp).unwrap_or_else(|| dispatch_sound(h, msg, wp))
    })
    .unwrap_or_else(|_| {
        unsafe {
            EndDialog(h, -1);
        }
        1
    })
}

fn read_controls(h: HWND) -> Options {
    let selected = |id| unsafe {
        SendDlgItemMessageW(h, id, CB_GETCURSEL, 0, 0).clamp(0, SYSTEM as isize) as u8
    };
    Options {
        correction: selected(301),
        layout: selected(302),
        volume: unsafe { SendDlgItemMessageW(h, 305, TBM_GETPOS, 0, 0) as u8 },
    }
}

fn refresh(h: HWND) {
    let opts = read_controls(h);
    label(h, 306, &format!("{} %", opts.volume));
    let ids = [opts.correction, opts.layout];
    let has_clip = ids.iter().any(|i| (1..SYSTEM).contains(i));
    unsafe {
        EnableWindow(GetDlgItem(h, 305), has_clip.into());
        for (button, id) in [(303, opts.correction), (304, opts.layout)] {
            EnableWindow(GetDlgItem(h, button), playable(id, opts.volume).into());
        }
    }
    label(
        h,
        307,
        if unsafe { IsDlgButtonChecked(h, 300) } == 0 {
            tr("sounds.off_hint")
        } else if ids.contains(&SYSTEM) {
            tr("sounds.system_hint")
        } else if !has_clip {
            tr("sounds.silent_hint")
        } else if opts.volume == 0 {
            tr("sounds.volume_hint")
        } else {
            ""
        },
    );
}

fn dispatch_sound(h: HWND, msg: u32, wp: usize) -> isize {
    let id = (wp & 0xffff) as i32;
    unsafe {
        if msg == WM_INITDIALOG {
            i18n::captions(h, 104);
            let Some((enabled, opts)) =
                STATE.with_borrow(|s| s.as_ref()?.prefs.as_ref().map(|p| (p.beep, p.sounds)))
            else {
                EndDialog(h, 0);
                return 1;
            };
            CheckDlgButton(h, 300, enabled.into());
            for (combo, selected) in [(301, opts.correction), (302, opts.layout)] {
                for name in std::iter::once(tr("sounds.silent"))
                    .chain(CLIPS.iter().map(|c| tr(c.0)))
                    .chain([tr("sounds.system")])
                {
                    if SendDlgItemMessageW(h, combo, CB_ADDSTRING, 0, wide(name).as_ptr() as isize)
                        < 0
                    {
                        EndDialog(h, -1);
                        return 1;
                    }
                }
                SendDlgItemMessageW(
                    h,
                    combo,
                    CB_SETCURSEL,
                    if selected <= SYSTEM {
                        selected as usize
                    } else {
                        0
                    },
                    0,
                );
            }
            SendDlgItemMessageW(h, 305, TBM_SETRANGEMAX, 1, 100);
            SendDlgItemMessageW(h, 305, TBM_SETPOS, 1, opts.volume.min(100) as isize);
            refresh(h);
            return 1;
        }
        if msg == WM_HSCROLL
            || msg == WM_COMMAND && wp == 300
            || (msg == WM_COMMAND && matches!(id, 301 | 302) && wp >> 16 == CBN_SELCHANGE as usize)
        {
            refresh(h);
            return 1;
        }
        if msg == WM_CLOSE || (msg == WM_COMMAND && id == IDCANCEL) {
            EndDialog(h, 0);
            return 1;
        }
        if msg != WM_COMMAND || wp >> 16 != 0 {
            return 0;
        }
        let opts = read_controls(h);
        match id {
            303 | 304 => {
                refresh(h);
                if !play(
                    if id == 303 {
                        opts.correction
                    } else {
                        opts.layout
                    },
                    opts.volume,
                ) {
                    label(h, 307, tr("sounds.play"));
                }
            }
            IDOK => {
                let enabled = IsDlgButtonChecked(h, 300) != 0;
                let saved = STATE.with_borrow_mut(|state| {
                    let s = state.as_mut()?;
                    let previous = s.prefs.as_ref()?;
                    let mut next = previous.clone();
                    next.beep = enabled;
                    next.sounds = opts;
                    next.save(&s.path.with_file_name("preferences.json"), previous)
                        .ok()?;
                    *s.shared.sounds.lock().expect("sound lock poisoned") = opts;
                    s.shared.current().settings.beep = enabled;
                    s.prefs = Some(next);
                    Some(())
                });
                if saved.is_none() {
                    label(h, 307, tr("sounds.save"));
                } else {
                    CheckDlgButton(GetParent(h), 144, enabled.into());
                    EndDialog(h, 1);
                }
            }
            _ => return 0,
        }
        1
    }
}
