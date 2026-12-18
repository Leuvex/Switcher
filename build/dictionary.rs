use crate::lexicon::{BUCKETS, bucket, keys, norm};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
    path::Path,
};
pub fn build(words: &str, mut output: impl Write) -> io::Result<()> {
    let mut entries = Vec::new();
    for (id, w) in words.lines().enumerate() {
        if id >= 1 << 24 {
            return Err(io::Error::other("too many words"));
        }
        keys(w, |key| {
            entries.push(((bucket(key) as u64) << 24) | id as u64)
        });
    }
    entries.sort_unstable();
    entries.dedup();
    let mut pos = 0;
    for b in 0..=BUCKETS {
        while pos < entries.len() && entries[pos] >> 24 < b as u64 {
            pos += 1
        }
        output.write_all(&u32::try_from(pos).map_err(io::Error::other)?.to_le_bytes())?;
    }
    for entry in entries {
        output.write_all(&entry.to_le_bytes()[..3])?
    }
    output.flush()
}

const INDEX: [&str; 4] = ["words.txt", "forms.txt", "lex.fst", "search.bin"];
const RULES: [&str; 2] = ["whitelist.txt", "autocorrect.txt"];
fn manifest(path: &Path) -> io::Result<serde_json::Value> {
    let mut files = serde_json::Map::new();
    for name in INDEX.into_iter().chain(RULES) {
        let bytes = fs::read(path.join(name))?;
        files.insert(
            name.into(),
            serde_json::json!(blake3::hash(&bytes).to_string()),
        );
    }

    let doc = serde_json::json!({"format":2,"files":files});
    fs::write(path.join("manifest.json"), serde_json::to_vec_pretty(&doc)?)?;
    Ok(doc["files"].clone())
}
fn index_key() -> io::Result<String> {
    let mut key = blake3::Hasher::new();
    for file in [
        "Cargo.lock",
        "Cargo.toml",
        "rust-toolchain.toml",
        "build/dictionary.rs",
        "src/lexicon.rs",
        "dictionaries/ru_RU.dic",
        "dictionaries/ru_RU.aff",
        "dictionaries/en_US.dic",
        "dictionaries/en_US.aff",
        "dictionaries/ru_freq.txt",
        "dictionaries/en_freq.txt",
    ] {
        println!("cargo:rerun-if-changed={file}");
        key.update(blake3::hash(&fs::read(file)?).as_bytes());
    }
    Ok(key.finalize().to_string())
}

fn restore(cache: &Path, out: &Path, key: &str) -> io::Result<()> {
    let doc: serde_json::Value = serde_json::from_slice(&fs::read(cache.join("index.json"))?)?;
    if doc["key"] != key {
        return Err(io::ErrorKind::InvalidData.into());
    }
    for name in INDEX {
        let data = fs::read(cache.join(name))?;
        if doc["files"][name] != blake3::hash(&data).to_string() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        if cache != out {
            fs::write(out.join(name), data)?;
        }
    }
    Ok(())
}

fn store(cache: &Path, out: &Path, stamp: &[u8]) -> io::Result<()> {
    fs::create_dir_all(cache)?;
    for name in INDEX {
        fs::copy(out.join(name), cache.join(name))?;
    }
    fs::write(cache.join("index.json"), stamp)
}

pub fn prepare() -> Result<(), Box<dyn std::error::Error>> {
    let src = Path::new("dictionaries");
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").ok_or("missing OUT_DIR")?);
    println!("cargo:rerun-if-env-changed=SWITCHER_DICTIONARY_CACHE");
    let key = index_key()?;
    let cache = std::env::var_os("SWITCHER_DICTIONARY_CACHE")
        .map(std::path::PathBuf::from)
        .filter(|root| root.is_absolute())
        .map(|root| root.join(&key));
    let local = restore(&out, &out, &key).is_ok();
    let shared = !local
        && cache
            .as_ref()
            .is_some_and(|dir| restore(dir, &out, &key).is_ok());
    if !local && !shared {
        eprintln!("Building dictionary indexes");
        build_indexes(src, &out)?;
    }
    for name in RULES {
        println!("cargo:rerun-if-changed=dictionaries/{name}");
        fs::copy(src.join(name), out.join(name))?;
    }
    let files = manifest(&out)?;
    let stamp = serde_json::to_vec(&serde_json::json!({"key":key,"files":files}))?;
    fs::write(out.join("index.json"), &stamp)?;
    if !shared
        && let Some(dir) = cache
        && (!local || !dir.join("index.json").exists())
    {
        let _ = store(&dir, &out, &stamp);
    }
    Ok(())
}

fn add_plural_forms(
    known: &mut BTreeMap<String, (u32, String)>,
    dict: &spellbook::Dictionary,
    aff: &str,
    dic: &str,
) {
    // Hunspell checks the conditions for each ending. Keep these forms out of
    // the frequency-ranked search index: they only protect valid input.
    let mut endings = BTreeMap::<_, std::collections::BTreeSet<_>>::new();
    for line in aff.lines() {
        let fields: Vec<_> = line.split_whitespace().collect();
        let ["SFX", flag, strip, add, _, ..] = fields.as_slice() else {
            continue;
        };
        if matches!(
            *add,
            "ами" | "ями" | "ах" | "ях" | "ам" | "ям" | "ов" | "ев" | "ей"
        ) && let Some(flag) = flag.chars().next()
        {
            endings
                .entry(flag)
                .or_default()
                .insert((if *strip == "0" { "" } else { *strip }, *add));
        }
    }
    for row in dic.lines().skip(1) {
        let Some((word, flags)) = row.split_once('/') else {
            continue;
        };
        if !word.chars().all(char::is_lowercase) {
            continue;
        }
        let rules = flags
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .chars()
            .filter_map(|flag| endings.get(&flag))
            .flatten();
        for &(strip, add) in rules {
            let Some(stem) = word.strip_suffix(strip) else {
                continue;
            };
            let form = format!("{stem}{add}");
            if let std::collections::btree_map::Entry::Vacant(entry) = known.entry(norm(&form))
                && dict.check(&form)
            {
                entry.insert((u32::MAX, form));
            }
        }
    }
}
fn build_indexes(src: &Path, out: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let mut known = BTreeMap::new();
    let mut list = String::new();

    for (lang, name) in [("ru", "ru_RU"), ("en", "en_US")] {
        let dic = fs::read_to_string(src.join(format!("{name}.dic")))?;
        let aff = fs::read_to_string(src.join(format!("{name}.aff")))?;
        validate_source(&aff, &dic).map_err(|reason| format!("{name}: {reason}"))?;
        let dict = spellbook::Dictionary::new(&aff, &dic).map_err(|e| format!("{name}: {e:?}"))?;
        for row in dic.lines().skip(1) {
            let word = row.split('/').next().unwrap().trim();
            if word.chars().count() < 2 || !dict.check(word) {
                continue;
            }
            let key = norm(word);
            if word.chars().any(char::is_uppercase)
                && key.chars().count() == 2
                && !word.chars().all(char::is_uppercase)
            {
                continue;
            }
            let entry = known.entry(key).or_insert((u32::MAX, word.to_string()));
            if word.chars().all(char::is_lowercase) {
                entry.1 = word.into()
            }
        }
        let freq = fs::read_to_string(src.join(format!("{lang}_freq.txt")))?;
        for (i, line) in freq.lines().enumerate() {
            let key = norm(line.trim());
            let n = key.chars().count();
            if !(2..=20).contains(&n)
                || !key.chars().all(|c| {
                    if lang == "ru" {
                        matches!(c, 'а'..='я')
                    } else {
                        c.is_ascii_lowercase()
                    }
                })
            {
                continue;
            }
            let title = key[..key.chars().next().unwrap().len_utf8()].to_uppercase()
                + &key[key.chars().next().unwrap().len_utf8()..];
            let form = if dict.check(&key) {
                key.clone()
            } else if dict.check(line) {
                line.into()
            } else if dict.check(&title) {
                title
            } else if let Some((_, form)) = known.get(&key) {
                form.clone()
            } else {
                continue;
            };
            // A common plural can share its spelling with a surname (weeks, Weeks).
            let plural = lang == "en"
                && form == key
                && key.strip_suffix('s').is_some_and(|stem| dict.check(stem));
            let entry = known.entry(key.clone()).or_insert((u32::MAX, form));
            if plural && entry.1.chars().any(char::is_lowercase) {
                entry.1.clone_from(&key);
            }
            if entry.0 != u32::MAX {
                continue;
            }
            entry.0 = (i + 1) as u32;
            list.push_str(&key);
            list.push('\n');
        }
        if lang == "ru" {
            add_plural_forms(&mut known, &dict, &aff, &dic);
        }
    }
    let mut map = fst::MapBuilder::new(fs::File::create(out.join("lex.fst"))?)?;
    let mut forms = String::new();
    for (key, (rank, form)) in known {
        let off = if form != key {
            let p = forms.len() + 1;
            forms.push_str(&form);
            forms.push('\n');
            p
        } else {
            0
        };
        map.insert(key, ((rank as u64) << 32) | off as u64)?;
    }
    map.finish()?;
    build(
        &list,
        std::io::BufWriter::new(fs::File::create(out.join("search.bin"))?),
    )?;
    fs::write(out.join("words.txt"), list)?;
    fs::write(out.join("forms.txt"), forms)?;
    Ok(())
}

fn validate_source(aff: &str, dic: &str) -> Result<(), &'static str> {
    if !aff
        .lines()
        .any(|l| l.split_whitespace().eq(["SET", "UTF-8"]))
    {
        return Err("expected SET UTF-8");
    }
    let mut rows = dic.lines();
    let expected = rows
        .next()
        .and_then(|n| n.trim().parse::<usize>().ok())
        .ok_or("missing entry count")?;
    if expected == 0 || rows.count() != expected {
        return Err("dictionary entry count mismatch");
    }
    Ok(())
}
