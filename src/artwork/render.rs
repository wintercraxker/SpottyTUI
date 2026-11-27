use std::io::{self, Write};

use base64::{Engine, engine::general_purpose::STANDARD};
use crossterm::{cursor::MoveTo, queue};
use ratatui::{Frame, buffer::CellDiffOption, layout::Rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protocol {
    Kitty,
    Iterm2,
    Blocks,
}

pub struct Graphics {
    protocol: Protocol,
    id: u32,
    alternate: bool,
    image: Option<(u64, Rect)>,
}

impl Graphics {
    pub fn new(protocol: Protocol) -> Self {
        Self {
            protocol,
            id: std::process::id()
                .wrapping_mul(4)
                .wrapping_add(0x5350_0000)
                .max(1),
            alternate: false,
            image: None,
        }
    }

    pub fn protocol(&self) -> Protocol {
        self.protocol
    }

    /// Kitty consumes the prepared PNG only once. A placement ID lets resize replace
    /// the previous rectangle without uploading the image or clearing the terminal.
    pub fn draw(
        &mut self,
        out: &mut impl Write,
        content: Option<(u64, &[u8])>,
        area: Rect,
        force: bool,
    ) -> io::Result<()> {
        if self.protocol == Protocol::Blocks {
            return Ok(());
        }
        let Some((version, png)) = content.filter(|_| !area.is_empty()) else {
            return self.clear(out);
        };
        if !force && self.image == Some((version, area)) {
            return Ok(());
        }
        if self.protocol == Protocol::Iterm2 {
            if let Some((_, previous)) = self.image {
                let overlap = previous.intersection(area);
                for y in overlap.top()..overlap.bottom() {
                    queue!(out, MoveTo(overlap.x, y))?;
                    write!(out, "\x1b[{}X", overlap.width)?;
                }
            }
            queue!(out, MoveTo(area.x, area.y))?;
            write!(
                out,
                "\x1b]1337;File=inline=1;size={};width={};height={};preserveAspectRatio=1;doNotMoveCursor=1:{}\x07",
                png.len(),
                area.width,
                area.height,
                STANDARD.encode(png)
            )?;
            out.flush()?;
            self.image = Some((version, area));
            return Ok(());
        }
        let replace = self.image.is_none_or(|(loaded, _)| loaded != version);
        let previous = self.kitty_id();
        if replace && self.image.is_some() {
            self.alternate = !self.alternate;
        }
        let id = self.kitty_id();
        if replace || force {
            // Keep the current placement visible while the replacement uploads.
            self.image = Some((version, area));
            upload(out, id, png)?;
        }
        queue!(out, MoveTo(area.x, area.y))?;
        write!(
            out,
            "\x1b_Ga=p,i={id},p=1,c={},r={},C=1,q=2\x1b\\",
            area.width, area.height
        )?;
        if previous != id {
            delete_kitty(out, previous)?;
        }
        out.flush()?;
        self.image = Some((version, area));
        Ok(())
    }

    fn kitty_id(&self) -> u32 {
        self.id.wrapping_add(u32::from(self.alternate))
    }

    pub fn clear(&mut self, out: &mut impl Write) -> io::Result<()> {
        if self.image.take().is_some() && self.protocol == Protocol::Kitty {
            delete_kitty(out, self.id)?;
            delete_kitty(out, self.id.wrapping_add(1))?;
            self.alternate = false;
            out.flush()?;
        }
        Ok(())
    }
}

fn delete_kitty(out: &mut impl Write, id: u32) -> io::Result<()> {
    write!(out, "\x1b_Ga=d,d=I,i={id},q=2\x1b\\")
}

/// Inline images occupy text cells; let the next frame restore the cells when
/// the image goes away by keeping this state in the diff buffer.
pub fn reserve_inline_image(frame: &mut Frame<'_>, area: Rect) {
    let buffer = frame.buffer_mut();
    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            buffer[(x, y)].set_diff_option(CellDiffOption::Skip);
        }
    }
}

fn upload(out: &mut impl Write, id: u32, png: &[u8]) -> io::Result<()> {
    // 3072 raw bytes produce at most 4096 base64 bytes, the Kitty chunk limit.
    let mut chunks = png.chunks(3072).peekable();
    let mut first = true;
    let mut encoded = [0; 4096];
    while let Some(chunk) = chunks.next() {
        let more = u8::from(chunks.peek().is_some());
        let len = STANDARD
            .encode_slice(chunk, &mut encoded)
            .map_err(io::Error::other)?;
        if first {
            write!(out, "\x1b_Ga=t,f=100,t=d,i={id},q=2,m={more};")?;
            first = false;
        } else {
            write!(out, "\x1b_Gm={more};")?;
        }
        out.write_all(&encoded[..len])?;
        out.write_all(b"\x1b\\")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_uploads_on_change_and_deletes_owned_image() {
        let mut out = Vec::new();
        let mut graphics = Graphics::new(Protocol::Kitty);
        let data = [7; 4097];
        let area = Rect::new(2, 2, 12, 6);
        graphics
            .draw(&mut out, Some((1, &data)), area, false)
            .unwrap();
        assert!(String::from_utf8_lossy(&out).contains("m=1;"));
        assert!(String::from_utf8_lossy(&out).contains("\x1b_Gm=0;"));
        out.clear();
        graphics
            .draw(&mut out, Some((1, &data)), area, false)
            .unwrap();
        assert!(out.is_empty());
        graphics
            .draw(&mut out, Some((1, &data)), Rect { x: 3, ..area }, false)
            .unwrap();
        assert!(String::from_utf8_lossy(&out).contains("a=p,"));
        assert!(!String::from_utf8_lossy(&out).contains("a=t,"));
        out.clear();
        graphics.clear(&mut out).unwrap();
        assert!(String::from_utf8_lossy(&out).contains("a=d,d=I,"));
        out.clear();
        Graphics::new(Protocol::Blocks)
            .draw(&mut out, Some((1, &data)), area, false)
            .unwrap();
        assert!(out.is_empty());
    }
}
