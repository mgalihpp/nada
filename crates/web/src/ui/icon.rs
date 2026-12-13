//! Nada's icon set (docs/design/Icon.dc.html): 24 px grid, 2 px stroke, round caps.

use dioxus::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IconName {
    Home,
    Search,
    Library,
    Upload,
    Plus,
    Play,
    Pause,
    Next,
    Prev,
    Shuffle,
    Repeat,
    Heart,
    HeartFilled,
    /// "Pilihan artis" on an album; filled once it is the pick.
    Star,
    StarFilled,
    More,
    Queue,
    Lyrics,
    Volume,
    Full,
    Down,
    Up,
    Left,
    Right,
    Close,
    Sliders,
    User,
    Clock,
    Check,
    Trash,
    Edit,
    Share,
    Download,
    WifiOff,
    Alert,
    Info,
    Note,
    Grid,
    List,
    Sort,
    Drag,
    Image,
    Lock,
    Eye,
    Mail,
    Back,
    Logout,
    Moon,
    Keyboard,
    Compass,
    Mic,
    Bell,
    Sun,
    /// Speaker with a slash, for mute. Built from `volume` with a strike.
    VolumeOff,
    /// Person with a check, for "following".
    UserCheck,
}

impl IconName {
    pub const fn path(self) -> &'static str {
        use IconName::*;
        match self {
            Home => "M3 10.5 12 3l9 7.5V20a1 1 0 0 1-1 1h-5v-6h-6v6H4a1 1 0 0 1-1-1z",
            Search => "M11 4a7 7 0 1 0 0 14a7 7 0 1 0 0-14zM20 20l-4-4",
            Library => "M5 4v16M10 4v16M14.5 4.5l5 15",
            Upload => "M12 16V4M7 9l5-5 5 5M4 20h16",
            Plus => "M12 5v14M5 12h14",
            Play => "M7 4.5v15l13-7.5z",
            Pause => "M6.5 4h4v16h-4zM13.5 4h4v16h-4z",
            Next => "M5 5l10 7-10 7zM17 5h2v14h-2z",
            Prev => "M19 5 9 12l10 7zM5 5h2v14H5z",
            Shuffle => "M3 7h3.5c4 0 6 10 10 10H21M18 14l3 3-3 3M3 17h3.5c1.5 0 2.7-1.4 3.7-3M14 10c.9-1.6 2-3 3.5-3H21M18 4l3 3-3 3",
            Repeat => "M4 11V9a3 3 0 0 1 3-3h13M17 3l3 3-3 3M20 13v2a3 3 0 0 1-3 3H4M7 21l-3-3 3-3",
            Star | StarFilled => "M12 3.5l2.6 5.3 5.9.9-4.3 4.1 1 5.8L12 16.9l-5.2 2.7 1-5.8-4.3-4.1 5.9-.9z",
            Heart | HeartFilled => {
                "M12 20s-7.5-4.6-7.5-10.2A4.3 4.3 0 0 1 12 7.1a4.3 4.3 0 0 1 7.5 2.7C19.5 15.4 12 20 12 20z"
            }
            More => "M5 12h.01M12 12h.01M19 12h.01",
            Queue => "M4 6h12M4 11h12M4 16h7M15 14v7l5.5-3.5z",
            Lyrics => "M4 5h16v11H10l-6 4zM8 9h8M8 12h5",
            Volume => "M4 9v6h4l5 4V5L8 9zM16.5 9a4 4 0 0 1 0 6M19 6.5a7.5 7.5 0 0 1 0 11",
            VolumeOff => "M4 9v6h4l5 4V5L8 9zM16 9l5 6M21 9l-5 6",
            Full => "M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5",
            Down => "M6 9l6 6 6-6",
            Up => "M6 15l6-6 6 6",
            Left => "M15 6l-6 6 6 6",
            Right => "M9 6l6 6-6 6",
            Close => "M6 6l12 12M18 6 6 18",
            Sliders => "M4 7h9M17 7h3M15 5v4M4 17h3M11 17h9M9 15v4",
            UserCheck => "M10 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM2 21a8 8 0 0 1 16 0M16 11l2 2 4-4",
            User => "M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM4 21a8 8 0 0 1 16 0",
            Clock => "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 7v5l3 2",
            Check => "M5 12.5l4.5 4.5L19 7",
            Trash => "M4 7h16M10 11v6M14 11v6M6 7l1 13h10l1-13M9 7V4h6v3",
            Edit => "M4 20h4L19 9l-4-4L4 16zM14 6l4 4",
            Share => "M12 15V3M7 8l5-5 5 5M5 13v7h14v-7",
            Download => "M12 4v12M7 11l5 5 5-5M4 20h16",
            WifiOff => {
                "M3 3l18 18M8.5 16.5a5 5 0 0 1 7 0M5 13a10 10 0 0 1 5-2.6M14.5 10.5a10 10 0 0 1 4.5 2.5M2 9.5a15 15 0 0 1 4.5-3M10.5 5.1A15 15 0 0 1 22 9.5M12 20h.01"
            }
            Alert => "M12 3 2 20h20zM12 10v4M12 17h.01",
            Info => "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM12 11v5M12 8h.01",
            Note => "M9 18V5l11-2v13M9 18a3 3 0 1 1-6 0 3 3 0 0 1 6 0zM20 16a3 3 0 1 1-6 0 3 3 0 0 1 6 0z",
            Grid => "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z",
            List => "M9 6h11M9 12h11M9 18h11M4 6h.01M4 12h.01M4 18h.01",
            Sort => "M4 7h16M7 12h10M10 17h4",
            Drag => "M9 6h.01M15 6h.01M9 12h.01M15 12h.01M9 18h.01M15 18h.01",
            Image => "M4 5h16v14H4zM4 16l5-5 4 4 3-3 4 4M15 9h.01",
            Lock => "M6 11h12v9H6zM9 11V8a3 3 0 0 1 6 0v3",
            Eye => "M2 12s4-7 10-7 10 7 10 7-4 7-10 7S2 12 2 12zM12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6z",
            Mail => "M3 6h18v12H3zM3 7l9 6 9-6",
            Back => "M19 12H5M11 6l-6 6 6 6",
            Logout => "M15 4h4v16h-4M10 8l-4 4 4 4M6 12h10",
            Moon => "M20 14A8 8 0 0 1 10 4a8 8 0 1 0 10 10z",
            Sun => {
                "M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"
            }
            Keyboard => "M3 6h18v12H3zM7 10h.01M11 10h.01M15 10h.01M7 14h10",
            Compass => "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM15.5 8.5l-2 5-5 2 2-5z",
            Mic => "M12 3a3 3 0 0 0-3 3v6a3 3 0 0 0 6 0V6a3 3 0 0 0-3-3zM5 11a7 7 0 0 0 14 0M12 18v3",
            Bell => "M6 16V11a6 6 0 0 1 12 0v5l2 2H4zM10 21h4",
        }
    }

    const fn filled(self) -> bool {
        matches!(self, IconName::Play | IconName::Pause | IconName::Next | IconName::Prev | IconName::HeartFilled | IconName::StarFilled)
    }
}

/// Decorative by default (`aria-hidden`); the button around it carries the label.
#[component]
pub fn Icon(name: IconName, #[props(default = 24)] size: u32, #[props(default)] class: String) -> Element {
    let filled = name.filled();
    let fill = if filled { "currentColor" } else { "none" };
    let stroke = if filled && !matches!(name, IconName::HeartFilled | IconName::StarFilled) { "none" } else { "currentColor" };
    let width = if matches!(name, IconName::More | IconName::Drag) { "3" } else { "2" };
    rsx! {
        svg {
            class: "flex-none {class}",
            width: "{size}",
            height: "{size}",
            view_box: "0 0 24 24",
            fill,
            stroke,
            stroke_width: width,
            stroke_linecap: "round",
            stroke_linejoin: "round",
            "aria-hidden": "true",
            path { d: name.path() }
        }
    }
}
