//! Vulpex: the product name in Aurora's catalogues. `build.rs` passes each
//! bundled Aurora catalogue through [`rebrand`] before it is compiled in, so
//! "Aurora Viewer", "Aurora" and their forms in every language read "Vulpex
//! Viewer" and "Vulpex" while `locales/*.ftl` stay Aurora's own files: a sync
//! with Aurora never conflicts on them, and a message Aurora adds is renamed
//! too. `lib.rs` includes this file for its tests only.
//!
//! What keeps the name Aurora:
//! - the names the grid stores or that other programs show, which this text
//!   only refers to: the inventory folders `#Aurora`, `#Aurora/Aurora
//!   Library`, `#Aurora/Aurora AO`, `~AuroraSelfTest`; the Blender and Maya
//!   add-on (Aurora LiveMesh, its "Aurora" sidebar tab); the Aurora 3D preview
//!   shape; the Aurora team's name plate;
//! - the offline demo's made-up world (its places, people and items);
//! - what the Aurora project itself publishes (the ffmpeg pack);
//! - lower-case words: the aurora of the sky, `aurora-viewer` identifiers.

/// Messages whose key starts with one of these are left as they are.
const KEEP_PREFIXES: &[&str] = &[
    "demo-",
    "blender-live-",
    "livemesh-",
    "world-appearance-aurora-",
    "nameplate-aurora-staff",
    "director-ffmpeg-pack-",
];

/// Messages left as they are.
const KEEP_KEYS: &[&str] = &[
    "common-aurora-demo",
    "common-aurora-plaza",
    "app-aurora-elsewhere",
    "shape-demo-name",
    "physics-demo-name",
    "import-preview-aurora",
    // the folder #Aurora/Aurora Library, under the name it has in inventory
    "picker-aurora-tab",
    "picker-empty-library",
    "texture-library-content-hint",
];

/// Inventory and add-on names, in any message: never renamed.
const KEEP_PHRASES: &[&str] = &["Aurora Library", "Aurora AO", "Aurora LiveMesh"];

const OLD: &str = "Aurora";
const NEW: &str = "Vulpex";

/// The catalogue `source` with the product name renamed.
pub fn rebrand(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let mut keep = false;
    for line in source.split_inclusive('\n') {
        let first = line.chars().next();
        if first == Some('#') {
            // a comment: not shown, kept as Aurora wrote it
            out.push_str(line);
            continue;
        }
        if first.is_some_and(|c| c.is_ascii_alphabetic() || c == '-')
            && let Some((key, _)) = line.split_once(" =")
        {
            let key = key.trim();
            keep = KEEP_KEYS.contains(&key) || KEEP_PREFIXES.iter().any(|prefix| key.starts_with(prefix));
        }
        if keep {
            out.push_str(line);
        } else {
            rename_line(line, &mut out);
        }
    }
    out
}

fn rename_line(line: &str, out: &mut String) {
    let mut rest = line;
    while let Some(at) = rest.find(OLD) {
        let (before, from) = rest.split_at(at);
        let after = &from[OLD.len()..];
        if renamable(before, after, from) {
            push_elided(before, out);
            out.push_str(NEW);
        } else {
            out.push_str(before);
            out.push_str(OLD);
        }
        rest = after;
    }
    out.push_str(rest);
}

/// Whether the "Aurora" that starts `from` (after `before`, followed by
/// `after`) is the product's name rather than part of an identifier, a path
/// or a kept name.
fn renamable(before: &str, after: &str, from: &str) -> bool {
    let prev = before.chars().next_back();
    let next = after.chars().next();
    let joined = |c: char| c.is_ascii_alphanumeric() || c == '_';
    if prev.is_some_and(|c| joined(c) || matches!(c, '#' | '/' | '~' | '-' | '.' | '@')) {
        return false;
    }
    if next.is_some_and(|c| joined(c) || matches!(c, '/' | '%' | '\\')) {
        return false;
    }
    !KEEP_PHRASES.iter().any(|phrase| from.starts_with(phrase))
}

/// Pushes `before`, undoing a French elision made for "Aurora", which starts
/// with a vowel: "d'Aurora" becomes "de Vulpex", "qu'Aurora" "que Vulpex".
fn push_elided(before: &str, out: &mut String) {
    for apostrophe in ['\'', '’'] {
        for (elided, full) in [("d", "de "), ("D", "De "), ("qu", "que "), ("Qu", "Que ")] {
            let tail = format!("{elided}{apostrophe}");
            if let Some(head) = before.strip_suffix(&tail)
                && !head.chars().next_back().is_some_and(char::is_alphanumeric)
            {
                out.push_str(head);
                out.push_str(full);
                return;
            }
        }
    }
    out.push_str(before);
}

#[cfg(test)]
mod tests {
    use super::rebrand;

    #[test]
    fn renames_the_product() {
        assert_eq!(
            rebrand("exit-title = Close Aurora Viewer?\n"),
            "exit-title = Close Vulpex Viewer?\n"
        );
        assert_eq!(
            rebrand("x = { \"Aurora Viewer \" }{ $version }\n"),
            "x = { \"Vulpex Viewer \" }{ $version }\n"
        );
        assert_eq!(
            rebrand("x = Auroraビューアを終了しますか？\n"),
            "x = Vulpexビューアを終了しますか？\n"
        );
        assert_eq!(rebrand("x = Die Aurora-Brücke\n"), "x = Die Vulpex-Brücke\n");
        assert_eq!(rebrand("x =\n    Welcome to Aurora!\n"), "x =\n    Welcome to Vulpex!\n");
    }

    #[test]
    fn undoes_french_elision() {
        assert_eq!(
            rebrand("x = Les réglages d'Aurora et d’Aurora, qu'Aurora garde\n"),
            "x = Les réglages de Vulpex et de Vulpex, que Vulpex garde\n"
        );
        // "d'" inside a word is not an article
        assert_eq!(rebrand("x = and'Aurora\n"), "x = and'Vulpex\n");
    }

    #[test]
    fn keeps_names_stored_elsewhere() {
        for kept in [
            "x = Place it in #Aurora/Aurora Library or below.\n",
            "x = New set name in #Aurora/Aurora AO\n",
            "x = It creates #RLV/~AuroraSelfTest.\n",
            "x = Install Aurora LiveMesh in Blender.\n",
            "x = See https://aurora-viewer.org and secondlife/Aurora%20Demo/1/2/3\n",
            "x = The aurora borealis\n",
            "# Welcome to Aurora: a comment\n",
            "demo-place = Aurora Plaza\n",
            "picker-aurora-tab = Aurora Library\n",
        ] {
            assert_eq!(rebrand(kept), kept);
        }
    }

    #[test]
    fn a_kept_message_keeps_its_continuation_lines() {
        let source = "demo-welcome =\n    Welcome to Aurora!\nexit-title = Quit Aurora\n";
        assert_eq!(
            rebrand(source),
            "demo-welcome =\n    Welcome to Aurora!\nexit-title = Quit Vulpex\n"
        );
    }
}
