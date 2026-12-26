//! A mod's look for the game's start: what the window shows from its first frame until the title,
//! and again under a resource reload, in place of Horizon's own mark. It is data, not code
//! (`assets/<mod id>/boot.json` in the mod's package), since no mod runs yet when the window opens.
use crate::hud::{HudAtlas, HudBatch, decode_image_bytes};
use crate::resource_source::ResourceSource;
use mod_api::{LoadingOverlayLogo, LoadingOverlayStyle};
use serde::Deserialize;
use std::sync::OnceLock;
use std::time::Instant;

/// The largest picture's side: what the boot screen's own atlas is wide.
const MAX_SIDE: u32 = 1024;
/// The largest file of a picture, the icon or the sound.
const MAX_FILE: u64 = 8 << 20;
const MAX_IMAGES: usize = 8;

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Anchor {
    #[default]
    Center,
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Anchor {
    /// Where along the free width and height the picture lies, 0 to 1.
    fn at(self) -> [f32; 2] {
        match self {
            Self::Center => [0.5, 0.5],
            Self::Top => [0.5, 0.0],
            Self::Bottom => [0.5, 1.0],
            Self::TopLeft => [0.0, 0.0],
            Self::TopRight => [1.0, 0.0],
            Self::BottomLeft => [0.0, 1.0],
            Self::BottomRight => [1.0, 1.0],
        }
    }
}

fn one() -> u32 {
    1
}
fn tick() -> u32 {
    100
}

/// A picture of the boot screen: a GUI sprite of the mod's own.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Image {
    /// `textures/gui/sprites/<sprite>.png` in the mod's namespace.
    sprite: String,
    /// How tall it is drawn, as a part of the window's smaller side.
    height: f32,
    #[serde(default)]
    anchor: Anchor,
    /// GUI pixels between it and the sides it is anchored to.
    #[serde(default)]
    margin: f32,
    /// How many frames the picture holds, one under the other, and each one's milliseconds.
    #[serde(default = "one")]
    frames: u32,
    #[serde(default = "tick")]
    frame_ms: u32,
    /// Milliseconds it takes to appear.
    #[serde(default)]
    fade_ms: u32,
}

/// `boot.json`. Colours are `#RRGGBB`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    background: String,
    bar_fill: Option<String>,
    bar_border: Option<String>,
    bar_background: Option<String>,
    #[serde(default)]
    images: Vec<Image>,
    /// `sounds/<sound>.ogg` in the mod's namespace, played once with the first frame.
    sound: Option<String>,
    /// The window's name and `<icon>.png` (from `textures/`), until a mod sets another.
    title: Option<String>,
    icon: Option<String>,
}

/// A picture decoded for the boot atlas, under the name the game's own atlas gives it later.
pub struct Picture {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

pub struct BootBrand {
    background: u32,
    bar_fill: Option<u32>,
    bar_border: Option<u32>,
    bar_background: Option<u32>,
    images: Vec<(String, Image)>,
    pub pictures: Vec<Picture>,
    /// The mod's files and the path of its sound among them.
    pub sound: Option<(ResourceSource, String)>,
    pub title: Option<String>,
    pub icon: Option<Vec<u8>>,
}

fn color(text: &str) -> Result<u32, String> {
    text.strip_prefix('#')
        .filter(|hex| hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
        .and_then(|hex| u32::from_str_radix(hex, 16).ok())
        .map(|rgb| 0xFF00_0000 | rgb)
        .ok_or_else(|| format!("{text:?} is not a #RRGGBB colour"))
}

impl BootBrand {
    /// The brand in the package of mod `id`, whose files `source` has; `None` when it has none.
    pub fn read(source: &ResourceSource, id: &str) -> Option<Result<Self, String>> {
        let text = source.read_limited(&format!("assets/{id}/boot.json"), 64 << 10);
        Some(Self::parse(source, id, &text.ok()?))
    }

    fn parse(source: &ResourceSource, id: &str, text: &[u8]) -> Result<Self, String> {
        let file: File = serde_json::from_slice(text).map_err(|e| e.to_string())?;
        if file.images.len() > MAX_IMAGES {
            return Err(format!("more than {MAX_IMAGES} images"));
        }
        let optional = |c: &Option<String>| c.as_deref().map(color).transpose();
        let read = |path: String| {
            source
                .read_limited(&path, MAX_FILE)
                .map_err(|e| format!("{path}: {e}"))
        };
        let (mut images, mut pictures) = (Vec::new(), Vec::<Picture>::new());
        for image in file.images {
            let sprite = &image.sprite;
            if !(image.height.is_finite() && image.margin.is_finite())
                || !(0.0..=1.0).contains(&image.height)
                || image.frames == 0
                || image.frame_ms == 0
            {
                return Err(format!("{sprite}: a height past 0 to 1, or no frames"));
            }
            let name = format!("{id}:gui/sprites/{sprite}");
            if !pictures.iter().any(|p| p.name == name) {
                let path = format!("assets/{id}/textures/gui/sprites/{sprite}.png");
                let (width, height, pixels) =
                    decode_image_bytes(&read(path)?).map_err(|e| format!("{sprite}: {e}"))?;
                if width.max(height) > MAX_SIDE || height < image.frames {
                    return Err(format!("{sprite}: past {MAX_SIDE} pixels a side, or too few rows"));
                }
                pictures.push(Picture {
                    name: name.clone(),
                    width,
                    height,
                    pixels,
                });
            }
            images.push((name, image));
        }
        let sound = file.sound.map(|s| format!("assets/{id}/sounds/{s}.ogg"));
        Ok(Self {
            background: color(&file.background)?,
            bar_fill: optional(&file.bar_fill)?,
            bar_border: optional(&file.bar_border)?,
            bar_background: optional(&file.bar_background)?,
            images,
            pictures,
            sound: sound.map(|path| (source.clone(), path)),
            title: file.title.filter(|title| !title.is_empty()),
            icon: file
                .icon
                .map(|icon| read(format!("assets/{id}/textures/{icon}.png")))
                .transpose()?,
        })
    }

    /// Dresses the loading overlay: its colours, and the pictures in place of the logo.
    pub fn style(&self, style: &mut LoadingOverlayStyle) {
        style.background = self.background;
        style.bar_fill = self.bar_fill.unwrap_or(style.bar_fill);
        style.bar_border = self.bar_border.unwrap_or(style.bar_border);
        style.bar_background = self.bar_background.or(style.bar_background);
        style.logo = LoadingOverlayLogo::Hidden;
    }

    /// The boot screen, before the overlay's bar.
    pub fn draw(&self, batch: &mut HudBatch, atlas: &HudAtlas) {
        let (w, h) = (batch.width, batch.height);
        // Batch colours are ABGR.
        let [_, r, g, b] = self.background.to_be_bytes();
        batch.fill(atlas, 0.0, 0.0, w, h, u32::from_be_bytes([255, b, g, r]));
        self.draw_images(batch, atlas, 255);
    }

    /// The pictures at `alpha`, their clock running since the first frame that had them.
    pub fn draw_images(&self, batch: &mut HudBatch, atlas: &HudAtlas, alpha: u8) {
        static FIRST: OnceLock<Instant> = OnceLock::new();
        let ms = FIRST.get_or_init(Instant::now).elapsed().as_millis() as u64;
        self.draw_images_at(batch, atlas, alpha, ms);
    }

    fn draw_images_at(&self, batch: &mut HudBatch, atlas: &HudAtlas, alpha: u8, ms: u64) {
        let (w, h) = (batch.width, batch.height);
        for (name, image) in &self.images {
            // A resource pack may have left the mod's sprite out of the game's own atlas.
            let Some(rect) = atlas.sprites.get(name).copied() else {
                continue;
            };
            let shown = match image.fade_ms {
                0 => 1.0,
                fade => (ms as f32 / fade as f32).min(1.0),
            };
            let frame_height = rect.h as f32 / image.frames as f32;
            let tall = w.min(h) * image.height;
            let wide = tall * rect.w as f32 / frame_height;
            let [ax, ay] = image.anchor.at();
            let free = |size: f32, taken: f32, at: f32| {
                let margin = image.margin * (1.0 - 2.0 * at);
                ((size - taken) * at + margin).round()
            };
            let (x, y) = (free(w, wide, ax), free(h, tall, ay));
            let step = (rect.v1 - rect.v0) / image.frames as f32;
            let frame = (ms / u64::from(image.frame_ms) % u64::from(image.frames)) as f32;
            let (v0, v1) = (rect.v0 + step * frame, rect.v0 + step * (frame + 1.0));
            let color = ((f32::from(alpha) * shown) as u32) << 24 | 0x00FF_FFFF;
            batch.quad(
                [[x, y], [x, y + tall], [x + wide, y + tall], [x + wide, y]],
                [
                    [rect.u0, v0],
                    [rect.u0, v1],
                    [rect.u1, v1],
                    [rect.u1, v0],
                ],
                color,
            );
        }
    }
}

static BRAND: OnceLock<BootBrand> = OnceLock::new();

/// The brand every loading screen of this launch wears; the first one given stays.
pub fn install(brand: BootBrand) {
    let _ = BRAND.set(brand);
}

/// The installed brand; none leaves Horizon's own look.
pub fn shown() -> Option<&'static BootBrand> {
    BRAND.get()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package(boot: &str) -> (tempfile::TempDir, ResourceSource) {
        let dir = tempfile::tempdir().unwrap();
        let sprites = dir.path().join("assets/pack/textures/gui/sprites");
        std::fs::create_dir_all(&sprites).unwrap();
        std::fs::write(dir.path().join("assets/pack/boot.json"), boot).unwrap();
        let mut png = Vec::new();
        let mut encoder = png::Encoder::new(&mut png, 2, 4);
        encoder.set_color(png::ColorType::Rgba);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[200; 32]).unwrap();
        writer.finish().unwrap();
        std::fs::write(sprites.join("man.png"), png).unwrap();
        let source = ResourceSource::directory(dir.path().to_owned());
        (dir, source)
    }

    #[test]
    fn a_mods_boot_file_dresses_the_screens_and_draws_its_frames() {
        let (_dir, source) = package(
            r##"{"background": "#102030", "bar_fill": "#ff8000", "title": "Pack",
                "images": [{"sprite": "man", "height": 0.25, "anchor": "bottom_right",
                            "margin": 8, "frames": 2, "frame_ms": 200}]}"##,
        );
        let brand = BootBrand::read(&source, "pack").unwrap().unwrap();
        let mut style = LoadingOverlayStyle::new(0);
        brand.style(&mut style);
        assert_eq!((style.background, style.bar_fill), (0xFF10_2030, 0xFFFF_8000));
        assert_eq!(style.bar_border, u32::MAX, "what it leaves out keeps the game's");

        let atlas = HudAtlas::boot_with(&brand.pictures);
        let at = |ms| {
            let mut batch = HudBatch::scratch([640, 400]);
            brand.draw_images_at(&mut batch, &atlas, 255, ms);
            let corner = |i: usize| (batch.vertices[i].pos, batch.vertices[i].uv);
            (corner(0), batch.width, batch.height)
        };
        let ((first, uv), w, h) = at(0);
        // A quarter of the height, a square frame, 8 pixels off the corner.
        let side = w.min(h) * 0.25;
        assert_eq!([first[0], first[1]], [(w - side - 8.0).round(), (h - side - 8.0).round()]);
        let ((_, second), ..) = at(200);
        assert!(second[1] > uv[1], "the second frame is under the first");
        assert_eq!(at(400).0.1, uv, "and it starts again");
    }

    #[test]
    fn a_wrong_boot_file_is_refused_whole_and_none_is_no_brand() {
        let (_dir, source) = package(r##"{"background": "red"}"##);
        assert!(BootBrand::read(&source, "pack").unwrap().is_err());
        assert!(BootBrand::read(&source, "other").is_none());
        let (_dir, source) =
            package(r##"{"background": "#000000", "images": [{"sprite": "gone", "height": 0.5}]}"##);
        assert!(BootBrand::read(&source, "pack").unwrap().is_err());
    }
}
