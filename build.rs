#[path = "src/desktop/catalog.rs"]
mod catalog;
#[path = "build/dictionary.rs"]
mod dictionary;
#[path = "src/lexicon.rs"]
mod lexicon;

fn ranking_resources() {
    println!("cargo:rustc-check-cfg=cfg(switcher_model)");
    println!("cargo:rerun-if-env-changed=SWITCHER_MODEL_DIR");
    let dir = std::env::var_os("SWITCHER_MODEL_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| "model/v11".into())
        .canonicalize()
        .expect("model directory");
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    for (name, expected) in [
        ("model.bin", 143364),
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
