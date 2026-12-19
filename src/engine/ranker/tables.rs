use std::sync::LazyLock;

type Table = fst::Map<&'static [u8]>;
static WORDS: LazyLock<Table> = LazyLock::new(|| {
    fst::Map::new(&include_bytes!(concat!(env!("OUT_DIR"), "/lexicon.fst"))[..]).unwrap()
});
static PAIRS: LazyLock<Table> = LazyLock::new(|| {
    fst::Map::new(&include_bytes!(concat!(env!("OUT_DIR"), "/pairs.fst"))[..]).unwrap()
});
static GRAMS: LazyLock<Table> = LazyLock::new(|| {
    fst::Map::new(&include_bytes!(concat!(env!("OUT_DIR"), "/grams.fst"))[..]).unwrap()
});

#[derive(Clone, Copy)]
pub(super) struct Word(u64);

impl Word {
    pub fn get(w: &str) -> Self {
        Self(
            super::compact::key(w, &mut [0; 48])
                .and_then(|k| WORDS.get(k))
                .unwrap_or(0),
        )
    }
    pub fn rank(self) -> u32 {
        (self.0 & 0xfffff) as u32
    }
    pub fn known(self) -> bool {
        self.0 & (1 << 20) != 0
    }
    pub fn count(self) -> u32 {
        ((self.0 >> 21) & 0x7ffff) as u32
    }
    pub fn strength(self) -> f64 {
        let r = self.rank();
        1. - f64::from(if r == 0 { 1000000 } else { r }).ln_1p() / 1000000f64.ln_1p()
    }
    pub fn yo(self, w: &str) -> Option<String> {
        let bits = self.0 >> 40;
        (bits != 0).then(|| {
            w.chars()
                .enumerate()
                .map(|(i, c)| {
                    if i < 24 && bits & (1 << i) != 0 {
                        'ё'
                    } else {
                        c
                    }
                })
                .collect()
        })
    }
}

pub(super) fn pair(w: &str) -> u32 {
    super::compact::key(w, &mut [0; 48])
        .and_then(|k| PAIRS.get(k))
        .unwrap_or(0) as u32
}

pub(super) fn letters(w: &str) -> (f64, f64, f64) {
    let text = format!("^{w}$");
    let offsets: Vec<_> = text
        .char_indices()
        .map(|(i, _)| i)
        .chain([text.len()])
        .collect();
    let (mut sum, mut weak, mut missing, mut total) = (0., f64::INFINITY, 0., 0.);
    for n in [2, 3] {
        for range in offsets.windows(n + 1) {
            let gram = &text[range[0]..range[n]];
            let value = (GRAMS.get(gram).unwrap_or(0) as f64).ln_1p() / 14.;
            sum += value;
            weak = weak.min(value);
            missing += f64::from(value == 0.);
            total += 1.;
        }
    }
    (sum / total, weak, missing / total)
}
