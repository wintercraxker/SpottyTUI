use image::{DynamicImage, imageops::FilterType};
use serde::{Deserialize, Serialize};

pub type Rgb = [u8; 3];

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Palette {
    pub dominant: Rgb,
    pub accent: Rgb,
    pub vibrant: Rgb,
}

#[derive(Clone, Copy, Default)]
struct Bucket {
    count: u32,
    sum: [u32; 3],
}

pub fn extract(image: &DynamicImage) -> Option<Palette> {
    let thumbnail = image.resize(64, 64, FilterType::Triangle).into_rgba8();
    let mut buckets = [Bucket::default(); 4096];
    for pixel in thumbnail.pixels() {
        let [red, green, blue, alpha] = pixel.0;
        if alpha < 128 {
            continue;
        }
        let index =
            usize::from(red >> 4) << 8 | usize::from(green >> 4) << 4 | usize::from(blue >> 4);
        let bucket = &mut buckets[index];
        bucket.count += 1;
        for (sum, value) in bucket.sum.iter_mut().zip([red, green, blue]) {
            *sum += u32::from(value);
        }
    }
    let average = |bucket: &Bucket| bucket.sum.map(|value| (value / bucket.count) as u8);
    let dominant = buckets.iter().max_by_key(|bucket| bucket.count)?;
    if dominant.count == 0 {
        return None;
    }
    let dominant_color = average(dominant);
    let select = |vibrant: bool| {
        buckets
            .iter()
            .filter(|bucket| bucket.count >= (dominant.count / 60).max(1))
            .map(|bucket| {
                let rgb = average(bucket);
                let chroma = chroma(rgb);
                let light = luminance(rgb);
                let visible = if light < 0.02 || light > 0.94 {
                    0.22
                } else {
                    1.0
                };
                let weight = if vibrant {
                    0.02 + 6.0 * chroma * chroma
                } else {
                    0.10 + 3.5 * chroma
                };
                let score = (bucket.count as f32).powf(if vibrant { 0.22 } else { 0.38 })
                    * weight
                    * visible;
                (rgb, score)
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(dominant_color, |(rgb, _)| rgb)
    };
    Some(Palette {
        dominant: dominant_color,
        accent: select(false),
        vibrant: select(true),
    })
}

fn chroma(rgb: Rgb) -> f32 {
    f32::from(rgb.into_iter().max().unwrap_or(0) - rgb.into_iter().min().unwrap_or(0)) / 255.0
}

pub fn source(
    palette: Palette,
    mode: crate::config::AlbumColor,
    intensity: u8,
    fallback: Rgb,
) -> Rgb {
    use crate::config::AlbumColor;
    let selected = match mode {
        AlbumColor::Dominant => palette.dominant,
        AlbumColor::Vibrant => palette.vibrant,
        AlbumColor::Muted => mix(palette.accent, [132; 3], 0.42),
        AlbumColor::Auto if chroma(palette.accent) < 0.38 && chroma(palette.vibrant) > 0.42 => {
            mix(palette.accent, palette.vibrant, 0.78)
        }
        AlbumColor::Auto => palette.accent,
    };
    let weight = f32::from(intensity) / 100.0;
    let weight = if mode == AlbumColor::Auto && chroma(selected) < 0.12 {
        weight * (0.35 + 0.65 * chroma(selected) / 0.12)
    } else {
        weight
    };
    mix(fallback, selected, weight)
}

pub fn saturate(color: Rgb, percent: u8) -> Rgb {
    let neutral =
        0.2126 * f32::from(color[0]) + 0.7152 * f32::from(color[1]) + 0.0722 * f32::from(color[2]);
    color.map(|value| {
        (neutral + (f32::from(value) - neutral) * f32::from(percent) / 100.)
            .round()
            .clamp(0., 255.) as u8
    })
}

fn luminance(rgb: Rgb) -> f32 {
    let [r, g, b] = rgb.map(|byte| {
        let channel = f32::from(byte) / 255.0;
        if channel <= 0.04045 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    });
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

pub fn contrast(a: Rgb, b: Rgb) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

pub fn mix(a: Rgb, b: Rgb, weight: f32) -> Rgb {
    std::array::from_fn(|index| {
        (f32::from(a[index]) * (1.0 - weight) + f32::from(b[index]) * weight).round() as u8
    })
}

pub fn legible(color: Rgb, bg: Rgb, minimum: f32) -> Rgb {
    if contrast(color, bg) >= minimum {
        return color;
    }
    let white = [255; 3];
    let black = [0; 3];
    let target = if contrast(white, bg) >= contrast(black, bg) {
        white
    } else {
        black
    };
    (1..=64)
        .map(|step| mix(color, target, step as f32 / 64.0))
        .find(|&candidate| contrast(candidate, bg) >= minimum)
        .unwrap_or(target)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    #[test]
    fn chooses_chromatic_accent_over_dark_background_and_ignores_transparency() {
        let mut image = RgbaImage::from_pixel(16, 16, Rgba([0, 0, 0, 255]));
        for x in 0..4 {
            for y in 0..16 {
                image.put_pixel(x, y, Rgba([220, 38, 58, 255]));
            }
        }
        let result = extract(&image.into()).unwrap();
        assert_eq!(result.dominant, [0; 3]);
        assert_eq!(result.accent, [220, 38, 58]);
        assert!(extract(&DynamicImage::new_rgba8(8, 8)).is_none());
    }

    #[test]
    fn adjusts_dark_and_light_accents_for_dark_and_light_backdrops() {
        for bg in [[18, 19, 25], [240, 242, 247]] {
            for color in [[20, 10, 28], [235, 230, 220]] {
                assert!(contrast(legible(color, bg, 4.5), bg) >= 4.5);
            }
        }
    }
}

#[cfg(test)]
mod modes_tests {
    use super::*;
    use crate::config::AlbumColor;

    #[test]
    fn intensity_and_modes_choose_distinct_album_sources() {
        let palette = Palette {
            dominant: [65, 78, 72],
            accent: [90, 120, 112],
            vibrant: [0, 212, 136],
        };
        let fallback = [203, 166, 247];
        assert_eq!(source(palette, AlbumColor::Auto, 0, fallback), fallback);
        assert_eq!(
            source(palette, AlbumColor::Dominant, 100, fallback),
            palette.dominant
        );
        assert_eq!(
            source(palette, AlbumColor::Vibrant, 100, fallback),
            palette.vibrant
        );
        assert_ne!(
            source(palette, AlbumColor::Auto, 100, fallback),
            palette.accent
        );
        assert!(chroma(source(palette, AlbumColor::Muted, 100, fallback)) < chroma(palette.accent));
    }

    #[test]
    fn auto_retains_theme_color_for_monochrome_artwork() {
        let backdrop = [30, 30, 46];
        let fallback = [203, 166, 247];
        for shade in [4, 124, 244] {
            let neutral = [shade; 3];
            let palette = Palette {
                dominant: neutral,
                accent: neutral,
                vibrant: neutral,
            };
            let auto = source(palette, AlbumColor::Auto, 100, fallback);
            assert!(chroma(auto) >= 0.18);
            assert!(contrast(legible(auto, backdrop, 4.5), backdrop) >= 4.5);
            assert_eq!(
                source(palette, AlbumColor::Dominant, 100, fallback),
                neutral
            );
        }
    }
}
