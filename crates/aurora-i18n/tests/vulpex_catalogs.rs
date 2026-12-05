//! Vulpex catalogues (`locales/vulpex/*.ftl`), appended to Aurora's by
//! `build.rs`. The shared catalogue tests (`catalogs.rs`) already walk the
//! combined text; these add what is specific to the fork's files.

const VULPEX: &[(&str, &str)] = &[
    ("en", include_str!("../locales/vulpex/en.ftl")),
    ("en-GB", include_str!("../locales/vulpex/en-GB.ftl")),
    ("fr", include_str!("../locales/vulpex/fr.ftl")),
    ("ja", include_str!("../locales/vulpex/ja.ftl")),
];

/// Every Vulpex key carries one of these prefixes, none of which Aurora uses,
/// so a sync with Aurora never brings a key that collides with ours.
const PREFIXES: &[&str] = &["combat-", "tactical-", "ping-", "allies-", "sharing-", "damage-", "vulpex-"];

fn message_ids(source: &str) -> impl Iterator<Item = (usize, &str)> {
    source.lines().enumerate().filter_map(|(number, line)| {
        let first = line.chars().next()?;
        if !first.is_ascii_alphabetic() {
            return None;
        }
        line.split_once(" =").map(|(id, _)| (number + 1, id.trim()))
    })
}

#[test]
fn vulpex_keys_use_vulpex_prefixes() {
    for (language, source) in VULPEX {
        let stray: Vec<_> = message_ids(source)
            .filter(|(_, id)| !PREFIXES.iter().any(|prefix| id.starts_with(prefix)))
            .collect();
        assert!(
            stray.is_empty(),
            "locales/vulpex/{language}.ftl keys without a Vulpex prefix: {stray:?}"
        );
    }
}

/// Same rule as Aurora's `english_catalog_values_spell_color`, for our file.
#[test]
fn vulpex_english_values_spell_color() {
    let source = VULPEX[0].1;
    let hits: Vec<_> = source
        .lines()
        .enumerate()
        .filter(|(_, line)| {
            let value = match line.split_once(" = ") {
                Some((_, value)) => value,
                None if line.starts_with(' ') || line.starts_with('\t') => line,
                None => return false,
            };
            value.to_ascii_lowercase().contains("colour")
        })
        .map(|(number, _)| number + 1)
        .collect();
    assert!(hits.is_empty(), "locales/vulpex/en.ftl values still spell colour: {hits:?}");
}

#[test]
fn every_vulpex_catalogue_has_its_aurora_catalogue() {
    for (language, vulpex) in VULPEX {
        let bundled = aurora_i18n::SOURCES.iter().find(|(code, _)| code == language);
        let Some((_, bundled)) = bundled else {
            panic!("locales/vulpex/{language}.ftl has no Aurora catalogue");
        };
        assert!(bundled.ends_with(vulpex), "build.rs did not append locales/vulpex/{language}.ftl");
    }
}

fn bundled(language: &str) -> &'static str {
    aurora_i18n::SOURCES
        .iter()
        .find(|(code, _)| *code == language)
        .expect("bundled catalogue")
        .1
}

fn value<'a>(source: &'a str, key: &str) -> &'a str {
    let start = format!("{key} = ");
    source
        .lines()
        .find_map(|line| line.strip_prefix(start.as_str()))
        .unwrap_or_else(|| panic!("{key} is in the catalogue"))
}

/// build.rs renames the product in Aurora's catalogues (vulpex_rebrand.rs).
#[test]
fn aurora_messages_name_vulpex() {
    for (language, key, expected) in [
        ("en", "exit-title", "Close Vulpex Viewer?"),
        ("en", "exit-login-body", "Do you want to quit Vulpex Viewer?"),
        ("en", "ui-bars-about", "About Vulpex Viewer"),
        (
            "en",
            "texture-library-empty",
            "Place resources in #Aurora/Aurora Library or any of its subfolders.",
        ),
    ] {
        assert_eq!(value(bundled(language), key), expected, "{language} {key}");
    }
    for language in ["fr", "ja", "de"] {
        let title = value(bundled(language), "exit-title");
        assert!(title.contains("Vulpex") && !title.contains("Aurora"), "{language}: {title}");
    }
}

/// What is left of "Aurora" in the English catalogue is a kept name: an
/// inventory folder, the add-on, the demo world, the Aurora team.
#[test]
fn english_keeps_aurora_only_where_meant() {
    let mut key = "";
    let mut stray = Vec::new();
    for line in bundled("en").lines() {
        if line.starts_with('#') {
            continue;
        }
        if let Some((id, _)) = line.split_once(" =")
            && line.starts_with(|c: char| c.is_ascii_alphabetic())
        {
            key = id;
        }
        let kept = [
            "demo-",
            "blender-live-",
            "livemesh-",
            "world-appearance-",
            "nameplate-aurora-staff",
            "director-ffmpeg-pack-",
        ]
        .iter()
        .any(|prefix| key.starts_with(prefix))
            || key.starts_with("picker-")
            || key.starts_with("texture-library-")
            || key.ends_with("-demo")
            || key.ends_with("-demo-name")
            || matches!(key, "common-aurora-plaza" | "app-aurora-elsewhere" | "import-preview-aurora");
        let cleaned = ["#Aurora", "Aurora Library", "Aurora AO", "AuroraSelfTest", "Aurora%20"]
            .iter()
            .fold(line.to_owned(), |text, name| text.replace(name, ""));
        if !kept && cleaned.contains("Aurora") {
            stray.push(line.to_owned());
        }
    }
    assert!(stray.is_empty(), "English messages still naming Aurora: {stray:#?}");
}
