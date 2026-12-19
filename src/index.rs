use crate::lexicon::{bucket, keys};
use std::{borrow::Cow, io};
const HEADER: usize = (crate::lexicon::BUCKETS + 1) * 4;
pub struct Index(Cow<'static, [u8]>);
impl Index {
    pub fn open(data: Cow<'static, [u8]>) -> io::Result<Self> {
        if data.len() < HEADER || !(data.len() - HEADER).is_multiple_of(3) {
            return Err(io::Error::other("invalid index size"));
        }
        let n = (data.len() - HEADER) / 3;
        let mut last = 0;
        for x in data[..HEADER].as_chunks::<4>().0 {
            let v = u32::from_le_bytes(*x) as usize;
            if v < last || v > n {
                return Err(io::Error::other("invalid bucket bounds"));
            }
            last = v;
        }
        if last != n || data[..4] != [0; 4] {
            return Err(io::Error::other("invalid bucket count"));
        }
        Ok(Self(data))
    }
    pub fn lookup(&self, w: &str) -> (Vec<usize>, Vec<u64>) {
        let mut query = Vec::new();
        keys(w, |key| query.push(key));
        query.sort_unstable();
        query.dedup();
        let mut ids = Vec::new();
        let bounds = self.0[..HEADER].as_chunks::<4>().0;
        for &key in &query {
            let b = bucket(key);
            let start = HEADER + 3 * u32::from_le_bytes(bounds[b]) as usize;
            let end = HEADER + 3 * u32::from_le_bytes(bounds[b + 1]) as usize;
            for &[a, b, c] in self.0[start..end].as_chunks::<3>().0 {
                ids.push(u32::from_le_bytes([a, b, c, 0]) as usize)
            }
        }
        ids.sort_unstable();
        ids.dedup();
        (ids, query)
    }
    // Check collisions only for candidates that survive the distance filter.
    pub fn matches(query: &[u64], word: &str) -> bool {
        let mut found = false;
        keys(word, |k| found |= query.binary_search(&k).is_ok());
        found
    }
}
