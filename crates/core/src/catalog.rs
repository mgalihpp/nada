//! Catalog rules: the virtual category tiles of "Jelajah semua".

use uuid::Uuid;

/// A category page is either a stored category or one of the computed tiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CategoryKind<'a> {
    Stored(&'a str),
    /// Newest listed tracks.
    NewUploads,
    /// Listed tracks by plays in the last 7 days.
    MostPlayed,
}

pub struct VirtualCategory {
    pub id: Uuid,
    pub slug: &'static str,
    pub name: &'static str,
    pub color: &'static str,
}

pub const NEW_UPLOADS: VirtualCategory = VirtualCategory {
    id: Uuid::from_u128(0x01937000_0000_7000_8000_0000000000f1),
    slug: "baru-diunggah",
    name: "Baru diunggah",
    color: "#1E6F5C",
};

pub const MOST_PLAYED: VirtualCategory = VirtualCategory {
    id: Uuid::from_u128(0x01937000_0000_7000_8000_0000000000f2),
    slug: "paling-diputar",
    name: "Paling diputar",
    color: "#A23B72",
};

pub fn category_kind(slug: &str) -> CategoryKind<'_> {
    match slug {
        s if s == NEW_UPLOADS.slug => CategoryKind::NewUploads,
        s if s == MOST_PLAYED.slug => CategoryKind::MostPlayed,
        s => CategoryKind::Stored(s),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn virtual_slugs_resolve() {
        assert_eq!(category_kind("baru-diunggah"), CategoryKind::NewUploads);
        assert_eq!(category_kind("paling-diputar"), CategoryKind::MostPlayed);
        assert_eq!(category_kind("galau"), CategoryKind::Stored("galau"));
        assert_ne!(NEW_UPLOADS.id, MOST_PLAYED.id);
    }
}
