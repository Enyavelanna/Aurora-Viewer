//! The armour of the vehicle you are seated in, as a bar on screen in Combat
//! mode. SLMC vehicles carry LBA armour (Listen Based Armour v2,
//! github.com/Krutchen/SLMCLBA): its `handlehp()` writes the hit points in
//! the floating text of one prim, `[LBA]`, then `[hp/max]`, then a bar
//! (LBA-v.2.32.lsl). LLCS2 Armor writes `▰▰▱ hp ⁄ max` instead
//! (wiki.secondlife.com/wiki/User:Nexii_Malthus/LLCS2_Armor). Both are read
//! from the floating text every viewer already receives, as it is shown
//! (`ui::hud::hover_text`, so RLVa's @showhovertext hides it here too):
//! nothing is asked of the simulator or of the vehicle.
//!
//! The vehicle is the linkset of the prim our avatar sits on (its parent in
//! the object updates), never a nearby one: another tank, even the same
//! model next to us, is another linkset. Its root is read first, then its
//! prims in link order; the first armour text found is the vehicle's.
//!
//! Vulpex only: Firestorm has no such bar. Nothing is written or sent.
use crate::{theme::Palette, world::World};
use aurora_i18n::tr;
use egui::{Align2, vec2};
use std::time::Instant;
use uuid::Uuid;

/// How long the bar's edge stays red after the armour drops.
const HIT_SECONDS: f32 = 0.6;
/// From the bottom of the window to the bar's centre: over the bottom bar
/// and the "Press Esc" line of mouselook.
const FROM_BOTTOM: f32 = 150.0;
const WIDTH: f32 = 240.0;

/// The armour read from one floating text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Armour {
    pub hp: f32,
    pub max: f32,
}

impl Armour {
    pub fn fraction(&self) -> f32 {
        (self.hp / self.max).clamp(0.0, 1.0)
    }
}

/// The armour a floating text shows, if it is an LBA or an LLCS2 one.
pub(crate) fn parse(text: &str) -> Option<Armour> {
    if text.contains("[LBA]") {
        // the first bracket holding "number/number": [250/250]
        return text
            .split('[')
            .skip(1)
            .filter_map(|part| part.split_once(']'))
            .find_map(|(inside, _)| {
                let (hp, max) = inside.split_once('/')?;
                armour(hp, max)
            });
    }
    if text.contains(['▰', '▱']) {
        // "▰▰▱ 3000 ⁄ 5000": the number before and after the fraction slash
        let (before, after) = text.split_once('⁄')?;
        return armour(before.split_whitespace().last()?, after.split_whitespace().next()?);
    }
    None
}

fn armour(hp: &str, max: &str) -> Option<Armour> {
    let hp: f32 = hp.trim().parse().ok().filter(|v: &f32| v.is_finite())?;
    let max: f32 = max.trim().parse().ok().filter(|v: &f32| v.is_finite() && *v > 0.0)?;
    Some(Armour {
        hp: hp.clamp(0.0, max),
        max,
    })
}

/// The vehicle our avatar is seated in, and its armour: None when standing,
/// or when no prim of the seat's linkset shows an armour text.
pub(crate) fn seated(world: &World) -> Option<(Uuid, Armour)> {
    let objects = &world.objects;
    let avatar = objects.get(objects.index_of_uuid(&world.agent_id)?)?;
    let seat = objects.parent_of(avatar)?;
    let root_index = objects.linkset_root(seat);
    let root = objects.get(root_index)?;
    if root.is_avatar() {
        return None;
    }
    let armour = std::iter::once(root_index)
        .chain(objects.children_of(&root.key).iter().copied())
        .filter_map(|i| objects.get(i))
        .filter(|o| !o.is_avatar() && !o.text.is_empty())
        .find_map(|o| parse(&crate::ui::hud::hover_text(world, o.full_id, false, &o.text)))?;
    Some((root.full_id, armour))
}

/// What the bar remembers between frames: the last reading of the vehicle,
/// to light the edge when the armour drops.
#[derive(Default)]
pub(crate) struct Tracker {
    last: Option<(Uuid, f32)>,
    hit_at: Option<Instant>,
}

impl Tracker {
    /// Takes this frame's reading; true while the edge shows a hit.
    pub fn update(&mut self, reading: Option<(Uuid, Armour)>, now: Instant) -> bool {
        match reading {
            Some((vehicle, armour)) => {
                if let Some((before, hp)) = self.last
                    && before == vehicle
                    && armour.hp < hp
                {
                    self.hit_at = Some(now);
                }
                self.last = Some((vehicle, armour.hp));
            }
            None => {
                self.last = None;
                self.hit_at = None;
            }
        }
        self.hit_at
            .is_some_and(|at| now.saturating_duration_since(at).as_secs_f32() < HIT_SECONDS)
    }
}

/// The colour of the bar: the theme's success, warning and danger.
pub(crate) fn tint(p: &Palette, fraction: f32) -> egui::Color32 {
    if fraction > 0.5 {
        p.success
    } else if fraction > 0.25 {
        p.warn
    } else {
        p.danger
    }
}

/// The bar, centred over the bottom of the window, while seated in an
/// armoured vehicle.
pub(crate) fn show(ctx: &egui::Context, p: &Palette, world: &World, tracker: &mut Tracker, now: Instant) {
    let reading = seated(world);
    let hit = tracker.update(reading, now);
    let Some((_, armour)) = reading else {
        return;
    };
    let rect = ctx.content_rect();
    let response = egui::Area::new(egui::Id::new("combat-vehicle-armour"))
        .pivot(Align2::CENTER_CENTER)
        .fixed_pos(egui::pos2(rect.center().x, rect.bottom() - FROM_BOTTOM))
        .order(egui::Order::Foreground)
        .interactable(false)
        .show(ctx, |ui| {
            crate::ui::widgets::overlay(ui, p, egui::Margin::symmetric(10, 6), |ui| {
                ui.set_width(WIDTH);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(tr!("combat-vehicle-armour-label")).small().color(p.muted));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let numbers = aurora_i18n::number_text(&format!("{:.0} / {:.0}", armour.hp, armour.max));
                        ui.label(egui::RichText::new(numbers).strong().color(p.ink));
                    });
                });
                crate::ui::widgets::progress(
                    ui,
                    p,
                    "combat-vehicle-armour",
                    armour.fraction(),
                    WIDTH,
                    "",
                    Some(tint(p, armour.fraction())),
                );
            })
        });
    if hit {
        ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("combat-vehicle-hit")))
            .rect_stroke(
                response.response.rect,
                ctx.global_style().visuals.window_corner_radius,
                egui::Stroke::new(2.0, p.danger),
                egui::StrokeKind::Outside,
            );
        ctx.request_repaint();
    }
}

/// The floating text of a stock LBA v2.32 prim (`handlehp()`), for the demo
/// and the tests.
pub(crate) fn lba_text(hp: f32, max: f32) -> String {
    let filled = ((hp / max).clamp(0.0, 1.0) * 10.0).ceil() as usize;
    format!(
        "[LBA] \n [{}/{}] \n [{}{}]",
        hp as i64,
        max as i64,
        "█".repeat(filled),
        "-".repeat(10 - filled)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stock_lba_text_gives_its_hit_points() {
        assert_eq!(parse(&lba_text(250.0, 250.0)), Some(Armour { hp: 250.0, max: 250.0 }));
        assert_eq!(parse("[LBA] \n [180/250] \n [████████--]"), Some(Armour { hp: 180.0, max: 250.0 }));
        // a maker's own colours or extra lines around the same brackets
        assert_eq!(parse("Tank Mk II\n[LBA]\n[ 40 / 300 ]"), Some(Armour { hp: 40.0, max: 300.0 }));
    }

    #[test]
    fn an_llcs2_text_gives_its_hit_points() {
        assert_eq!(parse("▰▰▰▱▱ 3000 ⁄ 5000"), Some(Armour { hp: 3000.0, max: 5000.0 }));
    }

    #[test]
    fn other_texts_are_not_armour() {
        for text in [
            "",
            "Free sit",
            "[250/250]",
            "[LBA]",
            "[LBA] [abc/250]",
            "[LBA] [10/0]",
            "[LBA] [NaN/250]",
            "3000 ⁄ 5000",
            "▰▰▱",
        ] {
            assert_eq!(parse(text), None, "{text:?}");
        }
    }

    #[test]
    fn hit_points_stay_within_the_maximum() {
        assert_eq!(parse("[LBA] [-5/100]").map(|a| a.hp), Some(0.0));
        assert_eq!(parse("[LBA] [150/100]").map(|a| a.fraction()), Some(1.0));
    }

    #[test]
    fn the_edge_lights_when_the_same_vehicle_loses_armour() {
        let now = Instant::now();
        let tank = Uuid::from_u128(1);
        let other = Uuid::from_u128(2);
        let full = Armour { hp: 250.0, max: 250.0 };
        let hurt = Armour { hp: 180.0, max: 250.0 };
        let mut tracker = Tracker::default();
        assert!(!tracker.update(Some((tank, full)), now), "first reading");
        assert!(tracker.update(Some((tank, hurt)), now), "armour dropped");
        let later = now + std::time::Duration::from_secs(1);
        assert!(!tracker.update(Some((tank, hurt)), later), "the flash fades");
        // another vehicle with less armour is not a hit
        assert!(!tracker.update(Some((other, Armour { hp: 10.0, max: 250.0 })), later));
        // repairs are not hits either
        assert!(!tracker.update(Some((other, Armour { hp: 50.0, max: 250.0 })), later));
        assert!(!tracker.update(None, later));
    }

    #[test]
    fn the_bar_turns_from_success_to_danger() {
        let p = crate::theme::Theme::default().skin_palette();
        assert_eq!(tint(&p, 1.0), p.success);
        assert_eq!(tint(&p, 0.4), p.warn);
        assert_eq!(tint(&p, 0.1), p.danger);
    }
}
