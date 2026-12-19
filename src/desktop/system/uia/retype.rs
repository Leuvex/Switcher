use super::{Action, Snapshot, rejected_pair};
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

pub(in crate::desktop) struct Refusal {
    pub from: String,
    pub to: String,
    pub retyped: bool,
}

#[derive(Default)]
pub(in crate::desktop) struct Feedback {
    pub queue: VecDeque<Refusal>,
    recent: Option<Recent>,
}

#[derive(PartialEq, Eq)]
pub(super) struct Location {
    pub pid: u32,
    pub child: usize,
    pub epoch: u64,
    pub generation: u64,
}

struct Recent {
    at: Instant,
    location: Location,
    field: Vec<i32>,
    offset: i32,
    digest: [u8; 32],
    original: String,
    refusal: Refusal,
    erased: bool,
}

fn words(value: &str) -> bool {
    let mut parts = value.split(' ');
    let word = |s: &str| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_alphabetic() || matches!(c, 'А'..='я' | 'ё' | 'Ё'))
    };
    value.chars().count() <= 64
        && word(parts.next().unwrap())
        && parts.next().is_none_or(word)
        && parts.next().is_none()
}

fn refusal(action: Action, original: &str, changed: &str, retyped: bool) -> Option<Refusal> {
    let clean = |s: &str| switcher::norm(s.trim_end_matches(['.', ',', '!', '?']));
    let a = clean(original);
    let b = clean(changed);
    if !words(&a) || !words(&b) || a == b {
        return None;
    }
    let (from, to) = if action == Action::Pair || (action == Action::Fix && b.contains(' ')) {
        if a.replace(' ', "") != b.replace(' ', "") {
            return None;
        }
        (a, b)
    } else {
        if retyped && !matches!(action, Action::Fix | Action::Switch) {
            return None;
        }
        rejected_pair(action, original, changed)?
    };
    Some(Refusal { from, to, retyped })
}

impl Feedback {
    fn push(&mut self, item: Refusal) {
        if self.queue.len() < 32 {
            self.queue.push_back(item);
        }
    }

    pub(super) fn undo(&mut self, action: Action, from: &str, to: &str) {
        self.recent = None;
        if let Some(item) = refusal(action, from, to, false) {
            self.push(item);
        }
    }

    pub(super) fn track(
        &mut self,
        location: Location,
        before: &Snapshot,
        action: Action,
        from: &str,
        to: &str,
    ) {
        self.recent = None;
        let (Some(offset), Some(item), Some(_)) = (
            before.offset,
            refusal(action, from, to, true),
            before.suffix,
        ) else {
            return;
        };
        self.recent = Some(Recent {
            at: Instant::now(),
            location,
            field: before.id.clone(),
            offset,
            digest: before.context,
            original: from.into(),
            refusal: item,
            erased: false,
        });
    }

    pub(super) fn keys(&mut self, epoch: u64, generation: u64, back: bool, cancel: bool) {
        if let Some(r) = &mut self.recent {
            if cancel
                || r.location.epoch != epoch
                || r.location.generation != generation
                || r.at.elapsed() >= Duration::from_secs(12)
            {
                self.recent = None;
            } else if back {
                r.erased = true;
            }
        }
    }

    pub(super) fn tracking(&self) -> bool {
        self.recent.is_some()
    }
    pub(super) fn armed(&self) -> bool {
        self.recent.as_ref().is_some_and(|r| r.erased)
    }

    pub(super) fn restored(&mut self, location: Location, current: &Snapshot) -> bool {
        let Some(r) = self.recent.take() else {
            return false;
        };
        if !r.erased
            || r.location != location
            || r.field != current.id
            || current.suffix.is_none()
            || r.at.elapsed() >= Duration::from_secs(12)
        {
            return false;
        }
        if current.offset == Some(r.offset) && current.context == r.digest {
            self.push(r.refusal);
            return true;
        }
        if let Some((first, last)) = r.original.split_once(' ')
            && first == current.input.word
            && r.offset >= 0
            && current.offset == r.offset.checked_sub(1 + last.chars().count() as i32)
        {
            self.recent = Some(r);
            return true;
        }
        false
    }
}
