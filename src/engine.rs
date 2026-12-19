#[cfg(switcher_model)]
mod ranker;
pub const HAS_MODEL: bool = cfg!(switcher_model);
use crate::{
    index::Index,
    norm,
    score::{Query, flip, flip_with_caps, russian},
    tracker::Layout,
};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};
type Error = Box<dyn std::error::Error>;
#[derive(Clone, Copy)]
struct Candidate<'a> {
    word: &'a str,
    rank: u32,
    cost: f64,
    score: f64,
}
#[derive(Default)]
struct Search<'a> {
    first: Option<Candidate<'a>>,
    second: Option<Candidate<'a>>,
    rejection: Option<&'static str>,
}
impl<'a> Search<'a> {
    fn winner(&self) -> Option<(f64, &'a str)> {
        self.first
            .filter(|_| self.rejection.is_none())
            .map(|c| (c.score, c.word))
    }
}
const FORMS: u64 = 1;
const WIKIPEDIA: u64 = 4;
const WIKTIONARY: u64 = 2;
const FREQUENT: u64 = 8;
const RANKED: u64 = 16;
const NAME: u64 = 32;
const NONSTANDARD: u64 = 64;
const HUNSPELL_LEMMA: u64 = 128;
const VERB: u64 = 256;
const INFINITIVE: u64 = 512;
const IMPERFECTIVE: u64 = 1024;
const INANIMATE_SUBJECT: u64 = 2048;
const TRANSITIVE: u64 = 4096;
const ACCUSATIVE: u64 = 8192;
const GENITIVE: u64 = 16384;
const DATIVE: u64 = 32768;
const ADVERB: u64 = 65536;

pub struct Engine {
    recognition: fst::Map<&'static [u8]>,
    pub deep: bool,
    pub using_previous: bool,
    pub settings: crate::settings::Settings,
    pub personal: crate::rules::Rules,
    lex: fst::Map<std::borrow::Cow<'static, [u8]>>,
    forms: String,
    words: String,
    offsets: Vec<usize>,
    index: Index,
    keep: HashSet<String>,
    rules: HashMap<String, String>,
}
fn future_auxiliary(word: &str) -> bool {
    matches!(
        word,
        "буду" | "будешь" | "будет" | "будем" | "будете" | "будут"
    )
}

fn measurement(word: &str) -> bool {
    matches!(
        word,
        "величина"
            | "вес"
            | "высота"
            | "глубина"
            | "давление"
            | "длина"
            | "длительность"
            | "доля"
            | "количество"
            | "концентрация"
            | "масса"
            | "мощность"
            | "объем"
            | "площадь"
            | "показатель"
            | "продолжительность"
            | "размер"
            | "расстояние"
            | "рост"
            | "скорость"
            | "стоимость"
            | "сумма"
            | "температура"
            | "толщина"
            | "уровень"
            | "цена"
            | "частота"
            | "число"
            | "ширина"
    )
}

fn modal(word: &str) -> bool {
    matches!(
        word,
        "надо"
            | "нужно"
            | "следует"
            | "пора"
            | "можно"
            | "нельзя"
            | "хочу"
            | "хочешь"
            | "хочет"
            | "хотим"
            | "хотите"
            | "хочется"
            | "хотят"
            | "могу"
            | "можешь"
            | "может"
            | "можем"
            | "можете"
            | "могут"
            | "могли"
            | "должен"
            | "должна"
            | "должны"
    )
}

fn title(w: &str) -> String {
    let mut it = w.chars();
    match it.next() {
        Some(c) => c.to_uppercase().to_string() + it.as_str(),
        None => String::new(),
    }
}
fn recase(src: &str, dst: &str) -> String {
    if src.chars().filter(|c| c.is_alphabetic()).count() > 1 && !src.chars().any(char::is_lowercase)
    {
        dst.to_uppercase()
    } else if src.starts_with(char::is_uppercase) {
        title(dst)
    } else {
        dst.into()
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Keep,
    Case,
    Fix,
    Switch,
    FixAndSwitch,
    Pair,
    SwitchPair,
    Line,
}
#[derive(Debug)]
pub struct Decision {
    pub action: Action,
    pub text: String,
    pub reason: &'static str,
}
#[derive(serde::Serialize, serde::Deserialize, PartialEq, Debug)]
pub struct EditContext {
    #[serde(default)]
    pub history: [u16; 5],
    pub sentence_start: bool,
    pub left: String,
    pub word: String,
}

fn letters(word: &str) -> bool {
    !word.is_empty()
        && word.chars().count() <= 64
        && word
            .chars()
            .all(|c| c.is_ascii_alphabetic() || matches!(c,'а'..='я'|'А'..='Я'|'ё'|'Ё'))
}

fn contraction(word: &str) -> bool {
    let Some((base, ending)) = word.split_once('\'') else {
        return false;
    };
    if word.len() > 64 || base.is_empty() || !base.bytes().all(|b| b.is_ascii_alphabetic()) {
        return false;
    }
    match ending.to_ascii_lowercase().as_str() {
        "t" => base.ends_with(['n', 'N']),
        "m" => base.eq_ignore_ascii_case("i"),
        "s" => true,
        "re" | "ve" | "ll" | "d" => base.len() > 1 || base.eq_ignore_ascii_case("i"),
        _ => false,
    }
}

fn sentence_join(word: &str) -> Option<(&str, &str)> {
    word.split_once(['!', '?'])
        .filter(|(left, right)| letters(left) && letters(right))
}

fn hyphenated(word: &str) -> bool {
    word.chars().count() <= 64
        && word
            .split_once('-')
            .is_some_and(|(left, right)| letters(left) && letters(right))
}

fn layout_keys(word: &str) -> bool {
    (matches!(word.as_bytes(), [b'~' | b'`', b';' | b':'])
        || word.bytes().any(|b| b.is_ascii_alphabetic())
        || (word.len() >= 3 && word.bytes().all(|b| b"`[];'".contains(&b))))
        && word
            .bytes()
            .all(|b| b.is_ascii_alphabetic() || b"`[];',.~{}:\"<>".contains(&b))
        && word.bytes().any(|b| !b.is_ascii_alphabetic())
        && (!word.contains("..") || word.ends_with("..") && !word[..word.len() - 2].contains('.'))
}

fn sentence_boundary(prefix: &str, truncated: bool, field: bool) -> bool {
    let line = prefix.trim_end_matches([' ', '\u{a0}', '\t']);
    if line.is_empty() {
        return field && !truncated;
    }
    if line.ends_with(['\r', '\n']) {
        return true;
    }
    let last = line.rsplit(char::is_whitespace).next().unwrap_or_default();
    if truncated && last.len() == line.len() {
        return false;
    }
    let last = last.trim_end_matches(['»', '”', '"', ')']);
    if last.ends_with(['!', '?']) {
        return true;
    }
    let Some(stem) = last.strip_suffix('.') else {
        return false;
    };
    if stem.bytes().all(|b| b.is_ascii_digit()) {
        return !stem.is_empty()
            && line.strip_suffix(last).is_some_and(|s| {
                s.rsplit(['\r', '\n'])
                    .next()
                    .unwrap_or_default()
                    .trim()
                    .is_empty()
            });
    }
    letters(stem)
        && stem.chars().count() > 1
        && !matches!(
            norm(stem).as_str(),
            "напр"
                | "табл"
                | "гл"
                | "проф"
                | "approx"
                | "vol"
                | "fig"
                | "sec"
                | "etc"
                | "см"
                | "ул"
                | "стр"
                | "рис"
                | "им"
                | "др"
                | "тд"
                | "mr"
                | "mrs"
                | "prof"
                | "dr"
                | "ms"
        )
}
impl EditContext {
    pub fn read_field(text: &str, truncated: bool) -> Option<Self> {
        Self::parse(text, truncated, true)
    }
    pub fn read(text: &str, truncated: bool) -> Option<Self> {
        Self::parse(text, truncated, false)
    }
    fn parse(text: &str, truncated: bool, field: bool) -> Option<Self> {
        let body = text.strip_suffix([' ', '\u{a0}'])?;
        let word = body.rsplit(char::is_whitespace).next()?;
        let stem = word
            .strip_prefix(',')
            .or_else(|| word.strip_suffix(['.', ',', '!', '?']))
            .unwrap_or(word);
        let joined = word
            .split_once(',')
            .is_some_and(|(a, b)| letters(a) && letters(b));
        if !(letters(stem)
            || sentence_join(word).is_some()
            || joined
            || hyphenated(word)
            || layout_keys(word)
            || word.strip_suffix(['!', '?']).is_some_and(layout_keys))
            || word.chars().count() > 64
        {
            return None;
        }
        let prefix = &body[..body.len() - word.len()];
        if truncated && prefix.is_empty() {
            return None;
        }
        let left = prefix
            .strip_suffix(' ')
            .and_then(|s| {
                let prev = s.rsplit(char::is_whitespace).next()?;
                let bare = prev.strip_suffix(['.', '!', '?', ',']).unwrap_or(prev);
                (letters(bare) && (!truncated || prev.len() < s.len())).then_some(prev)
            })
            .unwrap_or_default();
        Some(Self {
            sentence_start: sentence_boundary(prefix, truncated, field),
            history: if left.is_empty() {
                [0; 5]
            } else {
                ranker::context::history(prefix, left, truncated)
            },
            left: left.into(),
            word: word.into(),
        })
    }
    pub fn source(&self, decision: &Decision) -> Option<String> {
        let source = match decision.action {
            Action::Pair | Action::SwitchPair if !self.left.is_empty() => {
                format!("{} {}", self.left, self.word)
            }
            Action::Case | Action::Fix | Action::Switch | Action::FixAndSwitch => self.word.clone(),
            _ => return None,
        };
        if decision.text == source
            || decision.text.split(' ').count() > 2
            || !decision.text.split(' ').all(|s| {
                let bare = s.strip_suffix(['.', ',', '!', '?']).unwrap_or(s);
                letters(bare) || hyphenated(bare) || contraction(bare)
            })
        {
            return None;
        }
        Some(source)
    }
}

impl Decision {
    pub fn language(&self) -> Option<Layout> {
        if self.action == Action::Keep && self.reason != "known word" {
            return None;
        }
        let mut letters = self.text.chars().filter(|c| c.is_alphabetic());
        if letters.clone().count() < 2 {
            return None;
        }
        if letters.clone().all(|c| c.is_ascii_alphabetic()) {
            Some(Layout::En)
        } else if letters.all(|c| matches!(c,'а'..='я'|'А'..='Я'|'ё'|'Ё')) {
            Some(Layout::Ru)
        } else {
            None
        }
    }
    fn keep(w: &str, why: &'static str) -> Self {
        Self {
            action: Action::Keep,
            text: w.into(),
            reason: why,
        }
    }
}
fn mixed_scripts(text: &str) -> bool {
    let mut latin = false;
    let mut cyrillic = false;
    for c in text.chars().filter(|c| c.is_alphabetic()) {
        if c.is_ascii_alphabetic() {
            latin = true
        } else if matches!(c, 'А'..='я' | 'ё' | 'Ё') {
            cyrillic = true
        } else {
            return true;
        }
    }
    latin && cyrillic
}
impl Engine {
    pub fn builtin_rules(&self) -> Vec<(String, String)> {
        self.keep
            .iter()
            .map(|word| (word.clone(), String::new()))
            .chain(
                self.rules
                    .iter()
                    .map(|(word, to)| (word.clone(), to.clone())),
            )
            .collect()
    }

    pub fn open(dir: &Path) -> Result<Self, Error> {
        let result = crate::package::active(dir)
            .map_err(Error::from)
            .and_then(|path| Self::open_package(&path));
        match result {
            Ok(engine) => Ok(engine),
            Err(original) => {
                let Ok(path) = crate::package::pointer(dir, "previous") else {
                    return Err(original);
                };
                let mut engine = Self::open_package(&path).map_err(|backup| {
                    format!("active package: {original}; previous package: {backup}")
                })?;
                engine.using_previous = true;
                Ok(engine)
            }
        }
    }
    pub(crate) fn open_package(path: &Path) -> Result<Self, Error> {
        Self::load(crate::package::Package::open(path)?)
    }
    pub fn bundled() -> Result<Self, Error> {
        Self::load(crate::package::Package::bundled()?)
    }
    fn load(package: crate::package::Package<'_>) -> Result<Self, Error> {
        let read = |n: &str| {
            String::from_utf8(package.read(n)?.into_owned()).map_err(std::io::Error::other)
        };
        let words = read("words.txt")?;
        if !words.ends_with('\n') || words.lines().any(|word| word.is_empty()) {
            return Err("invalid dictionary word list".into());
        }
        let offsets = std::iter::once(0)
            .chain(words.match_indices('\n').map(|(i, _)| i + 1))
            .collect();
        let index = Index::open(package.read("search.bin")?)?;
        let keep = read("whitelist.txt")?
            .lines()
            .map(str::trim)
            .filter(|s| !s.starts_with('#'))
            .map(norm)
            .collect();
        let rules = read("autocorrect.txt")?
            .lines()
            .filter(|s| !s.starts_with('#'))
            .filter_map(|l| l.split_once('='))
            .map(|(k, v)| (norm(k.trim()), v.trim().into()))
            .collect();
        let recognition = fst::Map::new(&include_bytes!("../dictionaries/recognition.fst")[..])?;
        recognition.as_fst().verify()?;
        Ok(Self {
            recognition,
            deep: false,
            using_previous: false,
            settings: Default::default(),
            personal: Default::default(),
            lex: fst::Map::new(package.read("lex.fst")?)?,
            forms: read("forms.txt")?,
            words,
            offsets,
            index,
            keep,
            rules,
        })
    }
    // Recognition is separate from the frequency-ranked spelling candidates.
    fn recognized(&self, key: &str, capitalized: bool) -> bool {
        let tags = self.tags(key);
        if tags & NONSTANDARD != 0 {
            return capitalized && tags & NAME != 0;
        }
        tags & FORMS != 0
            || tags & (WIKIPEDIA | NAME) != 0
                && (capitalized
                    || tags & FREQUENT != 0
                    || tags & NAME != 0 && tags & WIKIPEDIA != 0
                    || tags & WIKTIONARY != 0 && tags & RANKED == 0 && key.chars().count() >= 5)
    }

    fn tags(&self, key: &str) -> u64 {
        self.recognition.get(key).unwrap_or_default()
    }

    fn spelling_override(&self, key: &str, left: &str) -> Option<&str> {
        let tags = self.tags(key);
        if !russian(key) || tags & (FORMS | HUNSPELL_LEMMA | NAME | FREQUENT | WIKIPEDIA) != FORMS {
            return None;
        }
        // A reflexive ending alone gives no evidence for changing a verb's root.
        if tags & (VERB | INFINITIVE) != 0 && (key.ends_with("ся") || key.ends_with("сь")) {
            return None;
        }
        let n = key.chars().count();
        // Imperatives ending in -и are not evidence for a nominal plural.
        let plural =
            tags & (VERB | INFINITIVE | WIKTIONARY | RANKED) == 0 && key.ends_with(['ы', 'и']);
        if !plural
            && (n < 6
                || n == 6 && tags & GENITIVE == 0
                || left.is_empty() && tags & (VERB | INFINITIVE) != 0)
        {
            return None;
        }
        let search = self.search(key, false);
        let (_, word) = search.winner()?;
        let first = search.first?;
        let target = self.tags(word);
        if first.cost > 0.5 || key.chars().last() != word.chars().last() {
            return None;
        }
        let m = word.chars().count();
        let same_start = key.chars().take(2).eq(word.chars().take(2));
        if plural && same_start && first.rank <= 30000 && n.abs_diff(m) == 1 {
            return Some(word);
        }
        if n != m
            || target & HUNSPELL_LEMMA == 0
            || target & (FREQUENT | RANKED) == 0
            || (key.starts_with("при") && word.starts_with("пре"))
            || (key.starts_with("пре") && word.starts_with("при"))
            || !key
                .chars()
                .zip(word.chars())
                .all(|(a, b)| a == b || "аеёиоуыэюя".contains(a) && "аеёиоуыэюя".contains(b))
        {
            return None;
        }
        let gap = search
            .second
            .map_or(f64::INFINITY, |next| next.score - first.score);
        // An accusative reading is more likely directly after a transitive infinitive.
        if tags & (GENITIVE | ACCUSATIVE | VERB | INFINITIVE) == GENITIVE
            && self.tags(left) & (INFINITIVE | TRANSITIVE) == INFINITIVE | TRANSITIVE
            && target & ACCUSATIVE != 0
            && gap > 0.0
        {
            return Some(word);
        }
        if tags & (VERB | INFINITIVE) == 0 {
            return (same_start && n >= 7 && first.rank <= 50000 && gap >= 0.4).then_some(word);
        }
        if left.is_empty()
            || !same_start
            || tags & target & (VERB | INFINITIVE) == 0
            || !key.chars().rev().take(2).eq(word.chars().rev().take(2))
        {
            return None;
        }
        self.verb_override(key, left, first, gap)
    }

    fn verb_override<'a>(
        &self,
        key: &str,
        left: &str,
        first: Candidate<'a>,
        gap: f64,
    ) -> Option<&'a str> {
        let word = first.word;
        let tags = self.tags(key);
        let target = self.tags(word);
        let prev = self.tags(left);
        let n = key.chars().count();
        if tags & INFINITIVE != 0 {
            let phase = matches!(
                left,
                "начал"
                    | "начала"
                    | "начали"
                    | "начинает"
                    | "продолжал"
                    | "продолжает"
                    | "перестал"
                    | "перестала"
                    | "стал"
                    | "стала"
                    | "стали"
            );
            if (phase || future_auxiliary(left))
                && gap >= 0.4
                && tags & IMPERFECTIVE == 0
                && target & IMPERFECTIVE != 0
            {
                return Some(word);
            }
            return (n >= 7
                && tags & RANKED == 0
                && key.chars().rev().nth(2) == word.chars().rev().nth(2)
                && tags & (IMPERFECTIVE | TRANSITIVE) == target & (IMPERFECTIVE | TRANSITIVE)
                && gap >= 0.4
                && first.rank <= 50000
                && (modal(left)
                    || matches!(left, "меня" | "тебя" | "его" | "ее" | "нас" | "вас" | "их")))
            .then_some(word);
        }
        if tags & IMPERFECTIVE == 0 && target & IMPERFECTIVE != 0 {
            let same_ending = ["ет", "ит", "ла", "ло", "л"]
                .iter()
                .any(|suffix| key.ends_with(suffix) && word.ends_with(suffix));
            return (prev & INANIMATE_SUBJECT != 0
                && measurement(left)
                && same_ending
                && gap >= 0.4)
                .then_some(word);
        }
        if tags & (TRANSITIVE | IMPERFECTIVE) == TRANSITIVE
            && target & TRANSITIVE == 0
            && key.chars().rev().nth(2) == word.chars().rev().nth(2)
            && left == "не"
        {
            return Some(word);
        }
        let plural_past = matches!(left, "мы" | "вы" | "они" | "все" | "всех")
            && key.ends_with("ли")
            && word.ends_with("ли")
            && tags & RANKED == 0;
        let adverb = tags & (WIKTIONARY | RANKED) == 0
            && prev & ADVERB != 0
            && !matches!(left, "что" | "как" | "когда" | "где");
        (n >= 7
            && (plural_past && gap >= 0.3 || adverb && gap >= 0.4)
            && first.rank <= 50000
            && tags & TRANSITIVE == target & TRANSITIVE)
            .then_some(word)
    }

    fn reflexive(&self, key: &str, left: &str) -> Option<String> {
        if (modal(left) && left != "может" || future_auxiliary(left))
            && let Some(stem) = key.strip_suffix("тся")
        {
            let alt = format!("{stem}ться");
            let tags = self.tags(&alt);
            if tags & (INFINITIVE | HUNSPELL_LEMMA) == INFINITIVE | HUNSPELL_LEMMA
                && (!future_auxiliary(left) || tags & IMPERFECTIVE != 0)
            {
                return Some(alt);
            }
        }
        None
    }

    fn inflection_hint(key: &str, left: &str) -> u64 {
        if key.ends_with("ть") && !matches!(left, "он" | "она" | "оно" | "это") {
            INFINITIVE
        } else if matches!(
            left,
            "много"
                | "мало"
                | "немного"
                | "несколько"
                | "сколько"
                | "столько"
                | "пять"
                | "шесть"
                | "семь"
                | "восемь"
                | "девять"
                | "десять"
                | "одиннадцать"
                | "двенадцать"
                | "тринадцать"
                | "четырнадцать"
                | "пятнадцать"
                | "шестнадцать"
                | "семнадцать"
                | "восемнадцать"
                | "девятнадцать"
                | "двадцать"
                | "тридцать"
                | "сорок"
                | "пятьдесят"
                | "шестьдесят"
                | "семьдесят"
                | "восемьдесят"
                | "девяносто"
                | "сто"
        ) {
            GENITIVE
        } else if (left.ends_with("ому") || left.ends_with("ему"))
            && !matches!(left, "потому" | "почему" | "поэтому")
        {
            DATIVE
        } else {
            0
        }
    }

    fn russian_spelling(&self, orig: &str, key: &str, left: &str) -> Option<String> {
        if matches!(left, "он" | "она" | "оно" | "они")
            && let Some(stem) = orig.strip_suffix("ться")
        {
            let word = format!("{stem}тся");
            let tags = self.tags(&norm(&word));
            if tags & (VERB | HUNSPELL_LEMMA) == VERB | HUNSPELL_LEMMA {
                return Some(word);
            }
        }
        let confirmed = |s: &str| {
            let tags = self.tags(s);
            tags & FORMS != 0 && tags & (HUNSPELL_LEMMA | FREQUENT | RANKED) != 0
        };
        // Only repair a single pattern, and require an attested result.
        for (from, to) in [
            ("щ", "сч"),
            ("сч", "щ"),
            ("жы", "жи"),
            ("шы", "ши"),
            ("чя", "ча"),
            ("щя", "ща"),
            ("чю", "чу"),
            ("щю", "щу"),
            ("ее", "ейе"),
            ("ои", "ойи"),
            ("ешся", "ешься"),
            ("ёшся", "ёшься"),
            ("ишся", "ишься"),
        ] {
            if orig.contains(from) {
                let word = orig.replacen(from, to, 1);
                if confirmed(&norm(&word)) {
                    return Some(word);
                }
            }
        }
        if let Some((prefix, rest)) = orig.split_once('ь')
            && rest.starts_with(['е', 'ё', 'я', 'ю'])
            && matches!(
                prefix,
                "с" | "об" | "раз" | "под" | "от" | "пред" | "в" | "из" | "без" | "над"
            )
        {
            let word = format!("{prefix}ъ{rest}");
            if confirmed(&norm(&word)) {
                return Some(word);
            }
        }
        self.repeated_letters(key)
    }

    fn repeated_letters(&self, key: &str) -> Option<String> {
        let mut chars = key.chars().peekable();
        let mut single = String::new();
        let mut double = String::new();
        let mut mixed = String::new();
        while let Some(ch) = chars.next() {
            let mut run = 1;
            while chars.next_if_eq(&ch).is_some() {
                run += 1;
            }
            single.push(ch);
            double.push(ch);
            mixed.push(ch);
            if run >= 2 {
                double.push(ch);
                if run == 2 || !"аеёиоуыэюя".contains(ch) {
                    mixed.push(ch);
                }
                if run == 2 {
                    single.push(ch);
                }
            }
        }
        if double == key {
            return None;
        }
        [double, mixed, single].into_iter().find(|word| {
            let tags = self.tags(word);
            word.chars().count() >= 3
                && tags & FORMS != 0
                && (tags & HUNSPELL_LEMMA != 0 || self.rank(word) <= 50000)
        })
    }

    fn missing_consonant(&self, key: &str) -> Option<String> {
        let mut result = None;
        for (index, ch) in key.char_indices().skip(1) {
            if !"бвгджзклмнпрстфхцчшщ".contains(ch) || key[..index].ends_with(ch)
            {
                continue;
            }
            let mut word = key.to_owned();
            word.insert(index, ch);
            let tags = self.tags(&word);
            if tags & FORMS != 0 && tags & (FREQUENT | RANKED | HUNSPELL_LEMMA) != 0 {
                if result.is_some() {
                    return None;
                }
                result = Some(word);
            }
        }
        result
    }
    fn stray_key(&self, key: &str) -> Option<String> {
        let mut found = None;
        let rare_term = russian(key) && key.chars().count() >= 9;
        let mut prev = None;
        for (offset, ch) in key.char_indices() {
            let repeated = prev == Some(ch);
            prev = Some(ch);
            let common = repeated || key[offset..].starts_with("ьы");
            let internal = rare_term && offset > 0 && offset + ch.len_utf8() < key.len();
            if !common && !internal {
                continue;
            }
            let mut word = key.to_owned();
            word.remove(offset);
            let tags = self.recognition.get(&word).unwrap_or_default();
            let plural = word.is_ascii()
                && word.ends_with("ers")
                && word
                    .strip_suffix('s')
                    .and_then(|singular| self.recognition.get(singular))
                    .is_some_and(|t| t & FORMS != 0);
            // A rare term without inflection data needs independent lexical evidence.
            let attested = internal
                && tags & (RANKED | WIKTIONARY | WIKIPEDIA | NAME | NONSTANDARD)
                    == RANKED | WIKTIONARY | WIKIPEDIA;
            if (attested
                || common
                    && (tags & FORMS != 0 && tags & (RANKED | FREQUENT | HUNSPELL_LEMMA) != 0
                        || plural))
                && found.as_ref() != Some(&word)
            {
                if found.is_some() {
                    return None;
                }
                found = Some(word);
            }
        }
        found
    }
    // A duplicated consonant can displace a nearby key in a long word.
    // Require a unique spelling attested by both title indexes.
    fn displaced_key(&self, key: &str) -> Option<String> {
        let mut best = None;
        let mut chars: Vec<_> = key.chars().collect();
        let index = chars.windows(2).position(|pair| pair[0] == pair[1])? + 1;
        if chars[index..].windows(2).any(|pair| pair[0] == pair[1]) {
            return None;
        }
        chars.remove(index);
        let mut word: String = chars.iter().collect();
        let sources = WIKIPEDIA | WIKTIONARY;
        for pos in index.saturating_sub(2).max(1)..=(index + 2).min(chars.len() - 1) {
            let offset = word.char_indices().nth(pos)?.0;
            for letter in "бвгджзйклмнпрстфхцчшщ".chars() {
                word.insert(offset, letter);
                let tags = self.recognition.get(&word).unwrap_or_default();
                if tags & (sources | NAME | NONSTANDARD) == sources && best.as_ref() != Some(&word)
                {
                    if best.is_some() {
                        return None;
                    }
                    best = Some(word.clone());
                }
                word.remove(offset);
            }
        }
        best
    }
    fn layout_target(&self, key: &str) -> bool {
        if self.lex.contains_key(key) || self.keep.contains(key) {
            return true;
        }
        let tags = self.recognition.get(key).unwrap_or_default();
        // Exact layout conversion preserves the spelling of the physical keys.
        tags & (FREQUENT | RANKED) != 0
            && (tags & (FORMS | NAME | WIKTIONARY | NONSTANDARD) != 0
                || tags & WIKIPEDIA != 0 && key.chars().count() >= 4)
    }
    fn accepts_layout(&self, raw: &str, key: &str, alt: &str, n: usize) -> bool {
        if self.lex.contains_key(alt) || self.keep.contains(alt) {
            return true;
        }
        if n < 3 || !self.layout_target(alt) {
            return false;
        }
        if n == 3 {
            let tags = self.recognition.get(alt).unwrap_or_default();
            return raw.chars().all(char::is_lowercase)
                && tags & FREQUENT != 0
                && tags & WIKTIONARY != 0
                && !self.recognition.contains_key(key);
        }
        !self.recognized(key, raw.starts_with(char::is_uppercase))
    }
    fn rank(&self, k: &str) -> u32 {
        self.lex
            .get(k)
            .map(|v| (v >> 32) as u32)
            .unwrap_or(u32::MAX)
    }
    fn proper<'a>(&'a self, k: &'a str) -> &'a str {
        if k == "i" {
            return "I";
        }
        let off = self.lex.get(k).unwrap_or(0) as u32 as usize;
        if off == 0
            || self
                .forms
                .get(off - 1..)
                .and_then(|s| s.lines().next())
                .is_some_and(|v| v.chars().all(char::is_lowercase))
        {
            k
        } else {
            self.forms
                .get(off - 1..)
                .and_then(|s| s.lines().next())
                .unwrap_or(k)
        }
    }
    fn best(&self, k: &str) -> Option<(f64, &str)> {
        self.search(k, false).winner()
    }
    fn search(&self, k: &str, capitalized: bool) -> Search<'_> {
        self.search_in_context(k, capitalized, "")
    }
    fn search_in_context(&self, k: &str, capitalized: bool, left: &str) -> Search<'_> {
        let expected = if left.is_empty() || capitalized || !russian(k) {
            0
        } else {
            Self::inflection_hint(k, left)
        };
        let n = k.chars().count();
        let deep = self.deep && n >= 8;
        let threshold = match n {
            0..=5 => 1.5,
            6..=7 => 1.7,
            8..=11 if deep => 2.45,
            _ if deep => 3.25,
            _ => 1.9,
        };
        let mut result = Search::default();
        if !(3..=20).contains(&n) || !k.chars().all(char::is_alphabetic) {
            result.rejection = Some("unsupported token");
            return result;
        }
        let query = Query::new(k);
        let ru = russian(k);
        let mut matching: Option<Candidate<'_>> = None;
        let (ids, keys) = self.index.lookup(k);
        for id in ids {
            let Some(&end) = self.offsets.get(id + 1) else {
                continue;
            };
            let w = &self.words[self.offsets[id]..end - 1];
            if w.chars().count().abs_diff(n) > 2 || russian(w) != ru {
                continue;
            }
            let cost = query.bounded_distance(w, if deep { 6 } else { 3 });
            if cost > if deep { 3.0 } else { 1.9 } || !Index::matches(&keys, w) {
                continue;
            }
            let rank = self.rank(w);
            if rank == u32::MAX {
                continue;
            }
            let r = (rank as f64).log10();
            let rare = 0.3 * (r - 4.3).max(0.);
            let swap_bonus = if n >= 6 && cost == 0.6 {
                rare.min(0.25)
            } else {
                0.
            };
            let score = cost - swap_bonus + 0.12 * r + rare + 0.4 * (r - 4.7).max(0.);
            let candidate = Candidate {
                word: w,
                rank,
                cost,
                score,
            };
            if expected != 0
                && cost <= 1.0
                && score <= threshold
                && matching.is_none_or(|other| score < other.score)
                && self.tags(w) & (expected | HUNSPELL_LEMMA) == expected | HUNSPELL_LEMMA
            {
                matching = Some(candidate);
            }
            if result.first.is_none_or(|first| score < first.score) {
                result.second = result.first;
                result.first = Some(candidate);
            } else if result.second.is_none_or(|second| score < second.score) {
                result.second = Some(candidate);
            }
        }
        if let (Some(top), Some(other)) = (result.first, matching)
            && other.score - top.score <= 0.4
            && self.tags(top.word) & expected == 0
            && (expected != INFINITIVE
                || future_auxiliary(left)
                || modal(left)
                || k.strip_suffix('ь') == Some(top.word))
        {
            result.second = result.first;
            result.first = Some(other);
        }
        let short_cost = if n == 3
            && expected == GENITIVE
            && result
                .first
                .is_some_and(|c| self.tags(c.word) & GENITIVE != 0)
        {
            0.75
        } else {
            0.6
        };
        result.rejection = match result.first {
            None => Some("no candidate within edit budget"),
            Some(c) if c.score > threshold => Some("score exceeds threshold"),
            Some(c) if n == 3 && (c.cost > short_cost || c.rank > if ru { 5000 } else { 300 }) => {
                Some("three-letter protection")
            }
            Some(c) if n == 4 && (c.cost > 1.0 || c.rank > 10000) => Some("four-letter protection"),
            Some(c) if capitalized && c.rank > 10000 => Some("possible proper name"),
            Some(c)
                if c.score > 1.9
                    && result.second.is_some_and(|next| next.score - c.score < 0.4) =>
            {
                Some("ambiguous deep correction")
            }
            _ => None,
        };
        result
    }
    fn alternate(&self, alt: &str, capitalized: bool) -> Search<'_> {
        let mut search = self.search(alt, capitalized);
        if let Some(c) = search.first
            && search.rejection.is_none()
            && (c.score > 1.3 || c.word.chars().count() < 4)
        {
            search.rejection = Some("uncertain layout and typo");
        }
        search
    }
    fn bias(k: &str, ctx: Option<Layout>) -> f64 {
        match ctx {
            None => 0.1,
            Some(lang) if (lang == Layout::Ru) == russian(k) => 0.3,
            Some(_) => -0.3,
        }
    }
    fn allow_alt_search(&self, orig: &str, k: &str, alt: &str) -> bool {
        let mixed =
            orig.chars().skip(1).any(char::is_uppercase) && orig.chars().any(char::is_lowercase);
        self.settings.auto_switch_layout
            && (!mixed || k.chars().next() == k.chars().nth(1))
            && alt.chars().all(char::is_alphabetic)
    }
    fn word(&self, raw: &str, ctx: Option<Layout>) -> Decision {
        self.scoped_word(raw, ctx, None, "")
    }
    pub fn decide_context(&self, app: &str, input: &EditContext) -> Decision {
        self.decide_context_with_caps(app, input, false)
    }
    pub fn decide_context_with_caps(
        &self,
        app: &str,
        input: &EditContext,
        caps_lock: bool,
    ) -> Decision {
        let mut evidence = Search::default();
        let mut d = self.edit_word(app, input, &mut evidence);
        if d.action == Action::Switch {
            self.finish_switch(app, input, caps_lock, &mut d);
        }
        #[cfg(switcher_model)]
        let mut d = ranker::refine(self, app, input, caps_lock, d, evidence);
        let raw = input.word.trim_end_matches(['.', ',', '!', '?']);
        let key = norm(raw);
        if self.settings.enabled
            && self.settings.capitalize_sentences
            && input.sentence_start
            && !self.personal.affects(&key)
            && !self.personal.scope(app).is_some_and(|r| r.affects(&key))
            && !self.keep.contains(&key)
            && !mixed_scripts(raw)
            && !matches!(d.action, Action::Pair | Action::SwitchPair)
            && (letters(raw) || matches!(d.action, Action::Switch | Action::FixAndSwitch))
            && !raw.chars().skip(1).any(char::is_uppercase)
            && d.text.starts_with(char::is_lowercase)
        {
            d.text = title(&d.text);
            if d.action == Action::Keep {
                d.action = Action::Case;
                d.reason = "sentence start";
            }
        }
        d
    }
    fn finish_switch(&self, app: &str, input: &EditContext, caps_lock: bool, d: &mut Decision) {
        let (left, right) = (input.left.as_str(), input.word.as_str());
        let stem = right
            .strip_suffix(['.', ',', '!', '?'])
            .filter(|_| d.text.ends_with(['.', ',', '!', '?']))
            .unwrap_or(right);
        if caps_lock || !self.settings.fix_case {
            let mut physical = flip_with_caps(stem, caps_lock);
            if contraction(d.text.trim_end_matches(['.', ',', '!', '?'])) {
                physical = physical.replace('"', "'");
            }
            physical.push_str(&right[stem.len()..]);
            if norm(&physical) == norm(&d.text) {
                d.text = physical;
            }
        }
        if left.chars().count() == 1 && stem.chars().count() >= 3 && russian(left) == russian(stem)
        {
            let first = flip(left);
            let scoped = self.personal.scope(app);
            let protected = |s: &str| {
                let key = norm(s);
                self.keep.contains(&key)
                    || self.personal.affects(&key)
                    || scoped.is_some_and(|r| r.affects(&key))
            };
            if matches!(
                norm(&first).as_str(),
                "я" | "и" | "в" | "с" | "к" | "у" | "а" | "о" | "i" | "a"
            ) && !protected(left)
                && !protected(stem)
                && !protected(&first)
            {
                let first = if first == "i" { "I" } else { &first };
                d.action = Action::SwitchPair;
                d.text = format!("{first} {}", d.text);
                d.reason = "layout pair";
            }
        }
    }
    pub fn manual_layout(&self, word: &str) -> Option<String> {
        self.manual_layout_with_caps(word, false)
    }
    pub fn manual_layout_with_caps(&self, word: &str, caps_lock: bool) -> Option<String> {
        if word.is_empty() || word.chars().count() > 64 || mixed_scripts(word) {
            return None;
        }
        let mut stem = word.strip_suffix(['.', ',', '!', '?']).unwrap_or(word);
        if stem != word
            && word.ends_with(['.', ','])
            && layout_keys(word)
            && !self.lex.contains_key(norm(stem))
            && self.layout_target(&norm(&flip(word)))
        {
            stem = word;
        }
        let mut text = flip_with_caps(stem, caps_lock);
        if !letters(stem)
            && !contraction(stem)
            && !(layout_keys(stem) && self.layout_target(&norm(&text)))
        {
            return None;
        }
        if !caps_lock
            && stem.is_ascii()
            && stem.bytes().any(|b| b.is_ascii_uppercase())
            && !stem.bytes().any(|b| b.is_ascii_lowercase())
        {
            text = text.to_uppercase();
        }
        text.push_str(&word[stem.len()..]);
        EditContext::read(&format!("{text} "), false)?;
        Some(text)
    }
    fn punctuation_layout(&self, raw: &str, app: &str) -> Option<Decision> {
        if !self.settings.auto_switch_layout
            || raw.len() < self.settings.min_word_length
            || !layout_keys(raw)
            || raw.len() > 2 && !raw.bytes().any(|b| b.is_ascii_alphabetic())
        {
            return None;
        }
        let scoped = self.personal.scope(app);
        let protected = |key: &str| {
            self.keep.contains(key)
                || self.personal.affects(key)
                || scoped.is_some_and(|r| r.affects(key))
                || self.rules.contains_key(key)
        };
        if contraction(raw)
            || raw.starts_with('<') && raw.ends_with('>')
            || raw.starts_with('{') && raw.ends_with('}')
            || raw.starts_with('"') && raw.ends_with('"')
        {
            return None;
        }
        let key = norm(raw);
        let bare = key.strip_suffix(['.', ',']).unwrap_or(&key);
        if protected(&key) || protected(bare) || self.lex.contains_key(bare) {
            return None;
        }
        let physical = flip(raw);
        let translated = physical.to_lowercase();
        let alt = norm(&translated);
        if self.personal.affects(&alt) || scoped.is_some_and(|r| r.affects(&alt)) {
            return None;
        }
        let (action, word) = if self.layout_target(&alt) {
            let proper = self.proper(&alt);
            (
                Action::Switch,
                if translated.contains('ё') && proper == alt {
                    &translated
                } else {
                    proper
                },
            )
        } else {
            // A trailing separator, filename or contraction is not evidence of a typo.
            if !self.settings.auto_fix_spelling
                || raw.len() < self.settings.min_spell_fix_length
                || !raw.starts_with([';', '[', ']', '\'', '`'])
                || !letters(&raw[1..])
            {
                return None;
            }
            let (_, word) = self.alternate(&alt, false).winner()?;
            (Action::FixAndSwitch, self.proper(word))
        };
        if self.personal.blocked(&alt, word) || scoped.is_some_and(|r| r.blocked(&alt, word)) {
            return None;
        }
        Some(Decision {
            action,
            text: if !raw.chars().any(char::is_uppercase) || raw.chars().any(char::is_lowercase) {
                recase(&physical, word)
            } else {
                recase(raw, word)
            },
            reason: "layout keys",
        })
    }
    fn edit_word<'a>(
        &'a self,
        app: &str,
        input: &EditContext,
        evidence: &mut Search<'a>,
    ) -> Decision {
        let (left, right) = (input.left.as_str(), input.word.as_str());
        if !self.settings.enabled {
            return Decision::keep(right, "disabled");
        }
        let scoped = self.personal.scope(app);
        let custom = |s: &str| {
            let key = norm(s);
            self.personal.affects(&key) || scoped.is_some_and(|r| r.affects(&key))
        };
        if let Some((a, b)) = sentence_join(right) {
            if self.settings.fix_spaces
                && !mixed_scripts(right)
                && !custom(a)
                && !custom(b)
                && !custom(right)
                && !self.keep.contains(&norm(a))
                && !self.keep.contains(&norm(b))
                && self.rank(&norm(a)) <= 20000
                && self.rank(&norm(b)) <= 20000
                && a.chars().count() >= 2
                && b.chars().count() >= 2
            {
                let second = if self.settings.capitalize_sentences {
                    title(b)
                } else {
                    b.to_owned()
                };
                return Decision {
                    action: Action::Case,
                    text: format!("{} {second}", &right[..a.len() + 1]),
                    reason: "sentence spacing",
                };
            }
            return Decision::keep(right, "punctuation");
        }
        if left.eq_ignore_ascii_case("csv") && right.contains(',') {
            return Decision::keep(right, "delimited data");
        }
        if let Some(d) = self.punctuation_layout(right, app) {
            return d;
        }
        if right.ends_with("..") || right.ends_with(",,") {
            return Decision::keep(right, "repeated punctuation");
        }
        if let Some(stem) = right.strip_suffix(['.', ',', '!', '?'])
            && (letters(stem)
                || layout_keys(stem)
                    && (right.ends_with(['!', '?']) || !stem.ends_with(['.', ','])))
        {
            let plain = EditContext {
                sentence_start: false,
                history: input.history,
                left: left.to_owned(),
                word: stem.to_owned(),
            };
            let mut d = self.edit_word(app, &plain, evidence);
            d.text.push_str(&right[stem.len()..]);
            return d;
        }
        if let Some((a, b)) = right.split_once(',')
            && letters(a)
            && letters(b)
        {
            if !self.settings.fix_spaces || custom(a) || custom(b) {
                return Decision::keep(right, "punctuation");
            }
            return self.scoped_word(right, None, scoped, "");
        }
        if let Some(rest) = right.strip_prefix(',') {
            if self.settings.fix_spaces
                && letters(left)
                && letters(rest)
                && !custom(left)
                && !custom(rest)
                && self.lex.contains_key(norm(left))
                && self.lex.contains_key(norm(rest))
            {
                return Decision {
                    action: Action::Pair,
                    text: format!("{left}, {rest}"),
                    reason: "space after comma",
                };
            }
            return Decision::keep(right, "punctuation");
        }
        if hyphenated(right) && self.rules.contains_key(&norm(right)) {
            return self.scoped_word(right, None, scoped, "");
        }
        if !letters(right) {
            return Decision::keep(right, "unsupported edit");
        }
        if !left.is_empty()
            && !custom(left)
            && !custom(right)
            && let Some(text) = self.repair_pair(left, right)
        {
            let pair = norm(&format!("{left} {right}"));
            if self.personal.blocked(&pair, &text)
                || scoped.is_some_and(|r| r.blocked(&pair, &text))
            {
                return Decision::keep(right, "blocked pair");
            }
            if !self.settings.fix_spaces {
                return Decision::keep(right, "pair correction disabled");
            }
            return Decision {
                action: Action::Pair,
                text,
                reason: "space between words",
            };
        }
        let d = self.scoped_with_search(right, None, scoped, left, Some(evidence));
        if d.action == Action::Switch
            && letters(left)
            && right.chars().count() >= 4
            && russian(left) == russian(right)
            && (self.lex.contains_key(norm(left)) || left.chars().count() == 1)
            && self.recognized(&norm(right), right.starts_with(char::is_uppercase))
        {
            return Decision::keep(right, "recognized in context");
        }
        if self.settings.fix_case
            && d.action == Action::Keep
            && d.reason == "known word"
            && matches!(
                norm(left).as_str(),
                "dr." | "mr." | "mrs." | "ms." | "prof."
            )
            && right.bytes().all(|b| b.is_ascii_lowercase())
            && self
                .recognition
                .get(right)
                .is_some_and(|tags| tags & NAME != 0)
            && !custom(right)
            && !custom(left)
        {
            return Decision {
                action: Action::Case,
                text: title(right),
                reason: "surname after title",
            };
        }
        d
    }
    pub fn decide_edit(&self, app: &str, raw: &str) -> Decision {
        if !self.settings.enabled || !raw.chars().all(char::is_alphabetic) {
            return Decision::keep(raw, "disabled or invalid edit");
        }
        self.scoped_word(raw, None, self.personal.scope(app), "")
    }
    fn scoped_word(
        &self,
        raw: &str,
        ctx: Option<Layout>,
        local: Option<&crate::rules::Rules>,
        left: &str,
    ) -> Decision {
        self.scoped_with_search(raw, ctx, local, left, None)
    }
    fn scoped_with_search<'a>(
        &'a self,
        raw: &str,
        ctx: Option<Layout>,
        local: Option<&crate::rules::Rules>,
        left: &str,
        evidence: Option<&mut Search<'a>>,
    ) -> Decision {
        if raw.len() > 256 {
            return Decision::keep(raw, "long token");
        }
        let orig = raw.trim_end_matches(['!', '?', ':', ',', '.']);
        let key = norm(orig);
        if self.personal.keep.contains(&key) || local.is_some_and(|r| r.keep.contains(&key)) {
            return Decision::keep(raw, "personal exception");
        }
        let result = if let Some(text) = local
            .and_then(|r| r.replace.get(&key))
            .or_else(|| self.personal.replace.get(&key))
        {
            Decision {
                action: Action::Fix,
                text: recase(orig, text) + &raw[orig.len()..],
                reason: "personal rule",
            }
        } else {
            if mixed_scripts(orig) {
                return Decision::keep(raw, "mixed or unsupported alphabet");
            }
            let previous = if letters(left) && russian(left) && !mixed_scripts(left) {
                let word = norm(left);
                if self.keep.contains(&word)
                    || self.personal.affects(&word)
                    || local.is_some_and(|rules| rules.affects(&word))
                {
                    String::new()
                } else {
                    word
                }
            } else {
                String::new()
            };
            let mut d = self.standard_word(raw, ctx, &previous, evidence);
            if self.settings.ai_context
                && previous == "для"
                && matches!(
                    d.reason,
                    "known word" | "distance" | "stray key" | "spelling pattern"
                )
                && orig.chars().all(char::is_lowercase)
                && let Some(stem) = d.text.strip_suffix("ние")
                && self.tags(&d.text) & (ACCUSATIVE | HUNSPELL_LEMMA | GENITIVE)
                    == ACCUSATIVE | HUNSPELL_LEMMA
            {
                let genitive = format!("{stem}ния");
                if self.tags(&genitive) & (GENITIVE | FORMS | NONSTANDARD) == GENITIVE | FORMS {
                    d = Decision {
                        action: Action::Fix,
                        text: genitive,
                        reason: "governed genitive",
                    };
                }
            }
            d
        };
        let enabled = match result.action {
            Action::Switch => {
                self.settings.auto_switch_layout
                    && key.chars().count() >= self.settings.min_word_length
            }
            Action::Fix | Action::FixAndSwitch => {
                self.settings.auto_fix_spelling
                    && (result.action != Action::FixAndSwitch || self.settings.auto_switch_layout)
                    && (result.reason.ends_with("rule")
                        || key.chars().count() >= self.settings.min_spell_fix_length)
            }
            Action::Case if result.reason == "punctuation" => self.settings.fix_spaces,
            Action::Case => self.settings.fix_case,
            _ => true,
        };
        if !enabled {
            return Decision::keep(raw, "settings");
        }
        let target = result.text.trim_end_matches(['!', '?', ':', ',', '.']);
        let blocked = |k: &str| {
            self.personal.blocked(k, target) || local.is_some_and(|r| r.blocked(k, target))
        };
        if result.action == Action::Switch
            && contraction(target)
            && (self.personal.affects(&norm(target))
                || local.is_some_and(|r| r.affects(&norm(target))))
        {
            return Decision::keep(raw, "protected contraction");
        }
        if blocked(&key) || (result.action == Action::FixAndSwitch && blocked(&flip(&key))) {
            return Decision::keep(raw, "blocked pair");
        }
        result
    }
    fn standard_word<'a>(
        &'a self,
        raw: &str,
        ctx: Option<Layout>,
        left: &str,
        evidence: Option<&mut Search<'a>>,
    ) -> Decision {
        if raw.len() > 256 {
            return Decision::keep(raw, "long token");
        }
        if let Some(inner) = raw.strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
            let mut d = self.word(inner, ctx);
            d.text = format!("({})", d.text);
            return d;
        }
        if let Some((l, r)) = raw.split_once(',')
            && !l.is_empty()
            && !r.is_empty()
            && self.lex.contains_key(norm(l))
            && self.lex.contains_key(norm(r))
        {
            return Decision {
                action: Action::Case,
                text: format!("{l}, {r}"),
                reason: "punctuation",
            };
        }
        if self.settings.fix_spaces
            && let Some((l, r)) = raw.split_once('?')
            && !l.is_empty()
            && !r.is_empty()
            && self.lex.contains_key(flip(&norm(l)))
            && self.lex.contains_key(flip(&norm(r)))
        {
            return Decision {
                action: Action::Switch,
                text: format!("{}, {}", flip(&norm(l)), flip(&norm(r))),
                reason: "layout punctuation",
            };
        }
        if let Some((l, r)) = raw.split_once('-')
            && !l.is_empty()
            && !r.is_empty()
            && self.proper(l) != l
            && self.proper(r) != r
        {
            return Decision {
                action: Action::Case,
                text: format!("{}-{}", self.proper(l), self.proper(r)),
                reason: "compound case",
            };
        }
        if let Some(rest) = raw.strip_prefix([',', '?'])
            && !rest.is_empty()
        {
            let sub = self.word(rest, ctx);
            if sub.action == Action::Switch
                || raw.starts_with(',') && self.lex.contains_key(norm(rest))
            {
                return Decision {
                    action: sub.action,
                    text: format!(",{}", sub.text),
                    reason: "leading punctuation",
                };
            }
        }
        let orig = raw.trim_end_matches(['!', '?', ':', ',', '.']);
        let tail = &raw[orig.len()..];
        let k = norm(orig);
        let n = k.chars().count();
        let changed = |action, word: &str, reason| Decision {
            action,
            text: (if orig.starts_with(char::is_lowercase)
                && orig.chars().skip(1).all(char::is_uppercase)
                && n > 2
            {
                title(word)
            } else {
                recase(orig, word)
            }) + if action == Action::Switch && tail == "?" {
                ","
            } else {
                tail
            },
            reason,
        };
        if k.is_empty() || n > 20 || k.chars().any(|c| c.is_numeric() || "/\\_@".contains(c)) {
            return Decision::keep(raw, "protected");
        }
        if self.keep.contains(&k) {
            return Decision::keep(raw, "whitelist");
        }
        if orig.starts_with(char::is_lowercase)
            && orig.chars().skip(1).any(char::is_uppercase)
            && orig.chars().skip(1).any(char::is_lowercase)
        {
            return Decision::keep(raw, "mixed case identifier");
        }
        if let Some(v) = self.rules.get(&k) {
            if orig.starts_with(char::is_uppercase)
                && v.contains(' ')
                && self
                    .recognition
                    .get(&k)
                    .is_some_and(|tags| tags & WIKIPEDIA != 0)
            {
                return Decision::keep(raw, "possible title");
            }
            return changed(Action::Fix, v, "rule");
        }
        let mixed =
            orig.chars().skip(1).any(char::is_uppercase) && orig.chars().any(char::is_lowercase);
        if mixed
            && (orig.chars().nth(1).is_some_and(char::is_uppercase) && n <= 3
                || orig.chars().nth(1).is_some_and(char::is_uppercase)
                    && orig.starts_with(char::is_uppercase)
                    && !self.lex.contains_key(&k)
                    && !self.lex.contains_key(flip(&k))
                    && k.chars().next() != k.chars().nth(1)
                    && self.best(&k).is_none_or(|(_, w)| {
                        !k.chars().take(2).eq(w.chars().take(2)) || Query::new(&k).distance(w) > 0.7
                    }))
        {
            return Decision::keep(raw, "acronym");
        }
        if mixed
            && !orig.chars().skip(2).all(char::is_lowercase)
            && !(orig.starts_with(char::is_lowercase)
                && orig.chars().skip(1).all(char::is_uppercase))
        {
            return Decision::keep(raw, "mixed");
        }
        let alt = flip(&k);
        let ar = self.rank(&alt);
        let known = self.lex.contains_key(&k) || self.keep.contains(&k);
        let other = if russian(&k) { Layout::En } else { Layout::Ru };
        if n == 2 && orig.bytes().all(|b| b.is_ascii_uppercase()) && !known {
            return Decision::keep(raw, "acronym");
        }
        if self.settings.auto_switch_layout
            && !known
            && other == Layout::En
            && n >= self.settings.min_word_length
            && contraction(&alt)
            && (self.lex.contains_key(&alt)
                || matches!(
                    alt.as_str(),
                    "it's"
                        | "she's"
                        | "he's"
                        | "that's"
                        | "what's"
                        | "there's"
                        | "here's"
                        | "where's"
                        | "who's"
                        | "how's"
                        | "let's"
                ))
        {
            return changed(Action::Switch, self.proper(&alt), "contraction");
        }
        let typed_rank = self.rank(&k);
        let prefers = match ctx {
            Some(lang) => lang == other,
            None => ar <= 300 && typed_rank > 3000 && typed_rank >= 20 * ar,
        };
        if self.settings.auto_switch_layout
            && n >= self.settings.min_word_length
            && other == Layout::En
            && !known
            && alt.ends_with('n')
            && n >= 3
            && self.lex.contains_key(format!("{alt}'t"))
        {
            return changed(Action::Switch, &alt, "contraction stem");
        }
        if self.settings.auto_switch_layout
            && n >= self.settings.min_word_length
            && (other != Layout::En || n >= 3)
            && (!known || prefers)
            && self.accepts_layout(orig, &k, &alt, n)
        {
            if n == 3
                && !left.is_empty()
                && other == Layout::En
                && !known
                && ar > 300
                && self.settings.auto_fix_spelling
                && n >= self.settings.min_spell_fix_length
                && orig.chars().all(char::is_lowercase)
                && !self.recognition.contains_key(&k)
                && let Some((_, word)) = self.best(&k)
                && self.rank(word) <= 100
                && Query::new(&k).distance(word) <= 0.5
            {
                return changed(Action::Fix, word, "short word in context");
            }
            return changed(Action::Switch, self.proper(&alt), "layout");
        }
        if self.settings.auto_fix_spelling
            && n >= self.settings.min_spell_fix_length
            && !left.is_empty()
            && orig.chars().all(char::is_lowercase)
            && k.ends_with("тся")
            && self.tags(&k) & VERB != 0
            && let Some(word) = self.reflexive(&k, left)
        {
            return changed(Action::Fix, &word, "governed infinitive");
        }
        if known || n < 3 {
            let proper = self.proper(&k);
            if mixed && known {
                return Decision {
                    action: Action::Case,
                    text: title(proper) + tail,
                    reason: "case",
                };
            }
            if proper != k && orig == k && (n != 2 || proper.chars().all(char::is_uppercase)) {
                return changed(Action::Case, proper, "dictionary case");
            }
            return Decision::keep(
                raw,
                if known && n >= 2 {
                    "known word"
                } else {
                    "short word"
                },
            );
        }
        if self.settings.auto_switch_layout
            && n < self.settings.min_word_length
            && self.layout_target(&alt)
        {
            return Decision::keep(raw, "below layout threshold");
        }
        if !self.settings.auto_fix_spelling || n < self.settings.min_spell_fix_length {
            return Decision::keep(raw, "settings");
        }
        let capitalized = orig.starts_with(char::is_uppercase);
        if self.recognized(&k, capitalized) {
            if orig.chars().all(char::is_lowercase)
                && let Some(word) = self.spelling_override(&k, left)
            {
                return changed(Action::Fix, word, "rare form");
            }
            return Decision::keep(raw, "recognized form");
        }
        if n >= 7
            && russian(&k)
            && let Some(last) = k.chars().next_back()
            && let Some(stem) = k.strip_suffix(last)
            && stem.ends_with(last)
            && self.keep.contains(stem)
            && self
                .recognition
                .get(stem)
                .is_some_and(|tags| tags & FORMS != 0 && tags & (FREQUENT | RANKED) != 0)
        {
            return changed(Action::Fix, stem, "repeated final key");
        }
        if russian(&k)
            && orig.chars().all(char::is_lowercase)
            && let Some(word) = self.russian_spelling(orig, &k, left)
        {
            return changed(Action::Fix, &word, "spelling pattern");
        }
        let possible_name = capitalized
            && self
                .recognition
                .get(&k)
                .is_none_or(|tags| tags & (NONSTANDARD | NAME | WIKIPEDIA) != NONSTANDARD);
        let search = self.search_in_context(&k, possible_name, left);
        let a = search.winner();
        if let Some(slot) = evidence {
            *slot = search;
        }
        let b = if n >= self.settings.min_word_length && self.allow_alt_search(orig, &k, &alt) {
            self.alternate(&alt, capitalized).winner()
        } else {
            None
        };
        if let Some((v, w)) = b
            && a.is_none_or(|(s, _)| v + Self::bias(&k, ctx) < s)
        {
            return changed(Action::FixAndSwitch, self.proper(w), "layout and distance");
        }
        if let Some((_, w)) = a {
            return changed(Action::Fix, self.proper(w), "distance");
        }
        if n >= 7 && orig.chars().all(char::is_lowercase) && !self.recognition.contains_key(&k) {
            if let Some(word) = self.stray_key(&k) {
                return changed(Action::Fix, &word, "stray key");
            }
            if (8..20).contains(&n)
                && russian(&k)
                && let Some(word) = self.missing_consonant(&k)
            {
                return changed(Action::Fix, &word, "missing doubled consonant");
            }
            if n >= 10
                && russian(&k)
                && let Some(word) = self.displaced_key(&k)
            {
                return changed(Action::Fix, &word, "displaced key");
            }
        }
        Decision::keep(raw, "no candidate")
    }
    pub fn decide_text(&self, raw: &str, ctx: Option<Layout>) -> Decision {
        if !self.settings.enabled {
            return Decision::keep(raw, "disabled or excluded");
        }
        if !raw.contains(' ') {
            return self.word(raw, ctx);
        }
        Decision {
            action: Action::Line,
            text: self.sequence(raw, ctx),
            reason: "sequence",
        }
    }
    fn repair_pair(&self, left: &str, right: &str) -> Option<String> {
        let b = right.trim_end_matches(['!', '?', ',', '.']);
        let tail = &right[b.len()..];
        if left.is_empty()
            || b.is_empty()
            || !left
                .chars()
                .skip(1)
                .chain(b.chars())
                .all(char::is_lowercase)
            || !left.starts_with(char::is_alphabetic)
            || (left.starts_with(char::is_uppercase) && left.chars().count() > 3)
            || mixed_scripts(left)
            || mixed_scripts(b)
            || russian(left) != russian(b)
        {
            return None;
        }
        let a = norm(left);
        let b = norm(b);
        let len = a.chars().count();
        let merged = format!("{a}{b}");
        if self.personal.affects(&a)
            || self.personal.affects(&b)
            || merged.chars().count() > 20
            || self.keep.contains(&a)
            || self.keep.contains(&b)
                && !(len >= 5
                    && b.chars().count() >= 4
                    && self.rank(&merged) <= 5000
                    && !self.lex.contains_key(&a)
                    && !self.recognized(&a, false))
        {
            return None;
        }
        let rare = self.rank(&a) > 20000 || self.rank(&b) > 20000;
        if !rare || (len == 1 && (self.rank(&b) < 10000 || a == "a" && self.lex.contains_key(&b))) {
            return None;
        }
        if a == "не" && self.tags(&b) & (VERB | INFINITIVE) != 0 {
            return None;
        }
        if self.lex.contains_key(&merged)
            && (self.rank(&merged) < 50000
                || !self.lex.contains_key(&a)
                || !self.lex.contains_key(&b))
        {
            return Some(recase(left, &merged) + tail);
        }
        if russian(&a)
            && (len == 1 || self.lex.contains_key(&a) || self.recognized(&a, false))
            && (self.lex.contains_key(&b)
                || self.recognized(&b, false)
                || self.tags(&b) & NONSTANDARD != 0
                || a.ends_with("ть") && b.chars().count() >= 5)
        {
            return None;
        }
        if self.rank(&a) <= 20000
            && b.chars().count() >= 4
            && (self.lex.contains_key(&b) || self.recognized(&b, false))
        {
            return None;
        }
        for cut in [len + 1, len.saturating_sub(1), len + 2, len + 3] {
            if cut > len + 1 && (self.lex.contains_key(&b) || self.recognized(&b, false) || len < 3)
            {
                continue;
            }
            if cut < 2 {
                continue;
            }
            let Some((offset, _)) = merged.char_indices().nth(cut) else {
                continue;
            };
            let (first, second) = merged.split_at(offset);
            if self.rank(first) > 10000 || second.chars().count() < 2 {
                continue;
            }
            if cut > len + 1
                && (self.rank(first) > 5000
                    || self.rank(second) > 10000
                    || second.chars().count() < 3)
            {
                continue;
            }
            if self.rank(second) < 20000 {
                return Some(format!("{} {second}{tail}", recase(left, first)));
            }
            if second.chars().count() >= 5
                && self.rank(&a) > 10000
                && self.settings.auto_fix_spelling
                && second.chars().count() >= self.settings.min_spell_fix_length
                && let Some((s, w)) = self.best(second)
                && s <= 1.65
                && self.rank(w) < 20000
            {
                return Some(format!("{} {w}{tail}", recase(left, first)));
            }
        }
        None
    }
    fn ends_sentence(text: &str) -> bool {
        sentence_boundary(text, false, false)
    }
    pub fn after_space(&self, left: &str, right: &str, ctx: Option<Layout>) -> Decision {
        if self.settings.enabled && self.settings.fix_spaces && !left.is_empty() {
            if let Some(text) = self.repair_pair(left, right) {
                return Decision {
                    action: Action::Pair,
                    text,
                    reason: "space between words",
                };
            }
            if right.chars().count() == 1
                && right.starts_with([',', '.', ':', '!', '?'])
                && !self.personal.affects(&norm(right))
            {
                return Decision {
                    action: Action::Pair,
                    text: format!("{left}{right}"),
                    reason: "space before punctuation",
                };
            }
        }
        let mut d = if self.settings.enabled && !right.contains(' ') {
            self.scoped_word(right, ctx, None, left)
        } else {
            self.decide_text(right, ctx)
        };
        if self.settings.enabled
            && self.settings.capitalize_sentences
            && !mixed_scripts(right)
            && Self::ends_sentence(left)
            && !self.personal.affects(&norm(right))
        {
            let upper = title(&d.text);
            if upper != d.text {
                d.text = upper;
                if d.action == Action::Keep {
                    d.action = Action::Fix;
                    d.reason = "sentence start"
                }
            }
        }
        d
    }
    fn sequence(&self, raw: &str, mut ctx: Option<Layout>) -> String {
        let words: Vec<_> = raw.split(' ').collect();
        let mut out = String::new();
        let mut sentence = false;
        let mut i = 0;
        while i < words.len() {
            let start = i;
            let w = words[i];
            let left = if i == 0 { "" } else { words[i - 1] };
            let mut d = self.scoped_word(w, ctx, None, left);
            if self.settings.fix_spaces
                && let Some(next) = words.get(i + 1)
                && let Some(pair) = self.repair_pair(w, next)
            {
                d.text = pair;
                i += 1;
            } else if !self.personal.affects(&norm(w))
                && w.chars().count() == 1
                && w.chars().all(char::is_lowercase)
            {
                let upcoming = words[i + 1..]
                    .iter()
                    .take(3)
                    .find(|s| s.chars().count() > 1);
                if let Some(next) = upcoming
                    && self.word(next, ctx).action == Action::Switch
                {
                    let alt = flip(w);
                    if "яивскуаоIia".contains(&alt) {
                        d.text = self.proper(&alt).into()
                    }
                }
            }
            if self.settings.fix_spaces
                && !out.is_empty()
                && (d.text.len() == 1 || d.text.starts_with(','))
                && d.text.starts_with([',', '.', ':', '!', '?'])
            {
                let mark = d.text.remove(0);
                out.push(mark);
                if d.text.is_empty() {
                    i += 1;
                    continue;
                }
            }
            if start > 0 {
                out.push(' ')
            }
            if sentence
                && !mixed_scripts(w)
                && self.settings.capitalize_sentences
                && !self.personal.affects(&norm(w))
            {
                out.push_str(&title(&d.text))
            } else {
                out.push_str(&d.text)
            }
            if let Some(lang) = d.language() {
                ctx = Some(lang)
            }
            sentence = Self::ends_sentence(&d.text);
            i += 1;
        }
        out
    }
}
