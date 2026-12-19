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
    (166, "tips.c166"),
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
            0x262626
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
        SetWindowSubclass(tab, Some(panel_proc), 150, h as usize);
        for id in 230..=234 {
            SetWindowSubclass(GetDlgItem(h, id), Some(panel_proc), id as usize, h as usize);
        }
    }
}

unsafe extern "system" fn panel_proc(
    panel: HWND,
    msg: u32,
    wp: usize,
    lp: isize,
    id: usize,
    data: usize,
) -> isize {
    // The dialog owns these panels and outlives this subclass.
    unsafe {
        let h = data as HWND;
        if msg == WM_NCDESTROY {
            RemoveWindowSubclass(panel, Some(panel_proc), id);
        }
        if GetPropW(h, CONTRAST).is_null() && (id == 150 || !GetPropW(h, DARK).is_null()) {
            if matches!(
                msg,
                BM_SETCHECK | BM_SETSTATE | WM_SETFOCUS | WM_KILLFOCUS | WM_ENABLE
            ) && id != 150
            {
                let result = DefSubclassProc(panel, msg, wp, lp);
                InvalidateRect(panel, null_mut(), 0);
                return result;
            }
            if msg == WM_ERASEBKGND {
                return 1;
            }
            if msg == WM_PAINT || msg == WM_PRINTCLIENT {
                let mut ps = PAINTSTRUCT::default();
                let dc = if msg == WM_PAINT {
                    BeginPaint(panel, &mut ps)
                } else {
                    wp as HDC
                };
                if !dc.is_null() {
                    match id {
                        150 => paint_tabs(h, panel, dc),
                        230..=234 => paint_group(h, panel, dc),
                        _ => paint_check(h, panel, dc),
                    }
                }
                if msg == WM_PAINT {
                    EndPaint(panel, &ps);
                }
                return 0;
            }
        }
        DefSubclassProc(panel, msg, wp, lp)
    }
}

fn paint_check(h: HWND, button: HWND, dc: HDC) {
    // The native button still owns the state, mnemonic, keyboard input and accessibility.
    unsafe {
        let saved = SaveDC(dc);
        let state = SendMessageW(button, BM_GETSTATE, 0, 0) as u32;
        let ui = SendMessageW(button, WM_QUERYUISTATE, 0, 0) as u32;
        let disabled = GetWindowLongW(button, GWL_STYLE) as u32 & WS_DISABLED != 0;
        let checked = state & BST_CHECKED != 0;
        let hot = state & (BST_HOT | BST_PUSHED) != 0;
        let mut area = RECT::default();
        GetClientRect(button, &mut area);
        let brush = GetStockObject(DC_BRUSH) as HBRUSH;
        SetDCBrushColor(dc, page_color(h));
        FillRect(dc, &area, brush);
        let dpi = GetDpiForWindow(button);
        let scale = |n| ((dpi * n + 48u32) / 96) as i32;
        let size = scale(13);
        let y = (area.bottom - size) / 2;
        let box_rect = RECT {
            left: 0,
            top: y,
            right: size,
            bottom: y + size,
        };
        let edge = if disabled {
            0x777777
        } else if hot {
            0xffffff
        } else {
            0xbcbcbc
        };
        SetDCBrushColor(
            dc,
            if checked {
                edge
            } else if hot {
                0x505050
            } else {
                0x303030
            },
        );
        FillRect(dc, &box_rect, brush);
        SetDCBrushColor(dc, edge);
        FrameRect(dc, &box_rect, brush);
        if checked {
            let pen = CreatePen(PS_SOLID, scale(2), 0x202020);
            if !pen.is_null() {
                let old = SelectObject(dc, pen);
                MoveToEx(dc, scale(3), y + scale(6), null_mut());
                LineTo(dc, scale(5), y + scale(9));
                LineTo(dc, scale(10), y + scale(3));
                SelectObject(dc, old);
                DeleteObject(pen);
            }
        }
        SelectObject(dc, SendMessageW(button, WM_GETFONT, 0, 0) as _);
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, if disabled { 0xaaaaaa } else { 0xf2f2f2 });
        let text = wide(&value(h, GetDlgCtrlID(button)));
        area.left = size + scale(5);
        let mut flags = DT_SINGLELINE | DT_VCENTER;
        if ui & UISF_HIDEACCEL != 0 {
            flags |= DT_HIDEPREFIX;
        }
        DrawTextW(dc, text.as_ptr(), -1, &mut area, flags);
        if state & BST_FOCUS != 0 && ui & UISF_HIDEFOCUS == 0 {
            area.left -= scale(2);
            DrawFocusRect(dc, &area);
        }
        RestoreDC(dc, saved);
    }
}

fn paint_group(h: HWND, group: HWND, dc: HDC) {
    // Group boxes overlap their siblings. Paint only the outline and its caption.
    unsafe {
        let saved = SaveDC(dc);
        let mut area = RECT::default();
        GetClientRect(group, &mut area);
        SelectObject(dc, SendMessageW(group, WM_GETFONT, 0, 0) as _);
        let title = wide(&value(h, GetDlgCtrlID(group)));
        let mut caption = RECT::default();
        let flags = DT_SINGLELINE | DT_NOPREFIX;
        DrawTextW(dc, title.as_ptr(), -1, &mut caption, flags | DT_CALCRECT);
        area.top = caption.bottom / 2;
        let pad = (GetDpiForWindow(group) / 24) as i32;
        OffsetRect(&mut caption, pad * 3, 0);
        caption.right = caption.right.min(area.right - pad * 2);
        let brush = GetStockObject(DC_BRUSH) as HBRUSH;
        SetDCBrushColor(dc, 0x585858);
        FrameRect(dc, &area, brush);
        let mut gap = caption;
        InflateRect(&mut gap, pad, 0);
        SetDCBrushColor(dc, page_color(h));
        FillRect(dc, &gap, brush);
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, 0xe4e4e4);
        DrawTextW(
            dc,
            title.as_ptr(),
            -1,
            &mut caption,
            flags | DT_END_ELLIPSIS,
        );
        RestoreDC(dc, saved);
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
        theme_tip(h);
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

fn theme_tip(h: HWND) {
    unsafe {
        let tip = GetPropW(h, HELP);
        if tip.is_null() {
            return;
        }
        let dark = !GetPropW(h, DARK).is_null();
        let theme = if dark { w!("") } else { null_mut() };
        SetWindowTheme(tip, theme, theme);
        let pad = if dark {
            (GetDpiForWindow(h) / 16) as i32
        } else {
            0
        };
        let margin = RECT {
            left: pad,
            top: pad,
            right: pad,
            bottom: pad,
        };
        SendMessageW(tip, TTM_SETMARGIN, 0, (&margin as *const RECT) as isize);
        let (bg, fg) = if dark {
            (0x393939, 0xf2f2f2)
        } else {
            (GetSysColor(COLOR_INFOBK), GetSysColor(COLOR_INFOTEXT))
        };
        SendMessageW(tip, TTM_SETTIPBKCOLOR, bg as usize, 0);
        SendMessageW(tip, TTM_SETTIPTEXTCOLOR, fg as usize, 0);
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
        theme_tip(h);
        let value = i32::from(dark);
        DwmSetWindowAttribute(
            h,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            (&value as *const i32).cast(),
            size_of::<i32>() as u32,
        );
        let mut child = GetWindow(h, GW_CHILD);
        while !child.is_null() {
            let id = GetDlgCtrlID(child);
            if matches!(id, 161 | 172) {
                // The list box client edge stays white even with dark scrollbars.
                let style = GetWindowLongW(child, GWL_EXSTYLE);
                let edge = WS_EX_CLIENTEDGE as i32;
                let next = if dark { style & !edge } else { style | edge };
                if next != style {
                    SetWindowLongW(child, GWL_EXSTYLE, next);
                    SetWindowPos(
                        child,
                        null_mut(),
                        0,
                        0,
                        0,
                        0,
                        SWP_FRAMECHANGED | SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE | SWP_NOZORDER,
                    );
                }
            }
            if normal
                && matches!(id, 120..=126 | 134 | 138 | 140 | 144 | 149 | 166 | 220..=224 | 230..=234 | 300)
            {
                if id < 230 || id == 300 {
                    SetWindowSubclass(child, Some(panel_proc), id as usize, h as usize);
                }
                SetWindowTheme(child, w!(""), w!(""));
            } else {
                let theme = match id {
                    _ if !dark => null_mut(),
                    128 | 137 | 145 | 146 | 151 | 163 | 171 | 174 | 176 | 182 | 184 | 200 | 202
                    | 204 | 206 | 301 | 302 => {
                        w!("DarkMode_CFD")
                    }
                    _ => w!("DarkMode_Explorer"),
                };
                SetWindowTheme(child, theme, null_mut());
            }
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
        if msg == WM_INITDIALOG && GetDlgItem(h, 150).is_null()
            || msg == WM_SETTINGCHANGE && wp == SPI_SETHIGHCONTRAST as usize
        {
            let dark = STATE.with(|s| {
                s.try_borrow()
                    .ok()?
                    .as_ref()?
                    .prefs
                    .as_ref()
                    .map(|p| p.dark)
            });
            apply(h, dark.unwrap_or(false));
        }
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
                let bg = if dark && matches!(msg, WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX) {
                    0x343434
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
