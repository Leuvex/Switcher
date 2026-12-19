mod compact;
pub(super) mod context;
mod network;
mod options;
mod tables;
use super::{Action, Decision, EditContext, Engine, Search, norm, title};
use options::{Edit, Options, relation};
use tables::{Word, letters, pair};

struct Input<'a> {
    text: &'a str,
    base: &'a str,
    key: &'a str,
    left: &'a str,
    rank: u32,
    tagged: bool,
    search: Search<'a>,
}

fn count(w: Word) -> f64 {
    f64::from(w.count()).ln_1p() / 12.
}
fn pair_score(w: &str) -> f64 {
    f64::from(pair(w)).ln_1p() / 8.
}
fn rounded(v: f64) -> f64 {
    format!("{v:.2}").parse().unwrap()
}

impl Input<'_> {
    fn features(&self, opts: &Options, j: usize) -> network::Row {
        let s = self.key;
        let opt = &opts.words[j];
        let w = norm(opt);
        let keep = w == s;
        let (a, b) = w.split_once(' ').unwrap_or((&w, &w));
        let space = w.contains(' ');
        let edit = if space { Edit::None } else { relation(s, &w) };
        let old = j < opts.old && opts.old > 1;
        let prior = [self.search.first, self.search.second]
            .into_iter()
            .enumerate()
            .find_map(|(i, c)| c.filter(|c| old && c.word == w).map(|c| (i + 1, c)));
        let (idx, cost, score, mut rank) = match prior {
            Some((i, c)) => (i, rounded(c.cost), rounded(c.score), c.rank),
            None if keep => (0, 0., 0., u32::MAX),
            None => (0, 1., 2., u32::MAX),
        };
        if keep {
            rank = self.rank;
        }
        let (src, x, y) = (Word::get(s), Word::get(a), Word::get(b));
        let (ax, bx) = (a.chars().count(), b.chars().count());
        let (ca, cb) = (count(x), count(y));
        let first = letters(a);
        let second = if space { letters(b) } else { first };
        let original = letters(s);
        let prev = pair_score(&format!("{} {a}", self.left));
        let inside = if space { pair_score(&w) } else { 0. };
        let length = w.chars().count();
        let n = s.chars().count();
        let splits = if old {
            opts.original_splits
        } else {
            opts.splits
        };
        let val = x.strength().min(y.strength());
        let flag = |v: bool| f64::from(v);
        [
            flag(keep),
            flag(w == norm(self.base)),
            flag(idx == 1),
            flag(idx == 2),
            flag(!keep && idx == 0),
            flag(space),
            (f64::from(rank.min(10000000)) + 1.).log10() / 7.,
            cost / 2.,
            score / 3.,
            length as f64 / 12.,
            flag(length < n),
            flag(length > n),
            flag(x.known() && y.known()),
            ca.min(cb),
            ca.max(cb),
            (first.0 + second.0) / 2.,
            first.1.min(second.1),
            first.2.max(second.2),
            prev,
            inside,
            prev + inside - ca,
            flag(edit != Edit::None),
            flag(edit == Edit::Swap),
            flag(edit == Edit::Repeat),
            flag(edit == Edit::Neighbor),
            flag(self.text.starts_with(char::is_uppercase)),
            flag(!s.is_ascii()),
            length as f64 - n as f64,
            count(src),
            flag(src.known()),
            flag(self.tagged),
            original.1,
            original.2,
            pair_score(&format!("{} {s}", self.left)),
            flag(self.text == self.base),
            ax.min(bx) as f64 / 10.,
            ax.max(bx) as f64 / 10.,
            flag(splits == 1),
            val,
            src.strength(),
            val - src.strength(),
            flag(x.rank() > 0 && y.rank() > 0),
            flag(j >= opts.old),
            flag(opt.contains(['ё', 'Ё'])),
            flag(ax.min(bx) == 1),
            opts.words.len() as f64 / 16.,
        ]
        .map(|v| v as f32)
    }

    fn select(&self, history: &[u16; 5]) -> Option<String> {
        let opts = Options::make(self.text, self.base, self.left, &self.search)?;
        let base = opts.words.iter().position(|w| w == self.base)?;
        let features: Vec<_> = (0..opts.words.len())
            .map(|j| self.features(&opts, j))
            .collect();
        // The context vocabulary folds ё into е. Keep that distinction in the spelling features.
        let extra = if self.tagged
            || Word::get(self.key).known()
            || opts.words.iter().any(|w| w.contains(['ё', 'Ё']))
        {
            None
        } else {
            context::interactions(&opts.words, self.left, history)
        };
        let best = network::select(&features, base, extra.as_deref());
        (best != base).then(|| opts.words[best].clone())
    }
}

fn alphabet(s: &str) -> bool {
    !s.is_empty()
        && (s.bytes().all(|c| c.is_ascii_alphabetic())
            || s.chars().all(|c| matches!(c,'а'..='я'|'А'..='Я'|'ё'|'Ё')))
}

pub(super) fn refine(
    engine: &Engine,
    app: &str,
    input: &EditContext,
    caps: bool,
    base: Decision,
    search: Search<'_>,
) -> Decision {
    let settings = &engine.settings;
    if !matches!(base.reason, "distance" | "no candidate")
        || caps
        || !settings.enabled
        || !settings.use_ai
        || !settings.auto_fix_spelling
    {
        return base;
    }
    let text = input.word.as_str();
    let n = text.chars().count();
    if !(3..=30).contains(&n)
        || n < settings.min_spell_fix_length
        || !alphabet(text)
        || !alphabet(&base.text)
        || !text.chars().skip(1).all(char::is_lowercase)
    {
        return base;
    }
    let key = norm(text);
    let scoped = engine.personal.scope(app);
    let protected = |s: &str| {
        engine.keep.contains(s)
            || engine.personal.affects(s)
            || scoped.is_some_and(|r| r.affects(s))
    };
    let source = Word::get(&key);
    if protected(&key) || (base.action == Action::Keep && source.known()) {
        return base;
    }
    let left = if settings.ai_context && alphabet(&input.left) && !protected(&norm(&input.left)) {
        norm(&input.left)
    } else {
        String::new()
    };
    let data = Input {
        text,
        base: &base.text,
        key: &key,
        left: &left,
        rank: engine.rank(&key),
        tagged: engine.tags(&key) != 0,
        search,
    };
    let Some(target) = data.select(&input.history) else {
        return base;
    };
    if target == text {
        return if source.count() >= 5 {
            Decision::keep(text, "ranked keep")
        } else {
            base
        };
    }
    if (target.contains(' ') && !settings.fix_spaces)
        || engine.personal.blocked(&key, &target)
        || scoped.is_some_and(|rules| rules.blocked(&key, &target))
    {
        return base;
    }
    Decision {
        action: Action::Fix,
        text: target,
        reason: "ranked spelling",
    }
}
