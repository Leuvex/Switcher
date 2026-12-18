use switcher::packet::{Code, Event};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
pub(crate) const MARKER: usize = 0x53575253;
pub(crate) fn encode(event: Event) -> INPUT {
    let mut ki = KEYBDINPUT {
        dwExtraInfo: MARKER,
        ..Default::default()
    };
    match event.code {
        Code::Unicode(unit) => {
            ki.wScan = unit;
            ki.dwFlags = KEYEVENTF_UNICODE;
        }
        code => {
            ki.wVk = match code {
                Code::Backspace => VK_BACK,
                Code::Enter => VK_RETURN,
                Code::Tab => VK_TAB,
                Code::Unicode(_) => unreachable!(),
            };
            ki.wScan = unsafe { MapVirtualKeyW(ki.wVk as u32, MAPVK_VK_TO_VSC) } as u16;
        }
    }
    if !event.down {
        ki.dwFlags |= KEYEVENTF_KEYUP
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki },
    }
}
