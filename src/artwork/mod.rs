mod cache;
pub(crate) mod download;
mod render;

use std::{
    collections::VecDeque,
    future::pending,
    io::ErrorKind,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

use anyhow::Result;
use reqwest::Client;
use tokio::{
    sync::Semaphore,
    task::{JoinHandle, spawn_blocking},
};

pub(crate) use cache::checksum;
pub use render::{Graphics, Protocol, reserve_inline_image};

use crate::{config, theme::palette::Palette};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Unavailable,
    Loading,
    Ready,
    Failed,
}

pub struct Artwork {
    client: Option<Client>,
    cache: Option<cache::Cache>,
    processing: Arc<Semaphore>,
    requested: Option<String>,
    completed: VecDeque<Cover>,
    job: Option<JoinHandle<Result<CoverData>>>,
    active: Option<CoverData>,
    use_palette: bool,
    cache_palette: bool,
    deadline: Option<Instant>,
    failed: bool,
    generation: u64,
}

struct Cover {
    url: String,
    data: CoverData,
}

#[derive(Clone)]
struct CoverData {
    bytes: Arc<[u8]>,
    palette: Option<Palette>,
    blocks: Option<Arc<image::RgbImage>>,
}

impl Artwork {
    pub fn new(
        config: config::Artwork,
        directory: PathBuf,
        supported: bool,
        use_palette: bool,
        cache_palette: bool,
    ) -> Self {
        let client = if config.enabled && (supported || use_palette) {
            download::client()
                .inspect_err(|_| tracing::warn!("Could not initialize artwork download"))
                .ok()
        } else {
            None
        };
        let cache = (client.is_some() && config.cache_enabled && config.max_cache_mb > 0)
            .then(|| cache::Cache::new(directory, config.max_cache_mb));
        let processing = Arc::new(Semaphore::new(1));
        if let Some(cache) = cache.clone() {
            let processing = processing.clone();
            tokio::spawn(async move {
                if let Ok(guard) = processing.acquire_owned().await {
                    let _ = spawn_blocking(move || {
                        let _guard = guard;
                        if let Err(error) = cache.prune()
                            && error.kind() != ErrorKind::NotFound
                        {
                            tracing::warn!("Could not prune artwork cache");
                        }
                    })
                    .await;
                }
            });
        }
        Self {
            client,
            cache,
            use_palette,
            cache_palette: use_palette && cache_palette,
            processing,
            requested: None,
            completed: VecDeque::new(),
            job: None,
            active: None,
            deadline: None,
            failed: false,
            generation: 0,
        }
    }

    pub fn select(&mut self, url: Option<&str>) {
        let Some(client) = &self.client else { return };
        if self.requested.as_deref() == url {
            return;
        }
        let client = client.clone();
        if let Some(job) = self.job.take() {
            job.abort();
        }
        self.active = None;
        self.failed = false;
        self.deadline = None;
        self.requested = url.map(str::to_owned);
        let Some(url) = url else { return };
        if let Some(index) = self.completed.iter().position(|cover| cover.url == url)
            && let Some(cover) = self.completed.remove(index)
        {
            self.activate(cover);
            return;
        }
        self.start_job(client, url.to_owned());
    }

    pub fn retry_at(&self) -> Option<Instant> {
        self.deadline
    }

    pub fn retry(&mut self) {
        if let (Some(client), Some(url)) = (&self.client, &self.requested) {
            self.start_job(client.clone(), url.clone());
        }
    }

    fn start_job(&mut self, client: Client, url: String) {
        let cache = self.cache.clone();
        let (use_palette, cache_palette) = (self.use_palette, self.cache_palette);
        let processing = self.processing.clone();
        self.deadline = None;
        self.failed = false;
        self.job = Some(tokio::spawn(async move {
            let path = cache.as_ref().map(|cache| cache.path(&url));
            if let (Some(cache), Some(path)) = (cache.clone(), path.clone()) {
                let guard = processing.clone().acquire_owned().await?;
                if let Some(data) = spawn_blocking(move || {
                    let _guard = guard;
                    cache.read(&path, use_palette, cache_palette)
                })
                .await?
                {
                    return Ok(data);
                }
            }
            let bytes = download::fetch(&client, &url).await?;
            let guard = processing.acquire_owned().await?;
            spawn_blocking(move || {
                let _guard = guard;
                let data = download::prepare(&bytes, use_palette)?;
                if let (Some(cache), Some(path)) = (cache, path)
                    && cache.write(&path, &data, cache_palette).is_err()
                {
                    tracing::warn!("Could not persist artwork cache entry");
                }
                Ok(data)
            })
            .await?
        }));
    }

    pub async fn received(&mut self) {
        let Some(job) = self.job.as_mut() else {
            return pending().await;
        };
        let result = job.await;
        self.job = None;
        match (result, &self.requested) {
            (Ok(Ok(data)), Some(url)) => self.activate(Cover {
                url: url.clone(),
                data,
            }),
            (result, _) => {
                let failure = match result {
                    Ok(Err(error)) => error.to_string(),
                    Err(error) => error.to_string(),
                    Ok(Ok(_)) => "No active artwork request".into(),
                };
                tracing::warn!(reason = failure, "Artwork could not be loaded");
                self.failed = true;
                self.deadline = Some(Instant::now() + Duration::from_secs(60));
            }
        }
    }

    fn activate(&mut self, cover: Cover) {
        self.generation = self.generation.wrapping_add(1);
        self.active = Some(cover.data.clone());
        self.completed.push_front(cover);
        self.completed.truncate(4);
    }

    pub fn status(&self) -> Status {
        if self.active.is_some() {
            Status::Ready
        } else if self.job.is_some() {
            Status::Loading
        } else if self.failed {
            Status::Failed
        } else {
            Status::Unavailable
        }
    }

    pub fn image(&self) -> Option<(u64, &[u8])> {
        self.active
            .as_ref()
            .map(|data| (self.generation, data.bytes.as_ref()))
    }

    pub fn blocks(&self) -> Option<&image::RgbImage> {
        self.active.as_ref()?.blocks.as_deref()
    }

    pub fn aspect_ratio(&self) -> Option<f32> {
        let png = self.active.as_ref()?.bytes.get(16..24)?;
        let width = u32::from_be_bytes(png[..4].try_into().ok()?);
        let height = u32::from_be_bytes(png[4..].try_into().ok()?);
        (width != 0 && height != 0).then(|| width as f32 / height as f32)
    }

    pub fn palette(&self) -> Option<Palette> {
        self.active.as_ref().and_then(|data| data.palette)
    }
}

pub fn cover_blocks(image: &image::DynamicImage) -> Arc<image::RgbImage> {
    Arc::new(
        image
            .resize(48, 48, image::imageops::FilterType::Triangle)
            .into_rgb8(),
    )
}

pub fn draw_blocks(
    frame: &mut ratatui::Frame<'_>,
    area: ratatui::layout::Rect,
    image: &image::RgbImage,
) {
    use ratatui::style::{Color, Style};

    if area.is_empty() {
        return;
    }
    let width = u32::from(area.width);
    let height = u32::from(area.height) * 2;
    let grayscale = std::env::var_os("NO_COLOR").is_some_and(|value| !value.is_empty());
    let sample = |x: u32, y: u32| {
        let [r, g, b] = image
            .get_pixel(x * image.width() / width, y * image.height() / height)
            .0;
        [r, g, b]
    };
    let buffer = frame.buffer_mut();
    for y in 0..area.height {
        for x in 0..area.width {
            let top = u32::from(y) * 2;
            let upper = sample(u32::from(x), top);
            let lower = sample(u32::from(x), top + 1);
            let cell = &mut buffer[(area.x + x, area.y + y)];
            if grayscale {
                let luminance = |[r, g, b]: [u8; 3]| {
                    (54 * u32::from(r) + 183 * u32::from(g) + 19 * u32::from(b)) >> 8
                };
                let shade = ((luminance(upper) + luminance(lower)) / 104).min(4) as usize;
                cell.set_symbol([" ", "░", "▒", "▓", "█"][shade]);
            } else {
                cell.set_symbol("▀").set_style(
                    Style::default()
                        .fg(Color::from(upper))
                        .bg(Color::from(lower)),
                );
            }
        }
    }
}

impl Drop for Artwork {
    fn drop(&mut self) {
        if let Some(task) = &self.job {
            task.abort();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn rapid_changes_discard_a_completed_but_unconsumed_cover_and_palette() {
        let mut covers = Artwork::new(
            config::Artwork {
                cache_enabled: false,
                ..config::Artwork::default()
            },
            PathBuf::new(),
            false,
            true,
            false,
        );
        let old = Palette {
            dominant: [221, 10, 10],
            accent: [221, 25, 15],
            vibrant: [221, 25, 15],
        };
        let new = Palette {
            dominant: [10, 10, 221],
            accent: [15, 25, 221],
            vibrant: [15, 25, 221],
        };
        covers.requested = Some("old".into());
        covers.job = Some(tokio::spawn(async move {
            Ok(CoverData {
                bytes: [1].into(),
                blocks: None,
                palette: Some(old),
            })
        }));
        while !covers.job.as_ref().unwrap().is_finished() {
            tokio::task::yield_now().await;
        }
        covers.completed.push_back(Cover {
            url: "new".into(),
            data: CoverData {
                bytes: [2].into(),
                blocks: None,
                palette: Some(new),
            },
        });
        covers.select(Some("new"));
        assert!(covers.job.is_none());
        assert_eq!(covers.palette(), Some(new));
        assert_eq!(covers.image().unwrap().1, &[2]);
        covers.select(None);
        assert!(covers.image().is_none());
        assert_eq!(covers.palette(), None);
    }
}
