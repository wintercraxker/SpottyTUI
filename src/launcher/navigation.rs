use crate::ui::chrome::Hint;

use super::Page;

pub fn primary(page: Page) -> &'static [Hint<'static>] {
    match page {
        Page::Home => &[("↑↓", "Browse"), ("Enter", "Open"), ("Esc", "Back")],
        Page::Themes => &[
            ("↑↓", "Theme"),
            ("Enter", "Apply"),
            ("C", "Colors"),
            ("S", "Save"),
            ("/", "Find"),
        ],
        Page::Layout => &[
            ("Tab", "Focus"),
            ("[ ]", "Section"),
            ("←→", "Adjust"),
            ("S", "Save"),
        ],
        Page::Keys => &[
            ("↑↓", "Action"),
            ("Enter", "Edit"),
            ("/", "Find"),
            ("S", "Save"),
            ("Esc", "Back"),
        ],
        Page::Settings => &[
            ("Tab", "Focus"),
            ("↑↓", "Browse"),
            ("Enter", "Edit"),
            ("S", "Save"),
            ("/", "Find"),
        ],
        Page::Visualizer => &[
            ("Tab", "Style"),
            ("+/-", "Gain"),
            ("[ ]", "Bands"),
            ("↑↓", "Height"),
            ("Space", "Play/Pause"),
            ("Esc", "Back"),
        ],
        Page::Lyrics => &[
            ("P", "Options"),
            ("↑↓", "Scroll"),
            ("F", "Follow"),
            ("V", "View"),
            ("Esc", "Back"),
        ],
        Page::History => &[
            ("Tab", "Statistics"),
            ("W", "Period"),
            ("↑↓", "Browse"),
            ("T", "Recording"),
        ],
        Page::Players => &[("↑↓", "Select"), ("Enter", "Use player"), ("R", "Refresh")],
        Page::Diagnostics => &[
            ("↑↓", "Browse"),
            ("R", "Recheck"),
            ("T", "Test Rich Presence"),
            ("Esc", "Back"),
        ],
        Page::Setup => &[
            ("↑↓", "Choose"),
            ("←→", "Adjust"),
            ("Enter", "Save"),
            ("X", "Skip"),
        ],
        _ => &[("Esc", "Back")],
    }
}

pub fn secondary(page: Page) -> &'static [Hint<'static>] {
    match page {
        Page::Home => &[
            ("F2", "First-run setup"),
            ("/", "Command palette"),
            ("?", "Playback shortcuts"),
        ],
        Page::Themes => &[
            ("Tab", "Preview another view"),
            ("A", "Dynamic Album"),
            ("F", "Favorite theme"),
            ("*", "Favorites filter"),
            ("Del", "Reset selected color"),
            ("N", "Duplicate theme"),
            ("F2", "Rename theme"),
            ("Ctrl+Z/Y", "Undo / redo palette edits"),
            ("I", "Import palette"),
            ("X", "Export theme"),
            ("R", "Reset colors"),
            ("Esc", "Back"),
        ],
        Page::Layout => &[
            ("P", "Save profile"),
            ("L", "Load profile"),
            ("F2", "Rename profile"),
            ("D", "Duplicate profile"),
            ("I/X", "Import / export layout"),
            ("R", "Reset view"),
            ("Del", "Reset property"),
            ("Esc", "Back"),
        ],
        Page::Keys => &[
            ("+", "Add shortcut"),
            ("Del", "Remove shortcut"),
            ("F2", "Reset one"),
            ("R", "Restore defaults"),
            ("P/L", "Save / load profile"),
            ("I/X", "Import / export"),
        ],
        Page::Settings => &[
            ("R", "Reset category"),
            ("Shift+R", "Reset all"),
            ("+", "Add binding"),
            ("Del", "Remove binding"),
            ("Esc", "Back"),
        ],
        Page::Visualizer => &[("C", "Cycle theme color"), ("F3", "Command palette")],
        Page::Lyrics => &[
            ("PgUp/PgDn", "Scroll by ten lines"),
            ("+/-", "Adjust timing"),
            ("0", "Reset timing"),
            ("I", "Load local LRC"),
            ("E", "Open LRC editor"),
            ("Enter", "Timestamp editor line"),
            ("T/X", "Edit line / export LRC"),
            ("O", "Save song lyric settings"),
            ("A", "Toggle lyric alignment"),
            ("S", "Find alternatives"),
            ("R", "Retry lookup"),
        ],
        Page::History => &[
            ("F", "Last.fm charts"),
            ("E", "Export"),
            ("D", "Delete history"),
            ("Esc", "Back"),
        ],
        Page::Players => &[("A", "Forget selection"), ("Esc", "Back")],
        _ => &[],
    }
}
