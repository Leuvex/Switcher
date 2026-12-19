use super::tables::{Word, pair};
use super::{Search, norm, title};
use std::collections::BTreeSet;
include!("near.rs");

#[derive(PartialEq, Eq, Copy, Clone)]
pub(super) enum Edit {
    None,
    Swap,
    Neighbor,
    Repeat,
    Other,
}

pub(super) fn relation(a: &str, b: &str) -> Edit {
    let a: Vec<_> = a.chars().collect();
    let b: Vec<_> = b.chars().collect();
    if a == b || a.len().abs_diff(b.len()) > 1 {
        return Edit::None;
    }
    let i = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    if a.len() == b.len() {
        if a[i + 1..] == b[i + 1..] {
            return if near(a[i]).contains(b[i]) {
                Edit::Neighbor
            } else {
                Edit::Other
            };
        }
        if i + 1 < a.len() && a[i] == b[i + 1] && a[i + 1] == b[i] && a[i + 2..] == b[i + 2..] {
            return Edit::Swap;
        }
    } else {
        let (long, short) = if a.len() > b.len() {
            (&a, &b)
        } else {
            (&b, &a)
        };
        if long[i + 1..] == short[i..] {
            return if i > 0 && long[i] == long[i - 1] {
                Edit::Repeat
            } else {
                Edit::Other
            };
        }
    }
    Edit::None
}

pub(super) struct Options {
    pub words: Vec<String>,
    pub old: usize,
    pub splits: usize,
    pub original_splits: usize,
}
fn push(list: &mut Vec<String>, word: String) {
    if !list.contains(&word) {
        list.push(word);
    }
}

fn edits(s: &str) -> BTreeSet<String> {
    let alphabet = if s.is_ascii() {
        "abcdefghijklmnopqrstuvwxyz"
    } else {
        "абвгдежзийклмнопрстуфхцчшщъыьэюя"
    };
    let mut result = BTreeSet::new();
    let mut word = String::with_capacity(s.len() + 2);
    let mut check = |w: &str| {
        if w != s && w.chars().count() >= 3 {
            let v = Word::get(w);
            if v.count() >= 3 || v.rank() != 0 {
                result.insert(w.to_owned());
            }
        }
    };
    for i in s.char_indices().map(|(i, _)| i).chain([s.len()]) {
        let (pre, post) = s.split_at(i);
        let mut chars = post.chars();
        let first = chars.next();
        let tail = chars.as_str();
        if let Some(c) = first {
            check(&format!("{pre}{tail}"));
            if let Some(next) = chars.next() {
                check(&format!("{pre}{next}{c}{}", chars.as_str()));
            }
        }
        for ch in alphabet.chars() {
            word.clear();
            word.push_str(pre);
            word.push(ch);
            let mid = word.len();
            word.push_str(post);
            check(&word);
            if first.is_some() {
                word.truncate(mid);
                word.push_str(tail);
                check(&word);
            }
        }
    }
    result
}

impl Options {
    pub fn make(text: &str, base: &str, left: &str, search: &Search<'_>) -> Option<Self> {
        let s = norm(text);
        let upper = text.starts_with(char::is_uppercase);
        let render = |w: &str| {
            if w == s {
                text.to_owned()
            } else if upper {
                title(w)
            } else {
                w.to_owned()
            }
        };
        if render(&norm(base)) != base {
            return None;
        }
        let mut words = vec![s.clone()];
        let mut splits = vec![];
        let n = s.chars().count();
        if n < 4 && text != base {
            return None;
        }
        let variants = edits(&s);
        let prev = |w: &str| pair(&format!("{left} {w}"));
        if n >= 4 {
            push(&mut words, norm(base));
            for c in [search.first, search.second].into_iter().flatten() {
                push(&mut words, c.word.to_owned());
            }
            for (i, (pos, _)) in s.char_indices().enumerate().skip(2).take(n - 3) {
                let (a, b) = s.split_at(pos);
                let (x, y) = (Word::get(a), Word::get(b));
                if (x.known() || x.count() >= 2) && (y.known() || y.count() >= 2) {
                    let w = format!("{a} {b}");
                    splits.push((pair(&w), x.count().min(y.count()), std::cmp::Reverse(i), w));
                }
            }
            splits.sort_unstable();
            words.extend(splits.iter().rev().take(2).map(|v| v.3.clone()));
            let mut extra: Vec<_> = variants
                .iter()
                .filter_map(|w| {
                    let f = Word::get(w).count();
                    (f >= 3 && (w.chars().count() <= 20 || w.chars().count() + 1 == n))
                        .then(|| (prev(w), f, w))
                })
                .collect();
            extra.sort_unstable();
            for (_, _, w) in extra.into_iter().rev() {
                push(&mut words, w.clone());
                if words.len() >= 8 {
                    break;
                }
            }
        }
        let old = words.len();
        let mut more = Vec::new();
        if n >= 4 {
            for (i, pos) in [
                (0, s.chars().next()?.len_utf8()),
                (1, s.len() - s.chars().next_back()?.len_utf8()),
            ] {
                let (a, b) = s.split_at(pos);
                let (short, long) = if i == 0 { (a, b) } else { (b, a) };
                let v = Word::get(long);
                if matches!(
                    short,
                    "и" | "в" | "к" | "с" | "у" | "а" | "о" | "я" | "a" | "i"
                ) && (v.known() || v.rank() != 0 || v.count() >= 2)
                {
                    more.push(format!("{a} {b}"));
                }
            }
        }
        for w in words.iter().skip(1) {
            if let Some(yo) = Word::get(w).yo(w) {
                more.push(yo);
            }
        }
        let mut ranked: Vec<_> = variants
            .into_iter()
            .filter_map(|w| {
                let v = Word::get(&w);
                if v.rank() == 0 || words.contains(&w) {
                    return None;
                }
                let bonus = matches!(relation(&s, &w), Edit::Neighbor | Edit::Swap | Edit::Repeat);
                let score = 2. * f64::from(prev(&w)).ln_1p() + 0.3 * f64::from(v.count()).ln_1p()
                    - 0.24 * f64::from(v.rank()).ln()
                    + f64::from(bonus);
                Some((score, w))
            })
            .collect();
        ranked.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
        for (_, w) in ranked {
            let yo = Word::get(&w).yo(&w);
            more.push(w);
            more.extend(yo);
            if more.len() >= 16 {
                break;
            }
        }
        let mut words: Vec<_> = words.iter().map(|w| render(w)).collect();
        for w in more {
            push(&mut words, render(&w));
            if words.len() == 16 {
                break;
            }
        }
        if words.len() < 2 {
            return None;
        }
        Some(Self {
            splits: words.iter().filter(|w| w.contains(' ')).count(),
            original_splits: splits.len(),
            words,
            old,
        })
    }
}
