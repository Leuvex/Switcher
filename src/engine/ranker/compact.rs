// Preserve lexical order so the build can stream the sorted TSVs into fst.
pub fn key<'a>(word: &str, buf: &'a mut [u8; 48]) -> Option<&'a [u8]> {
    let mut n = 0;
    for c in word.chars() {
        *buf.get_mut(n)? = match c {
            'a'..='z' | ' ' => c as u8,
            'а'..='я' => 128 + (c as u32 - 'а' as u32) as u8,
            _ => return None,
        };
        n += 1;
    }
    Some(&buf[..n])
}
