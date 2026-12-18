use super::*;
use std::sync::atomic::{AtomicBool, Ordering};
use switcher::engine::Action;
use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ALIAS, SND_MEMORY, SND_SYNC};

const CLIPS: [(&str, &[u8]); 8] = [
    (
        "Бархат",
        include_bytes!("../../assets/sounds/01-Velvet.wav"),
    ),
    ("Стекло", include_bytes!("../../assets/sounds/02-Glass.wav")),
    (
        "Бамбук",
        include_bytes!("../../assets/sounds/03-Bamboo.wav"),
    ),
    ("Капля", include_bytes!("../../assets/sounds/04-Drop.wav")),
    (
        "Переключение",
        include_bytes!("../../assets/sounds/05-Switch.wav"),
    ),
    ("Клавиша", include_bytes!("../../assets/sounds/06-Key.wav")),
    ("Шёлк", include_bytes!("../../assets/sounds/07-Silk.wav")),
    (
        "Импульс",
        include_bytes!("../../assets/sounds/08-Pulse.wav"),
    ),
];
const SYSTEM: u8 = 9;
const TBM_GETPOS: u32 = WM_USER;
static BUSY: AtomicBool = AtomicBool::new(false);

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
        play(self.selection(action), self.volume);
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

fn play(id: u8, volume: u8) -> bool {
    if !(1..=SYSTEM).contains(&id)
        || (volume == 0 && id != SYSTEM)
        || BUSY.swap(true, Ordering::AcqRel)
    {
        return false;
    }
    let result = std::thread::Builder::new()
        .name("sound".into())
        .spawn(move || {
            // Synchronous playback on this worker keeps the buffer alive and prevents overlapping cues.
            unsafe {
                if id == SYSTEM {
                    PlaySoundW(w!("SystemDefault"), null_mut(), SND_ALIAS | SND_SYNC);
                } else {
                    let data = scaled(CLIPS[usize::from(id - 1)].1, volume);
                    PlaySoundW(data.as_ptr().cast(), null_mut(), SND_MEMORY | SND_SYNC);
                }
            }
            BUSY.store(false, Ordering::Release);
        });
    if result.is_err() {
        BUSY.store(false, Ordering::Release);
    }
    result.is_ok()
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
        error("Не удалось открыть настройки звука.");
    }
}

unsafe extern "system" fn dialog(h: HWND, msg: u32, wp: usize, _: isize) -> isize {
    std::panic::catch_unwind(|| dispatch_sound(h, msg, wp)).unwrap_or_else(|_| {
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
            EnableWindow(
                GetDlgItem(h, button),
                (id == SYSTEM || (id != 0 && opts.volume > 0)).into(),
            );
        }
    }
    label(
        h,
        307,
        if ids.contains(&SYSTEM) {
            "Громкость системного звука задаётся в Windows."
        } else if !has_clip {
            "Для обоих действий выбран режим без звука."
        } else if opts.volume == 0 {
            "Увеличьте громкость, чтобы услышать сигнал."
        } else {
            ""
        },
    );
}

fn dispatch_sound(h: HWND, msg: u32, wp: usize) -> isize {
    let id = (wp & 0xffff) as i32;
    unsafe {
        if msg == WM_INITDIALOG {
            let Some((enabled, opts)) =
                STATE.with_borrow(|s| s.as_ref()?.prefs.as_ref().map(|p| (p.beep, p.sounds)))
            else {
                EndDialog(h, 0);
                return 1;
            };
            CheckDlgButton(h, 300, enabled.into());
            for (combo, selected) in [(301, opts.correction), (302, opts.layout)] {
                for name in std::iter::once("Без звука")
                    .chain(CLIPS.iter().map(|c| c.0))
                    .chain(["Звук Windows"])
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
                    label(
                        h,
                        307,
                        "Не удалось начать воспроизведение. Попробуйте ещё раз.",
                    );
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
                    label(
                        h,
                        307,
                        "Не удалось сохранить настройки. Проверьте права и изменения файла.",
                    );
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
