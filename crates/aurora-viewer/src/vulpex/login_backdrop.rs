//! Vulpex: a background picture of the user's choice for each saved account,
//! drawn by the wide login stage (`login_stage.rs`) in place of the account's
//! portrait. The account chips keep the portrait.
//!
//! The picture is read from a file the user picks, made at most
//! `MAX_SIDE` pixels on its longer side and kept as a PNG of the viewer's own
//! (`config_dir()/login-backgrounds/<hash of grid and name>.png`), so the
//! original may move or go. Nothing is sent anywhere. Demo mode keeps the
//! choice in memory only: the settings folder is shared by every viewer on
//! the PC (AGENTS.md, section 4).
//!
//! The file dialog, the decoding and the writing run on threads of their
//! own; the frame only polls their results.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc;

/// An account, as `login_accounts::Account::key` names it: grid and name.
pub(crate) type Key = (String, String);

/// The longest side kept: enough for a 4K screen's stage, small to load.
const MAX_SIDE: u32 = 2560;

/// Pictures the dialog offers.
const EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "webp", "bmp", "tga", "gif"];

enum Loaded {
    /// The account's picture read from disk, or None when it has none.
    Read(Key, Option<egui::ColorImage>),
    /// The picture chosen in the dialog.
    Chosen(Key, egui::ColorImage),
    /// The dialog closed without a picture (or one that could not be read).
    Cancelled,
}

#[derive(Default)]
pub struct State {
    textures: HashMap<Key, egui::TextureHandle>,
    /// Accounts read from disk already (with or without a picture).
    known: HashSet<Key>,
    channel: Option<(mpsc::Sender<Loaded>, mpsc::Receiver<Loaded>)>,
    /// An account's dialog is open: one at a time.
    choosing: bool,
    /// The account shown last and when it was first shown: the stage's
    /// entrance animation runs from there.
    shown: Option<(Key, f64)>,
}

impl State {
    fn sender(&mut self) -> mpsc::Sender<Loaded> {
        self.channel.get_or_insert_with(mpsc::channel).0.clone()
    }

    /// The results of the threads, as textures.
    fn poll(&mut self, ctx: &egui::Context) {
        let Some((_, rx)) = &self.channel else { return };
        let mut done = Vec::new();
        while let Ok(loaded) = rx.try_recv() {
            done.push(loaded);
        }
        for loaded in done {
            let (key, image) = match loaded {
                Loaded::Read(key, image) => (key, image),
                Loaded::Chosen(key, image) => {
                    self.choosing = false;
                    (key, Some(image))
                }
                Loaded::Cancelled => {
                    self.choosing = false;
                    continue;
                }
            };
            self.known.insert(key.clone());
            // a disk read with nothing never undoes a picture chosen meanwhile
            if let Some(image) = image {
                let texture = ctx.load_texture(
                    format!("vulpex-login-background-{}", file_name(&key)),
                    image,
                    egui::TextureOptions::LINEAR,
                );
                self.textures.insert(key, texture);
            }
        }
    }

    /// The account's own background picture, if it has one; the first call
    /// for an account starts reading it from disk.
    pub(crate) fn picture(&mut self, ctx: &egui::Context, key: &Key) -> Option<egui::TextureHandle> {
        self.poll(ctx);
        if !self.known.contains(key) {
            self.known.insert(key.clone());
            if !demo() {
                let tx = self.sender();
                let key = key.clone();
                let ctx = ctx.clone();
                let spawned = std::thread::Builder::new().name("vulpex-login-background".into()).spawn(move || {
                    let path = path(&key);
                    let image = path.exists().then(|| read(&path)).flatten();
                    let _ = tx.send(Loaded::Read(key, image));
                    ctx.request_repaint();
                });
                if let Err(e) = spawned {
                    log::warn!("login background: cannot start reading: {e}");
                }
            }
        }
        self.textures.get(key).cloned()
    }

    pub(crate) fn has_picture(&self, key: &Key) -> bool {
        self.textures.contains_key(key)
    }

    pub(crate) fn choosing(&self) -> bool {
        self.choosing
    }

    /// Opens the file dialog for the account; the picture chosen replaces
    /// its background once read.
    pub(crate) fn choose(&mut self, ctx: &egui::Context, key: Key, title: String) {
        if self.choosing {
            return;
        }
        let tx = self.sender();
        let ctx = ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("vulpex-login-background-dialog".into())
            .spawn(move || {
                let picked = rfd::FileDialog::new().set_title(&title).add_filter(&title, EXTENSIONS).pick_file();
                let image = picked.and_then(|source| {
                    let image = read(&source)?;
                    if !demo() {
                        save(&image, &path(&key));
                    }
                    Some(image)
                });
                // a dialog closed without a picture keeps what was there
                let _ = tx.send(match image {
                    Some(image) => Loaded::Chosen(key, image),
                    None => Loaded::Cancelled,
                });
                ctx.request_repaint();
            });
        match spawned {
            Ok(_) => self.choosing = true,
            Err(e) => log::warn!("login background: cannot open the file dialog: {e}"),
        }
    }

    /// Goes back to the account's portrait, and forgets the picture.
    pub(crate) fn reset(&mut self, key: &Key) {
        self.textures.remove(key);
        if !demo() {
            let path = path(key);
            if path.exists()
                && let Err(e) = std::fs::remove_file(&path)
            {
                log::warn!("login background: cannot remove {}: {e}", path.display());
            }
        }
    }

    /// Seconds since `key` became the account shown, for the entrance
    /// animation (0 on its first frame).
    pub(crate) fn shown_for(&mut self, key: &Key, now: f64) -> f32 {
        match &self.shown {
            Some((shown, since)) if shown == key => (now - since).max(0.0) as f32,
            _ => {
                self.shown = Some((key.clone(), now));
                0.0
            }
        }
    }
}

fn demo() -> bool {
    std::env::var_os("AURORA_DEMO").is_some()
}

/// FNV-1a, 64 bits: a file name that stays the same from one build to the
/// next (std's hasher does not promise it).
fn fnv(bytes: &[u8]) -> u64 {
    bytes
        .iter()
        .fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3))
}

fn file_name(key: &Key) -> String {
    let text = format!("{}\n{}", key.0.trim().to_lowercase(), key.1.trim().to_lowercase());
    format!("{:016x}.png", fnv(text.as_bytes()))
}

fn path(key: &Key) -> PathBuf {
    crate::settings::config_dir().join("login-backgrounds").join(file_name(key))
}

/// The longer side brought down to `MAX_SIDE`, the shape kept.
fn fitted(width: u32, height: u32) -> (u32, u32) {
    let longest = width.max(height);
    if longest <= MAX_SIDE || longest == 0 {
        return (width, height);
    }
    let k = MAX_SIDE as f64 / longest as f64;
    (
        ((width as f64 * k).round() as u32).max(1),
        ((height as f64 * k).round() as u32).max(1),
    )
}

fn read(path: &Path) -> Option<egui::ColorImage> {
    let image = match image::open(path) {
        Ok(image) => image,
        Err(e) => {
            log::warn!("login background: cannot read {}: {e}", path.display());
            return None;
        }
    };
    let (w, h) = fitted(image.width(), image.height());
    let image = if (w, h) == (image.width(), image.height()) {
        image
    } else {
        image.resize_exact(w, h, image::imageops::FilterType::Triangle)
    };
    let rgba = image.to_rgba8();
    Some(egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], rgba.as_raw()))
}

fn save(image: &egui::ColorImage, path: &Path) {
    let [w, h] = image.size;
    let bytes: Vec<u8> = image.pixels.iter().flat_map(|c| c.to_srgba_unmultiplied()).collect();
    let Some(buffer) = image::RgbaImage::from_raw(w as u32, h as u32, bytes) else {
        return;
    };
    if let Some(folder) = path.parent()
        && let Err(e) = std::fs::create_dir_all(folder)
    {
        log::warn!("login background: cannot create {}: {e}", folder.display());
        return;
    }
    if let Err(e) = buffer.save(path) {
        log::warn!("login background: cannot save {}: {e}", path.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(grid: &str, name: &str) -> Key {
        (grid.to_string(), name.to_string())
    }

    #[test]
    fn file_names_are_stable_and_per_account() {
        let a = file_name(&key("https://login.agni.lindenlab.com/cgi-bin/login.cgi", "Some Body"));
        assert_eq!(
            a,
            file_name(&key("https://login.agni.lindenlab.com/cgi-bin/login.cgi", " some body "))
        );
        assert_ne!(
            a,
            file_name(&key("https://login.aditi.lindenlab.com/cgi-bin/login.cgi", "Some Body"))
        );
        assert_ne!(
            a,
            file_name(&key("https://login.agni.lindenlab.com/cgi-bin/login.cgi", "Other Body"))
        );
        assert_eq!(fnv(b""), 0xcbf2_9ce4_8422_2325);
        assert!(a.ends_with(".png") && a.len() == 20);
    }

    #[test]
    fn big_pictures_are_brought_down_keeping_their_shape() {
        assert_eq!(fitted(1920, 1080), (1920, 1080));
        assert_eq!(fitted(5120, 2880), (2560, 1440));
        assert_eq!(fitted(3000, 6000), (1280, 2560));
        assert_eq!(fitted(0, 0), (0, 0));
    }

    #[test]
    fn the_entrance_restarts_when_another_account_is_shown() {
        let mut state = State::default();
        assert_eq!(state.shown_for(&key("g", "a"), 10.0), 0.0);
        assert_eq!(state.shown_for(&key("g", "a"), 10.5), 0.5);
        assert_eq!(state.shown_for(&key("g", "b"), 11.0), 0.0);
        assert_eq!(state.shown_for(&key("g", "b"), 12.0), 1.0);
    }
}
