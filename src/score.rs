const RU: &str = "ёйцукенгшщзхъфывапролджэячсмитьбю";
const EN: &str = "`qwertyuiop[]asdfghjkl;'zxcvbnm,.";
const RU_SHIFT: &str = "ЁЙЦУКЕНГШЩЗХЪФЫВАПРОЛДЖЭЯЧСМИТЬБЮ";
const EN_SHIFT: &str = "~QWERTYUIOP{}ASDFGHJKL:\"ZXCVBNM<>";
pub fn russian(s: &str) -> bool {
    s.chars().any(|c| matches!(c, 'А'..='я' | 'ё' | 'Ё'))
}
pub fn flip(s: &str) -> String {
    flip_with_caps(s, false)
}
pub fn flip_with_caps(s: &str, caps_lock: bool) -> String {
    let (from, to, shifted_from, shifted_to) = if russian(s) {
        (RU, EN, RU_SHIFT, EN_SHIFT)
    } else {
        (EN, RU, EN_SHIFT, RU_SHIFT)
    };
    s.chars()
        .map(|c| {
            for ((key, shifted), (target, shifted_target)) in from
                .chars()
                .zip(shifted_from.chars())
                .zip(to.chars().zip(shifted_to.chars()))
            {
                if c == key || c == shifted {
                    // Caps Lock only affects the letter side of a punctuation key.
                    let invert = caps_lock && key.is_alphabetic() != target.is_alphabetic();
                    return if (c == shifted) ^ invert {
                        shifted_target
                    } else {
                        target
                    };
                }
            }
            c
        })
        .collect()
}
fn pos(c: char) -> Option<(i32, i32)> {
    let i = RU.chars().position(|x| x == c).or_else(|| EN.find(c))? as i32;
    Some(match i {
        0 => (-4, 0),
        1..13 => ((i - 1) * 4, 0),
        13..24 => ((i - 13) * 4 + 1, 1),
        _ => ((i - 24) * 4 + 3, 2),
    })
}
fn sub(a: char, b: char) -> u16 {
    if a == b {
        return 0;
    }
    if "ао еи иы еэ ея ое ую ая зс дт бп вф гк жш чш щш хг цс ьъ йи ae ei ai ou sz cs ck yi ao ui gj fv".split_whitespace().any(|p|p.contains(a)&&p.contains(b)){return 10}
    if let (Some((x, y)), Some((u, v))) = (pos(a), pos(b))
        && (y - v).abs() <= 1
        && (x - u).abs() <= 4
    {
        return 14;
    }
    20
}
fn cons(c: char) -> bool {
    "бвгджзйклмнпрстфхцчшщbcdfghjklmnpqrstvwxz".contains(c)
}
fn gap(w: &[char], i: usize, insert: bool) -> u16 {
    let c = w[i];
    let l = if i == 0 { '\0' } else { w[i - 1] };
    let r = w.get(i + 1).copied().unwrap_or_default();
    if c == l || c == r || "ьъ".contains(c) || insert && cons(c) && (cons(l) || cons(r)) {
        10
    } else if insert {
        15
    } else if cons(c) && cons(l) && cons(r) {
        14
    } else if i + 1 == w.len() {
        24
    } else {
        20
    }
}
pub struct Query {
    text: Vec<char>,
    costs: [[u16; 64]; 20],
    deletions: [u16; 20],
}
fn col(c: char) -> usize {
    match c {
        'a'..='z' => c as usize - 97,
        'а'..='я' => c as usize - 'а' as usize + 26,
        _ => 63,
    }
}
impl Query {
    pub fn new(w: &str) -> Self {
        let mut costs = [[20; 64]; 20];
        let text: Vec<_> = w.chars().take(20).collect();
        for (i, &c) in text.iter().enumerate() {
            for b in ('a'..='z').chain('а'..='я') {
                if c.is_ascii() == b.is_ascii() {
                    costs[i][col(b)] = sub(c, b)
                }
            }
        }
        let mut deletions = [0; 20];
        for (i, del) in deletions.iter_mut().enumerate().take(text.len()) {
            *del = gap(&text, i, false);
        }
        Self {
            text,
            costs,
            deletions,
        }
    }
    pub fn distance(&self, word: &str) -> f64 {
        self.bounded_distance(word, 40)
    }
    pub(crate) fn bounded_distance(&self, word: &str, gaps: usize) -> f64 {
        let a = &self.text;
        let mut buf = ['\0'; 20];
        let mut n = 0;
        for c in word.chars() {
            if n == 20 {
                return f64::INFINITY;
            }
            buf[n] = c;
            n += 1
        }
        let b = &buf[..n];
        // Every insertion or deletion costs at least 10. Keep only cells
        // reachable within the gap budget, including the path to the endpoint.
        let mut d = [[10000u16; 21]; 21];
        d[0][0] = 0;
        let below = (gaps + a.len()).saturating_sub(n) / 2;
        let above = (gaps + n).saturating_sub(a.len()) / 2;
        let mut columns = [0; 20];
        let mut ins = [0; 20];
        for j in 0..n {
            columns[j] = col(b[j]);
            ins[j] = gap(b, j, true);
            d[0][j + 1] = d[0][j] + ins[j]
        }
        for i in 0..a.len() {
            let del = self.deletions[i];
            d[i + 1][0] = d[i][0] + del;
            for j in i.saturating_sub(below)..n.min(i + above + 1) {
                let mut v = (d[i][j] + self.costs[i][columns[j]])
                    .min(d[i + 1][j] + ins[j])
                    .min(d[i][j + 1] + del);
                if i > 0 && j > 0 && a[i] == b[j - 1] && a[i - 1] == b[j] {
                    v = v.min(d[i - 1][j - 1] + 12)
                }
                if i > 0 && j > 0 {
                    v = v.min(
                        d[i - 1][j - 1]
                            + 12
                            + self.costs[i - 1][columns[j]]
                            + self.costs[i][columns[j - 1]],
                    );
                }
                if i >= 2
                    && j >= 2
                    && ((a[i - 2], a[i - 1], a[i]) == (b[j - 1], b[j], b[j - 2])
                        || (a[i - 2], a[i - 1], a[i]) == (b[j], b[j - 2], b[j - 1]))
                {
                    v = v.min(d[i - 2][j - 2] + 24);
                }
                d[i + 1][j + 1] = v;
            }
        }
        f64::from(d[a.len()][n]) / 20.
    }
}
