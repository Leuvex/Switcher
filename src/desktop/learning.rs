use super::*;

const TYPES: [&str; 3] = ["Слово", "Замена", "Отклонено"];

pub(super) fn selected(h: HWND) -> Option<(usize, usize)> {
    unsafe {
        let index = SendDlgItemMessageW(h, 172, LB_GETCURSEL, 0, 0);
        if index < 0 {
            return None;
        }
        let key = SendDlgItemMessageW(h, 172, LB_GETITEMDATA, index as usize, 0);
        if key <= 0 {
            return None;
        }
        let code = key as usize - 1;
        Some((code % 3, code / 3))
    }
}

fn matches_query(row: &str, query: &str) -> bool {
    query.is_empty() || switcher::norm(row).contains(query)
}

pub(super) fn render(
    h: HWND,
    filter: usize,
    rules: &[Vec<String>; 3],
    builtins: &std::cell::OnceCell<Vec<(String, String)>>,
    shared: &SharedEngine,
) {
    let query = switcher::norm(value(h, 184).trim());
    let mut count = 0;
    let mut limited = false;
    unsafe {
        let list = GetDlgItem(h, 172);
        let visible = IsWindowVisible(list) != 0;
        if visible {
            SendMessageW(list, WM_SETREDRAW, 0, 0);
        }
        SendMessageW(list, LB_RESETCONTENT, 0, 0);
        SendMessageW(list, LB_SETHORIZONTALEXTENT, 1200, 0);
        let stops = [72i32, 228];
        SendMessageW(list, LB_SETTABSTOPS, 2, stops.as_ptr() as isize);
        let mut add = |kind: &str, body: &str, scope: &str, key: usize| {
            let line = format!("{kind}\t{body}\t{scope}");
            if !matches_query(&line, &query) {
                return true;
            }
            if count >= 500 {
                limited = true;
                return false;
            }
            let pos = SendMessageW(list, LB_ADDSTRING, 0, wide(&line).as_ptr() as isize);
            if pos < 0 {
                limited = true;
                return false;
            }
            SendMessageW(list, LB_SETITEMDATA, pos as usize, key as isize);
            count += 1;
            true
        };
        if filter == 4 {
            let entries = builtins.get_or_init(|| {
                let mut rows = shared.current().builtin_rules();
                rows.sort_unstable();
                rows
            });
            for (from, to) in entries {
                let keep = to.is_empty();
                let body = if keep {
                    from.clone()
                } else {
                    format!("{from} → {to}")
                };
                if !add(if keep { "Слово" } else { "Замена" }, &body, "Встроено", 0)
                {
                    break;
                }
            }
        } else {
            for (kind, rows) in rules.iter().enumerate() {
                if filter != 3 && filter != kind {
                    continue;
                }
                for (index, row) in rows.iter().enumerate() {
                    let (body, scope) = row.rsplit_once(" @").unwrap_or((row, "Везде"));
                    if !add(TYPES[kind], body, scope, 1 + kind + 3 * index) {
                        break;
                    }
                }
            }
        }
        if visible {
            SendMessageW(list, WM_SETREDRAW, 1, 0);
            windows_sys::Win32::Graphics::Gdi::InvalidateRect(list, null_mut(), 1);
        }
        label(
            h,
            190,
            if limited {
                "Первые 500. Уточните поиск."
            } else if count == 0 {
                "Нет совпадений"
            } else if filter == 4 {
                "Встроенные правила доступны только для чтения."
            } else {
                "Выберите правило, чтобы изменить его и сохранить."
            },
        );
    }
}

pub(super) fn confirm_reset(h: HWND) -> bool {
    unsafe {
        MessageBoxW(
            h,
            w!(
                "Удалить все личные слова, автозамены и отклонённые замены во всех программах? Встроенные списки останутся."
            ),
            w!("Сбросить обучение?"),
            MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING,
        ) == IDYES
    }
}
