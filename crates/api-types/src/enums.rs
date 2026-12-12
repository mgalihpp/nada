use serde::{Deserialize, Serialize};

/// Declares a unit enum stored as lowercase text in the database and on the wire.
macro_rules! text_enum {
    ($(#[$m:meta])* $name:ident { $($variant:ident => $text:literal),* $(,)? } default $default:ident) => {
        $(#[$m])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
        #[serde(rename_all = "snake_case")]
        pub enum $name { $($variant),* }

        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$variant),*];

            pub const fn as_str(self) -> &'static str {
                match self { $($name::$variant => $text),* }
            }

            pub fn parse(s: &str) -> Option<Self> {
                match s { $($text => Some($name::$variant),)* _ => None }
            }
        }

        impl Default for $name {
            fn default() -> Self { $name::$default }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str(self.as_str()) }
        }

        impl std::str::FromStr for $name {
            type Err = String;
            fn from_str(s: &str) -> Result<Self, Self::Err> {
                Self::parse(s).ok_or_else(|| format!("invalid {}: {s}", stringify!($name)))
            }
        }
    };
}

text_enum!(Role { User => "user", Admin => "admin" } default User);

text_enum!(
    /// Who may see a track or playlist. Uploads always start private.
    Visibility { Private => "private", Unlisted => "unlisted", Public => "public" } default Private
);

text_enum!(TrackStatus { Uploading => "uploading", Processing => "processing", Ready => "ready", Failed => "failed" } default Uploading);

text_enum!(AlbumKind { Album => "album", Single => "single", Ep => "ep" } default Single);

text_enum!(Theme { Dark => "dark", Light => "light", System => "system" } default Dark);

text_enum!(AudioQuality { Normal => "normal", High => "high" } default Normal);

text_enum!(TextSize { Small => "small", Default => "default", Large => "large" } default Default);

text_enum!(RepeatMode { Off => "off", All => "all", One => "one" } default Off);

text_enum!(PlayEventKind { Start => "start", Skip => "skip", Complete => "complete", Error => "error" } default Start);

text_enum!(
    /// Where a play started. Feeds the "2 taps to a song" metric.
    PlaySource {
        QuickPick => "quick_pick",
        HomeShelf => "home_shelf",
        Search => "search",
        Playlist => "playlist",
        Album => "album",
        Artist => "artist",
        Category => "category",
        Library => "library",
        Liked => "liked",
        Queue => "queue",
        Other => "other",
    } default Other
);

text_enum!(LibraryKind { Playlist => "playlist", Album => "album" } default Playlist);

text_enum!(
    LibraryFilter { All => "all", Playlists => "playlists", Albums => "albums", Artists => "artists", Uploads => "uploads" } default All
);

text_enum!(
    LibrarySort { Recent => "recent", Added => "added", Alphabetical => "alphabetical", Creator => "creator" } default Recent
);

text_enum!(
    SearchType {
        All => "all",
        Tracks => "tracks",
        Artists => "artists",
        Albums => "albums",
        Playlists => "playlists",
        Uploads => "uploads",
        Users => "users",
    } default All
);

text_enum!(JobKind { ProcessTrack => "process_track", RefreshStats => "refresh_stats", CleanupUploads => "cleanup_uploads" } default ProcessTrack);

text_enum!(JobStatus { Queued => "queued", Running => "running", Done => "done", Failed => "failed" } default Queued);

impl AudioQuality {
    pub const fn kbps(self) -> u32 {
        match self {
            AudioQuality::Normal => 128,
            AudioQuality::High => 256,
        }
    }
}

impl RepeatMode {
    pub const fn next(self) -> Self {
        match self {
            RepeatMode::Off => RepeatMode::All,
            RepeatMode::All => RepeatMode::One,
            RepeatMode::One => RepeatMode::Off,
        }
    }
}

impl Visibility {
    pub const fn label(self) -> &'static str {
        match self {
            Visibility::Private => "Pribadi",
            Visibility::Unlisted => "Unlisted",
            Visibility::Public => "Publik",
        }
    }
}
