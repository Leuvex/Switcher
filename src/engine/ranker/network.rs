use super::context;
use std::sync::LazyLock;

const WIDTH: usize = 46;
pub(super) type Row = [f32; WIDTH];
const HIDDEN: usize = 256;
struct Network {
    threshold: f32,
    bias: [f32; HIDDEN],
    output: [f32; HIDDEN],
    columns: Vec<[f32; HIDDEN]>,
}

pub(super) static DATA: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/model.bin"));
static MODEL: LazyLock<Network> = LazyLock::new(|| {
    let bytes = &DATA[context::ENCODER_BYTES..];
    let mut values = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| f32::from_le_bytes(*p));
    let threshold = values.next().unwrap();
    let mut row = || std::array::from_fn(|_| values.next().unwrap());
    let bias = row();
    let output = row();
    let count = 3 * WIDTH + context::EXTRA;
    let columns = (0..count).map(|_| row()).collect();
    assert!(values.next().is_none());
    Network {
        threshold,
        bias,
        output,
        columns,
    }
});

pub(super) fn select(rows: &[Row], base: usize, extra: Option<&[context::Interaction]>) -> usize {
    let net = &*MODEL;
    let mut avg = [0.; WIDTH];
    for row in rows {
        for (v, x) in avg.iter_mut().zip(row) {
            *v += x;
        }
    }
    for v in &mut avg {
        *v /= rows.len() as f32;
    }
    let mut baseline = 0.;
    let mut best = (base, f32::NEG_INFINITY);
    for (i, row) in rows.iter().enumerate() {
        let mut hidden = net.bias;
        let add = |hidden: &mut [f32; HIDDEN], x: f32, column: &[f32; HIDDEN]| {
            if x != 0. {
                for (h, w) in hidden.iter_mut().zip(column) {
                    *h += x * w;
                }
            }
        };
        for (j, column) in net.columns[..3 * WIDTH].iter().enumerate() {
            let k = j % WIDTH;
            let x = match j / WIDTH {
                0 => row[k],
                1 => row[k] - rows[base][k],
                _ => row[k] - avg[k],
            };
            add(&mut hidden, x, column);
        }
        if let Some(extra) = extra {
            for (&x, column) in extra[i].iter().zip(&net.columns[3 * WIDTH..]) {
                add(&mut hidden, x, column);
            }
        }
        let score = hidden
            .iter()
            .zip(net.output.iter())
            .map(|(v, w)| v.tanh() * w)
            .sum::<f32>();
        if i == base {
            baseline = score;
        }
        if score > best.1 {
            best = (i, score);
        }
    }
    if best.1 - baseline > net.threshold {
        best.0
    } else {
        base
    }
}
