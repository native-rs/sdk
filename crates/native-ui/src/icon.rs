//! Command icons: Path's set from `native-rs/design` (`icons/actions`, `icons/native`), drawn
//! as single-colour SVG. Only the window's own buttons use the Windows icon font, as every
//! Windows title bar does.
//!
//! File, folder and drive icons are not listed here: components request those from the
//! Windows Shell so they match the rest of the system.

/// Icon font shipped with Windows 11.
pub const ICON_FONT: &str = "Segoe Fluent Icons";
/// Same code points on Windows 10.
pub const ICON_FONT_FALLBACK: &str = "Segoe MDL2 Assets";

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Icon {
    Back,
    Forward,
    Up,
    Refresh,
    Home,
    Search,
    Add,
    NewFolder,
    Cut,
    Copy,
    Paste,
    Rename,
    Delete,
    Share,
    Sort,
    Filter,
    View,
    More,
    Settings,
    Pin,
    Folder,
    Download,
    Save,
    Edit,
    Play,
    Pause,
    Accept,
    Cancel,
    ChevronLeft,
    ChevronRight,
    ChevronUp,
    ChevronDown,
    Menu,
    WindowMinimize,
    WindowMaximize,
    WindowRestore,
    WindowClose,
}

impl Icon {
    pub const ALL: [Self; 37] = [
        Self::Back,
        Self::Forward,
        Self::Up,
        Self::Refresh,
        Self::Home,
        Self::Search,
        Self::Add,
        Self::NewFolder,
        Self::Cut,
        Self::Copy,
        Self::Paste,
        Self::Rename,
        Self::Delete,
        Self::Share,
        Self::Sort,
        Self::Filter,
        Self::View,
        Self::More,
        Self::Settings,
        Self::Pin,
        Self::Folder,
        Self::Download,
        Self::Save,
        Self::Edit,
        Self::Play,
        Self::Pause,
        Self::Accept,
        Self::Cancel,
        Self::ChevronLeft,
        Self::ChevronRight,
        Self::ChevronUp,
        Self::ChevronDown,
        Self::Menu,
        Self::WindowMinimize,
        Self::WindowMaximize,
        Self::WindowRestore,
        Self::WindowClose,
    ];

    /// The icon as SVG, 16 × 16, painted in one colour. `None` for the window buttons, which
    /// are glyphs of the Windows icon font.
    pub const fn svg(self) -> Option<&'static [u8]> {
        match self {
            Self::Back => Some(include_bytes!("../icons/arrow-left.svg")),
            Self::Forward => Some(include_bytes!("../icons/arrow-right.svg")),
            Self::Up => Some(include_bytes!("../icons/arrow-up.svg")),
            Self::Refresh => Some(include_bytes!("../icons/arrow-rotate-right.svg")),
            Self::Home => Some(include_bytes!("../icons/house.svg")),
            Self::Search => Some(include_bytes!("../icons/magnifier.svg")),
            Self::Add => Some(include_bytes!("../icons/plus.svg")),
            Self::NewFolder => Some(include_bytes!("../icons/folder-plus.svg")),
            Self::Cut => Some(include_bytes!("../icons/scissors.svg")),
            Self::Copy => Some(include_bytes!("../icons/copy.svg")),
            Self::Paste => Some(include_bytes!("../icons/clipboard-paste.svg")),
            Self::Rename => Some(include_bytes!("../icons/font-cursor.svg")),
            Self::Delete => Some(include_bytes!("../icons/trash-bin.svg")),
            Self::Share => Some(include_bytes!("../icons/arrow-up-from-square.svg")),
            Self::Sort => Some(include_bytes!("../icons/arrow-up-arrow-down.svg")),
            Self::Filter => Some(include_bytes!("../icons/funnel.svg")),
            Self::View => Some(include_bytes!("../icons/layout-cells.svg")),
            Self::More => Some(include_bytes!("../icons/ellipsis.svg")),
            Self::Settings => Some(include_bytes!("../icons/gear.svg")),
            Self::Pin => Some(include_bytes!("../icons/pin.svg")),
            Self::Folder => Some(include_bytes!("../icons/folder.svg")),
            Self::Download => Some(include_bytes!("../icons/arrow-down-to-line.svg")),
            Self::Save => Some(include_bytes!("../icons/floppy-disk.svg")),
            Self::Edit => Some(include_bytes!("../icons/pencil.svg")),
            Self::Play => Some(include_bytes!("../icons/play.svg")),
            Self::Pause => Some(include_bytes!("../icons/pause.svg")),
            Self::Accept => Some(include_bytes!("../icons/check.svg")),
            Self::Cancel => Some(include_bytes!("../icons/xmark.svg")),
            Self::ChevronLeft => Some(include_bytes!("../icons/chevron-left.svg")),
            Self::ChevronRight => Some(include_bytes!("../icons/chevron-right.svg")),
            Self::ChevronUp => Some(include_bytes!("../icons/chevron-up.svg")),
            Self::ChevronDown => Some(include_bytes!("../icons/chevron-down.svg")),
            Self::Menu => Some(include_bytes!("../icons/bars.svg")),
            Self::WindowMinimize
            | Self::WindowMaximize
            | Self::WindowRestore
            | Self::WindowClose => None,
        }
    }

    /// Private-use code point shared by `Segoe Fluent Icons` and `Segoe MDL2 Assets`.
    pub const fn code_point(self) -> char {
        match self {
            Self::Back => '\u{E72B}',
            Self::Forward => '\u{E72A}',
            Self::Up => '\u{E74A}',
            Self::Refresh => '\u{E72C}',
            Self::Home => '\u{E80F}',
            Self::Search => '\u{E721}',
            Self::Add => '\u{E710}',
            Self::NewFolder => '\u{E8F4}',
            Self::Cut => '\u{E8C6}',
            Self::Copy => '\u{E8C8}',
            Self::Paste => '\u{E77F}',
            Self::Rename => '\u{E8AC}',
            Self::Delete => '\u{E74D}',
            Self::Share => '\u{E72D}',
            Self::Sort => '\u{E8CB}',
            Self::Filter => '\u{E71C}',
            Self::View => '\u{E890}',
            Self::More => '\u{E712}',
            Self::Settings => '\u{E713}',
            Self::Pin => '\u{E718}',
            Self::Folder => '\u{E8B7}',
            Self::Download => '\u{E896}',
            Self::Save => '\u{E74E}',
            Self::Edit => '\u{E70F}',
            Self::Play => '\u{E768}',
            Self::Pause => '\u{E769}',
            Self::Accept => '\u{E73E}',
            Self::Cancel => '\u{E711}',
            Self::ChevronLeft => '\u{E76B}',
            Self::ChevronRight => '\u{E76C}',
            Self::ChevronUp => '\u{E70E}',
            Self::ChevronDown => '\u{E70D}',
            Self::Menu => '\u{E700}',
            Self::WindowMinimize => '\u{E921}',
            Self::WindowMaximize => '\u{E922}',
            Self::WindowRestore => '\u{E923}',
            Self::WindowClose => '\u{E8BB}',
        }
    }
}
