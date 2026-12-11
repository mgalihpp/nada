//! Beranda: quick picks mixing and the shelf catalogue.

use uuid::Uuid;

pub const QUICK_PICKS: usize = 8;
pub const SHELF_SIZE: i64 = 12;

/// Shelves in display order. Empty shelves are left out of the response.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShelfKind {
    Continue,
    TopWeek,
    NewUploads,
    ForYou,
    RecentPlaylists,
}

impl ShelfKind {
    pub const ALL: [ShelfKind; 5] =
        [ShelfKind::Continue, ShelfKind::ForYou, ShelfKind::TopWeek, ShelfKind::NewUploads, ShelfKind::RecentPlaylists];

    pub const fn id(self) -> &'static str {
        match self {
            ShelfKind::Continue => "continue",
            ShelfKind::TopWeek => "top_week",
            ShelfKind::NewUploads => "new_uploads",
            ShelfKind::ForYou => "for_you",
            ShelfKind::RecentPlaylists => "recent_playlists",
        }
    }

    pub const fn title(self) -> &'static str {
        match self {
            ShelfKind::Continue => "Lanjut dengar",
            ShelfKind::TopWeek => "Paling sering diputar minggu ini",
            ShelfKind::NewUploads => "Baru diunggah",
            ShelfKind::ForYou => "Untuk kamu",
            ShelfKind::RecentPlaylists => "Playlist terakhir",
        }
    }

    pub const fn subtitle(self) -> Option<&'static str> {
        match self {
            ShelfKind::ForYou => Some("Dari lagu yang sering kamu dengar"),
            _ => None,
        }
    }
}

/// Alternates recent plays and all-time favourites, then tops up with `fallback` (newest
/// tracks), without repeats.
pub fn quick_picks(recent: &[Uuid], favourites: &[Uuid], fallback: &[Uuid]) -> Vec<Uuid> {
    let mut out: Vec<Uuid> = Vec::with_capacity(QUICK_PICKS);
    let push = |id: Uuid, out: &mut Vec<Uuid>| {
        if out.len() < QUICK_PICKS && !out.contains(&id) {
            out.push(id);
        }
    };
    for i in 0..recent.len().max(favourites.len()) {
        for list in [recent, favourites] {
            if let Some(id) = list.get(i) {
                push(*id, &mut out);
            }
        }
    }
    for id in fallback {
        push(*id, &mut out);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(n: usize) -> Vec<Uuid> {
        (0..n).map(|_| Uuid::now_v7()).collect()
    }

    #[test]
    fn picks_interleave_dedupe_and_cap() {
        let r = ids(3);
        let f = vec![r[0], Uuid::now_v7(), Uuid::now_v7()];
        let picks = quick_picks(&r, &f, &[]);
        assert_eq!(picks, vec![r[0], r[1], f[1], r[2], f[2]]);

        let many = ids(20);
        assert_eq!(quick_picks(&many, &[], &[]).len(), QUICK_PICKS);
    }

    #[test]
    fn picks_fall_back_to_newest() {
        let newest = ids(10);
        assert_eq!(quick_picks(&[], &[], &newest), newest[..QUICK_PICKS].to_vec());
        let r = ids(1);
        assert_eq!(quick_picks(&r, &[], &newest)[..2], [r[0], newest[0]]);
    }
}
