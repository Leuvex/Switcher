use super::{alphabet, network::DATA, norm};
use std::sync::LazyLock;

const SIZE: usize = 32768;
const DIM: usize = 32;
const HIDDEN: usize = 96;

static WORDS: LazyLock<fst::Map<&'static [u8]>> = LazyLock::new(|| {
    fst::Map::new(&include_bytes!(concat!(env!("OUT_DIR"), "/context.fst"))[..]).unwrap()
});
// Little-endian f32: input embeddings, candidate vectors with bias,
// then the bias and transposed weights for each of the two linear layers.
pub(super) const ENCODER_BYTES: usize = 8_606_208;

fn id(word: &str) -> Option<u16> {
    WORDS.get(word).map(|i| i as u16)
}

pub(in crate::engine) fn history(prefix: &str, left: &str, truncated: bool) -> [u16; 5] {
    let mut ids = [0; 5];
    let Some(mut earlier) = prefix
        .strip_suffix(' ')
        .and_then(|s| s.strip_suffix(left))
        .and_then(|s| s.strip_suffix(' '))
    else {
        return ids;
    };
    for slot in ids.iter_mut().rev() {
        let (rest, word) = match earlier.rsplit_once(' ') {
            Some(pair) => pair,
            None if !truncated => ("", earlier),
            None => break,
        };
        if word.len() > 128 || !alphabet(word) {
            break;
        }
        *slot = id(&norm(word)).unwrap_or(1);
        earlier = rest;
    }
    ids
}

fn row<const N: usize>(offset: usize) -> [f32; N] {
    let bytes = &DATA[offset * 4..(offset + N) * 4];
    std::array::from_fn(|i| f32::from_le_bytes(bytes[4 * i..4 * i + 4].try_into().unwrap()))
}

fn linear<const N: usize>(input: impl Iterator<Item = f32>, offset: usize) -> [f32; N] {
    let mut result = row::<N>(offset);
    for (i, x) in input.enumerate() {
        if x != 0. {
            let column = row::<N>(offset + (i + 1) * N);
            for (v, w) in result.iter_mut().zip(column) {
                *v += x * w;
            }
        }
    }
    result
}

fn encode(history: &[u16; 5], left: u16) -> [f32; DIM] {
    let tokens = history.iter().copied().chain([left]);
    let values = tokens.flat_map(|i| row::<DIM>(usize::from(i) * DIM));
    let start = SIZE * (2 * DIM + 1);
    let h = linear::<HIDDEN>(values, start);
    linear(h.into_iter().map(f32::tanh), start + (6 * DIM + 1) * HIDDEN)
}

pub(super) const EXTRA: usize = DIM + 1;
pub(super) type Interaction = [f32; EXTRA];

pub(super) fn interactions(
    words: &[String],
    left: &str,
    history: &[u16; 5],
) -> Option<Vec<Interaction>> {
    if history[4] < 2 || history.iter().any(|&i| usize::from(i) >= SIZE) {
        return None;
    }
    let previous = id(left)?;
    let mut known = Vec::new();
    let mut mean = [0.; EXTRA];
    for (j, w) in words.iter().enumerate().skip(1) {
        if let Some(i) = id(w) {
            let vector = row::<EXTRA>(SIZE * DIM + usize::from(i) * EXTRA);
            for (sum, x) in mean.iter_mut().zip(vector) {
                *sum += x;
            }
            known.push((j, vector));
        }
    }
    if known.len() < 2 {
        return None;
    }
    for x in &mut mean {
        *x /= known.len() as f32;
    }
    let ctx = encode(history, previous);
    let mut result = vec![[0.; EXTRA]; words.len()];
    for (j, vector) in known {
        for k in 0..DIM {
            result[j][k] = (vector[k] - mean[k]) * ctx[k];
        }
        result[j][DIM] = vector[DIM] - mean[DIM];
    }
    Some(result)
}
