//! Draws the profile card as a PNG. No Discord types, so it can be tested.

use std::io::Cursor;

use ab_glyph::{FontRef, PxScale};
use image::{ImageFormat, Rgba, RgbaImage, imageops};
use imageproc::drawing::{draw_text_mut, text_size};

const WIDTH: u32 = 800;
const HEIGHT: u32 = 480;
/// 30% of the card height.
const AVATAR: u32 = 144;
const CENTER: (f32, f32) = (132.0, 140.0);

const BACKGROUND: Rgba<u8> = Rgba([30, 31, 38, 255]);
const PANEL: Rgba<u8> = Rgba([43, 45, 56, 255]);
const ACCENT: Rgba<u8> = Rgba([88, 101, 242, 255]);
const WHITE: Rgba<u8> = Rgba([255, 255, 255, 255]);
const MUTED: Rgba<u8> = Rgba([170, 174, 190, 255]);

const REGULAR: &[u8] = include_bytes!("../../assets/fonts/DejaVuSans.ttf");
const BOLD: &[u8] = include_bytes!("../../assets/fonts/DejaVuSans-Bold.ttf");

pub struct Card {
    pub display_name: String,
    pub username: String,
    pub user_id: u64,
    pub level: i64,
    pub xp: i64,
}

/// Renders the card. CPU-bound: call it from a blocking task.
pub fn render(card: &Card, avatar_bytes: &[u8]) -> Result<Vec<u8>, image::ImageError> {
    let regular = FontRef::try_from_slice(REGULAR).expect("bundled font is valid");
    let bold = FontRef::try_from_slice(BOLD).expect("bundled font is valid");
    let avatar = image::load_from_memory(avatar_bytes)?
        .resize_to_fill(AVATAR, AVATAR, imageops::FilterType::Lanczos3)
        .to_rgba8();

    let mut img = RgbaImage::from_pixel(WIDTH, HEIGHT, BACKGROUND);
    draw_frame(&mut img);
    draw_avatar(&mut img, &avatar);

    let mut text = |value: &str, x: i32, y: i32, size: f32, font: &FontRef, colour| {
        draw_text_mut(&mut img, colour, x, y, PxScale::from(size), font, value);
    };

    // Names sit beside the avatar.
    let max_width = WIDTH - 260 - 32;
    let name = fit(&card.display_name, 48.0, &bold, max_width);
    let handle = fit(&format!("@{}", card.username), 30.0, &regular, max_width);
    text(&name, 260, 96, 48.0, &bold, WHITE);
    text(&handle, 260, 156, 30.0, &regular, MUTED);

    for (x, label, value) in [(48, "LEVEL", card.level), (424, "XP", card.xp)] {
        text(label, x + 24, 280, 24.0, &bold, MUTED);
        text(&value.to_string(), x + 24, 312, 52.0, &bold, WHITE);
    }
    text(
        &format!("ID  {}", card.user_id),
        48,
        420,
        22.0,
        &regular,
        MUTED,
    );

    let mut png = Cursor::new(Vec::new());
    img.write_to(&mut png, ImageFormat::Png)?;
    Ok(png.into_inner())
}

/// Stat panels, drawn first so text goes on top.
fn draw_frame(img: &mut RgbaImage) {
    for left in [48, 424] {
        for y in 260..390 {
            for x in left..left + 328 {
                img.put_pixel(x, y, PANEL);
            }
        }
    }
}

/// The circular avatar, a ring around it, and a glow that fades outward.
fn draw_avatar(img: &mut RgbaImage, avatar: &RgbaImage) {
    let radius = AVATAR as f32 / 2.0;
    let (ring_inner, ring_outer, glow_outer) = (radius + 5.0, radius + 11.0, radius + 32.0);
    let origin = (CENTER.0 - radius, CENTER.1 - radius);

    for (x, y, pixel) in img.enumerate_pixels_mut() {
        let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
        let d = (px - CENTER.0).hypot(py - CENTER.1);
        if d > glow_outer {
            continue;
        }
        // Coverage values between 0 and 1 give smooth (anti-aliased) edges.
        let inside = |r: f32| (r - d + 0.5).clamp(0.0, 1.0);
        if d > ring_outer {
            let fade = 1.0 - (d - ring_outer) / (glow_outer - ring_outer);
            blend(pixel, ACCENT, 0.6 * fade * fade);
        }
        blend(
            pixel,
            ACCENT,
            inside(ring_outer) * (1.0 - inside(ring_inner)),
        );

        let alpha = inside(radius);
        if alpha > 0.0 {
            let ax = ((px - origin.0).max(0.0) as u32).min(AVATAR - 1);
            let ay = ((py - origin.1).max(0.0) as u32).min(AVATAR - 1);
            let source = *avatar.get_pixel(ax, ay);
            blend(pixel, source, alpha * f32::from(source[3]) / 255.0);
        }
    }
}

fn blend(under: &mut Rgba<u8>, over: Rgba<u8>, alpha: f32) {
    for i in 0..3 {
        let mixed = f32::from(under[i]) * (1.0 - alpha) + f32::from(over[i]) * alpha;
        under[i] = mixed.round() as u8;
    }
}

/// Shortens text with an ellipsis until it fits.
fn fit(value: &str, size: f32, font: &FontRef, max_width: u32) -> String {
    let width = |s: &str| text_size(PxScale::from(size), font, s).0;
    if width(value) <= max_width {
        return value.to_owned();
    }
    let mut short = value.to_owned();
    while short.pop().is_some() && width(&format!("{short}…")) > max_width {}
    format!("{short}…")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_avatar() -> Vec<u8> {
        let img = RgbaImage::from_fn(256, 256, |x, y| Rgba([x as u8, y as u8, 180, 255]));
        let mut png = Cursor::new(Vec::new());
        img.write_to(&mut png, ImageFormat::Png).unwrap();
        png.into_inner()
    }

    #[test]
    fn renders_a_card_even_with_a_very_long_name() {
        let card = Card {
            display_name: "A very long display name ".repeat(4),
            username: "rinne".into(),
            user_id: 123456789012345678,
            level: 3,
            xp: 450,
        };
        let png = render(&card, &sample_avatar()).unwrap();
        if let Ok(path) = std::env::var("CARD_PREVIEW") {
            std::fs::write(path, &png).unwrap();
        }
        let img = image::load_from_memory(&png).unwrap();
        assert_eq!((img.width(), img.height()), (WIDTH, HEIGHT));
    }

    #[test]
    fn bad_avatar_data_is_an_error() {
        let card = Card {
            display_name: "a".into(),
            username: "a".into(),
            user_id: 1,
            level: 0,
            xp: 0,
        };
        assert!(render(&card, b"not an image").is_err());
    }
}
