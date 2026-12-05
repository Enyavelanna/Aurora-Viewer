use std::path::Path;

// Vulpex: the product name in Aurora's catalogues (vulpex_rebrand.rs).
#[path = "vulpex_rebrand.rs"]
mod vulpex_rebrand;

fn main() {
    let manifest = std::env::var_os("CARGO_MANIFEST_DIR").expect("Cargo supplies the manifest directory");
    let locales = Path::new(&manifest).join("locales");
    println!("cargo:rerun-if-changed={}", locales.display());
    let mut paths: Vec<_> = std::fs::read_dir(&locales)
        .expect("bundled locales directory")
        .map(|entry| entry.expect("bundled locale entry").path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "ftl"))
        .collect();
    paths.sort();
    let mut source = String::from("pub const SOURCES: &[(&str, &str)] = &[\n");
    // Vulpex: `locales/vulpex/<language>.ftl` holds the fork's own messages and
    // is appended to that language's catalogue, so Aurora's catalogues stay
    // untouched and every catalogue test covers both.
    let vulpex = locales.join("vulpex");
    println!("cargo:rerun-if-changed={}", vulpex.display());
    println!("cargo:rerun-if-changed=vulpex_rebrand.rs");
    // Vulpex: each catalogue is written renamed to OUT_DIR, and compiled from there.
    let output = std::env::var_os("OUT_DIR").expect("Cargo supplies OUT_DIR");
    let renamed = Path::new(&output).join("locales");
    std::fs::create_dir_all(&renamed).expect("create the renamed locales directory");
    for path in paths {
        println!("cargo:rerun-if-changed={}", path.display());
        let language = path.file_stem().and_then(|name| name.to_str()).expect("UTF-8 locale name");
        let aurora = std::fs::read_to_string(&path).expect("read a bundled catalogue");
        let target = renamed.join(format!("{language}.ftl"));
        std::fs::write(&target, vulpex_rebrand::rebrand(&aurora)).expect("write a renamed catalogue");
        let extra = vulpex.join(format!("{language}.ftl"));
        if extra.is_file() {
            println!("cargo:rerun-if-changed={}", extra.display());
            source.push_str(&format!(
                "({language:?}, concat!(include_str!({:?}), \"\\n\", include_str!({:?}))),\n",
                target.to_string_lossy(),
                extra.to_string_lossy()
            ));
        } else {
            source.push_str(&format!("({language:?}, include_str!({:?})),\n", target.to_string_lossy()));
        }
    }
    // A Vulpex file without its Aurora catalogue would be silently ignored.
    if let Ok(entries) = std::fs::read_dir(&vulpex) {
        for entry in entries {
            let path = entry.expect("Vulpex locale entry").path();
            if path.extension().is_some_and(|extension| extension == "ftl") {
                let name = path.file_name().expect("file name");
                assert!(
                    locales.join(name).is_file(),
                    "locales/vulpex/{name:?} has no matching Aurora catalogue"
                );
            }
        }
    }
    source.push_str("];\n");
    std::fs::write(Path::new(&output).join("locales.rs"), source).expect("write bundled locale index");
}
