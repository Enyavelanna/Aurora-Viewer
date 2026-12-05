//! The Vulpex colours of the brand surfaces: the startup splash, the night
//! sky behind the login and loading screens (`ui::aurora_bg`), the lights of
//! the login cards, and the rez effect's gradient (`Palette::aurora_gradient`).
//! Aurora draws them from the theme's violet, indigo, teal and navy; Vulpex
//! swaps those for Copper, Apricot, Ember and Graphite here, so the rest of
//! the interface keeps its theme and Aurora's files only call `sky`.

use crate::theme::{Palette, hex};
use vulpex_brand::colors::{APRICOT, COPPER, EMBER, GRAPHITE, PEACH};

/// The palette the brand surfaces are drawn with. The high-contrast palette
/// (Preferences › Accessibility) is left as it is.
pub(crate) fn sky(p: &Palette) -> Palette {
    if p.high_contrast {
        return *p;
    }
    Palette {
        violet: hex(COPPER),
        violet_light: hex(APRICOT),
        violet_pale: hex(APRICOT),
        indigo: hex(EMBER),
        indigo_light: hex(PEACH),
        teal: hex(APRICOT),
        navy: hex(GRAPHITE),
        ..*p
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rez_gradient_runs_from_apricot_to_copper() {
        let p = sky(&crate::theme::Theme::default().palette());
        assert_eq!(p.aurora_gradient(), [hex(APRICOT), hex(PEACH), hex(COPPER)]);
        assert_eq!(p.navy, hex(GRAPHITE));
    }

    #[test]
    fn high_contrast_keeps_its_colours() {
        let mut theme = crate::theme::Theme::default().palette();
        theme.high_contrast = true;
        assert_eq!(sky(&theme).violet, theme.violet);
    }

    #[test]
    fn the_mixed_tones_sit_halfway() {
        let half = |a: &str, b: &str| hex(a).lerp_to_gamma(hex(b), 0.5);
        let close = |a: egui::Color32, b: egui::Color32| a.to_array().iter().zip(b.to_array()).all(|(x, y)| x.abs_diff(y) <= 1);
        assert!(close(half(COPPER, APRICOT), hex(PEACH)));
        assert!(close(half(COPPER, GRAPHITE), hex(EMBER)));
    }
}
