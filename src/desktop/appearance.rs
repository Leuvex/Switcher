use super::*;
use windows_sys::Win32::{
    Graphics::{
        Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute},
        Gdi::*,
    },
    UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
};

const TIPS: &[(i32, &str)] = &[
    (128, "tips.c128"),
    (151, "tips.c151"),
    (163, "tips.c163"),
    (184, "tips.c184"),
    (120, "tips.c120"),
    (121, "tips.c121"),
    (122, "tips.c122"),
    (123, "tips.c123"),
    (124, "tips.c124"),
    (125, "tips.c125"),
    (126, "tips.c126"),
    (134, "tips.c134"),
    (137, "tips.c137"),
    (138, "tips.c138"),
    (140, "tips.c140"),
    (144, "tips.c144"),
    (145, "tips.c145"),
    (146, "tips.c146"),
    (149, "tips.c149"),
    (220, "tips.c220"),
    (221, "tips.c221"),
    (222, "tips.c222"),
    (223, "tips.c223"),
    (224, "tips.c224"),
];
const DARK: windows_sys::core::PCWSTR = w!("Switcher.Dark");
const HELP: windows_sys::core::PCWSTR = w!("Switcher.Help");

const PIN: windows_sys::core::PCWSTR = w!("Switcher.Pinned");
const CONTRAST: windows_sys::core::PCWSTR = w!("Switcher.Contrast");

fn page_color(h: HWND) -> u32 {
    unsafe {
        if GetPropW(h, DARK).is_null() {
            GetSysColor(COLOR_3DFACE)
        } else {
            0x292929
        }
    }
}

pub(super) fn init(h: HWND) {
    // Keep the native tab's keyboard navigation, accessibility and hit testing.
    unsafe {
        let tab = GetDlgItem(h, 150);
        SetWindowPos(
            tab,
            HWND_BOTTOM,
            0,
            0,
            0,
            0,
            SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
        );
        SetWindowSubclass(tab, Some(tab_proc), 1, h as usize);
    }
}

unsafe extern "system" fn tab_proc(
    tab: HWND,
    msg: u32,
    wp: usize,
    lp: isize,
    id: usize,
    data: usize,
) -> isize {
    // The dialog owns the tab and outlives this subclass.
    unsafe {
        let h = data as HWND;
        if msg == WM_NCDESTROY {
            RemoveWindowSubclass(tab, Some(tab_proc), id);
        }
        if GetPropW(h, CONTRAST).is_null() {
            if msg == WM_ERASEBKGND {
                return 1;
            }
            if msg == WM_PAINT || msg == WM_PRINTCLIENT {
                let mut ps = PAINTSTRUCT::default();
                let dc = if msg == WM_PAINT {
                    BeginPaint(tab, &mut ps)
                } else {
                    wp as HDC
                };
                if !dc.is_null() {
                    paint_tabs(h, tab, dc);
                }
                if msg == WM_PAINT {
                    EndPaint(tab, &ps);
                }
                return 0;
            }
        }
        DefSubclassProc(tab, msg, wp, lp)
    }
}

fn paint_tabs(h: HWND, tab: HWND, dc: HDC) {
    // Derive every edge from the native item rectangles, including at fractional DPI.
    unsafe {
        let mut area = RECT::default();
        GetClientRect(tab, &mut area);
        let saved = SaveDC(dc);
        let brush = GetStockObject(DC_BRUSH) as HBRUSH;
        let dark = !GetPropW(h, DARK).is_null();
        let bg = if dark {
            0x202020
        } else {
            GetSysColor(COLOR_3DFACE)
        };
        let line = if dark { 0x595959 } else { 0xd6d6d6 };
        let page = page_color(h);
        SetDCBrushColor(dc, bg);
        FillRect(dc, &area, brush);
        let mut rects = [RECT::default(); 3];
        for (index, r) in rects.iter_mut().enumerate() {
            SendMessageW(tab, TCM_GETITEMRECT, index, (r as *mut RECT) as isize);
        }
        area.top = rects[0].bottom - 1;
        SetDCBrushColor(dc, page);
        FillRect(dc, &area, brush);
        SetDCBrushColor(dc, line);
        FrameRect(dc, &area, brush);
        SelectObject(dc, SendMessageW(tab, WM_GETFONT, 0, 0) as _);
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(
            dc,
            if dark {
                0xf2f2f2
            } else {
                GetSysColor(COLOR_WINDOWTEXT)
            },
        );
        let current = SendMessageW(tab, TCM_GETCURSEL, 0, 0) as usize;
        for (i, mut r) in rects.into_iter().enumerate() {
            if i == current {
                r.bottom = area.top + 2;
                SetDCBrushColor(dc, line);
                FrameRect(dc, &r, brush);
                InflateRect(&mut r, -1, -1);
                SetDCBrushColor(dc, page);
                FillRect(dc, &r, brush);
            }
            let mut text = [0u16; 128];
            let mut item = TCITEMW {
                mask: TCIF_TEXT,
                pszText: text.as_mut_ptr(),
                cchTextMax: text.len() as i32,
                ..Default::default()
            };
            SendMessageW(tab, TCM_GETITEMW, i, (&mut item as *mut TCITEMW) as isize);
            DrawTextW(
                dc,
                text.as_ptr(),
                -1,
                &mut r,
                DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
            );
            if current == i
                && windows_sys::Win32::UI::Input::KeyboardAndMouse::GetFocus() == tab
                && SendMessageW(tab, WM_QUERYUISTATE, 0, 0) as u32 & UISF_HIDEFOCUS == 0
            {
                InflateRect(&mut r, -2, -2);
                DrawFocusRect(dc, &r);
            }
        }
        RestoreDC(dc, saved);
    }
}

pub(super) fn dismiss(h: HWND) -> bool {
    unsafe {
        let tip = GetPropW(h, HELP);
        let tool = RemovePropW(h, PIN);
        if tip.is_null() {
            return false;
        }
        SendMessageW(tip, TTM_POP, 0, 0);
        if tool.is_null() {
            return false;
        }
        let info = track_info(h, tool);
        SendMessageW(
            tip,
            TTM_TRACKACTIVATE,
            0,
            (&info as *const TTTOOLINFOW) as isize,
        );

        true
    }
}

fn track_info(h: HWND, button: HWND) -> TTTOOLINFOW {
    TTTOOLINFOW {
        cbSize: size_of::<TTTOOLINFOW>() as u32,
        hwnd: h,
        uId: unsafe { GetDlgCtrlID(button) } as usize,
        uFlags: TTF_TRACK,
        ..Default::default()
    }
}

fn explain(h: HWND, id: i32) -> bool {
    let target = if id >= 400 { id - 400 } else { id };
    let Some(&(_, key)) = TIPS.iter().find(|&&(n, _)| n == target) else {
        return false;
    };
    unsafe {
        let tip = GetPropW(h, HELP);
        let button = GetDlgItem(h, target + 400);
        if tip.is_null() || button.is_null() {
            MessageBoxW(
                h,
                wide(tr(key)).as_ptr(),
                wide(tr("general.title")).as_ptr(),
                MB_OK,
            );
            return true;
        }
        let same = GetPropW(h, PIN) == button;
        dismiss(h);
        if same {
            return true;
        }
        let mut r = RECT::default();
        GetWindowRect(button, &mut r);
        let point = (((r.bottom + 4) as u16 as u32) << 16) | (r.left as u16 as u32);
        SendMessageW(tip, TTM_TRACKPOSITION, 0, point as isize);
        let info = track_info(h, button);
        SetPropW(h, PIN, button);
        SendMessageW(
            tip,
            TTM_TRACKACTIVATE,
            1,
            (&info as *const TTTOOLINFOW) as isize,
        );
        true
    }
}

pub(super) fn before_message(h: HWND, m: &MSG) -> bool {
    if m.message == WM_KEYDOWN && m.wParam == 27 && dismiss(h) {
        return true;
    }
    if matches!(
        m.message,
        WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_NCLBUTTONDOWN | WM_KEYDOWN
    ) && unsafe { GetPropW(h, PIN) != m.hwnd && !GetPropW(h, PIN).is_null() }
    {
        dismiss(h);
    }
    false
}
pub(super) fn tips(h: HWND) {
    dismiss(h);
    // The standard tooltip control copies each string on TTM_ADDTOOLW.
    unsafe {
        let old = RemovePropW(h, HELP);
        if !old.is_null() {
            DestroyWindow(old);
        }
        let tip = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            TOOLTIPS_CLASSW,
            null_mut(),
            WS_POPUP | TTS_ALWAYSTIP | TTS_NOPREFIX,
            0,
            0,
            0,
            0,
            h,
            null_mut(),
            GetModuleHandleW(null_mut()),
            null_mut(),
        );
        if tip.is_null() {
            return;
        }
        SetPropW(h, HELP, tip);
        SendMessageW(
            tip,
            TTM_SETMAXTIPWIDTH,
            0,
            (320 * GetDpiForWindow(h) / 96) as isize,
        );
        SendMessageW(tip, TTM_SETDELAYTIME, TTDT_AUTOPOP as usize, 16000);
        for &(id, key) in TIPS {
            let mut text = wide(tr(key));
            let mut tool = TTTOOLINFOW {
                cbSize: size_of::<TTTOOLINFOW>() as u32,
                uFlags: TTF_IDISHWND | TTF_SUBCLASS,
                hwnd: h,
                uId: GetDlgItem(h, id) as usize,
                lpszText: text.as_mut_ptr(),
                ..Default::default()
            };
            let button = GetDlgItem(h, id + 400);
            for target in [GetDlgItem(h, id), button] {
                tool.uId = target as usize;
                SendMessageW(tip, TTM_ADDTOOLW, 0, (&tool as *const TTTOOLINFOW) as isize);
            }
            let mut track = track_info(h, button);
            track.lpszText = text.as_mut_ptr();
            SendMessageW(
                tip,
                TTM_ADDTOOLW,
                0,
                (&track as *const TTTOOLINFOW) as isize,
            );
        }
    }
}

pub(super) fn apply(h: HWND, wanted: bool) {
    // High contrast takes precedence over the saved preference.
    unsafe {
        let mut contrast = HIGHCONTRASTW {
            cbSize: size_of::<HIGHCONTRASTW>() as u32,
            ..Default::default()
        };
        let normal = SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            contrast.cbSize,
            (&mut contrast as *mut HIGHCONTRASTW).cast(),
            0,
        ) != 0
            && contrast.dwFlags & HCF_HIGHCONTRASTON == 0;
        if normal {
            RemovePropW(h, CONTRAST);
        } else {
            SetPropW(h, CONTRAST, h);
        }
        let dark = wanted && normal;
        if dark {
            SetPropW(h, DARK, h);
        } else {
            RemovePropW(h, DARK);
        }
        let value = i32::from(dark);
        DwmSetWindowAttribute(
            h,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            (&value as *const i32).cast(),
            size_of::<i32>() as u32,
        );
        let mut child = GetWindow(h, GW_CHILD);
        while !child.is_null() {
            let theme = if normal
                && matches!(GetDlgCtrlID(child),120..=126|134|138|140|144|149|220..=224|230..=234)
            {
                w!("")
            } else if !dark {
                null_mut()
            } else {
                match GetDlgCtrlID(child) {
                    128 | 137 | 145 | 146 | 151 | 163 | 171 | 182 => w!("DarkMode_CFD"),
                    _ => w!("DarkMode_Explorer"),
                }
            };
            SetWindowTheme(child, theme, null_mut());
            child = GetWindow(child, GW_HWNDNEXT);
        }
        RedrawWindow(
            h,
            null_mut(),
            null_mut(),
            RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN,
        );
    }
}

fn draw_help(h: HWND, item: &DRAWITEMSTRUCT) {
    // Keep the full button hit area while drawing a smaller, DPI-scaled help glyph.
    unsafe {
        let dc = item.hDC;
        let saved = SaveDC(dc);
        let mut rect = item.rcItem;
        let contrast = !GetPropW(h, CONTRAST).is_null();
        let dark = !GetPropW(h, DARK).is_null();
        let pressed = item.itemState & ODS_SELECTED != 0;
        let bg = if contrast {
            GetSysColor(COLOR_BTNFACE)
        } else {
            page_color(h)
        };
        SetDCBrushColor(dc, bg);
        FillRect(dc, &rect, GetStockObject(DC_BRUSH) as HBRUSH);
        let dpi = GetDpiForWindow(h);
        let size = (dpi * 12 + 48) / 96;
        let font = CreateFontW(
            -(size as i32),
            0,
            0,
            0,
            600,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            0,
            0,
            CLEARTYPE_QUALITY as u32,
            0,
            w!("Segoe UI"),
        );
        if !font.is_null() {
            SelectObject(dc, font);
        }
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(
            dc,
            if contrast {
                GetSysColor(COLOR_BTNTEXT)
            } else if dark {
                0xd0d0d0
            } else {
                0x606060
            },
        );
        if pressed {
            OffsetRect(&mut rect, 0, 1);
        }
        let diameter = ((dpi * 15 + 48) / 96) as i32;
        let x = (rect.right - diameter) / 2;
        let y = rect.top + (rect.bottom - rect.top - diameter) / 2;
        SelectObject(dc, GetStockObject(DC_PEN));
        SelectObject(dc, GetStockObject(NULL_BRUSH));
        SetDCPenColor(dc, GetTextColor(dc));
        Ellipse(dc, x, y, x + diameter, y + diameter);
        rect = RECT {
            left: x,
            top: y - 1,
            right: x + diameter,
            bottom: y + diameter - 1,
        };
        DrawTextW(
            dc,
            w!("?"),
            1,
            &mut rect,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        if item.itemState & (ODS_FOCUS | ODS_NOFOCUSRECT) == ODS_FOCUS {
            DrawFocusRect(dc, &item.rcItem);
        }
        RestoreDC(dc, saved);
        if !font.is_null() {
            DeleteObject(font);
        }
    }
}

pub(super) fn handle(h: HWND, msg: u32, wp: usize, lp: isize) -> Option<isize> {
    // Dialog color messages supply a borrowed DC. DC_BRUSH is owned by GDI.
    unsafe {
        match msg {
            WM_DRAWITEM if lp != 0 && (520..=624).contains(&wp) => {
                draw_help(h, &*(lp as *const DRAWITEMSTRUCT));
                return Some(1);
            }
            WM_NCDESTROY => {
                RemovePropW(h, DARK);
                RemovePropW(h, HELP);
                RemovePropW(h, PIN);
                RemovePropW(h, CONTRAST);
            }
            WM_HELP if lp != 0 && explain(h, (*(lp as *const HELPINFO)).iCtrlId) => return Some(1),
            WM_COMMAND if wp >> 16 == 0 && (520..=624).contains(&wp) && explain(h, wp as i32) => {
                return Some(1);
            }
            WM_ACTIVATE if wp & 0xffff == 0 => {
                dismiss(h);
            }
            WM_SHOWWINDOW if wp == 0 => {
                dismiss(h);
            }
            WM_CTLCOLORDLG | WM_CTLCOLORBTN | WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT
            | WM_CTLCOLORLISTBOX
                if GetPropW(h, CONTRAST).is_null() =>
            {
                let dc = wp as HDC;
                let dark = !GetPropW(h, DARK).is_null();
                let footer =
                    msg == WM_CTLCOLORDLG || matches!(GetDlgCtrlID(lp as HWND), 113 | IDCANCEL);
                let bg = if footer {
                    if dark {
                        0x202020
                    } else {
                        GetSysColor(COLOR_3DFACE)
                    }
                } else if dark && matches!(msg, WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX) {
                    0x393939
                } else {
                    page_color(h)
                };
                SetTextColor(
                    dc,
                    if dark {
                        0xf2f2f2
                    } else {
                        GetSysColor(COLOR_WINDOWTEXT)
                    },
                );
                SetBkColor(dc, bg);
                SetDCBrushColor(dc, bg);
                return Some(GetStockObject(DC_BRUSH) as isize);
            }
            _ => {}
        }
    }
    None
}
