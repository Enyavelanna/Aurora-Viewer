//! Vulpex's default skin colours: Aurora's theme (`crate::theme::Theme`)
//! recoloured in the brand palette (`vulpex_brand::colors`), following the
//! brand guide and the wide login stage (`login_stage.rs`):
//!
//! - Graphite for the application chrome: the bars are Graphite, and the
//!   panels, fields and raised faces are neutral tones of it, one step
//!   lighter or darker each, so the surfaces keep Aurora's hierarchy
//!   (field < bar < panel < raised);
//! - Chalk for the text, and greys of Chalk for the secondary text, about
//!   as readable on the panels as Aurora's (6:1 and 3.5:1);
//! - Copper for the active control (the accent), Apricot (and a paler
//!   Apricot) for its light shades;
//! - Graphite text on a filled Copper face: Chalk or white on Copper reads
//!   about 2.5:1, Graphite about 7:1 (WCAG AA asks 4.5:1).
//!
//! Danger (Quit, Delete, errors) stays a red, so it still reads as a
//! warning beside the Copper accent, but an ember red of the Copper family
//! instead of Aurora's pink salmon, with Graphite text on its buttons. The
//! other status colours (success, warn, amber, rose) keep Aurora's values.
//!
//! A `theme.json` of a skin still overrides any of these, and the
//! high-contrast and colour-blind palettes are applied on top as before.

use crate::settings::{ColorSettings, Rgba};
use crate::theme::Theme;
use vulpex_brand::colors::{APRICOT, CHALK, COPPER, GRAPHITE};

/// A `#RRGGBB` brand constant as a settings colour.
fn rgba(s: &str) -> Rgba {
    let c = crate::theme::hex(s);
    [c.r(), c.g(), c.b(), 255]
}

/// Aurora's default theme in Vulpex's colours (`Theme::default`).
pub(crate) fn brand(aurora: Theme) -> Theme {
    Theme {
        violet: COPPER.into(),
        violet_light: APRICOT.into(),
        // lighter than Apricot: the pale shade stays above the light one,
        // which a chosen accent colour (`interface_colors`) relies on
        violet_pale: "#FFE3C9".into(),
        indigo: GRAPHITE.into(),
        indigo_light: APRICOT.into(),
        teal: COPPER.into(),
        navy: GRAPHITE.into(),
        ink: CHALK.into(),
        on_accent: GRAPHITE.into(),
        bar: GRAPHITE.into(),
        // neutral steps of Graphite around the bars (Aurora: #181B23,
        // #252830, #363B47, a blue grey)
        field: "#131518".into(),
        panel: "#22252A".into(),
        raised: "#33373D".into(),
        // Chalk dimmed, for the secondary text (Aurora: #9AA6C6, #6F7BA0)
        muted: "#A8A39C".into(),
        muted_dim: "#7E7973".into(),
        // ember red (Aurora: #F87171, #A85252), light enough to read 4.5:1
        // on a tinted background without being moved
        danger: "#F56E58".into(),
        danger_dim: "#A8473A".into(),
        ..aurora
    }
}

/// Aurora's chat, name tag and mini-map colours in Vulpex's
/// (`ColorSettings::default`).
pub(crate) fn chat_colors(aurora: ColorSettings) -> ColorSettings {
    let (chalk, apricot, copper, graphite) = (rgba(CHALK), rgba(APRICOT), rgba(COPPER), rgba(GRAPHITE));
    let (muted, muted_dim, pale) = (rgba("#A8A39C"), rgba("#7E7973"), rgba("#FFE3C9"));
    ColorSettings {
        tag_friend: apricot,
        tag_muted: muted_dim,
        tag_match: chalk,
        tag_mismatch: chalk,
        map_me: copper,
        map_friend: apricot,
        map_muted: muted_dim,
        chat_mine: muted,
        chat_others: chalk,
        chat_friends: apricot,
        chat_muted: muted_dim,
        chat_system: muted,
        // between Copper and Apricot, apart from the friends' Apricot
        chat_object_im: rgba("#F7AE7E"),
        chat_urls: copper,
        chat_slurl: copper,
        sender_avatar: pale,
        // Graphite text on a Copper (you) or Apricot (others) pill, as on
        // the brand's buttons (Aurora: amber on violet and indigo)
        mention_text: graphite,
        mention_residents: apricot,
        mention_me: copper,
        ..aurora
    }
}

/// Aurora's old default of a recoloured chat colour (`#RRGGBB`, opaque).
const fn aurora(v: u32) -> Rgba {
    [(v >> 16) as u8, (v >> 8) as u8, v as u8, 255]
}

/// A saved colour still at Aurora's old default takes Vulpex's
/// (`vulpex::settings::sanitize`, at each load). The mention pills and
/// their text change together, only when all three are still Aurora's, so
/// Graphite text never lands on a pill the user chose, nor amber on Copper.
pub(crate) fn upgrade_chat_colors(k: &mut ColorSettings) {
    let new = ColorSettings::default();
    if k.mention_residents == aurora(0x8B5CF6) && k.mention_me == aurora(0x4F46E5) && k.mention_text == aurora(0xFCD34D) {
        k.mention_residents = new.mention_residents;
        k.mention_me = new.mention_me;
        k.mention_text = new.mention_text;
    }
    macro_rules! upgrade {
        ($($field:ident = $old:expr),* $(,)?) => {
            $(if k.$field == aurora($old) {
                k.$field = new.$field;
            })*
        };
    }
    upgrade!(
        tag_friend = 0x818CF8,
        tag_muted = 0x6F7BA0,
        tag_match = 0xE8EDFB,
        tag_mismatch = 0xE8EDFB,
        map_me = 0x8B5CF6,
        map_friend = 0x818CF8,
        map_muted = 0x6F7BA0,
        chat_mine = 0x9AA6C6,
        chat_others = 0xE8EDFB,
        chat_friends = 0x818CF8,
        chat_muted = 0x6F7BA0,
        chat_system = 0x9AA6C6,
        chat_object_im = 0xA78BFA,
        chat_urls = 0x5EEAD4,
        chat_slurl = 0x5EEAD4,
        sender_avatar = 0xC4B5FD,
    );
}

#[cfg(test)]
mod tests {
    use crate::theme::{Theme, hex};
    use egui::Color32;

    fn luminance(c: Color32) -> f32 {
        let lin = |v: u8| {
            let s = v as f32 / 255.0;
            if s <= 0.04045 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
    }

    fn contrast(a: Color32, b: Color32) -> f32 {
        let (x, y) = (luminance(a), luminance(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    #[test]
    fn the_default_theme_wears_the_brand_colours() {
        let p = Theme::default().skin_palette();
        assert_eq!(p.violet, hex(vulpex_brand::colors::COPPER));
        assert_eq!(p.ink, hex(vulpex_brand::colors::CHALK));
        assert_eq!(p.on_accent, hex(vulpex_brand::colors::GRAPHITE));
        assert_eq!(p.bar, hex(vulpex_brand::colors::GRAPHITE));
    }

    /// The chat, name tag and mini-map defaults: no Aurora violet, indigo
    /// or teal left, and the mentions read on their pill.
    #[test]
    fn the_chat_colours_wear_the_brand_colours() {
        let k = crate::settings::ColorSettings::default();
        let c = |v: crate::settings::Rgba| Color32::from_rgb(v[0], v[1], v[2]);
        let aurora = [
            "#8B5CF6", "#4F46E5", "#818CF8", "#A78BFA", "#C4B5FD", "#5EEAD4", "#E8EDFB", "#9AA6C6", "#6F7BA0",
        ]
        .map(hex);
        for (name, v) in [
            ("tag_friend", k.tag_friend),
            ("map_me", k.map_me),
            ("map_friend", k.map_friend),
            ("chat_mine", k.chat_mine),
            ("chat_others", k.chat_others),
            ("chat_friends", k.chat_friends),
            ("chat_object_im", k.chat_object_im),
            ("chat_urls", k.chat_urls),
            ("chat_slurl", k.chat_slurl),
            ("sender_avatar", k.sender_avatar),
            ("mention_residents", k.mention_residents),
            ("mention_me", k.mention_me),
        ] {
            assert!(!aurora.contains(&c(v)), "{name} is still Aurora's");
        }
        let panel = Theme::default().skin_palette().panel;
        for (name, v) in [
            ("chat_others", k.chat_others),
            ("chat_mine", k.chat_mine),
            ("chat_urls", k.chat_urls),
            ("sender_avatar", k.sender_avatar),
        ] {
            assert!(contrast(c(v), panel) >= 4.5, "{name} on a panel");
        }
        assert!(contrast(c(k.mention_text), c(k.mention_me)) >= 4.5);
        assert!(contrast(c(k.mention_text), c(k.mention_residents)) >= 4.5);
    }

    /// A profile saved by Aurora takes the Vulpex colours where it kept
    /// Aurora's defaults, and keeps the ones its user chose.
    #[test]
    fn a_saved_aurora_profile_takes_the_brand_colours() {
        use super::{aurora, upgrade_chat_colors};
        let new = crate::settings::ColorSettings::default();
        let mut k = crate::settings::ColorSettings {
            sender_avatar: aurora(0xC4B5FD),
            map_me: aurora(0x8B5CF6),
            chat_urls: aurora(0x5EEAD4),
            mention_residents: aurora(0x8B5CF6),
            mention_me: aurora(0x4F46E5),
            mention_text: aurora(0xFCD34D),
            // the user's own choices
            chat_friends: [10, 200, 30, 255],
            tag_friend: aurora(0x818CF8),
            ..new
        };
        upgrade_chat_colors(&mut k);
        assert_eq!(k.sender_avatar, new.sender_avatar);
        assert_eq!(k.map_me, new.map_me);
        assert_eq!(k.chat_urls, new.chat_urls);
        assert_eq!(k.tag_friend, new.tag_friend);
        assert_eq!(
            (k.mention_residents, k.mention_me, k.mention_text),
            (new.mention_residents, new.mention_me, new.mention_text)
        );
        assert_eq!(k.chat_friends, [10, 200, 30, 255], "a chosen colour stays");
        // a chosen mention pill keeps Aurora's other pill and amber text
        let mut k = crate::settings::ColorSettings {
            mention_residents: [20, 60, 120, 255],
            mention_me: aurora(0x4F46E5),
            mention_text: aurora(0xFCD34D),
            ..new
        };
        upgrade_chat_colors(&mut k);
        assert_eq!(k.mention_text, aurora(0xFCD34D));
        assert_eq!(k.mention_me, aurora(0x4F46E5));
        assert_eq!(k.mention_residents, [20, 60, 120, 255]);
        // the defaults stay as they are
        let mut k = new;
        upgrade_chat_colors(&mut k);
        assert_eq!(k, new);
    }

    #[test]
    fn text_reads_on_the_accent_and_the_panels() {
        let p = Theme::default().skin_palette();
        assert!(contrast(p.on_accent, p.violet) >= 4.5, "text on a Copper face");
        assert!(contrast(p.ink, p.panel) >= 4.5, "text on a panel");
        assert!(contrast(p.ink, p.indigo) >= 4.5, "text on a pressed button");
        assert!(contrast(p.teal, p.panel) >= 4.5, "links on a panel");
        assert!(contrast(p.muted, p.panel) >= 4.5, "secondary text on a panel");
        assert!(contrast(p.ink, p.raised) >= 4.5, "text on a button");
        assert!(contrast(p.ink, p.field) >= 4.5, "text in a field");
        // a danger button (Quit) writes `navy` on `danger`
        assert!(contrast(p.navy, p.danger) >= 4.5, "text on a danger button");
        assert!(contrast(p.danger, p.panel) >= 4.5, "an error on a panel");
    }
}
