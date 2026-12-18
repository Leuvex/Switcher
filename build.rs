#[path = "src/desktop/catalog.rs"]
mod catalog;
#[path = "build/dictionary.rs"]
mod dictionary;
#[path = "src/lexicon.rs"]
mod lexicon;

fn main() {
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
