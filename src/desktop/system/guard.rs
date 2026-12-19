use super::class;
use std::mem::size_of;
use switcher::{input::Field, settings::Settings};
use windows::Win32::{
    System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
        CoUninitialize,
    },
    UI::Accessibility::{
        CUIAutomation, ExpandCollapseState, ExpandCollapseState_Collapsed, IUIAutomation,
        IUIAutomationExpandCollapsePattern, IUIAutomationValuePattern, UIA_CONTROLTYPE_ID,
        UIA_ComboBoxControlTypeId, UIA_DocumentControlTypeId, UIA_EditControlTypeId,
        UIA_ExpandCollapsePatternId, UIA_IsPasswordPropertyId, UIA_ValuePatternId,
    },
};
use windows_sys::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{
        ES_PASSWORD, GUITHREADINFO, GWL_STYLE, GetForegroundWindow, GetGUIThreadInfo,
        GetWindowLongW, GetWindowThreadProcessId,
    },
};
#[derive(PartialEq)]
pub(super) struct Focus {
    pub(super) top: HWND,
    pub(super) child: HWND,
    pub(super) pid: u32,
}
pub(super) fn capture() -> Option<Focus> {
    // Both out parameters are stack-owned and are not retained by user32.
    unsafe {
        let top = GetForegroundWindow();
        if top.is_null() {
            return None;
        }
        let mut pid = 0;
        let thread = GetWindowThreadProcessId(top, &mut pid);
        let mut info = GUITHREADINFO {
            cbSize: size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        if thread == 0 || GetGUIThreadInfo(thread, &mut info) == 0 || info.hwndFocus.is_null() {
            return None;
        }
        let mut owner = 0;
        if GetWindowThreadProcessId(info.hwndFocus, &mut owner) == 0 || owner != pid {
            return None;
        }
        Some(Focus {
            top,
            child: info.hwndFocus,
            pid,
        })
    }
}
fn fallback_allowed(languages: &[u16], old: u16, wanted: u16, current: u16, refused: bool) -> bool {
    refused
        && current == old
        && old != wanted
        && matches!(languages, [0x409, 0x419] | [0x419, 0x409])
        && languages.contains(&old)
        && languages.contains(&wanted)
}

fn alt_shift() -> [windows_sys::Win32::UI::Input::KeyboardAndMouse::INPUT; 4] {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
    [
        (VK_MENU, 0),
        (VK_SHIFT, 0),
        (VK_SHIFT, KEYEVENTF_KEYUP),
        (VK_MENU, KEYEVENTF_KEYUP),
    ]
    .map(|(key, flags)| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                dwFlags: flags,
                dwExtraInfo: super::encode::MARKER,
                ..Default::default()
            },
        },
    })
}

pub(super) fn switch_layout(
    pid: u32,
    h: HWND,
    language: Option<switcher::tracker::Layout>,
    fallback: bool,
) {
    use switcher::tracker::Layout;
    use windows_sys::Win32::UI::{
        Input::KeyboardAndMouse::{GetKeyboardLayout, GetKeyboardLayoutList, INPUT, SendInput},
        WindowsAndMessaging::{
            PostMessageW, SMTO_ABORTIFHUNG, SMTO_BLOCK, SMTO_ERRORONEXIT, SendMessageTimeoutW,
            WM_INPUTLANGCHANGEREQUEST,
        },
    };
    let wanted = match language {
        Some(Layout::Ru) => 0x419,
        Some(Layout::En) => 0x409,
        None => return,
    };
    unsafe {
        let thread = GetWindowThreadProcessId(h, std::ptr::null_mut());
        if thread == 0 {
            return;
        }
        let old = GetKeyboardLayout(thread) as usize as u16;
        if !matches!(old, 0x409 | 0x419) || old == wanted {
            return;
        }
        let mut layouts = [std::ptr::null_mut(); 64];
        let count = GetKeyboardLayoutList(layouts.len() as i32, layouts.as_mut_ptr());
        if count <= 0 {
            return;
        }
        if let Some(&layout) = layouts[..count as usize]
            .iter()
            .find(|&&l| l as usize as u16 == wanted)
            && capture().is_some_and(|f| f.pid == pid && f.child == h)
        {
            if !fallback || count != 2 {
                PostMessageW(h, WM_INPUTLANGCHANGEREQUEST, 0, layout as isize);
                return;
            }
            let Some(input) = super::uia::idle() else {
                PostMessageW(h, WM_INPUTLANGCHANGEREQUEST, 0, layout as isize);
                return;
            };
            let generation = super::edit::focus_generation();
            let mut result = 0;
            // An unanswered request may still take effect. Only an explicit refusal permits a retry.
            let answered = SendMessageTimeoutW(
                h,
                WM_INPUTLANGCHANGEREQUEST,
                0,
                layout as isize,
                SMTO_ABORTIFHUNG | SMTO_BLOCK | SMTO_ERRORONEXIT,
                80,
                &mut result,
            );
            if answered == 0 || result != 0 {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
            let languages = [layouts[0] as usize as u16, layouts[1] as usize as u16];
            if fallback_allowed(
                &languages,
                old,
                wanted,
                GetKeyboardLayout(thread) as usize as u16,
                result == 0,
            ) && super::edit::focus_generation() == generation
                && capture().is_some_and(|f| f.pid == pid && f.child == h)
                && super::uia::idle() == Some(input)
            {
                let keys = alt_shift();
                SendInput(keys.len() as u32, keys.as_ptr(), size_of::<INPUT>() as i32);
            }
        }
    }
}

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}
pub(super) fn serve(mut inspect: impl FnMut(&IUIAutomation, bool) -> Option<Vec<u8>>) -> i32 {
    if !super::target::parent_pipe() {
        return 1;
    }
    // A GUI worker has no visible window. Start its message queue before COM startup.
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetMessageW, MSG, PostMessageW, WM_APP};
        let mut message = MSG::default();
        if PostMessageW(std::ptr::null_mut(), WM_APP, 0, 0) != 0 {
            GetMessageW(&mut message, std::ptr::null_mut(), WM_APP, WM_APP);
        }
        if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
            return 1;
        }
        let _apt = Apartment;
        let Ok(api) =
            CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
        else {
            return 1;
        };
        // The host window may appear before the accessibility tree is ready.
        // Prime the provider without requesting any text or retaining an element.
        if let Some(target) = capture()
            && std::env::var("SWITCHER_CARET").ok()
                == Some(format!("{}:{}", target.pid, target.child as usize))
            && class(target.top).is_some_and(|c| super::uia::prepare_class(&c))
        {
            drop(api.GetFocusedElement());
        }
        super::worker::serve(|all_apps| inspect(&api, all_apps))
    }
}
fn text_control(
    kind: UIA_CONTROLTYPE_ID,
    combo: impl FnOnce() -> Option<(bool, ExpandCollapseState)>,
) -> bool {
    kind == UIA_EditControlTypeId
        || kind == UIA_DocumentControlTypeId
        || (kind == UIA_ComboBoxControlTypeId
            && combo() == Some((false, ExpandCollapseState_Collapsed)))
}

pub(super) fn inspect(
    api: &IUIAutomation,
    settings: &Settings,
    on_edit: impl FnOnce(&windows::Win32::UI::Accessibility::IUIAutomationElement) -> Option<()>,
) -> Option<Field> {
    let target = capture()?;
    let expected = std::env::var_os("SWITCHER_EXPECTED_EDIT");
    if let Some(ref value) = expected
        && value.to_str() != Some(&format!("{}:{}", target.pid, target.child as usize))
    {
        return None;
    }
    let name = super::target::allowed_app(target.pid)?;
    let child = class(target.child)?;
    if !settings.allows_target(&name, &[&class(target.top)?, &child]) {
        return None;
    }
    if child.eq_ignore_ascii_case("Edit") || child.to_ascii_lowercase().starts_with("richedit") {
        let style = unsafe { GetWindowLongW(target.child, GWL_STYLE) };
        if style == 0 {
            return None;
        }
        if style & ES_PASSWORD != 0 {
            return Some(Field::Password);
        }
    }
    unsafe {
        let field = api.GetFocusedElement().ok()?;
        if field.CurrentProcessId().ok()? as u32 != target.pid {
            return None;
        }
        if expected.is_some() && field.CurrentNativeWindowHandle().ok()?.0 != target.child {
            return None;
        }
        let prop = field
            .GetCurrentPropertyValueEx(UIA_IsPasswordPropertyId, true)
            .ok()?;
        if bool::try_from(&prop).ok()? {
            return Some(Field::Password);
        }
        let kind = field.CurrentControlType().ok()?;
        if !text_control(kind, || {
            let value: IUIAutomationValuePattern =
                field.GetCurrentPatternAs(UIA_ValuePatternId).ok()?;
            let list: IUIAutomationExpandCollapsePattern = field
                .GetCurrentPatternAs(UIA_ExpandCollapsePatternId)
                .ok()?;
            Some((
                value.CurrentIsReadOnly().ok()?.as_bool(),
                list.CurrentExpandCollapseState().ok()?,
            ))
        }) || !field.CurrentIsEnabled().ok()?.as_bool()
            || !field.CurrentHasKeyboardFocus().ok()?.as_bool()
        {
            return None;
        }
        on_edit(&field)?;
        let latest = api.GetFocusedElement().ok()?;
        if !api.CompareElements(&field, &latest).ok()?.as_bool() || capture()? != target {
            return None;
        }
        Some(Field::Editable)
    }
}
pub fn child() -> i32 {
    if std::env::var_os("SWITCHER_EXPECTED_EDIT").is_none() {
        return 1;
    }
    let mut settings = Settings::guard_defaults();
    serve(|api, all_apps| {
        settings.check_all_apps = all_apps;
        match inspect(api, &settings, |_| Some(())) {
            Some(Field::Editable) => Some(vec![21]),
            Some(Field::Password) => Some(vec![22]),
            _ => None,
        }
    })
}
pub fn probe_target(pid: u32, h: HWND, all_apps: bool) -> Field {
    thread_local! {static CLIENT: super::worker::Client = Default::default();}
    match CLIENT
        .with(|c| c.probe(pid, h, "--field-child", "SWITCHER_EXPECTED_EDIT", all_apps))
        .as_deref()
    {
        Some([21]) => Field::Editable,
        Some([22]) => Field::Password,
        _ => Field::Unknown,
    }
}
