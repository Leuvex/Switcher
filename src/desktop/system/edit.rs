use super::{Owned, class, guard, legacy_running};
use std::{
    cell::Cell,
    io,
    ptr::null_mut,
    time::{Duration, Instant},
};
use switcher::engine::Action;
use switcher::{
    engine::{Decision, EditContext},
    input::Field,
};
use windows_sys::Win32::{
    Foundation::HWND,
    UI::{
        Accessibility::*, Controls::*, Input::KeyboardAndMouse::IsWindowEnabled,
        WindowsAndMessaging::*,
    },
};

use std::sync::atomic::{AtomicU64, Ordering};
static GENERATION: AtomicU64 = AtomicU64::new(0);
pub(super) fn focus_generation() -> u64 {
    GENERATION.load(Ordering::Acquire)
}
thread_local! {
    static FOCUS: Cell<u64> = const { Cell::new(0) };
    static CHANGE: Cell<Option<(HWND,Instant)>> = const { Cell::new(None) };
}

unsafe extern "system" fn changed(
    _: HWINEVENTHOOK,
    event: u32,
    h: HWND,
    object: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    if event != EVENT_OBJECT_VALUECHANGE {
        GENERATION.fetch_add(1, Ordering::Release);
        FOCUS.set(FOCUS.get().wrapping_add(1));
        CHANGE.set(None);
    } else if object == OBJID_CLIENT && !h.is_null() {
        CHANGE.set(Some((h, Instant::now())));
    }
}

fn send(h: HWND, msg: u32, w: usize, l: isize) -> Option<usize> {
    let mut value = 0;
    // Only synchronous, system-marshalled Edit messages use caller-owned buffers.
    let ok = unsafe {
        SendMessageTimeoutW(
            h,
            msg,
            w,
            l,
            SMTO_ABORTIFHUNG | SMTO_BLOCK | SMTO_ERRORONEXIT,
            100,
            &mut value,
        )
    };
    (ok != 0).then_some(value)
}

fn focused(pid: u32, h: HWND) -> Option<()> {
    let f = guard::capture()?;
    if f.pid != pid || f.child != h || class(h)?.to_lowercase() != "edit" {
        return None;
    }
    let style = unsafe { GetWindowLongW(h, GWL_STYLE) };
    (style & ES_MULTILINE != 0
        && style & (ES_READONLY | ES_PASSWORD) == 0
        && unsafe { IsWindowEnabled(h) } != 0
        && send(h, EM_GETPASSWORDCHAR, 0, 0)? == 0)
        .then_some(())
}

pub(super) fn snapshot(pid: u32, h: HWND) -> Option<Vec<u16>> {
    focused(pid, h)?;
    let end = send(h, WM_GETTEXTLENGTH, 0, 0)?;
    if !(2..=4095).contains(&end) || send(h, EM_GETSEL, 0, 0)? != end | (end << 16) {
        return None;
    }
    let mut text = vec![0u16; end + 1];
    if send(h, WM_GETTEXT, text.len(), text.as_mut_ptr() as isize)? != end {
        return None;
    }
    text.pop();
    Some(text)
}

struct ManualEdit {
    at: Instant,
    window: usize,
    generation: u64,
    expected: blake3::Hash,
}
static MANUAL: std::sync::Mutex<Option<ManualEdit>> = std::sync::Mutex::new(None);

pub(super) fn expect_manual(
    target: &guard::Focus,
    context: [u8; 32],
    delete: usize,
    replacement: &str,
) -> Option<()> {
    let before = String::from_utf16(&snapshot(target.pid, target.child)?).ok()?;
    if blake3::hash(before.as_bytes()).as_bytes() != &context {
        return None;
    }
    let (cut, _) = before.char_indices().rev().nth(delete.checked_sub(1)?)?;
    let mut hash = blake3::Hasher::new();
    hash.update(&before.as_bytes()[..cut]);
    hash.update(replacement.as_bytes());
    *MANUAL.lock().ok()? = Some(ManualEdit {
        at: Instant::now(),
        window: target.child as usize,
        generation: focus_generation(),
        expected: hash.finalize(),
    });
    Some(())
}

fn consume_manual(pending: &mut Option<ManualEdit>, window: usize, before: &[u16]) -> bool {
    pending.take().is_some_and(|m| {
        m.window == window
            && m.generation == focus_generation()
            && m.at.elapsed() < Duration::from_secs(1)
            && String::from_utf16(before).is_ok_and(|s| blake3::hash(s.as_bytes()) == m.expected)
    })
}

fn boundary(text: &str) -> Option<(EditContext, usize)> {
    if let Some(body) = text
        .strip_suffix("\r\n")
        .or_else(|| text.strip_suffix(['\n', '\r', '\t']))
    {
        let width = text.len() - body.len();
        return Some((EditContext::read_field(&format!("{body} "), false)?, width));
    }
    Some((EditContext::read_field(text, false)?, 1))
}

const SETTLE: Duration = Duration::from_millis(10);

fn wait_ms(elapsed: Option<Duration>) -> u32 {
    elapsed.map_or(50, |age| {
        SETTLE.saturating_sub(age).as_micros().div_ceil(1000) as u32
    })
}

fn correction(
    before: &[u16],
    decide: impl Fn(&EditContext) -> Decision,
) -> Option<(usize, Vec<u16>, Decision)> {
    let text = String::from_utf16(before).ok()?;
    let (context, width) = boundary(&text)?;
    let d = decide(&context);
    let word = context.source(&d)?;
    let end = before.len().checked_sub(width)?;
    let start = end.checked_sub(word.encode_utf16().count())?;
    if !word.encode_utf16().eq(before[start..end].iter().copied()) {
        return None;
    }
    let replacement = d
        .text
        .encode_utf16()
        .chain(before[end..].iter().copied())
        .chain([0])
        .collect();
    Some((start, replacement, d))
}

fn correct(
    decide: impl Fn(&EditContext) -> Decision,
    valid: impl Fn() -> bool,
    target: &guard::Focus,
    epoch: u64,
    listener: &super::uia::Listener,
    fallback: bool,
) -> Option<Action> {
    let (pid, h) = (target.pid, target.child);
    focused(pid, h)?;
    if legacy_running().ok()?
        || guard::probe_target(pid, h, listener.check_all_apps()) != Field::Editable
    {
        return None;
    }
    let before = snapshot(pid, h)?;
    if consume_manual(&mut *MANUAL.lock().ok()?, h as usize, &before) {
        return None;
    }
    if matches!(before.last(), Some(32 | 160)) && listener.armed() {
        if snapshot(pid, h)? != before || !valid() {
            return None;
        }
        if listener.restored(target, epoch, &before) {
            return None;
        }
    }
    let (start, replacement, d) = correction(&before, decide)?;
    let end = before.len();
    if start + replacement.len() - 1 > send(h, EM_GETLIMITTEXT, 0, 0)?
        || snapshot(pid, h)? != before
        || !valid()
    {
        return None;
    }
    send(h, EM_SETSEL, start, end as isize)?;
    focused(pid, h)?;
    if send(h, EM_GETSEL, 0, 0)? != start | (end << 16) {
        return None;
    }
    if !valid() || legacy_running().ok() != Some(false) {
        send(h, EM_SETSEL, end, end as isize)?;
        return None;
    }
    send(h, EM_REPLACESEL, 1, replacement.as_ptr() as isize)?;
    let actual = snapshot(pid, h)?;
    if actual[..] != [&before[..start], &replacement[..replacement.len() - 1]].concat() {
        return None;
    }
    if guard::capture().as_ref() != Some(target) {
        return None;
    }
    if matches!(before.last(), Some(32 | 160)) {
        let original = String::from_utf16(&before[start..end - 1]).ok()?;
        listener.remember(target, epoch, &actual, &before, original, &d);
    }
    if matches!(
        d.action,
        Action::Switch | Action::SwitchPair | Action::FixAndSwitch
    ) {
        guard::switch_layout(pid, h, d.language(), fallback)
    }
    Some(d.action)
}

pub fn run(
    start: impl FnOnce() -> io::Result<super::uia::Listener>,
    mode: impl Fn() -> Option<u64>,
    allows: impl Fn(&str, &[&str]) -> bool,
    decide: impl Fn(&str, &EditContext) -> Decision,
    feedback: impl Fn(Action),
    fallback: impl Fn() -> bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let lock = unsafe {
        windows_sys::Win32::System::Threading::CreateMutexW(
            null_mut(),
            0,
            windows_sys::core::w!("Local\\SwitcherRust.Notepad"),
        )
    };
    if lock.is_null() {
        return Err(io::Error::last_os_error().into());
    }
    let _lock = Owned(lock);
    if unsafe { windows_sys::Win32::Foundation::GetLastError() }
        == windows_sys::Win32::Foundation::ERROR_ALREADY_EXISTS
    {
        return Err("Edit adapter already running".into());
    }

    let listener = start()?;
    // Out-of-context callbacks run on this thread while it pumps messages. Unhook before exit.
    unsafe {
        let mut hooks = Vec::new();
        for event in [
            EVENT_OBJECT_FOCUS,
            EVENT_SYSTEM_FOREGROUND,
            EVENT_OBJECT_VALUECHANGE,
        ] {
            let hook = SetWinEventHook(
                event,
                event,
                null_mut(),
                Some(changed),
                0,
                0,
                WINEVENT_OUTOFCONTEXT
                    | if event == EVENT_OBJECT_VALUECHANGE {
                        WINEVENT_SKIPOWNPROCESS
                    } else {
                        0
                    },
            );
            if hook.is_null() {
                let err = io::Error::last_os_error();
                for old in hooks {
                    UnhookWinEvent(old);
                }
                return Err(err.into());
            }
            hooks.push(hook);
        }
        let mut last = None;
        let mut epoch = mode();
        let mut generation = FOCUS.get();
        loop {
            let timeout = wait_ms(CHANGE.get().map(|(_, at)| at.elapsed()));
            if MsgWaitForMultipleObjects(0, std::ptr::null(), 0, timeout, QS_ALLINPUT)
                == windows_sys::Win32::Foundation::WAIT_FAILED
            {
                let err = io::Error::last_os_error();
                for hook in hooks {
                    UnhookWinEvent(hook);
                }
                return Err(err.into());
            }
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let Some(current) = mode() else { break };
            if generation != FOCUS.get() {
                generation = FOCUS.get();
                last = None;
            }
            if epoch != Some(current) || current % 2 == 1 {
                epoch = Some(current);
                CHANGE.set(None);
                last = None;
                continue;
            }
            let Some((h, at)) = CHANGE.get() else {
                continue;
            };
            if at.elapsed() < SETTLE {
                continue;
            }
            CHANGE.set(None);
            if at.elapsed() > Duration::from_secs(1) {
                continue;
            }
            let Some(f) = guard::capture() else { continue };
            if f.child != h
                || f.pid == std::process::id()
                || !class(h).is_some_and(|c| c.eq_ignore_ascii_case("edit"))
            {
                continue;
            }
            let Some(app) = super::target::allowed_app(f.pid) else {
                continue;
            };
            let Some(top) = class(f.top) else { continue };
            if !allows(&app, &[&top, "Edit"]) || focused(f.pid, h).is_none() {
                continue;
            }
            let Some(len) = send(h, WM_GETTEXTLENGTH, 0, 0) else {
                continue;
            };
            let grew = last.is_none_or(|(old, n)| old != h || len > n);
            let valid = || {
                // Deliver pending WinEvents after the blocking UIA probe.
                PeekMessageW(&mut MSG::default(), null_mut(), 0, 0, PM_NOREMOVE);
                at.elapsed() < Duration::from_secs(1)
                    && mode() == Some(current)
                    && generation == FOCUS.get()
                    && CHANGE.get().is_none()
            };
            if grew
                && (2..=4095).contains(&len)
                && valid()
                && let Some(action) = correct(
                    |word| decide(&app, word),
                    valid,
                    &f,
                    current,
                    &listener,
                    fallback(),
                )
            {
                feedback(action);
            }
            // A later keystroke queued during the probe still needs its own growth check.
            if CHANGE.get().is_none() {
                last = send(h, WM_GETTEXTLENGTH, 0, 0).map(|n| (h, n));
            }
        }
        for hook in hooks {
            UnhookWinEvent(hook);
        }
        Ok(())
    }
}
