//! Shared UI primitives. Screens build from these and never touch web-sys.

pub mod button;
pub mod card;
pub mod cover;
pub mod icon;
pub mod layer;
pub mod menu;
pub mod overlay;
pub mod page;
pub mod stat;
pub mod state;
pub mod toast;
pub mod track;
pub mod a_auth;
pub mod a_controls;
pub mod b_browse;
pub mod b_clock;
pub mod b_hits;
pub mod b_pull;
pub mod b_tile;
pub mod b_track_table;
pub mod c_header;
pub mod c_library;
pub mod c_playlist;

pub use button::{Button, Chip, IconButton, Tag, Variant};
pub use card::{Card, Shelf};
pub use cover::{Art, Cover};
pub use icon::{Icon, IconName};
pub use layer::{use_ui, FullView, Overlay, Panel, Ui};
pub use overlay::{ContextMenu, Dialog, DialogActions, MenuItem, Sheet};
pub use page::{AuthFrame, Logo, PageHeading};
pub use stat::{Stat, Stats};
pub use state::{EmptyState, ErrorState, OfflineBanner, Skeleton, SkeletonRows};
pub use toast::{use_toaster, Toaster};
pub use track::{EqBars, PlayingBadge, PlayingBars, TrackList, TrackRow};
