use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    time::SystemTime,
};

use std::fmt::Write as _;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::theme::palette::{Palette, extract};

use super::CoverData;

#[derive(Deserialize, Serialize)]
struct CachedPalette {
    algorithm: u8,
    checksum: String,
    palette: Option<Palette>,
}

const PALETTE_ALGORITHM: u8 = 2;

pub(crate) fn checksum(bytes: &[u8]) -> String {
    let mut name = String::with_capacity(64);
    for byte in Sha256::digest(bytes) {
        let _ = write!(name, "{byte:02x}");
    }
    name
}

fn atomic_write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other("Missing cache directory"))?;
    let mut pending = tempfile::NamedTempFile::new_in(parent)?;
    pending.write_all(bytes)?;
    pending.persist(path)?;
    Ok(())
}

#[derive(Clone)]
pub struct Cache {
    root: PathBuf,
    max_bytes: u64,
}

impl Cache {
    pub fn new(root: PathBuf, max_mb: u32) -> Self {
        Self {
            root: root.join("covers-v1"),
            max_bytes: u64::from(max_mb) * 1024 * 1024,
        }
    }

    pub fn path(&self, url: &str) -> PathBuf {
        self.root.join(format!("{}.png", checksum(url.as_bytes())))
    }

    pub fn read(&self, path: &Path, use_palette: bool, cache_palette: bool) -> Option<CoverData> {
        let bytes = read_limited(path, super::download::MAX_BYTES).ok()?;
        let image = super::download::cached_image(&bytes).ok()?;
        if let Ok(file) = fs::File::open(path) {
            let _ = file.set_modified(SystemTime::now());
        }
        let palette = if use_palette {
            let cached = cache_palette
                .then(|| self.read_palette(path, &bytes))
                .flatten();
            cached.unwrap_or_else(|| {
                let palette = extract(&image);
                if cache_palette && self.write_palette(path, &bytes, palette).is_ok() {
                    let _ = self.prune();
                }
                palette
            })
        } else {
            None
        };
        Some(CoverData {
            bytes: bytes.into(),
            blocks: Some(super::cover_blocks(&image)),
            palette,
        })
    }

    fn read_palette(&self, path: &Path, bytes: &[u8]) -> Option<Option<Palette>> {
        let data = read_limited(&path.with_extension("toml"), 512).ok()?;
        let palette: CachedPalette = toml::from_str(std::str::from_utf8(&data).ok()?).ok()?;
        (palette.algorithm == PALETTE_ALGORITHM && palette.checksum == checksum(bytes))
            .then_some(palette.palette)
    }

    fn write_palette(&self, path: &Path, bytes: &[u8], palette: Option<Palette>) -> io::Result<()> {
        let data = toml::to_string(&CachedPalette {
            algorithm: PALETTE_ALGORITHM,
            checksum: checksum(bytes),
            palette,
        })
        .map_err(io::Error::other)?;
        atomic_write(&path.with_extension("toml"), data.as_bytes())
    }

    pub fn write(&self, path: &Path, data: &CoverData, cache_palette: bool) -> io::Result<()> {
        if data.bytes.len() as u64 > self.max_bytes {
            return Ok(());
        }
        fs::create_dir_all(&self.root)?;
        atomic_write(path, &data.bytes)?;
        let palette = if cache_palette {
            self.write_palette(path, &data.bytes, data.palette)
        } else {
            Ok(())
        };
        let prune = self.prune();
        palette.and(prune)
    }

    pub fn prune(&self) -> io::Result<()> {
        let mut entries = Vec::new();
        let mut total = 0_u64;
        for entry in fs::read_dir(&self.root)? {
            let entry = entry?;
            let name = entry.file_name();
            let valid = name
                .to_str()
                .and_then(|name| name.strip_suffix(".png"))
                .is_some_and(|key| {
                    key.len() == 64 && key.bytes().all(|byte| byte.is_ascii_hexdigit())
                });
            if !valid || !entry.file_type()?.is_file() {
                continue;
            }
            let info = entry.metadata()?;
            let palette_size = fs::symlink_metadata(entry.path().with_extension("toml"))
                .ok()
                .filter(|info| info.is_file())
                .map_or(0, |info| info.len());
            let size = info.len().saturating_add(palette_size);
            total = total.saturating_add(size);
            entries.push((
                info.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                size,
                entry.path(),
            ));
        }
        entries.sort_unstable();
        for (_, size, path) in entries {
            if total <= self.max_bytes {
                break;
            }
            match fs::remove_file(&path) {
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
            let _ = fs::remove_file(path.with_extension("toml"));
            total -= size;
        }
        Ok(())
    }
}

fn read_limited(path: &Path, max_bytes: usize) -> io::Result<Vec<u8>> {
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_file() || metadata.len() > max_bytes as u64 {
        return Err(io::Error::other("Invalid cache entry"));
    }
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(max_bytes as u64 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > max_bytes {
        return Err(io::Error::other("Cache entry is too large"));
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_rejects_corruption_and_ignores_unrelated_files_when_pruning() {
        let tmp = tempfile::tempdir().unwrap();
        let cache = Cache::new(tmp.path().into(), 1);
        let path = cache.path("https://example.org/first");
        let mut data = io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgb8(1, 1)
            .write_to(&mut data, image::ImageFormat::Png)
            .unwrap();
        let bytes = data.into_inner();
        cache
            .write(
                &path,
                &CoverData {
                    blocks: None,
                    bytes: bytes.clone().into(),
                    palette: None,
                },
                false,
            )
            .unwrap();
        assert_eq!(
            cache.read(&path, false, false).unwrap().bytes.as_ref(),
            bytes
        );
        let other = cache.root.join("unrelated");
        fs::write(&other, "keep").unwrap();
        fs::write(&path, vec![0; 600_000]).unwrap();
        assert!(cache.read(&path, false, false).is_none());
        let second = cache.path("https://example.org/second");
        cache
            .write(
                &second,
                &CoverData {
                    blocks: None,
                    bytes: vec![0; 600_000].into(),
                    palette: None,
                },
                false,
            )
            .unwrap();
        assert_eq!(u8::from(path.exists()) + u8::from(second.exists()), 1);
        assert!(other.exists());
    }
}

#[cfg(test)]
mod palette_tests {
    use super::*;

    #[test]
    fn palette_is_cached_verified_recovered_and_evicted_with_its_cover() {
        let temp = tempfile::tempdir().unwrap();
        let cache = Cache::new(temp.path().into(), 1);
        let path = cache.path("first");
        let mut data = io::Cursor::new(Vec::new());
        let expected = [179, 49, 90];
        image::DynamicImage::from(image::RgbImage::from_pixel(4, 4, image::Rgb(expected)))
            .write_to(&mut data, image::ImageFormat::Png)
            .unwrap();
        let bytes = data.into_inner();
        let data = CoverData {
            blocks: None,
            bytes: bytes.clone().into(),
            palette: Some(Palette {
                dominant: expected,
                accent: expected,
                vibrant: expected,
            }),
        };
        cache.write(&path, &data, true).unwrap();
        assert_eq!(cache.read_palette(&path, &bytes), Some(data.palette));
        assert_eq!(cache.read_palette(&path, b"stale"), None);
        fs::write(path.with_extension("toml"), "corrupt").unwrap();
        assert_eq!(
            cache.read(&path, true, false).unwrap().palette,
            data.palette
        );
        assert_eq!(cache.read_palette(&path, &bytes), None);
        assert_eq!(cache.read(&path, true, true).unwrap().palette, data.palette);
        assert_eq!(cache.read_palette(&path, &bytes), Some(data.palette));
        let empty_cache = Cache::new(temp.path().into(), 0);
        empty_cache.prune().unwrap();
        assert!(!path.exists() && !path.with_extension("toml").exists());
    }
}
