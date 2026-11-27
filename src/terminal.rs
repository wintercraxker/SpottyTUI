use std::{
    env,
    io::{self, IsTerminal, Stdout},
};

use crossterm::{
    cursor::{Hide, Show},
    event::{
        DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
        KeyboardEnhancementFlags, PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
    },
    execute,
    terminal::{self, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{Terminal, backend::CrosstermBackend};

use crate::artwork::{Graphics, Protocol};

pub struct Session {
    pub screen: Terminal<CrosstermBackend<Stdout>>,
    pub graphics: Graphics,
    _modes: Modes,
}

struct Modes {
    kitty: bool,
}

impl Session {
    pub fn open() -> io::Result<Self> {
        let mut stdout = io::stdout();
        if !stdout.is_terminal() || !io::stdin().is_terminal() {
            return Err(io::Error::other("Spotty TUI needs an interactive terminal"));
        }
        let (protocol, _) = graphics_protocol();
        let kitty = direct_kitty();
        terminal::enable_raw_mode()?;
        let modes = Modes { kitty };
        execute!(
            stdout,
            EnterAlternateScreen,
            Hide,
            EnableMouseCapture,
            EnableBracketedPaste
        )?;
        if kitty {
            execute!(
                stdout,
                PushKeyboardEnhancementFlags(
                    KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES
                        | KeyboardEnhancementFlags::REPORT_ALTERNATE_KEYS
                        | KeyboardEnhancementFlags::REPORT_EVENT_TYPES
                        | KeyboardEnhancementFlags::REPORT_ALL_KEYS_AS_ESCAPE_CODES
                )
            )?;
        }
        Ok(Self {
            screen: Terminal::new(CrosstermBackend::new(stdout))?,
            graphics: Graphics::new(protocol),
            _modes: modes,
        })
    }

    pub fn clear_images(&mut self) -> io::Result<()> {
        self.graphics.clear(self.screen.backend_mut())
    }

    pub fn draw_images(
        &mut self,
        placement: &crate::launcher::Placement<'_>,
        force: bool,
    ) -> io::Result<()> {
        self.graphics.draw(
            self.screen.backend_mut(),
            placement
                .image
                .as_ref()
                .map(|(id, bytes)| (*id, bytes.as_ref())),
            placement.area,
            force,
        )
    }

    pub fn cell_aspect() -> f32 {
        terminal::window_size()
            .ok()
            .filter(|size| {
                size.width != 0 && size.height != 0 && size.columns != 0 && size.rows != 0
            })
            .map_or(2.0, |size| {
                let x = f32::from(size.width) / f32::from(size.columns);
                let y = f32::from(size.height) / f32::from(size.rows);
                (y / x).clamp(0.25, 8.0)
            })
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.clear_images();
        let _ = self.screen.show_cursor();
    }
}

impl Drop for Modes {
    fn drop(&mut self) {
        let mut stdout = io::stdout();
        if self.kitty {
            let _ = execute!(stdout, PopKeyboardEnhancementFlags);
        }
        let _ = execute!(
            stdout,
            DisableBracketedPaste,
            DisableMouseCapture,
            LeaveAlternateScreen,
            Show
        );
        let _ = terminal::disable_raw_mode();
    }
}

fn direct_kitty() -> bool {
    env::var("TERM").is_ok_and(|term| term == "xterm-kitty")
        && env::var("TERM_PROGRAM").as_deref() != Ok("vscode")
        && env::var_os("TMUX").is_none()
        && env::var_os("STY").is_none()
}

pub fn graphics_protocol() -> (Protocol, &'static str) {
    use Protocol::*;
    if env::var_os("TMUX").is_some()
        || env::var_os("STY").is_some()
        || env::var("TERM").is_ok_and(|term| term.starts_with("tmux") || term.starts_with("screen"))
    {
        return (Blocks, "Multiplexer detected");
    }
    if env::var_os("SPOTTY_GRAPHICS").is_some() {
        return match env::var("SPOTTY_GRAPHICS").as_deref() {
            Ok("kitty") => (Kitty, "SPOTTY_GRAPHICS override"),
            Ok("iterm2") => (Iterm2, "SPOTTY_GRAPHICS override"),
            Ok("blocks" | "auto") => {
                if env::var("SPOTTY_GRAPHICS").as_deref() == Ok("blocks") {
                    return (Blocks, "SPOTTY_GRAPHICS override");
                }
                detect_graphics()
            }
            _ => (Blocks, "Unknown SPOTTY_GRAPHICS value"),
        };
    }
    detect_graphics()
}

fn detect_graphics() -> (Protocol, &'static str) {
    match env::var("TERM_PROGRAM").as_deref() {
        Ok("vscode") => (
            Protocol::Blocks,
            "VS Code image support is controlled by terminal settings",
        ),
        Ok("iTerm.app" | "WezTerm" | "mintty") => (Protocol::Iterm2, "Identified by TERM_PROGRAM"),
        _ if direct_kitty() || env::var("TERM").as_deref() == Ok("xterm-ghostty") => {
            (Protocol::Kitty, "Identified by TERM")
        }
        _ => (Protocol::Blocks, "No image protocol identified"),
    }
}
