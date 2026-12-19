#[path = "src/desktop/catalog.rs"]
mod catalog;
#[path = "build/dictionary.rs"]
mod dictionary;
#[path = "src/lexicon.rs"]
mod lexicon;

fn context_resources(dir: &std::path::Path, out: &std::path::Path) {
    let load = |name: &str, expected: &str| {
        let p = dir.join(name);
        println!("cargo:rerun-if-changed={}", p.display());
        let bytes = std::fs::read(p).expect("missing context data");
        assert_eq!(
            blake3::hash(&bytes).to_hex().as_str(),
            expected,
            "unexpected {name}"
        );
        bytes
    };
    let words = load(
        "words.txt",
        "c9ff7eab15ba37c42a6fc8534c93dd1315f4da8df0764d41e50510077e8c0fe0",
    );
    let text = std::str::from_utf8(&words).expect("invalid context words");
    let mut vocab: Vec<_> = text.lines().enumerate().collect();
    assert_eq!(vocab.len(), 32768);
    assert_eq!(&vocab[..2], &[(0, ""), (1, "?")]);
    vocab.sort_unstable_by_key(|&(_, w)| w);
    let table = fst::Map::from_iter(
        vocab
            .into_iter()
            .filter(|&(i, _)| i >= 2)
            .map(|(i, w)| (w, i as u64)),
    )
    .unwrap();
    let model = load(
        "model.bin",
        "254e93381af71e8398903a3bc2e71c2feaf169d22ad1bf073ed089ff9f50ac1f",
    );
    assert_eq!(model.len(), 8_783_364);
    std::fs::write(out.join("model.bin"), model).unwrap();
    std::fs::write(out.join("context.fst"), table.as_fst().as_bytes()).unwrap();
}

fn ranking_resources() {
    println!("cargo:rustc-check-cfg=cfg(switcher_model)");
    println!("cargo:rerun-if-env-changed=SWITCHER_MODEL_DIR");
    let dir = std::env::var_os("SWITCHER_MODEL_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| "model/v15".into())
        .canonicalize()
        .expect("model directory");
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    context_resources(&dir, &out);
    for (name, expected) in [
        ("lexicon.fst", 13126076),
        ("grams.fst", 130609),
        ("pairs.fst", 4087700),
    ] {
        let input = dir.join(name);
        println!("cargo:rerun-if-changed={}", input.display());
        let bytes = std::fs::read(&input).expect("incomplete model");
        assert_eq!(bytes.len(), expected, "invalid {name}");
        std::fs::write(out.join(name), bytes).expect("stage model");
    }
    println!("cargo:rustc-cfg=switcher_model");
}

fn main() {
    ranking_resources();
    println!("cargo:rerun-if-changed=locales");
    println!("cargo:rerun-if-changed=src/desktop/catalog.rs");
    let [ru, en] = catalog::bundled().expect("invalid bundled translations");
    assert!(ru.code != en.code && ru.name != en.name);
    println!("cargo:rerun-if-changed=build.rs");
    dictionary::prepare().expect("cannot prepare dictionary");
    println!("cargo:rerun-if-changed=desktop.rc");
    println!("cargo:rerun-if-changed=assets");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile_for("desktop.rc", ["Switcher"], embed_resource::NONE)
            .manifest_required()
            .unwrap();
        println!("cargo:rustc-link-arg-bin=Switcher=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg-bin=Switcher=/MANIFESTDEPENDENCY:type='win32' name='Microsoft.Windows.Common-Controls' version='6.0.0.0' processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'"
        );
    }
}
