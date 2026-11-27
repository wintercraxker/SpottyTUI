use std::{io::Cursor, sync::Arc, time::Duration};

use anyhow::{Result, ensure};
use image::{DynamicImage, ImageFormat, ImageReader, Limits, imageops::FilterType};
use reqwest::{Client, Url, redirect::Policy};

use crate::theme::palette::extract;

use super::CoverData;

pub const MAX_BYTES: usize = 5 * 1024 * 1024;
const MAX_SIDE: u32 = 512;

pub fn client() -> Result<Client> {
    // Install ring before reqwest initializes its Rustls connector.
    let _ = rustls::crypto::ring::default_provider().install_default();
    Ok(Client::builder()
        .timeout(Duration::from_secs(8))
        .connect_timeout(Duration::from_secs(3))
        .user_agent(concat!("Spotty-TUI/", env!("CARGO_PKG_VERSION")))
        .redirect(Policy::custom(|attempt| {
            if attempt.previous().len() >= 5 || !allowed(attempt.url()) {
                attempt.error("Artwork redirect rejected")
            } else {
                attempt.follow()
            }
        }))
        .build()?)
}

fn allowed(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https")
        && url.host().is_some()
        && url.username().is_empty()
        && url.password().is_none()
}

pub async fn fetch(client: &Client, url: &str) -> Result<Vec<u8>> {
    let mut url = Url::parse(url)?;
    ensure!(allowed(&url), "Unsupported artwork URL");
    if url.host_str() == Some("open.spotify.com")
        && url
            .path()
            .strip_prefix("/image/")
            .is_some_and(|id| !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_hexdigit()))
    {
        url.set_host(Some("i.scdn.co"))?;
    }
    let mut response = client
        .get(url)
        .send()
        .await
        .map_err(reqwest::Error::without_url)?
        .error_for_status()
        .map_err(reqwest::Error::without_url)?;
    ensure!(
        response.content_length().unwrap_or(0) <= MAX_BYTES as u64,
        "Artwork is too large"
    );
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(reqwest::Error::without_url)?
    {
        ensure!(
            bytes.len() + chunk.len() <= MAX_BYTES,
            "Artwork is too large"
        );
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

pub(super) fn prepare(bytes: &[u8], palette: bool) -> Result<CoverData> {
    let image = decode(bytes, 4096)?;
    let image = if image.width() > MAX_SIDE || image.height() > MAX_SIDE {
        image.resize(MAX_SIDE, MAX_SIDE, FilterType::Triangle)
    } else {
        image
    };
    let palette = if palette { extract(&image) } else { None };
    let blocks = Some(super::cover_blocks(&image));
    let mut png = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(image.into_rgba8()).write_to(&mut png, ImageFormat::Png)?;
    Ok(CoverData {
        bytes: Arc::from(png.into_inner()),
        palette,
        blocks,
    })
}

pub fn cached_image(bytes: &[u8]) -> Result<DynamicImage> {
    ensure!(
        bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        "Invalid cached PNG"
    );
    decode(bytes, MAX_SIDE)
}

fn decode(bytes: &[u8], max_side: u32) -> Result<DynamicImage> {
    let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
    ensure!(
        matches!(
            reader.format(),
            Some(ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::WebP)
        ),
        "Unsupported artwork format"
    );
    let mut limits = Limits::default();
    limits.max_image_width = Some(max_side);
    limits.max_image_height = Some(max_side);
    limits.max_alloc = Some(80 * 1024 * 1024);
    reader.limits(limits);
    let mut decoder = reader.into_decoder()?;
    let orientation = image::ImageDecoder::orientation(&mut decoder)?;
    let mut image = DynamicImage::from_decoder(decoder)?;
    image.apply_orientation(orientation);
    Ok(image)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prepares_png_with_aspect_ratio_and_rejects_invalid_bytes() {
        let mut original = Cursor::new(Vec::new());
        DynamicImage::new_rgb8(1024, 512)
            .write_to(&mut original, ImageFormat::Png)
            .unwrap();
        let CoverData {
            bytes: png,
            palette,
            ..
        } = prepare(original.get_ref(), true).unwrap();
        assert!(palette.is_some());
        let size = decode(&png, MAX_SIDE).unwrap();
        assert_eq!((size.width(), size.height()), (512, 256));
        assert!(prepare(b"<html>404</html>", true).is_err());
    }
}
