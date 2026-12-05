//! The tactical look of the mini-map, while Combat mode is on and
//! Combat › Mini-map › Tactical look is switched on.
//!
//! Terrain and map tiles say little about cover where fights happen (builds
//! and skyboxes), so this look leaves them out: a plain dark ground, the
//! outlines of the blocks around you (solid at your level, dashed above you,
//! faint below you), a lettered grid anchored to each region so that a squad
//! can call a cell ("C3"), contacts in hostile and ally colours with a short
//! tag, and the places of recent deaths as danger zones.
//!
//! Only your level is drawn: `Settings::level_band` metres above and below
//! you (100 by default). A sim with two groups of builds at different
//! heights (a ground build and a skybox) shows one of them, with a marker
//! saying how far the other one is. Avatars past the band are drawn hollow,
//! with their height difference.
//!
//! It reads like a radar: a round disc centred on you and turned so that
//! your look direction points up, a compass bezel (ticks, N E S W), faint
//! range rings and a crosshair. Only the sim you are on is drawn: its grid,
//! its blocks and the avatars in it; an avatar of that sim past the edge of
//! the disc (the map zoomed in) is a pin on the bezel at its bearing, with
//! its distance. The wheel zooms as on the classic map.
//!
//! Vulpex only: Firestorm has no such map. It draws what the viewer already
//! knows and writes nothing anywhere. Aurora's `ui::minimap::MiniMap::draw`
//! calls in through short hooks (`active`, `Cache::under`, `contact`,
//! `Cache::take`, `Cache::pin`, `Cache::ping_names`, `me`, `me_area`,
//! `Cache::over`).
use super::tactical::Settings;
use crate::{ui::minimap::View, world::World};
use aurora_i18n::tr;
use egui::{Align2, Color32, FontId, Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};
use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use uuid::Uuid;

/// The look of the mini-map in Combat mode.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub(crate) enum Style {
    /// Aurora's map, with the Combat dots, pings and markers.
    Classic,
    /// This module's map.
    #[default]
    Tactical,
}

/// The default and the bounds of `Settings::level_band`, in metres.
pub(crate) const LEVEL_BAND: f32 = 100.0;
pub(crate) const LEVEL_BAND_MIN: f32 = 5.0;
pub(crate) const LEVEL_BAND_MAX: f32 = 500.0;

/// Above your feet and below your head: the slice of a block that makes it
/// stand at your level (the avatar's position is its middle, about 0.9 m
/// above the feet). A floor under you stays "below".
const FEET: f32 = 0.6;
const HEAD: f32 = 1.0;
/// Blocks smaller than this on every side are left out: props, not cover.
const MIN_SIDE: f32 = 1.0;
/// A build past the band is named by the marker only from this size up.
const BUILD_SIDE: f32 = 4.0;
/// Beyond the band, how much farther blocks are still gathered for the
/// marker of the other level.
const MARKER_REACH: f32 = 400.0;
const MAX_BLOCKS: usize = 8000;
const REFRESH: Duration = Duration::from_millis(500);
const RECENTER_M: f64 = 8.0;
/// Grid cells, in metres, anchored to the south-west corner of each region.
pub(crate) const CELL: f64 = 32.0;
/// How long the place of a death stays a danger zone, and its radius.
const DANGER_SECONDS: f32 = 45.0;
const DANGER_RADIUS_M: f32 = 12.0;

const FLAGS_PHANTOM: u32 = 1 << 10;
const FLAGS_TEMPORARY_ON_REZ: u32 = 1 << 29;

// theme-guard: content — the tactical map's own colours, over its own dark ground (Vulpex brand: Graphite, Chalk, Copper, Apricot)
const GROUND: Color32 = Color32::from_rgb(15, 17, 20);
const GRID: Color32 = Color32::from_rgba_premultiplied(29, 29, 28, 30);
const GRID_TEXT: Color32 = Color32::from_rgb(168, 162, 156);
const BLOCK_FILL: Color32 = Color32::from_rgb(58, 63, 70);
const BLOCK_EDGE: Color32 = Color32::from_rgb(201, 195, 188);
const BELOW_FILL: Color32 = Color32::from_rgb(34, 38, 43);
const ABOVE_EDGE: Color32 = Color32::from_rgba_premultiplied(118, 114, 110, 150);
pub(crate) const HOSTILE: Color32 = Color32::from_rgb(255, 90, 90);
const COPPER: Color32 = Color32::from_rgb(241, 139, 83);
const APRICOT: Color32 = Color32::from_rgb(255, 209, 168);
const CHALK: Color32 = Color32::from_rgb(250, 245, 239);
const PLATE: Color32 = Color32::from_rgba_premultiplied(20, 22, 25, 220);
const OUTLINE: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 200);
const BEZEL: Color32 = Color32::from_rgba_premultiplied(9, 10, 12, 225);
const RANGE: Color32 = Color32::from_rgba_premultiplied(60, 35, 21, 60);

/// The width of the compass bezel around the radar disc, in points.
const BEZEL_W: f32 = 14.0;

/// The radius of the radar disc in `rect`.
pub(crate) fn radar_radius(rect: Rect) -> f32 {
    (rect.width().min(rect.height()) * 0.5 - BEZEL_W).max(10.0)
}

/// The south-west corner and the size of the sim you are on, in global
/// metres.
pub(crate) fn main_bounds(world: &World) -> Option<[f64; 4]> {
    let h = world.main_region?;
    let (ox, oy) = aurora_net::handle_to_origin(h);
    let (w, d) = world
        .regions
        .get(&h)
        .map_or((256, 256), |r| (r.heightmap.size_x.max(256), r.heightmap.size_y.max(256)));
    Some([ox as f64, oy as f64, w as f64, d as f64])
}

/// Whether `g` (global metres) lies in the sim of `bounds` (`main_bounds`);
/// with no sim known yet, everything does.
pub(crate) fn in_sim(bounds: Option<[f64; 4]>, g: (f64, f64)) -> bool {
    bounds.is_none_or(|[x, y, w, d]| g.0 >= x && g.0 < x + w && g.1 >= y && g.1 < y + d)
}

/// The direction from the disc's `center` towards `at`, when `at` lies past
/// `radius`: where its pin goes on the bezel.
pub(crate) fn ring_direction(center: Pos2, radius: f32, at: Pos2) -> Option<Vec2> {
    let d = at - center;
    (d.length() > radius && d.length() > 1e-3).then(|| d.normalized())
}

/// An avatar of your sim past the edge of the disc.
#[derive(Clone, Debug)]
pub(crate) struct Pin {
    dir: Vec2,
    color: Color32,
    distance: f32,
}

/// Whether the mini-map takes the tactical look this frame.
pub(crate) fn active(cfg: &Settings) -> bool {
    cfg.available() && cfg.map_style == Style::Tactical
}

/// `Settings::level_band`, within bounds whatever the file said.
pub(crate) fn band(cfg: &Settings) -> f32 {
    if cfg.level_band.is_finite() {
        cfg.level_band.clamp(LEVEL_BAND_MIN, LEVEL_BAND_MAX)
    } else {
        LEVEL_BAND
    }
}

/// Where a block stands against your height.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub(crate) enum Level {
    Below,
    Here,
    Above,
    /// Past the band: another level, not drawn.
    Hidden,
}

/// `bottom` and `top` of a block against `z`, the avatar's height.
pub(crate) fn level(bottom: f32, top: f32, z: f32, band: f32) -> Level {
    if bottom > z + band || top < z - band {
        Level::Hidden
    } else if bottom > z + HEAD {
        Level::Above
    } else if top < z - FEET {
        Level::Below
    } else {
        Level::Here
    }
}

/// One block seen from above: the outline of its box, in global metres,
/// and its height span (region metres).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Block {
    pub outline: Vec<[f64; 2]>,
    pub bottom: f32,
    pub top: f32,
    pub side: f32,
    area: f32,
}

/// The box of a prim (`scale`, turned by `rotation` around `position`) seen
/// from above: its outline (render metres) and its lowest and highest point.
pub(crate) fn footprint(position: Vec3, rotation: Quat, scale: Vec3) -> (Vec<[f64; 2]>, f32, f32) {
    let mut points = Vec::with_capacity(8);
    let (mut bottom, mut top) = (f32::MAX, f32::MIN);
    for corner in 0..8 {
        let unit = Vec3::new(
            if corner & 1 == 0 { -0.5 } else { 0.5 },
            if corner & 2 == 0 { -0.5 } else { 0.5 },
            if corner & 4 == 0 { -0.5 } else { 0.5 },
        );
        let p = position + rotation * (unit * scale);
        bottom = bottom.min(p.z);
        top = top.max(p.z);
        points.push([p.x as f64, p.y as f64]);
    }
    (convex_hull(points), bottom, top)
}

/// The convex outline of `points`, counter-clockwise (Andrew's monotone chain).
pub(crate) fn convex_hull(mut points: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    points.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    points.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6);
    if points.len() < 3 {
        return points;
    }
    let cross = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
    let mut hull: Vec<[f64; 2]> = Vec::with_capacity(points.len() * 2);
    for pass in 0..2 {
        let start = hull.len();
        let iter: Box<dyn Iterator<Item = &[f64; 2]>> = if pass == 0 {
            Box::new(points.iter())
        } else {
            Box::new(points.iter().rev())
        };
        for &p in iter {
            while hull.len() >= start + 2 && cross(hull[hull.len() - 2], hull[hull.len() - 1], p) <= 1e-9 {
                hull.pop();
            }
            hull.push(p);
        }
        hull.pop();
    }
    hull
}

fn area(outline: &[[f64; 2]]) -> f32 {
    let n = outline.len();
    let twice: f64 = (0..n)
        .map(|i| {
            let (a, b) = (outline[i], outline[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    (twice.abs() * 0.5) as f32
}

/// The column letters of a grid cell: A to Z, then AA, AB…
pub(crate) fn column_letters(mut column: usize) -> String {
    let mut out = Vec::new();
    loop {
        out.push(b'A' + (column % 26) as u8);
        if column < 26 {
            break;
        }
        column = column / 26 - 1;
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

/// The name of the cell at `local` (region metres) in a region `size_y`
/// metres deep: columns from the west (A), rows from the north (1), so that
/// it reads like a printed map.
pub(crate) fn cell_name(local_x: f32, local_y: f32, size_y: u32) -> String {
    let rows = (size_y as f64 / CELL).ceil().max(1.0) as usize;
    let column = (local_x.max(0.0) as f64 / CELL) as usize;
    let from_south = ((local_y.max(0.0) as f64 / CELL) as usize).min(rows - 1);
    format!("{}{}", column_letters(column), rows - from_south)
}

/// A death seen in Combat: its place stays a danger zone for a while.
#[derive(Clone, Debug)]
pub(crate) struct Danger {
    /// Global metres.
    pub position: [f64; 3],
    pub at: Instant,
}

/// After a Combat death: the place where `target` stood becomes a danger
/// zone, when the viewer sees that avatar.
pub(crate) fn mark_danger(cfg: &mut Settings, world: &World, target: Uuid, now: Instant) {
    let Some((_, pos, _)) = crate::ui::minimap::avatars(world).into_iter().find(|(id, _, _)| *id == target) else {
        return;
    };
    let (x, y) = crate::ui::minimap::to_global(world, pos);
    prune_danger(&mut cfg.session.danger, now);
    cfg.session.danger.push(Danger {
        position: [x, y, pos.z as f64],
        at: now,
    });
}

fn prune_danger(danger: &mut Vec<Danger>, now: Instant) {
    danger.retain(|d| now.duration_since(d.at).as_secs_f32() < DANGER_SECONDS);
    // a long fight keeps the newest
    let extra = danger.len().saturating_sub(64);
    danger.drain(..extra);
}

/// The blocks around the map, gathered twice a second (the world's
/// objects move little between two looks).
#[derive(Default)]
pub(crate) struct Cache {
    blocks: Vec<Block>,
    built: Option<Instant>,
    center: (f64, f64),
    half_m: f64,
    z: f32,
    /// This frame's pins, drawn on the bezel by `over`.
    pins: Vec<Pin>,
    /// This frame's places of you and the contacts with their tags, which
    /// the ping names keep clear of.
    taken: Vec<Rect>,
}

impl Cache {
    /// An avatar of your sim past the edge of the disc: a pin on the bezel
    /// at its bearing, `distance` metres away.
    pub(crate) fn pin(&mut self, dir: Vec2, color: Color32, distance: f32) {
        self.pins.push(Pin { dir, color, distance });
    }

    /// A place a ping name must not cover (a contact and its tag, you).
    pub(crate) fn take(&mut self, area: Rect) {
        self.taken.push(area);
    }

    /// The ping names of this frame, kept inside `disc` and off what was
    /// taken.
    pub(crate) fn ping_names(&mut self, disc: (Pos2, f32)) -> PingNames<'_> {
        PingNames {
            disc,
            taken: &mut self.taken,
        }
    }

    fn refresh(&mut self, world: &World, center: (f64, f64), half_m: f64, z: f32, band: f32, now: Instant) {
        let stale = self.built.is_none_or(|t| now.duration_since(t) >= REFRESH)
            || (self.center.0 - center.0).hypot(self.center.1 - center.1) > RECENTER_M
            || half_m > self.half_m
            || (z - self.z).abs() > band * 0.5;
        if !stale {
            return;
        }
        let reach = half_m * 1.25 + 16.0;
        self.blocks = gather(world, center, reach, z, band + MARKER_REACH);
        self.built = Some(now);
        self.center = center;
        self.half_m = reach;
        self.z = z;
    }

    /// Under the avatars: the ground, the grid, the blocks of your level and
    /// the danger zones.
    pub(crate) fn under(&mut self, painter: &egui::Painter, view: &View, rect: Rect, world: &World, cfg: &mut Settings, now: Instant) {
        self.pins.clear();
        self.taken.clear();
        // the disc only: past it the world shows through
        let (c, radius) = (view.center, radar_radius(rect));
        painter.circle_filled(c, radius, GROUND);
        grid(painter, view, rect, world);
        range_rings(painter, view, rect);
        let z = world.agent.position.z;
        let band = band(cfg);
        let half_m = (rect.width().hypot(rect.height()) * 0.5 / view.ppm.max(1e-3)) as f64;
        self.refresh(world, view.to_global(rect.center()), half_m, z, band, now);
        // below first, then your level, then what is above as outlines
        for wanted in [Level::Below, Level::Here, Level::Above] {
            for b in self.blocks.iter().filter(|b| level(b.bottom, b.top, z, band) == wanted) {
                let pts: Vec<Pos2> = b.outline.iter().map(|p| view.to_screen(p[0], p[1])).collect();
                if pts.len() < 3 || !Rect::from_points(&pts).intersects(rect) {
                    continue;
                }
                let pts = clip_to_disc(pts, c, radius);
                if pts.len() < 3 {
                    continue;
                }
                match wanted {
                    Level::Below => painter.add(Shape::convex_polygon(pts, BELOW_FILL, Stroke::NONE)),
                    Level::Here => painter.add(Shape::convex_polygon(pts, BLOCK_FILL, Stroke::new(1.2, BLOCK_EDGE))),
                    _ => {
                        let mut closed = pts;
                        closed.push(closed[0]);
                        painter.extend(Shape::dashed_line(&closed, Stroke::new(1.0, ABOVE_EDGE), 4.0, 3.0));
                        continue;
                    }
                };
            }
        }
        prune_danger(&mut cfg.session.danger, now);
        for d in &cfg.session.danger {
            let fade = 1.0 - now.duration_since(d.at).as_secs_f32() / DANGER_SECONDS;
            danger_zone(
                painter,
                view.to_screen(d.position[0], d.position[1]),
                DANGER_RADIUS_M * view.ppm,
                fade,
                (c, radius),
            );
        }
    }

    /// Over everything: the bezel round the disc and its pins, then, at the
    /// bottom of the disc, your cell with the radar's range and the markers
    /// of the other levels. Nothing is drawn past the bezel.
    pub(crate) fn over(&self, painter: &egui::Painter, view: &View, rect: Rect, world: &World, cfg: &Settings) {
        bezel(painter, view, rect);
        let (c, radius) = (view.center, radar_radius(rect));
        let font = FontId::proportional(9.0);
        for pin in &self.pins {
            let n = vec2(-pin.dir.y, pin.dir.x);
            let tip = c + pin.dir * (radius + 9.0);
            let base = c + pin.dir * (radius - 1.0);
            let tri = vec![tip, base + n * 5.0, base - n * 5.0];
            painter.add(Shape::convex_polygon(tri, pin.color, Stroke::new(1.0, OUTLINE)));
            let text = tr!("tactical-map-meters", value = format!("{:.0}", pin.distance));
            let at = c + pin.dir * (radius - 11.0);
            painter.text(at + vec2(1.0, 1.0), Align2::CENTER_CENTER, &text, font.clone(), OUTLINE);
            painter.text(at, Align2::CENTER_CENTER, &text, font.clone(), pin.color);
        }

        let me = world.agent.position;
        let size_y = world
            .main_region
            .and_then(|h| world.regions.get(&h))
            .map_or(256, |r| r.heightmap.size_y.max(256));
        let small = FontId::proportional(10.0);
        // stacked upwards from the bottom of the disc
        let mut y = c.y + radius - 4.0;
        let range = tr!("tactical-map-meters", value = format!("{:.0}", radius / view.ppm.max(1e-3)));
        let cell = format!("{} · {range}", cell_name(me.x, me.y, size_y));
        y = chip(painter, pos2(c.x, y), &cell, CHALK, &small).top() - 2.0;

        let band = band(cfg);
        let (mut above, mut below) = (None::<f32>, None::<f32>);
        for b in self.blocks.iter().filter(|b| b.side >= BUILD_SIDE) {
            if level(b.bottom, b.top, me.z, band) != Level::Hidden {
                continue;
            }
            if b.bottom > me.z {
                above = Some(above.map_or(b.bottom - me.z, |a| a.min(b.bottom - me.z)));
            } else {
                below = Some(below.map_or(me.z - b.top, |a| a.min(me.z - b.top)));
            }
        }
        if let Some(d) = above {
            let text = tr!("tactical-map-build-above", distance = format!("{d:.0}"));
            y = chip(painter, pos2(c.x, y), &text, APRICOT, &small).top() - 2.0;
        }
        if let Some(d) = below {
            let text = tr!("tactical-map-build-below", distance = format!("{d:.0}"));
            chip(painter, pos2(c.x, y), &text, APRICOT, &small);
        }
    }
}

/// The blocks within `reach` metres of `center` and `vertical` metres of
/// `z`, the biggest first, as many as the map draws.
fn gather(world: &World, center: (f64, f64), reach: f64, z: f32, vertical: f32) -> Vec<Block> {
    let mut blocks = Vec::new();
    let Some((ox, oy)) = world.main_origin() else {
        return blocks;
    };
    for (_, o) in world.objects.iter() {
        // the sim you are on only
        if Some(o.key.region) != world.main_region {
            continue;
        }
        if o.pcode != aurora_prim::params::LL_PCODE_VOLUME || o.update_flags & (FLAGS_PHANTOM | FLAGS_TEMPORARY_ON_REZ) != 0 {
            continue;
        }
        if o.scale.max_element() < MIN_SIDE || !o.scale.is_finite() {
            continue;
        }
        // children follow their root; attachments and seated objects are left out
        let (mut position, mut rotation) = (o.position, o.rotation);
        if o.parent_id != 0 {
            let Some(par) = world.objects.parent_of(o).and_then(|i| world.objects.get(i)) else {
                continue;
            };
            if par.is_avatar() || par.parent_id != 0 {
                continue;
            }
            position = par.position + par.rotation * o.position;
            rotation = par.rotation * o.rotation;
        }
        let Some(off) = world.region_offset(o.key.region) else {
            continue;
        };
        let position = position + off;
        let radius = o.scale.length() * 0.5;
        if (position.z - z).abs() > vertical + radius {
            continue;
        }
        let (gx, gy) = (ox as f64 + position.x as f64, oy as f64 + position.y as f64);
        if (gx - center.0).abs() > reach + radius as f64 || (gy - center.1).abs() > reach + radius as f64 {
            continue;
        }
        let (outline, bottom, top) = footprint(position, rotation, o.scale);
        if outline.len() < 3 {
            continue;
        }
        let outline: Vec<[f64; 2]> = outline.into_iter().map(|p| [p[0] + ox as f64, p[1] + oy as f64]).collect();
        let area = area(&outline);
        blocks.push(Block {
            outline,
            bottom,
            top,
            side: o.scale.max_element(),
            area,
        });
    }
    blocks.sort_by(|a, b| b.area.total_cmp(&a.area));
    blocks.truncate(MAX_BLOCKS);
    blocks
}

/// The direction on screen of the bearing `angle` (radians from the east,
/// counter-clockwise), however the map is turned.
fn screen_dir(view: &View, angle: f32) -> Vec2 {
    let (x, y) = view.cam;
    let d = view.to_screen(x + angle.cos() as f64, y + angle.sin() as f64) - view.to_screen(x, y);
    if d.length() > 1e-6 { d.normalized() } else { vec2(0.0, -1.0) }
}

/// The radar's faint copper range rings, at a third and two thirds of the
/// disc, with their distance, and its crosshair.
fn range_rings(painter: &egui::Painter, view: &View, rect: Rect) {
    let (c, radius) = (view.center, radar_radius(rect));
    let stroke = Stroke::new(1.0, RANGE);
    painter.line_segment([c - vec2(radius, 0.0), c + vec2(radius, 0.0)], stroke);
    painter.line_segment([c - vec2(0.0, radius), c + vec2(0.0, radius)], stroke);
    let font = FontId::proportional(9.0);
    for k in [1.0, 2.0] {
        let r = radius * k / 3.0;
        painter.circle_stroke(c, r, stroke);
        let metres = r / view.ppm.max(1e-3);
        let text = tr!("tactical-map-meters", value = format!("{metres:.0}"));
        painter.text(
            c + vec2(3.0, -r - 1.0),
            Align2::LEFT_BOTTOM,
            text,
            font.clone(),
            COPPER.gamma_multiply(0.7),
        );
    }
}

/// The bezel round the disc, the one band the radar darkens past it, and
/// the compass on it: a tick every 10°, a longer one every 45°, N E S W
/// turned with the map.
fn bezel(painter: &egui::Painter, view: &View, rect: Rect) {
    let (c, radius) = (view.center, radar_radius(rect));
    let outer = radius + BEZEL_W;
    let steps = 96;
    let mut mesh = egui::Mesh::default();
    for i in 0..=steps {
        let a = i as f32 / steps as f32 * std::f32::consts::TAU;
        let u = vec2(a.cos(), a.sin());
        mesh.colored_vertex(c + u * radius, BEZEL);
        mesh.colored_vertex(c + u * outer, BEZEL);
    }
    for i in 0..steps as u32 {
        let k = i * 2;
        mesh.add_triangle(k, k + 1, k + 3);
        mesh.add_triangle(k, k + 3, k + 2);
    }
    painter.add(Shape::mesh(mesh));
    painter.circle_stroke(c, radius, Stroke::new(1.5, COPPER));
    painter.circle_stroke(c, outer, Stroke::new(1.0, COPPER.gamma_multiply(0.5)));
    for deg in (0..360).step_by(10) {
        let u = screen_dir(view, (deg as f32).to_radians());
        let long = deg % 45 == 0;
        let len = if long { 7.0 } else { 3.5 };
        let stroke = Stroke::new(if long { 1.5 } else { 1.0 }, CHALK.gamma_multiply(if long { 0.8 } else { 0.4 }));
        painter.line_segment([c + u * (radius + 1.0), c + u * (radius + 1.0 + len)], stroke);
    }
    let font = FontId::proportional(10.0);
    for (key, deg) in [
        ("map-dir-e", 0.0f32),
        ("map-dir-n", 90.0),
        ("map-dir-w", 180.0),
        ("map-dir-s", 270.0),
    ] {
        let u = screen_dir(view, deg.to_radians());
        let color = if key == "map-dir-n" { APRICOT } else { CHALK };
        let label = match key {
            "map-dir-e" => tr!("map-dir-e"),
            "map-dir-n" => tr!("map-dir-n"),
            "map-dir-w" => tr!("map-dir-w"),
            _ => tr!("map-dir-s"),
        };
        let at = c + u * (radius + BEZEL_W * 0.5);
        painter.circle_filled(at, 6.5, BEZEL);
        painter.text(at, Align2::CENTER_CENTER, label, font.clone(), color);
    }
}

/// The segment `a`–`b` cut to the disc of `c` and `r`, if any of it lies
/// inside.
pub(crate) fn clip_segment(c: Pos2, r: f32, a: Pos2, b: Pos2) -> Option<[Pos2; 2]> {
    let d = b - a;
    let f = a - c;
    let qa = d.dot(d);
    if qa < 1e-9 {
        return (f.length() <= r).then_some([a, b]);
    }
    let qb = 2.0 * f.dot(d);
    let qc = f.dot(f) - r * r;
    let disc = qb * qb - 4.0 * qa * qc;
    if disc <= 0.0 {
        return None;
    }
    let root = disc.sqrt();
    let t0 = ((-qb - root) / (2.0 * qa)).max(0.0);
    let t1 = ((-qb + root) / (2.0 * qa)).min(1.0);
    (t0 < t1).then(|| [a + d * t0, a + d * t1])
}

/// The disc of `c` and `r` as a polygon fine enough for the map (64 sides),
/// counter-clockwise on screen.
fn disc_polygon(c: Pos2, r: f32) -> Vec<Pos2> {
    (0..64)
        .map(|i| {
            let a = -(i as f32) / 64.0 * std::f32::consts::TAU;
            c + vec2(a.cos(), a.sin()) * r
        })
        .collect()
}

/// A convex outline cut to the disc of `c` and `r` (Sutherland–Hodgman
/// against `disc_polygon`); empty when it lies outside.
pub(crate) fn clip_to_disc(points: Vec<Pos2>, c: Pos2, r: f32) -> Vec<Pos2> {
    if points.iter().all(|p| p.distance(c) <= r) {
        return points;
    }
    let edges = disc_polygon(c, r);
    // inside: on the same side of each edge as the centre
    let side = |a: Pos2, b: Pos2, p: Pos2| (b - a).x * (p - a).y - (b - a).y * (p - a).x;
    let mut out = points;
    for i in 0..edges.len() {
        let (a, b) = (edges[i], edges[(i + 1) % edges.len()]);
        let centre = side(a, b, c).signum();
        let input = std::mem::take(&mut out);
        let n = input.len();
        for j in 0..n {
            let (p, q) = (input[j], input[(j + 1) % n]);
            let (sp, sq) = (side(a, b, p) * centre, side(a, b, q) * centre);
            if sp >= 0.0 {
                out.push(p);
            }
            if (sp >= 0.0) != (sq >= 0.0) {
                let t = sp / (sp - sq);
                out.push(p + (q - p) * t);
            }
        }
        if out.is_empty() {
            break;
        }
    }
    out
}

/// The lettered grid of the sim you are on, cut to the disc, and the cell
/// names when the cells are big enough to hold them.
fn grid(painter: &egui::Painter, view: &View, rect: Rect, world: &World) {
    let px = (CELL as f32) * view.ppm;
    if px < 12.0 {
        return;
    }
    let (disc_c, disc_r) = (view.center, radar_radius(rect));
    let stroke = Stroke::new(1.0, GRID);
    let font = FontId::proportional(10.0);
    let line = |a: Pos2, b: Pos2| {
        if let Some(seg) = clip_segment(disc_c, disc_r, a, b) {
            painter.line_segment(seg, stroke);
        }
    };
    for r in world.regions.values().filter(|r| Some(r.handle) == world.main_region) {
        let (ox, oy) = aurora_net::handle_to_origin(r.handle);
        let (w, h) = (r.heightmap.size_x.max(256) as f64, r.heightmap.size_y.max(256) as f64);
        let (ox, oy) = (ox as f64, oy as f64);
        let bounds = Rect::from_points(&[
            view.to_screen(ox, oy),
            view.to_screen(ox + w, oy),
            view.to_screen(ox + w, oy + h),
            view.to_screen(ox, oy + h),
        ]);
        if !bounds.intersects(rect) {
            continue;
        }
        let (cols, rows) = ((w / CELL).ceil() as usize, (h / CELL).ceil() as usize);
        for c in 0..=cols {
            let x = ox + (c as f64 * CELL).min(w);
            line(view.to_screen(x, oy), view.to_screen(x, oy + h));
        }
        for row in 0..=rows {
            let y = oy + (row as f64 * CELL).min(h);
            line(view.to_screen(ox, y), view.to_screen(ox + w, y));
        }
        if px < 48.0 {
            continue;
        }
        for c in 0..cols {
            for row in 0..rows {
                let (x0, y1) = (ox + c as f64 * CELL, oy + ((row + 1) as f64 * CELL).min(h));
                let at = view.to_screen(x0 + 2.0, y1 - 2.0);
                if at.distance(disc_c) > disc_r - 12.0 {
                    continue;
                }
                let name = format!("{}{}", column_letters(c), rows - row);
                painter.text(at, Align2::LEFT_TOP, name, font.clone(), GRID_TEXT);
            }
        }
    }
}

/// A hatched, fading disk where someone died, cut to the radar's `disc`.
fn danger_zone(painter: &egui::Painter, c: Pos2, r: f32, fade: f32, disc: (Pos2, f32)) {
    let r = r.max(10.0);
    if c.distance(disc.0) > r + disc.1 {
        return;
    }
    let fade = fade.clamp(0.0, 1.0);
    let fill = clip_to_disc(disc_polygon(c, r), disc.0, disc.1);
    if fill.len() >= 3 {
        painter.add(Shape::convex_polygon(fill, HOSTILE.gamma_multiply(0.12 * fade), Stroke::NONE));
    }
    let hatch = Stroke::new(1.5, HOSTILE.gamma_multiply(0.45 * fade));
    let step = 7.0;
    let (dir, normal) = (vec2(1.0, -1.0).normalized(), vec2(1.0, 1.0).normalized());
    let mut d = -r + step * 0.5;
    while d < r {
        let half = (r * r - d * d).max(0.0).sqrt();
        let mid = c + normal * d;
        if let Some(seg) = clip_segment(disc.0, disc.1, mid - dir * half, mid + dir * half) {
            painter.line_segment(seg, hatch);
        }
        d += step;
    }
    // the dashed edge, in the runs that lie inside the disc
    let ring: Vec<Pos2> = (0..=48)
        .map(|i| {
            let a = i as f32 / 48.0 * std::f32::consts::TAU;
            c + vec2(a.cos(), a.sin()) * r
        })
        .collect();
    let edge = Stroke::new(1.2, HOSTILE.gamma_multiply(fade));
    let mut run: Vec<Pos2> = Vec::new();
    for p in ring {
        if p.distance(disc.0) <= disc.1 {
            run.push(p);
        } else if run.len() > 1 {
            painter.extend(Shape::dashed_line(&std::mem::take(&mut run), edge, 4.0, 3.0));
        } else {
            run.clear();
        }
    }
    if run.len() > 1 {
        painter.extend(Shape::dashed_line(&run, edge, 4.0, 3.0));
    }
}

/// Whether the pointer at `at` is over the radar (its disc or its bezel)
/// in `rect`: past it, the transparent corners take no click, wheel or
/// tooltip.
pub(crate) fn on_disc(rect: Rect, at: Pos2) -> bool {
    at.distance(rect.center()) <= radar_radius(rect) + BEZEL_W
}

/// Cut to the disc of `c` and `r` every shape painted on `painter`'s layer
/// since `from` (`painter_len`): the contacts, the Combat markers and pings,
/// their labels and the tracking beacon, so that nothing shows past the
/// radar. A shape wholly inside is kept as it is, one wholly outside goes;
/// the others are tessellated and their triangles cut, except text, which
/// goes rather than being sliced.
pub(crate) fn clip_painted(painter: &egui::Painter, from: usize, c: Pos2, r: f32) {
    let ctx = painter.ctx();
    let font_size = ctx.fonts(|f| f.font_image_size());
    let options = ctx.tessellation_options(|o| *o);
    let mut tess = egui::epaint::Tessellator::new(ctx.pixels_per_point(), options, font_size, Vec::new());
    let layer = painter.layer_id();
    ctx.graphics_mut(|g| {
        let list = g.entry(layer);
        for idx in from..list.next_idx().0 {
            list.mutate_shape(egui::layers::ShapeIdx(idx), |clipped| {
                let shape = std::mem::replace(&mut clipped.shape, Shape::Noop);
                clipped.shape = clip_shape(&mut tess, shape, c, r);
            });
        }
    });
}

/// The length of `painter`'s layer: what `clip_painted` starts from.
pub(crate) fn painter_len(painter: &egui::Painter) -> usize {
    painter.ctx().graphics_mut(|g| g.entry(painter.layer_id()).next_idx().0)
}

fn clip_shape(tess: &mut egui::epaint::Tessellator, shape: Shape, c: Pos2, r: f32) -> Shape {
    match shape {
        Shape::Noop | Shape::Callback(_) => shape,
        Shape::Vec(shapes) => Shape::Vec(shapes.into_iter().map(|s| clip_shape(tess, s, c, r)).collect()),
        shape => {
            let bounds = shape.visual_bounding_rect();
            if !bounds.is_finite() || bounds.is_negative() {
                return shape;
            }
            let corners = [bounds.left_top(), bounds.right_top(), bounds.right_bottom(), bounds.left_bottom()];
            if corners.iter().all(|p| p.distance(c) <= r) {
                return shape;
            }
            if bounds.distance_to_pos(c) > r || matches!(shape, Shape::Text(_)) {
                return Shape::Noop;
            }
            let mut mesh = egui::epaint::Mesh::default();
            tess.tessellate_shape(shape, &mut mesh);
            Shape::mesh(clip_mesh(&mesh, c, r))
        }
    }
}

/// The triangles of `mesh` cut to the disc of `c` and `r`, their texture
/// coordinates and colours carried along the cuts.
pub(crate) fn clip_mesh(mesh: &egui::epaint::Mesh, c: Pos2, r: f32) -> egui::epaint::Mesh {
    use egui::epaint::Vertex;
    let mut out = egui::epaint::Mesh::with_texture(mesh.texture_id);
    let edges = disc_polygon(c, r);
    let side = |a: Pos2, b: Pos2, p: Pos2| (b - a).x * (p - a).y - (b - a).y * (p - a).x;
    let lerp = |p: &Vertex, q: &Vertex, t: f32| {
        let ch = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
        Vertex {
            pos: p.pos + (q.pos - p.pos) * t,
            uv: p.uv + (q.uv - p.uv) * t,
            color: Color32::from_rgba_premultiplied(
                ch(p.color.r(), q.color.r()),
                ch(p.color.g(), q.color.g()),
                ch(p.color.b(), q.color.b()),
                ch(p.color.a(), q.color.a()),
            ),
        }
    };
    for tri in mesh.indices.as_chunks::<3>().0 {
        let Some(vs) = tri
            .iter()
            .map(|&i| mesh.vertices.get(i as usize).copied())
            .collect::<Option<Vec<Vertex>>>()
        else {
            continue;
        };
        if vs.iter().all(|v| v.pos.distance(c) <= r) {
            let base = out.vertices.len() as u32;
            out.vertices.extend(vs);
            out.indices.extend([base, base + 1, base + 2]);
            continue;
        }
        let mut poly = vs;
        for i in 0..edges.len() {
            let (a, b) = (edges[i], edges[(i + 1) % edges.len()]);
            let centre = side(a, b, c).signum();
            let input = std::mem::take(&mut poly);
            let n = input.len();
            for j in 0..n {
                let (p, q) = (&input[j], &input[(j + 1) % n]);
                let (sp, sq) = (side(a, b, p.pos) * centre, side(a, b, q.pos) * centre);
                if sp >= 0.0 {
                    poly.push(*p);
                }
                if (sp >= 0.0) != (sq >= 0.0) {
                    poly.push(lerp(p, q, sp / (sp - sq)));
                }
            }
            if poly.len() < 3 {
                break;
            }
        }
        if poly.len() < 3 {
            continue;
        }
        let base = out.vertices.len() as u32;
        for k in 1..poly.len() as u32 - 1 {
            out.indices.extend([base, base + k, base + k + 1]);
        }
        out.vertices.extend(poly);
    }
    out
}

/// The window behind the radar: nothing past the disc, so that the world
/// shows round it (no fill, no shadow, no border).
pub(crate) fn frame(frame: egui::Frame) -> egui::Frame {
    frame.fill(Color32::TRANSPARENT).shadow(egui::Shadow::NONE).stroke(Stroke::NONE)
}

/// A label on a dark plate, the middle of its bottom edge at `at`.
fn chip(painter: &egui::Painter, at: Pos2, text: &str, color: Color32, font: &FontId) -> Rect {
    let galley = painter.layout_no_wrap(text.to_owned(), font.clone(), color);
    let size = galley.size() + vec2(10.0, 4.0);
    let rect = Rect::from_min_size(at - vec2(size.x * 0.5, size.y), size);
    painter.rect_filled(rect, 0.0, PLATE);
    painter.galley(rect.min + vec2(5.0, 2.0), galley, color);
    rect
}

/// A height difference as the map writes it: "+312 m", "-40 m".
pub(crate) fn height_text(dz: f32) -> String {
    let sign = if dz >= 0.0 { "+" } else { "-" };
    tr!("tactical-map-meters", value = format!("{sign}{:.0}", dz.abs()))
}

/// An avatar on the tactical map: a square in `color` (an ally's colour,
/// or `HOSTILE`), a dark edge, a tag beside it. Past the level band it is
/// hollow and its tag ends with its height difference; within the band, a
/// small arrow says when it stands well above or below you.
pub(crate) fn contact(painter: &egui::Painter, at: Pos2, r: f32, color: Color32, dz: Option<f32>, band: f32, tag: &str) -> Rect {
    let s = r.clamp(3.5, 9.0);
    let square = Rect::from_center_size(at, vec2(s * 2.0, s * 2.0));
    let off_level = dz.is_some_and(|dz| dz.abs() > band);
    if off_level {
        painter.rect_stroke(square, 0.0, Stroke::new(2.0, color), egui::StrokeKind::Inside);
    } else {
        painter.rect_filled(square.expand(1.0), 0.0, OUTLINE);
        painter.rect_filled(square, 0.0, color);
        if let Some(dz) = dz.filter(|dz| dz.abs() > 3.0) {
            let (tip, base) = if dz > 0.0 { (-1.0, 1.0) } else { (1.0, -1.0) };
            let x = square.right() + 4.0;
            let tri = vec![
                pos2(x, at.y + tip * 4.0),
                pos2(x + 3.5, at.y + base * 2.0),
                pos2(x - 3.5, at.y + base * 2.0),
            ];
            painter.add(Shape::convex_polygon(tri, color, Stroke::NONE));
        }
    }
    let mut label = tag.to_owned();
    if let Some(dz) = dz.filter(|_| off_level) {
        if !label.is_empty() {
            label.push(' ');
        }
        label.push_str(&height_text(dz));
    }
    let mut area = square.expand(1.0);
    if !label.is_empty() {
        area = area.union(crate::ui::minimap::text_shadow(
            painter,
            pos2(square.right() + 9.0, at.y),
            Align2::LEFT_CENTER,
            &label,
            10.0,
            color,
        ));
    }
    area
}

/// The ping names on the radar: smaller than on the classic map, and moved
/// off your arrow and the contacts' tags (the classic map draws them under
/// the ping, where a ping at your feet covers you).
pub(crate) struct PingNames<'a> {
    disc: (Pos2, f32),
    taken: &'a mut Vec<Rect>,
}

impl PingNames<'_> {
    /// The name of a ping whose icon, `icon` pixels in radius, is at `at`.
    pub(crate) fn paint(&mut self, painter: &egui::Painter, at: Pos2, icon: f32, text: &str, color: Color32) {
        let size = painter
            .layout_no_wrap(text.to_owned(), FontId::proportional(PING_NAME), color)
            .size()
            + vec2(1.0, 1.0);
        let spot = ping_name_spot(at, icon + 3.0, size, self.disc, self.taken);
        crate::ui::minimap::text_shadow(painter, spot.min, Align2::LEFT_TOP, text, PING_NAME, color);
        self.taken.push(spot);
    }
}

/// Size of a ping name on the radar, points.
const PING_NAME: f32 = 10.0;

/// Where a ping name of `size` goes: beside the ping, `gap` pixels from its
/// centre, pushed away from the middle of the disc (where you are), or
/// turned around the ping until it sits inside the disc and off every
/// `taken` place. With no free place it takes the first one inside the disc
/// (past the disc the name would be cut away), then the outward one.
pub(crate) fn ping_name_spot(at: Pos2, gap: f32, size: Vec2, disc: (Pos2, f32), taken: &[Rect]) -> Rect {
    let (c, r) = disc;
    let out = at - c;
    let base = if out.length() > 1.0 { out.normalized() } else { vec2(0.0, -1.0) };
    let place = |dir: Vec2| {
        let reach = gap + dir.x.abs() * size.x * 0.5 + dir.y.abs() * size.y * 0.5;
        Rect::from_center_size(at + dir * reach, size)
    };
    let inside = |spot: &Rect| {
        [spot.left_top(), spot.right_top(), spot.left_bottom(), spot.right_bottom()]
            .iter()
            .all(|q| q.distance(c) <= r)
    };
    let spots: Vec<Rect> = [0.0_f32, 45.0, -45.0, 90.0, -90.0, 135.0, -135.0, 180.0]
        .into_iter()
        .map(|deg| place(egui::emath::Rot2::from_angle(deg.to_radians()) * base))
        .collect();
    spots
        .iter()
        .find(|spot| inside(spot) && !taken.iter().any(|t| t.intersects(**spot)))
        .or_else(|| spots.iter().find(|spot| inside(spot)))
        .copied()
        .unwrap_or(spots[0])
}

/// The place of your arrow (`me`), kept clear by the ping names.
pub(crate) fn me_area(view: &View, at: (f64, f64), r: f32) -> Rect {
    let s = r.clamp(5.0, 10.0) * 1.3 * 1.4 + 2.0;
    Rect::from_center_size(view.to_screen(at.0, at.1), vec2(s * 2.0, s * 2.0))
}

/// The tag of a contact: an ally's name, anyone else's distance from you.
pub(crate) fn tag(ally: bool, name: impl FnOnce() -> String, pos: Vec3, me: Vec3) -> String {
    if ally {
        name()
    } else {
        tr!("tactical-map-meters", value = format!("{:.0}", (pos - me).length()))
    }
}

/// You: a copper arrow along your heading (`yaw`, from the east, counter-
/// clockwise), wherever the map is turned.
pub(crate) fn me(painter: &egui::Painter, view: &View, at: (f64, f64), yaw: f32, r: f32) {
    let c = view.to_screen(at.0, at.1);
    let ahead = view.to_screen(at.0 + yaw.cos() as f64, at.1 + yaw.sin() as f64) - c;
    let f = if ahead.length() > 1e-4 {
        ahead.normalized()
    } else {
        vec2(0.0, -1.0)
    };
    let n = vec2(-f.y, f.x);
    let s = r.clamp(5.0, 10.0) * 1.3;
    let tip = c + f * s * 1.4;
    let left = c - f * s + n * s;
    let right = c - f * s - n * s;
    let notch = c - f * s * 0.4;
    painter.add(Shape::convex_polygon(vec![tip, left, notch], COPPER, Stroke::NONE));
    painter.add(Shape::convex_polygon(vec![tip, notch, right], COPPER, Stroke::NONE));
    painter.add(Shape::closed_line(vec![tip, left, notch, right], Stroke::new(1.5, CHALK)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_follows_the_avatar_and_the_band() {
        let z = 100.0;
        // a wall rising from your floor
        assert_eq!(level(99.0, 103.0, z, 100.0), Level::Here);
        // the floor you stand on
        assert_eq!(level(98.5, 99.1, z, 100.0), Level::Below);
        // the ceiling of the room
        assert_eq!(level(102.0, 102.5, z, 100.0), Level::Above);
        // a skybox 300 m up and the ground 150 m down: another level
        assert_eq!(level(400.0, 410.0, z, 100.0), Level::Hidden);
        assert_eq!(level(-60.0, -50.0, z, 100.0), Level::Hidden);
        // a tower that reaches your level from far below is at your level
        assert_eq!(level(-50.0, 120.0, z, 100.0), Level::Here);
        // just inside the band
        assert_eq!(level(199.0, 205.0, z, 100.0), Level::Above);
    }

    #[test]
    fn band_is_bounded() {
        let mut cfg = Settings::default();
        assert_eq!(band(&cfg), LEVEL_BAND);
        cfg.level_band = f32::NAN;
        assert_eq!(band(&cfg), LEVEL_BAND);
        cfg.level_band = 0.0;
        assert_eq!(band(&cfg), LEVEL_BAND_MIN);
        cfg.level_band = 1e9;
        assert_eq!(band(&cfg), LEVEL_BAND_MAX);
    }

    #[test]
    fn footprint_of_a_box_turned_on_its_vertical_axis() {
        let rot = Quat::from_rotation_z(std::f32::consts::FRAC_PI_4);
        let (outline, bottom, top) = footprint(Vec3::new(10.0, 20.0, 30.0), rot, Vec3::new(2.0, 2.0, 4.0));
        assert_eq!(outline.len(), 4);
        assert!((bottom - 28.0).abs() < 1e-4 && (top - 32.0).abs() < 1e-4);
        // a diamond: its corners on the axes, sqrt(2) from the centre
        let reach = outline.iter().map(|p| (p[0] - 10.0).hypot(p[1] - 20.0)).fold(0.0, f64::max);
        assert!((reach - 2f64.sqrt()).abs() < 1e-4);
        assert!((area(&outline) - 4.0).abs() < 1e-3);
    }

    #[test]
    fn footprint_of_a_tilted_box_is_its_shadow() {
        // a 4 m plank tilted 90° around x stands up: 4 m tall, 0.5 m deep
        let rot = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
        let (outline, bottom, top) = footprint(Vec3::ZERO, rot, Vec3::new(2.0, 4.0, 0.5));
        assert!((top - bottom - 4.0).abs() < 1e-4);
        assert!((area(&outline) - 1.0).abs() < 1e-3);
    }

    #[test]
    fn convex_hull_drops_inner_and_repeated_points() {
        let hull = convex_hull(vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0], [0.5, 0.5], [1.0, 1.0]]);
        assert_eq!(hull.len(), 4);
        assert!(!hull.contains(&[0.5, 0.5]));
        assert_eq!(convex_hull(vec![[1.0, 1.0], [1.0, 1.0]]).len(), 1);
    }

    #[test]
    fn cells_read_like_a_printed_map() {
        assert_eq!(column_letters(0), "A");
        assert_eq!(column_letters(25), "Z");
        assert_eq!(column_letters(26), "AA");
        assert_eq!(column_letters(27), "AB");
        // north-west corner of a 256 m region, then its south-east corner
        assert_eq!(cell_name(1.0, 255.0, 256), "A1");
        assert_eq!(cell_name(255.0, 1.0, 256), "H8");
        assert_eq!(cell_name(70.0, 180.0, 256), "C3");
        // out of the region's edges, the nearest cell
        assert_eq!(cell_name(-3.0, 300.0, 256), "A1");
        // a 512 m region has 16 rows
        assert_eq!(cell_name(0.0, 0.0, 512), "A16");
    }

    #[test]
    fn danger_zones_fade_out_and_stay_few() {
        let now = Instant::now();
        let mut danger: Vec<Danger> = (0..100)
            .map(|i| Danger {
                position: [i as f64, 0.0, 0.0],
                at: now,
            })
            .collect();
        prune_danger(&mut danger, now);
        assert_eq!(danger.len(), 64);
        assert_eq!(danger[0].position[0], 36.0);
        prune_danger(&mut danger, now + Duration::from_secs_f32(DANGER_SECONDS + 1.0));
        assert!(danger.is_empty());
    }

    #[test]
    fn only_the_current_sim_counts() {
        let sim = Some([256_000.0, 512_000.0, 256.0, 256.0]);
        assert!(in_sim(sim, (256_000.0, 512_000.0)));
        assert!(in_sim(sim, (256_255.9, 512_255.9)));
        // the neighbour to the east, and the one to the south
        assert!(!in_sim(sim, (256_256.0, 512_100.0)));
        assert!(!in_sim(sim, (256_100.0, 511_999.0)));
        // no sim known yet: nothing is left out
        assert!(in_sim(None, (0.0, 0.0)));
    }

    #[test]
    fn pins_go_on_the_ring_towards_the_avatar() {
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 160.0));
        let r = radar_radius(rect);
        assert_eq!(r, 80.0 - BEZEL_W);
        let c = rect.center();
        // inside the disc: drawn as a contact, no pin
        assert!(ring_direction(c, r, c + vec2(r - 1.0, 0.0)).is_none());
        // past it, to the north-east of the screen: a pin that way
        let dir = ring_direction(c, r, c + vec2(300.0, -300.0)).expect("a pin");
        assert!((dir.length() - 1.0).abs() < 1e-5);
        assert!(dir.x > 0.0 && dir.y < 0.0 && (dir.x + dir.y).abs() < 1e-5);
        // a tiny map keeps a disc
        assert_eq!(radar_radius(Rect::from_min_size(Pos2::ZERO, vec2(20.0, 20.0))), 10.0);
    }

    #[test]
    fn grid_lines_stop_at_the_edge_of_the_disc() {
        let c = pos2(100.0, 100.0);
        // a line through the middle keeps its chord
        let [a, b] = clip_segment(c, 50.0, pos2(0.0, 100.0), pos2(200.0, 100.0)).expect("a chord");
        assert!((a.x - 50.0).abs() < 1e-3 && (b.x - 150.0).abs() < 1e-3);
        // inside: unchanged
        let seg = clip_segment(c, 50.0, pos2(90.0, 90.0), pos2(110.0, 110.0)).expect("inside");
        assert_eq!(seg, [pos2(90.0, 90.0), pos2(110.0, 110.0)]);
        // one end out: cut there
        let [_, b] = clip_segment(c, 50.0, pos2(100.0, 100.0), pos2(100.0, 300.0)).expect("half");
        assert!((b.y - 150.0).abs() < 1e-3);
        // passing by, or a tangent: nothing
        assert!(clip_segment(c, 50.0, pos2(0.0, 0.0), pos2(200.0, 0.0)).is_none());
        assert!(clip_segment(c, 50.0, pos2(0.0, 50.0), pos2(200.0, 50.0)).is_none());
    }

    #[test]
    fn blocks_are_cut_to_the_disc() {
        let c = pos2(0.0, 0.0);
        let square = |h: f32, at: Pos2| vec![at + vec2(-h, -h), at + vec2(h, -h), at + vec2(h, h), at + vec2(-h, h)];
        // inside: kept as it is
        assert_eq!(clip_to_disc(square(10.0, c), c, 50.0), square(10.0, c));
        // far outside: gone
        assert!(clip_to_disc(square(10.0, pos2(200.0, 0.0)), c, 50.0).is_empty());
        // across the edge: every point within the disc
        let cut = clip_to_disc(square(20.0, pos2(50.0, 0.0)), c, 50.0);
        assert!(cut.len() >= 3);
        assert!(cut.iter().all(|p| p.distance(c) <= 50.0 + 1e-3), "{cut:?}");
        assert!(cut.iter().any(|p| p.x < 45.0));
        // bigger than the disc: the disc's outline
        let cover = clip_to_disc(square(500.0, c), c, 50.0);
        assert!(cover.len() >= 64);
        assert!(
            cover.iter().all(|p| p.distance(c) <= 50.0 + 1e-3 && p.distance(c) >= 49.9),
            "{cover:?}"
        );
    }

    #[test]
    fn painted_triangles_are_cut_to_the_disc() {
        use egui::epaint::{Mesh, Vertex};
        let c = pos2(0.0, 0.0);
        let v = |x: f32, y: f32, a: u8| Vertex {
            pos: pos2(x, y),
            uv: pos2(x / 100.0, y / 100.0),
            color: Color32::from_rgba_premultiplied(a, a, a, a),
        };
        // one triangle inside, one across the edge, one far outside
        let mesh = Mesh {
            vertices: vec![
                v(0.0, 0.0, 200),
                v(10.0, 0.0, 200),
                v(0.0, 10.0, 200),
                v(0.0, 0.0, 0),
                v(100.0, 0.0, 200),
                v(0.0, 100.0, 200),
                v(300.0, 300.0, 255),
                v(310.0, 300.0, 255),
                v(300.0, 310.0, 255),
            ],
            indices: (0..9).collect(),
            ..Mesh::default()
        };
        let cut = clip_mesh(&mesh, c, 50.0);
        assert!(cut.vertices.iter().all(|v| v.pos.distance(c) <= 50.0 + 1e-3));
        // the inside triangle is kept whole
        assert_eq!(&cut.vertices[..3], &mesh.vertices[..3]);
        // the cut one keeps a part, its colours and uvs carried along
        assert!(cut.indices.len() > 3 && cut.indices.len().is_multiple_of(3));
        let edge = cut
            .vertices
            .iter()
            .find(|v| (v.pos.x - 50.0).abs() < 0.5 && v.pos.y.abs() < 0.5)
            .expect("cut on the x axis");
        assert!((edge.uv.x - 0.5).abs() < 0.01);
        assert!((edge.color.a() as i32 - 100).abs() <= 2, "{:?}", edge.color);
        assert!(cut.indices.iter().all(|&i| (i as usize) < cut.vertices.len()));
    }

    #[test]
    fn the_corners_are_empty_space() {
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 200.0));
        assert!(on_disc(rect, rect.center()));
        // on the bezel
        assert!(on_disc(rect, pos2(100.0, 2.0)));
        // the corners
        assert!(!on_disc(rect, pos2(5.0, 5.0)));
        assert!(!on_disc(rect, pos2(195.0, 195.0)));
    }

    #[test]
    fn the_radar_turns_with_the_look_direction() {
        // looking north (rot 0): north is up; looking east: north is left
        let north_up = View::new(pos2(100.0, 100.0), (0.0, 0.0), 1.0, 0.0);
        let n = screen_dir(&north_up, std::f32::consts::FRAC_PI_2);
        assert!(n.y < -0.99, "{n:?}");
        let east_up = View::new(pos2(100.0, 100.0), (0.0, 0.0), 1.0, std::f32::consts::FRAC_PI_2);
        let e = screen_dir(&east_up, 0.0);
        assert!(e.y < -0.99, "{e:?}");
        let n = screen_dir(&east_up, std::f32::consts::FRAC_PI_2);
        assert!(n.x < -0.99, "{n:?}");
    }

    #[test]
    fn ping_names_keep_off_you_and_the_contacts() {
        let disc = (pos2(100.0, 100.0), 150.0);
        let size = vec2(60.0, 12.0);
        let me = Rect::from_center_size(disc.0, vec2(30.0, 30.0));
        // a ping right at your feet: its name leaves your arrow alone
        let spot = ping_name_spot(pos2(104.0, 98.0), 10.0, size, disc, &[me]);
        assert!(!spot.intersects(me), "{spot:?}");
        // a ping east of you: its name goes further east, away from you
        let east = ping_name_spot(pos2(130.0, 100.0), 10.0, size, disc, &[me]);
        assert!(east.left() > 130.0 && !east.intersects(me), "{east:?}");
        // a contact's tag where the name would go: it turns aside
        let tag = Rect::from_min_size(pos2(138.0, 90.0), vec2(40.0, 20.0));
        let aside = ping_name_spot(pos2(130.0, 100.0), 10.0, size, disc, &[me, tag]);
        assert!(!aside.intersects(tag) && !aside.intersects(me), "{aside:?}");
        // near the bezel it stays inside the disc, even with nowhere free
        let disc = (pos2(100.0, 100.0), 90.0);
        let edge = ping_name_spot(pos2(180.0, 100.0), 10.0, size, disc, &[me]);
        for q in [edge.left_top(), edge.right_top(), edge.left_bottom(), edge.right_bottom()] {
            assert!(q.distance(disc.0) <= disc.1, "{edge:?}");
        }
    }

    #[test]
    fn tags_name_allies_and_measure_the_others() {
        let me = Vec3::ZERO;
        assert_eq!(tag(true, || "Rook".into(), Vec3::new(3.0, 4.0, 0.0), me), "Rook");
        let other = tag(false, || unreachable!(), Vec3::new(3.0, 4.0, 0.0), me);
        assert!(other.contains('5'), "{other}");
        assert!(height_text(312.4).contains("+312"));
        assert!(height_text(-40.0).contains("-40"));
    }
}
