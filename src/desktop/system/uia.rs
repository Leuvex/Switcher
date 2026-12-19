mod retype;
use super::{STOP, SharedEngine, class, encode::encode, guard, legacy_running};
pub(in crate::desktop) use retype::Feedback;
use retype::Location;
use std::{
    io,
    mem::size_of,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};
use switcher::engine::Action;
use switcher::{input::Field, packet::plan};
use windows::Win32::{System::Ole::*, UI::Accessibility::*};
use windows_sys::Win32::UI::{
    Input::KeyboardAndMouse::*,
    WindowsAndMessaging::{
        ES_MULTILINE, GWL_STYLE, GetWindowLongW, MSG, PM_NOREMOVE, PeekMessageW,
    },
};

#[derive(serde::Serialize, serde::Deserialize, PartialEq)]
struct Snapshot {
    offset: Option<i32>,
    suffix: Option<char>,
    id: Vec<i32>,
    input: switcher::engine::EditContext,
    context: [u8; 32],
}

impl Snapshot {
    fn followed_by_space(&self, next: &Self) -> bool {
        self.id == next.id
            && self.input == next.input
            && self.suffix.is_none()
            && next.suffix.is_some()
            && self
                .offset
                .zip(next.offset)
                .is_some_and(|(old, new)| old >= 0 && old.checked_add(1) == Some(new))
    }
}

fn snapshot(field: &IUIAutomationElement) -> Option<Snapshot> {
    unsafe {
        let pattern: IUIAutomationTextPattern =
            field.GetCurrentPatternAs(UIA_TextPatternId).ok()?;
        let ranges = pattern.GetSelection().ok()?;
        if ranges.Length().ok()? != 1 {
            return None;
        }
        let range = ranges.GetElement(0).ok()?;
        let start = TextPatternRangeEndpoint_Start;
        if range
            .CompareEndpoints(start, &range, TextPatternRangeEndpoint_End)
            .ok()?
            != 0
        {
            return None;
        }
        let readonly = range.GetAttributeValue(UIA_IsReadOnlyAttributeId).ok()?;
        if bool::try_from(&readonly).ok()? {
            return None;
        }
        // Some Chromium providers move across editor boundaries into surrounding UI.
        // Verify the caret and limit every text read to this field's document range.
        let document = pattern.DocumentRange().ok()?;
        let end = TextPatternRangeEndpoint_End;
        let at_end = range.CompareEndpoints(end, &document, end).ok()?;
        if at_end > 0 {
            // Chromium may place a textarea caret just after the last text node.
            // Accept that boundary only if the preceding character is inside it.
            let previous = range.Clone().ok()?;
            if previous
                .MoveEndpointByUnit(start, TextUnit_Character, -1)
                .ok()?
                != -1
                || previous.CompareEndpoints(start, &document, end).ok()? >= 0
                || previous.CompareEndpoints(start, &document, start).ok()? < 0
            {
                return None;
            }
            range.MoveEndpointByRange(end, &document, end).ok()?;
            range.MoveEndpointByRange(start, &document, end).ok()?;
        }
        if range.CompareEndpoints(start, &document, start).ok()? <= 0 {
            return None;
        }
        let moved = range
            .MoveEndpointByUnit(start, TextUnit_Character, -66)
            .ok()?;
        if !(-66..=-1).contains(&moved) {
            return None;
        }
        let relative = range.CompareEndpoints(start, &document, start).ok()?;
        if relative < 0 {
            range.MoveEndpointByRange(start, &document, start).ok()?;
        }
        let text = String::from_utf16(&range.GetText(133).ok()?).ok()?;
        let count = text.chars().count() as i32;
        if count == 0 || count > -moved || (relative >= 0 && count != -moved) {
            return None;
        }
        let truncated = relative > 0;
        let suffix = text
            .chars()
            .next_back()
            .filter(|c| matches!(c, ' ' | '\u{a0}'));
        if suffix.is_none() && at_end < 0 {
            let next = range.Clone().ok()?;
            next.MoveEndpointByRange(start, &range, TextPatternRangeEndpoint_End)
                .ok()?;
            let extends_word = match next
                .MoveEndpointByUnit(TextPatternRangeEndpoint_End, TextUnit_Character, 1)
                .ok()?
            {
                0 => false,
                1 => {
                    if next.CompareEndpoints(end, &document, end).ok()? > 0 {
                        return None;
                    }
                    let next = String::from_utf16(&next.GetText(2).ok()?).ok()?;
                    !next.chars().next()?.is_whitespace()
                        && !next.starts_with(['.', ',', '!', '?', ':', ';', ')', ']'])
                }
                _ => return None,
            };

            if extends_word {
                return None;
            }
        }
        let offset = if !truncated {
            Some(count)
        } else if at_end >= 0 {
            Some(-1)
        } else {
            let earlier = range
                .MoveEndpointByUnit(start, TextUnit_Character, -4096)
                .ok()?;
            if (-4096..=0).contains(&earlier)
                && range.CompareEndpoints(start, &document, start).ok()? == 0
            {
                Some(count - earlier)
            } else {
                let remaining = range
                    .MoveEndpointByUnit(end, TextUnit_Character, 4096)
                    .ok()?;
                ((0..=4096).contains(&remaining)
                    && range.CompareEndpoints(end, &document, end).ok()? == 0)
                    .then_some(-1 - remaining)
            }
        };
        let input = if suffix.is_some() {
            switcher::engine::EditContext::read_field(&text, truncated)?
        } else {
            switcher::engine::EditContext::read_field(&format!("{text} "), truncated)?
        };
        // GetRuntimeId transfers ownership of the SAFEARRAY to the caller.
        let array = field.GetRuntimeId().ok()?;
        if array.is_null() {
            return None;
        }
        let result = (|| {
            if SafeArrayGetDim(array) != 1 || SafeArrayGetElemsize(array) != 4 {
                return None;
            }
            let lo = SafeArrayGetLBound(array, 1).ok()?;
            let hi = SafeArrayGetUBound(array, 1).ok()?;
            if !(0..32).contains(&hi.checked_sub(lo)?) {
                return None;
            }
            let mut id = Vec::new();
            for i in lo..=hi {
                let mut n = 0i32;
                SafeArrayGetElement(array, &i, (&mut n as *mut i32).cast()).ok()?;
                id.push(n);
            }
            Some(Snapshot {
                offset,
                suffix,
                id,
                input,
                context: *blake3::hash(text.as_bytes()).as_bytes(),
            })
        })();
        let _ = SafeArrayDestroy(array);
        result
    }
}

pub(in crate::desktop) fn child() -> i32 {
    let mut settings = switcher::settings::Settings::guard_defaults();
    guard::serve(|api, all_apps| {
        settings.check_all_apps = all_apps;
        let target = guard::capture()?;
        let expected = format!("{}:{}", target.pid, target.child as usize);
        if std::env::var("SWITCHER_CARET").ok()? != expected {
            return None;
        }
        let mut result = None;
        let state = guard::inspect(api, &settings, |field| {
            result = Some(snapshot(field)?);
            Some(())
        });
        if state != Some(Field::Editable) || guard::capture() != Some(target) {
            return None;
        }
        serde_json::to_vec(&result?).ok()
    })
}

fn native_snapshot(text: &[u16]) -> Option<Snapshot> {
    let text = String::from_utf16(text).ok()?;
    let suffix = text
        .chars()
        .next_back()
        .filter(|c| matches!(c, ' ' | '\u{a0}'));
    let input = if suffix.is_some() {
        switcher::engine::EditContext::read_field(&text, false)?
    } else {
        switcher::engine::EditContext::read_field(&format!("{text} "), false)?
    };
    Some(Snapshot {
        id: Vec::new(),
        offset: Some(text.chars().count() as i32),
        context: *blake3::hash(text.as_bytes()).as_bytes(),
        input,
        suffix,
    })
}

thread_local! {static CLIENT: super::worker::Client = Default::default();}

pub(super) fn prepare_class(top: &str) -> bool {
    top.starts_with("Chrome_WidgetWin_") || top == "RuneWindow"
}

fn prepare_editor(shared: &SharedEngine) -> Option<()> {
    let f = guard::capture()?;
    let top = class(f.top)?;
    if !prepare_class(&top) || f.pid == std::process::id() {
        return None;
    }
    let app = super::target::allowed_app(f.pid)?;
    if !shared
        .current()
        .settings
        .allows_target(&app, &[&top, &class(f.child)?])
        || legacy_running().ok()?
    {
        return None;
    }
    CLIENT.with(|client| client.prepare(f.pid, f.child))
}
fn probe(target: &guard::Focus, native: bool, all_apps: bool) -> Option<Snapshot> {
    if native {
        if guard::probe_target(target.pid, target.child, all_apps) != Field::Editable {
            return None;
        }
        return native_snapshot(&super::edit::snapshot(target.pid, target.child)?);
    }
    let bytes = CLIENT.with(|c| {
        c.probe(
            target.pid,
            target.child,
            "--caret-child",
            "SWITCHER_CARET",
            all_apps,
        )
    })?;
    serde_json::from_slice(&bytes).ok()
}

pub(super) fn caps_lock() -> bool {
    unsafe { GetKeyState(VK_CAPITAL as i32) & 1 != 0 }
}
fn pressed(key: u16) -> bool {
    unsafe { GetAsyncKeyState(key as i32) < 0 }
}
pub(super) fn idle() -> Option<u32> {
    if [
        VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN, VK_SPACE, VK_LBUTTON, VK_RBUTTON,
    ]
    .into_iter()
    .any(pressed)
    {
        return None;
    }
    let mut info = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    (unsafe { GetLastInputInfo(&mut info) } != 0).then_some(info.dwTime)
}

pub(super) struct Request {
    key: u16,
    generation: u64,
    pid: u32,
    window: usize,
    epoch: u64,
    at: Instant,
}
impl Request {
    pub(super) fn new(epoch: u64, key: u16) -> Option<Self> {
        let generation = super::edit::focus_generation();
        let target = guard::capture()?;
        Some(Self {
            key,
            generation,
            pid: target.pid,
            window: target.child as usize,
            epoch,
            at: Instant::now(),
        })
    }
    fn matches(&self, focus: &guard::Focus, version: u64) -> bool {
        self.pid == focus.pid
            && self.window == focus.child as usize
            && self.epoch == version
            && self.generation == super::edit::focus_generation()
            && self.at.elapsed() < Duration::from_millis(450)
    }
}

fn rejected_pair(action: Action, from: &str, to: &str) -> Option<(String, String)> {
    if !matches!(action, Action::Fix | Action::FixAndSwitch | Action::Switch) {
        return None;
    }
    let clean = |s: &str| switcher::norm(s.trim_end_matches(['.', ',', '!', '?']));
    let mut from = clean(from);
    let to = clean(to);
    if action == Action::FixAndSwitch {
        from = switcher::score::flip(&from);
    }
    if from == to
        || [&from, &to]
            .into_iter()
            .any(|s| s.is_empty() || !s.chars().all(char::is_alphabetic))
    {
        return None;
    }
    Some((from, to))
}

struct Last {
    automatic: Option<Action>,
    at: Instant,
    epoch: u64,
    pid: u32,
    window: usize,
    after: Snapshot,
    original: String,
    changed: String,
    generation: u64,
}
impl Last {
    fn matches(&self, focus: &guard::Focus, version: u64, current: &Snapshot) -> bool {
        self.pid == focus.pid
            && self.window == focus.child as usize
            && self.epoch == version
            && self.generation == super::edit::focus_generation()
            && self.at.elapsed() < Duration::from_secs(30)
            && current.offset.is_some()
            && self.after == *current
    }
}

struct Replacement {
    delete: usize,
    text: String,
    original: String,
    action: Action,
    language: Option<switcher::tracker::Layout>,
}
fn replacement(before: &Snapshot, d: switcher::engine::Decision) -> Option<Replacement> {
    let original = before.input.source(&d)?;
    let language = if matches!(
        d.action,
        Action::Switch | Action::SwitchPair | Action::FixAndSwitch
    ) {
        d.language()
    } else {
        None
    };
    let suffix = before.suffix.map(String::from).unwrap_or_default();
    Some(Replacement {
        delete: original.chars().count() + suffix.chars().count(),
        text: format!("{}{suffix}", d.text),
        original,
        action: d.action,
        language,
    })
}
fn manual_change(
    before: &Snapshot,
    last: Option<&Last>,
    engine: &switcher::engine::Engine,
    caps: bool,
) -> Option<Replacement> {
    use switcher::tracker::Layout;
    let (from, to) = if let Some(undo) = last {
        (undo.changed.clone(), undo.original.clone())
    } else {
        let word = &before.input.word;
        (word.clone(), engine.manual_layout_with_caps(word, caps)?)
    };
    let suffix = before.suffix.map(String::from).unwrap_or_default();
    let language = if switcher::score::russian(&to.to_lowercase()) {
        Layout::Ru
    } else {
        Layout::En
    };
    Some(Replacement {
        delete: from.chars().count() + suffix.chars().count(),
        text: format!("{to}{suffix}"),
        original: from,
        action: Action::Switch,
        language: Some(language),
    })
}
fn attempt(
    shared: &SharedEngine,
    epoch: &AtomicU64,
    version: u64,
    stop: &AtomicU64,
    manual: Option<&Request>,
    last: &mut Option<Last>,
) -> Option<()> {
    let input = idle()?;
    let target = guard::capture()?;
    if manual.is_some_and(|request| !request.matches(&target, version)) {
        return None;
    }
    let generation = super::edit::focus_generation();
    let since = Instant::now();
    let valid = || {
        stop.load(Ordering::Acquire) == 0
            && epoch.load(Ordering::Acquire) == version
            && super::edit::focus_generation() == generation
            && manual.is_none_or(|r| r.matches(&target, version))
            && since.elapsed() < Duration::from_secs(1)
            && idle() == Some(input)
            && guard::capture().as_ref() == Some(&target)
    };
    if target.pid == std::process::id() {
        return None;
    }
    let edit = class(target.child)?;
    let native = edit.eq_ignore_ascii_case("Edit")
        && unsafe { GetWindowLongW(target.child, GWL_STYLE) } & ES_MULTILINE != 0;
    if native && manual.is_none() {
        return None;
    }
    let app = super::target::allowed_app(target.pid)?;
    let top = class(target.top)?;
    let all_apps = {
        let engine = shared.current();
        if !engine.settings.allows_target(&app, &[&top, &edit]) {
            return None;
        }
        engine.settings.check_all_apps
    };
    if legacy_running().ok()? {
        return None;
    }
    if !valid() {
        return None;
    }
    // Refresh the caret worker's keyboard state before taking the engine lock.
    unsafe {
        PeekMessageW(&mut MSG::default(), std::ptr::null_mut(), 0, 0, PM_NOREMOVE);
    }
    let caps = caps_lock();
    let mut before = probe(&target, native, all_apps)?;
    if manual.is_none() && before.suffix.is_none() && valid() {
        // A renderer can expose the old caret for one frame after Space.
        std::thread::sleep(Duration::from_millis(16));
        if !valid() {
            return None;
        }
        let updated = probe(&target, native, all_apps)?;
        if !before.followed_by_space(&updated) {
            return None;
        }
        before = updated;
    }
    if !valid() {
        return None;
    }
    let location = || Location {
        pid: target.pid,
        child: target.child as usize,
        epoch: version,
        generation,
    };
    if manual.is_none() && shared.rejected.lock().ok()?.armed() {
        if !valid() || probe(&target, native, all_apps)? != before || !valid() {
            return None;
        }
        if shared.rejected.lock().ok()?.restored(location(), &before) {
            *last = None;
            return Some(());
        }
    }
    let previous = last.take();
    let undo = previous
        .as_ref()
        .filter(|prior| prior.matches(&target, version, &before));
    let action = if manual.is_some() {
        before.offset?;
        manual_change(&before, undo, &shared.current(), caps)?
    } else {
        before.suffix?;
        replacement(
            &before,
            shared
                .current()
                .decide_context_with_caps(&app, &before.input, caps),
        )?
    };
    let packet: Vec<_> = plan(action.delete, &action.text)
        .into_iter()
        .map(encode)
        .collect();
    if !valid() || probe(&target, native, all_apps)? != before || legacy_running().ok()? || !valid()
    {
        return None;
    }
    if native {
        super::edit::expect_manual(&target, before.context, action.delete, &action.text)?;
        if !valid() {
            return None;
        }
    }
    // The packet stays live for SendInput. A partial send must never be retried.
    let sent = unsafe {
        SendInput(
            packet.len() as u32,
            packet.as_ptr(),
            size_of::<INPUT>() as i32,
        )
    };
    if sent as usize != packet.len()
        || epoch.load(Ordering::Acquire) != version
        || guard::capture().as_ref() != Some(&target)
    {
        return None;
    }
    let after_input = idle()?;
    let after = probe(&target, native, all_apps)?;
    let text = action.text;
    if before.offset.zip(after.offset).is_some_and(|(a, b)| {
        if a < 0 && b < 0 {
            a != b
        } else if a >= 0 && b >= 0 {
            a as usize + text.chars().count() != b as usize + action.delete
        } else {
            false
        }
    }) || before.suffix != after.suffix
        || super::edit::focus_generation() != generation
        || guard::capture().as_ref() != Some(&target)
        || before.id != after.id
        || after.input.word != text.trim_end().rsplit(' ').next()?
        || text
            .trim_end()
            .split_once(' ')
            .is_some_and(|(left, _)| after.input.left != left)
        || idle() != Some(after_input)
        || epoch.load(Ordering::Acquire) != version
        || stop.load(Ordering::Acquire) != 0
    {
        return None;
    }
    if manual.is_none() && shared.current().settings.learn_retyping {
        shared.rejected.lock().ok()?.track(
            location(),
            &before,
            action.action,
            &action.original,
            text.trim_end(),
        );
    }
    if after.offset.is_some() && (manual.is_none() || undo.is_none()) {
        *last = Some(Last {
            automatic: manual.is_none().then_some(action.action),
            at: Instant::now(),
            pid: target.pid,
            window: target.child as usize,
            epoch: version,
            original: action.original,
            changed: text.trim_end().to_owned(),
            after,
            generation,
        });
    } else if manual.is_some()
        && let Some(prior) = undo
        && let Some(kind) = prior.automatic
        && shared.current().settings.remember_undo
    {
        shared
            .rejected
            .lock()
            .ok()?
            .undo(kind, &prior.original, &prior.changed);
    }
    super::feedback(shared, action.action);
    let fallback = shared.current().settings.toggle_hotkey_if_ignored;
    guard::switch_layout(target.pid, target.child, action.language, fallback);
    Some(())
}

pub(super) struct Listener(
    Arc<AtomicU64>,
    Option<std::thread::JoinHandle<()>>,
    std::sync::mpsc::SyncSender<Last>,
    Arc<SharedEngine>,
);
impl Listener {
    fn location(target: &guard::Focus, epoch: u64) -> Location {
        Location {
            pid: target.pid,
            child: target.child as usize,
            epoch,
            generation: super::edit::focus_generation(),
        }
    }
    pub(super) fn check_all_apps(&self) -> bool {
        self.3.current().settings.check_all_apps
    }
    pub(super) fn armed(&self) -> bool {
        self.3.rejected.lock().unwrap().armed()
    }
    pub(super) fn restored(&self, target: &guard::Focus, epoch: u64, before: &[u16]) -> bool {
        native_snapshot(before).is_some_and(|s| {
            self.3
                .rejected
                .lock()
                .unwrap()
                .restored(Self::location(target, epoch), &s)
        })
    }
    pub(super) fn remember(
        &self,
        target: &guard::Focus,
        epoch: u64,
        after: &[u16],
        before: &[u16],
        original: String,
        decision: &switcher::engine::Decision,
    ) {
        let Some(after) = native_snapshot(after) else {
            return;
        };
        if after.suffix.is_none() {
            return;
        }
        if self.3.current().settings.learn_retyping
            && let Some(before) = native_snapshot(before)
        {
            self.3.rejected.lock().unwrap().track(
                Self::location(target, epoch),
                &before,
                decision.action,
                &original,
                &decision.text,
            );
        }
        let _ = self.2.try_send(Last {
            automatic: Some(decision.action),
            at: Instant::now(),
            pid: target.pid,
            window: target.child as usize,
            epoch,
            original,
            changed: decision.text.clone(),
            after,
            generation: super::edit::focus_generation(),
        });
    }
}
impl Drop for Listener {
    fn drop(&mut self) {
        self.0.store(1, Ordering::Release);
        if let Some(worker) = self.1.take() {
            let _ = worker.join();
        }
    }
}
pub(super) fn start(
    epoch: Arc<AtomicU64>,
    shared: Arc<SharedEngine>,
    requests: std::sync::mpsc::Receiver<Request>,
) -> io::Result<Listener> {
    let stop = Arc::new(AtomicU64::new(0));
    let signal = stop.clone();
    let (edits, received) = std::sync::mpsc::sync_channel(1);
    let native_shared = shared.clone();
    let worker = std::thread::Builder::new()
        .name("caret".into())
        .spawn(move || {
            let mut prepared = None;
            let mut armed = None;
            let mut space_down = false;
            let mut last: Option<Last> = None;
            let mut pending: Option<Request> = None;
            while signal.load(Ordering::Acquire) == 0 {
                let version = epoch.load(Ordering::Acquire);
                if version == STOP {
                    break;
                }
                let state = (version, super::edit::focus_generation());
                if version.is_multiple_of(2) && prepared != Some(state) {
                    prepared = Some(state);
                    prepare_editor(&shared);
                }
                if shared.rejected.lock().unwrap().tracking() {
                    let cancel = version % 2 == 1
                        || [
                            VK_LEFT, VK_RIGHT, VK_UP, VK_DOWN, VK_HOME, VK_END, VK_TAB, VK_RETURN,
                            VK_DELETE, VK_LBUTTON, VK_RBUTTON, VK_CONTROL, VK_MENU, VK_LWIN,
                            VK_RWIN,
                        ]
                        .into_iter()
                        .any(pressed);
                    shared.rejected.lock().unwrap().keys(
                        version,
                        state.1,
                        pressed(VK_BACK),
                        cancel,
                    );
                }
                let space = pressed(VK_SPACE);
                if space && !space_down {
                    last = None;
                }
                space_down = space;
                if let Ok(edit) = received.try_recv() {
                    last = Some(edit);
                }
                if let Ok(request) = requests.try_recv() {
                    shared
                        .rejected
                        .lock()
                        .unwrap()
                        .keys(version, state.1, false, true);
                    pending = Some(request);
                }
                if version % 2 == 1 {
                    armed = None;
                    last = None;
                    pending = None;
                } else if let Some(request) = pending.as_ref() {
                    armed = None;
                    if request.at.elapsed() >= Duration::from_millis(450) {
                        pending = None;
                    } else if !pressed(request.key) && idle().is_some() {
                        attempt(&shared, &epoch, version, &signal, Some(request), &mut last);
                        pending = None;
                    }
                } else if space {
                    if armed.is_none() {
                        armed = Some((version, super::edit::focus_generation(), guard::capture()));
                    }
                } else if let Some((v, generation, Some(f))) = armed.take()
                    && version == v
                    && generation == super::edit::focus_generation()
                    && guard::capture() == Some(f)
                {
                    attempt(&shared, &epoch, v, &signal, None, &mut last);
                }
                if last.as_ref().is_some_and(|l| {
                    l.epoch != version
                        || l.generation != super::edit::focus_generation()
                        || l.at.elapsed() >= Duration::from_secs(30)
                        || [
                            VK_LEFT, VK_RIGHT, VK_UP, VK_DOWN, VK_HOME, VK_END, VK_TAB, VK_RETURN,
                            VK_BACK, VK_DELETE, VK_LBUTTON, VK_RBUTTON,
                        ]
                        .into_iter()
                        .any(pressed)
                }) {
                    last = None;
                }
                // Once Space is down, minimize the delay between release and the first probe.
                std::thread::sleep(Duration::from_millis(if armed.is_some() { 3 } else { 12 }));
            }
        })?;
    Ok(Listener(stop, Some(worker), edits, native_shared))
}
