pub fn norm(s: &str) -> String {
    s.to_lowercase().replace('ё', "е")
}
pub const PREFIX: usize = 7;
pub fn keys(w: &str, mut f: impl FnMut(u64)) {
    let mut buf = [0; PREFIX];
    let mut n = 0;
    for c in w.chars().take(PREFIX) {
        buf[n] = match c {
            'а'..='я' => c as u64 - 'а' as u64 + 1,
            'a'..='z' => c as u64 - 'a' as u64 + 33,
            _ => return,
        };
        n += 1;
    }
    fn walk(b: &[u64], k: u64, left: u8, f: &mut impl FnMut(u64)) {
        if let Some((&c, t)) = b.split_first() {
            walk(t, (k << 6) | c, left, f);
            if left > 0 {
                walk(t, k, left - 1, f)
            }
        } else {
            f(k)
        }
    }
    walk(&buf[..n], 0, 2, &mut f);
}
pub(crate) const BITS: u32 = 20;
pub(crate) const BUCKETS: usize = 1 << BITS;
pub(crate) fn bucket(key: u64) -> usize {
    (key.wrapping_mul(0x9e3779b97f4a7c15) >> (64 - BITS)) as usize
}
