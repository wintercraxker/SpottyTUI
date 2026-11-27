use std::{fs, path::Path};

use anyhow::{Context, Result, ensure};
use ratatui::style::Color;
use serde::Deserialize;

use super::Theme;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    name: String,
    colors: Colors,
    #[serde(default)]
    source: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Colors {
    background: Option<String>,
    accent: Option<String>,
    border: Option<String>,
    title: Option<String>,
    artist: Option<String>,
    album: Option<String>,
    progress: Option<String>,
    progress_empty: Option<String>,
    shortcut: Option<String>,
    status: Option<String>,
    heading: Option<String>,
    selection: Option<String>,
    keycap: Option<String>,
    visualizer: Option<String>,
    lyric_active: Option<String>,
    lyric_inactive: Option<String>,
    notification: Option<String>,
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 80
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

pub fn names(directory: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(directory)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let file = entry.file_name();
            let name = file.to_str()?.strip_suffix(".toml")?;
            (valid_name(name) && load(directory, name, super::default_theme()).is_ok())
                .then(|| name.into())
        })
        .collect();
    names.sort_unstable();
    names
}

pub fn load(directory: &Path, name: &str, base: Theme) -> Result<Theme> {
    ensure!(
        valid_name(name),
        "Theme names use letters, digits, underscores or hyphens"
    );
    read_file(&directory.join(format!("{name}.toml")), base)
}

fn decode(text: &str, base: Theme) -> Result<Theme> {
    let file: File = toml::from_str(text)?;
    ensure!(!file.name.trim().is_empty(), "Theme display name is empty");
    let colors = file.colors;
    let parse = |value: Option<String>, default: Color, field: &str| {
        value.as_deref().map_or(Ok(default), |text| {
            let hex = text
                .strip_prefix('#')
                .filter(|hex| hex.len() == 6)
                .with_context(|| format!("{field} must be #RRGGBB"))?;
            ensure!(
                hex.bytes().all(|b| b.is_ascii_hexdigit()),
                "{field} must be #RRGGBB"
            );
            Ok(Color::from_u32(u32::from_str_radix(hex, 16)?))
        })
    };
    let accent = parse(colors.accent, base.accent, "accent")?;
    let background = parse(colors.background, base.background, "background")?;
    let album = parse(colors.album, base.album, "album")?;
    let shortcut = parse(colors.shortcut, accent, "shortcut")?;
    Ok(Theme {
        background,
        surface: background,
        accent,
        border: parse(colors.border, accent, "border")?,
        title: parse(colors.title, base.title, "title")?,
        artist: parse(colors.artist, base.artist, "artist")?,
        album,
        progress: parse(colors.progress, accent, "progress")?,
        progress_empty: parse(colors.progress_empty, base.progress_empty, "progress_empty")?,
        shortcut,
        status: parse(colors.status, accent, "status")?,
        heading: parse(colors.heading, accent, "heading")?,
        selection: parse(colors.selection, accent, "selection")?,
        keycap: parse(colors.keycap, shortcut, "keycap")?,
        visualizer: parse(colors.visualizer, accent, "visualizer")?,
        lyric_active: parse(colors.lyric_active, accent, "lyric_active")?,
        lyric_inactive: parse(colors.lyric_inactive, album, "lyric_inactive")?,
        notification: parse(colors.notification, accent, "notification")?,
    })
}

pub fn read_file(path: &Path, base: Theme) -> Result<Theme> {
    let meta = fs::metadata(path)?;
    ensure!(
        meta.is_file() && meta.len() <= 32 * 1024,
        "Expected a TOML theme file up to 32 KiB"
    );
    decode(&fs::read_to_string(path)?, base)
}

/// Accept Pywal's colors.json and Wallust templates with flat named colors.
pub fn read_palette(path: &Path) -> Result<Theme> {
    let metadata = fs::metadata(path)?;
    ensure!(
        metadata.is_file() && metadata.len() <= 32 * 1024,
        "Expected a palette JSON file up to 32 KiB"
    );
    let json: serde_json::Value = serde_json::from_slice(&fs::read(path)?)?;
    let special = json.get("special").unwrap_or(&json);
    let colors = json.get("colors").unwrap_or(&json);
    let get = |object: &serde_json::Value, key: &str| {
        let value = object
            .get(key)
            .and_then(serde_json::Value::as_str)
            .with_context(|| format!("Palette field {key} is missing"))?;
        super::parse_hex(value)
    };
    let background = get(special, "background")?;
    let title = get(special, "foreground")?;
    let accent = get(colors, "color4")?;
    let artist = get(colors, "color7").unwrap_or(title);
    let album = get(colors, "color15").unwrap_or(title);
    let progress_empty = get(colors, "color8").unwrap_or(super::default_theme().progress_empty);
    Ok(Theme {
        background,
        surface: background,
        accent,
        border: accent,
        title,
        artist,
        album,
        progress: accent,
        progress_empty,
        shortcut: accent,
        status: accent,
        heading: accent,
        selection: accent,
        keycap: accent,
        visualizer: accent,
        lyric_active: accent,
        lyric_inactive: album,
        notification: accent,
    })
}

pub fn display_name(directory: &Path, id: &str) -> Option<String> {
    let path = directory.join(format!("{id}.toml"));
    let meta = fs::metadata(&path).ok()?;
    if !valid_name(id) || !meta.is_file() || meta.len() > 32 * 1024 {
        return None;
    }
    let name = toml::from_str::<File>(&fs::read_to_string(path).ok()?)
        .ok()?
        .name;
    Some(
        name.chars()
            .filter(|ch| !ch.is_control())
            .take(80)
            .collect(),
    )
}

pub fn writable_name(name: &str) -> Result<()> {
    ensure!(
        valid_name(name),
        "Theme IDs use letters, digits, hyphens and underscores"
    );
    ensure!(
        !matches!(name, "album" | "terminal") && super::preset(name).is_none(),
        "This name is reserved for a built-in theme"
    );
    Ok(())
}

pub fn external(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|data| data.is_file() && data.len() <= 32 * 1024)
        && fs::read_to_string(path)
            .ok()
            .and_then(|text| toml::from_str::<File>(&text).ok())
            .is_some_and(|file| file.source.as_deref() == Some("external"))
}

pub fn write_import(path: &Path, name: &str, theme: Theme) -> Result<()> {
    write_with_source(path, name, theme, false, true)
}

pub fn write_theme(path: &Path, name: &str, theme: Theme, replace: bool) -> Result<()> {
    write_with_source(path, name, theme, replace, replace && external(path))
}

fn write_with_source(
    path: &Path,
    name: &str,
    theme: Theme,
    replace: bool,
    external: bool,
) -> Result<()> {
    use std::io::Write;
    let fallback = super::default_theme();
    let mut colors = toml::Table::new();
    for (index, key) in super::COLOR_FIELDS.iter().enumerate() {
        let value = match theme.color(index) {
            Color::Rgb(_, _, _) => theme.color(index),
            _ => fallback.color(index),
        };
        colors.insert((*key).into(), toml::Value::String(super::hex(value)));
    }
    let mut document = toml::Table::new();
    document.insert("name".into(), toml::Value::String(name.into()));
    if external {
        document.insert("source".into(), toml::Value::String("external".into()));
    }
    document.insert("colors".into(), toml::Value::Table(colors));
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
    temporary.write_all(toml::to_string_pretty(&document)?.as_bytes())?;
    temporary.as_file().sync_all()?;
    if replace {
        temporary.persist(path)?;
    } else {
        temporary
            .persist_noclobber(path)
            .context("That file already exists. Use a new name.")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_partial_custom_theme_and_rejects_bad_inputs() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("example.toml");
        let base = super::super::default_theme();
        fs::write(&path, "name = 'Example'\n[colors]\naccent = '#CBA612'").unwrap();
        let theme = load(temp.path(), "example", base).unwrap();
        assert_eq!(theme.accent, Color::Rgb(203, 166, 18));
        assert_eq!(theme.shortcut, theme.accent);
        assert_eq!(theme.title, base.title);
        assert_eq!(names(temp.path()), vec!["example"]);
        assert!(load(temp.path(), "../example", base).is_err());
        fs::write(path, "name = 'Example'\n[colors]\nprogress = '#FOO001'").unwrap();
        assert!(load(temp.path(), "example", base).is_err());
        assert!(names(temp.path()).is_empty());
    }
    #[test]
    fn saving_requires_explicit_overwrite() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("example.toml");
        let original = super::super::default_theme();
        write_theme(&path, "Example", original, false).unwrap();
        let mut edited = original;
        edited.set_color(1, Color::Rgb(252, 86, 40));
        assert!(write_theme(&path, "Example", edited, false).is_err());
        assert_eq!(read_file(&path, original).unwrap().accent, original.accent);
        write_theme(&path, "Example", edited, true).unwrap();
        assert_eq!(read_file(&path, original).unwrap().accent, edited.accent);
    }
}
