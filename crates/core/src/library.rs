//! Koleksi: which items a filter shows and how they sort. The database supplies entries that
//! are already privacy-filtered; this module only arranges them.

use api_types::{LibraryFilter, LibraryItem, LibrarySort, Timestamp};

use crate::normalize::name_key;

pub const LIKED_SONGS_LABEL: &str = "Lagu disukai";
pub const UPLOADS_LABEL: &str = "Upload kamu";

/// One row of the library before sorting. `last_activity` drives the `recent` sort,
/// `added_at` the `added` sort.
#[derive(Debug, Clone)]
pub struct Entry {
    pub item: LibraryItem,
    pub name: String,
    pub creator: String,
    pub added_at: Timestamp,
    pub last_activity: Timestamp,
}

fn shown_by(item: &LibraryItem, filter: LibraryFilter) -> bool {
    matches!(
        (filter, item),
        (LibraryFilter::All, _)
            | (LibraryFilter::Playlists, LibraryItem::LikedSongs { .. } | LibraryItem::Playlist { .. })
            | (LibraryFilter::Albums, LibraryItem::Album { .. })
            | (LibraryFilter::Artists, LibraryItem::Artist { .. })
            | (LibraryFilter::Uploads, LibraryItem::Uploads { .. })
    )
}

/// Lagu disukai first, then Upload kamu, then pinned playlists, then the rest in `sort` order.
fn tier(item: &LibraryItem) -> u8 {
    match item {
        LibraryItem::LikedSongs { .. } => 0,
        LibraryItem::Uploads { .. } => 1,
        LibraryItem::Playlist { pinned: true, .. } => 2,
        _ => 3,
    }
}

pub fn arrange(entries: Vec<Entry>, filter: LibraryFilter, sort: LibrarySort, q: Option<&str>) -> Vec<LibraryItem> {
    let needle = q.map(name_key).filter(|s| !s.is_empty());
    let mut shown: Vec<Entry> = entries
        .into_iter()
        .filter(|e| shown_by(&e.item, filter))
        .filter(|e| needle.as_ref().is_none_or(|n| name_key(&e.name).contains(n.as_str())))
        .collect();
    shown.sort_by(|a, b| {
        tier(&a.item).cmp(&tier(&b.item)).then_with(|| match sort {
            LibrarySort::Recent => b.last_activity.cmp(&a.last_activity),
            LibrarySort::Added => b.added_at.cmp(&a.added_at),
            LibrarySort::Alphabetical => name_key(&a.name).cmp(&name_key(&b.name)),
            LibrarySort::Creator => {
                name_key(&a.creator).cmp(&name_key(&b.creator)).then_with(|| name_key(&a.name).cmp(&name_key(&b.name)))
            }
        })
    });
    shown.into_iter().map(|e| e.item).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use api_types::{ArtistId, ArtistSummary};
    use time::{Duration, OffsetDateTime};

    fn artist(name: &str, creator: &str, days_ago: i64) -> Entry {
        let at = OffsetDateTime::UNIX_EPOCH + Duration::days(1000 - days_ago);
        Entry {
            item: LibraryItem::Artist {
                artist: ArtistSummary { id: ArtistId::default(), name: name.into(), image_url: None, track_count: 1 },
            },
            name: name.into(),
            creator: creator.into(),
            added_at: at,
            last_activity: at,
        }
    }

    fn pinned_entry(item: LibraryItem, name: &str) -> Entry {
        Entry { item, name: name.into(), creator: String::new(), added_at: OffsetDateTime::UNIX_EPOCH, last_activity: OffsetDateTime::UNIX_EPOCH }
    }

    fn names(items: &[LibraryItem]) -> Vec<String> {
        items
            .iter()
            .map(|i| match i {
                LibraryItem::LikedSongs { .. } => "liked".into(),
                LibraryItem::Uploads { .. } => "uploads".into(),
                LibraryItem::Artist { artist } => artist.name.clone(),
                _ => "other".into(),
            })
            .collect()
    }

    fn sample() -> Vec<Entry> {
        vec![
            artist("Bara", "zz", 5),
            pinned_entry(LibraryItem::Uploads { count: 2 }, UPLOADS_LABEL),
            artist("Arka", "aa", 1),
            pinned_entry(LibraryItem::LikedSongs { count: 3 }, LIKED_SONGS_LABEL),
        ]
    }

    #[test]
    fn liked_songs_pinned_first_then_sorted() {
        assert_eq!(names(&arrange(sample(), LibraryFilter::All, LibrarySort::Recent, None)), ["liked", "uploads", "Arka", "Bara"]);
        assert_eq!(names(&arrange(sample(), LibraryFilter::All, LibrarySort::Creator, None)), ["liked", "uploads", "Arka", "Bara"]);
        let mut s = sample();
        s.push(artist("Ceri", "bb", 0));
        assert_eq!(names(&arrange(s, LibraryFilter::All, LibrarySort::Alphabetical, None)), ["liked", "uploads", "Arka", "Bara", "Ceri"]);
    }

    #[test]
    fn filters_and_query() {
        assert_eq!(names(&arrange(sample(), LibraryFilter::Artists, LibrarySort::Added, None)), ["Arka", "Bara"]);
        assert_eq!(names(&arrange(sample(), LibraryFilter::Uploads, LibrarySort::Recent, None)), ["uploads"]);
        assert_eq!(names(&arrange(sample(), LibraryFilter::Playlists, LibrarySort::Recent, None)), ["liked"]);
        assert_eq!(names(&arrange(sample(), LibraryFilter::All, LibrarySort::Recent, Some("  bára "))), ["Bara"]);
    }
}
