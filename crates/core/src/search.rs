//! Search query parsing, top-hit choice, and recent-search identity.

use api_types::validate::SEARCH_QUERY_MAX;
use api_types::{RecentSearchInput, SearchType};
use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::normalize;

/// Items per section when `type=all`.
pub const SECTION_PREVIEW: i64 = 5;
/// Items per page when one section is requested.
pub const SECTION_PAGE: i64 = 20;
pub const RECENT_MAX: i64 = 20;

/// A user query ready for SQL: `norm` feeds trigram similarity, `tsquery` the prefix full-text match.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchText {
    pub text: String,
    pub norm: String,
    pub tsquery: String,
}

/// `None` means "nothing searchable", which the API answers with empty results.
pub fn parse_query(raw: &str) -> Option<SearchText> {
    let text: String = normalize::clean(raw).chars().take(SEARCH_QUERY_MAX).collect();
    let norm = normalize::name_key(&text);
    // Only alphanumeric terms reach to_tsquery, so quotes, `&`, `:` or `!` can never make it throw.
    let terms: Vec<String> = norm
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .map(|t| format!("{t}:*"))
        .collect();
    if terms.is_empty() {
        return None;
    }
    Some(SearchText { text, tsquery: terms.join(" & "), norm })
}

/// Cache identity: the same normalized query, filter and page for the same viewer.
pub fn cache_key(viewer: Uuid, kind: SearchType, query_norm: &str, offset: i64) -> String {
    format!("{viewer}|{kind}|{offset}|{query_norm}")
}

/// How well a result name fits the query: exact, prefix, word prefix, or loose.
pub fn match_quality(query_norm: &str, name: &str) -> u8 {
    let name = normalize::name_key(name);
    if name == query_norm {
        3
    } else if name.starts_with(query_norm) {
        2
    } else if name.split(' ').any(|w| w.starts_with(query_norm)) {
        1
    } else {
        0
    }
}

/// Picks the best first item across sections. `candidates` is in tie-break priority order
/// (tracks, artists, albums, playlists, users); `None` marks an empty section.
pub fn pick_top(query_norm: &str, candidates: &[Option<&str>]) -> Option<usize> {
    let mut best: Option<(usize, u8)> = None;
    for (i, name) in candidates.iter().enumerate() {
        let Some(name) = name else { continue };
        let q = match_quality(query_norm, name);
        if best.is_none_or(|(_, b)| q > b) {
            best = Some((i, q));
        }
    }
    best.map(|(i, _)| i)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RecentKind {
    Track,
    Artist,
    Album,
    Playlist,
    User,
}

impl RecentKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            RecentKind::Track => "track",
            RecentKind::Artist => "artist",
            RecentKind::Album => "album",
            RecentKind::Playlist => "playlist",
            RecentKind::User => "user",
        }
    }

    /// Name used in "tidak ditemukan" errors.
    pub const fn label(self) -> &'static str {
        match self {
            RecentKind::Track => "Lagu",
            RecentKind::Artist => "Artis",
            RecentKind::Album => "Album",
            RecentKind::Playlist => "Playlist",
            RecentKind::User => "Pengguna",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "track" => RecentKind::Track,
            "artist" => RecentKind::Artist,
            "album" => RecentKind::Album,
            "playlist" => RecentKind::Playlist,
            "user" => RecentKind::User,
            _ => return None,
        })
    }
}

/// What makes two recent searches "the same" for dedupe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecentKey {
    Query(String),
    Item(RecentKind, Uuid),
}

pub fn recent_key(input: RecentSearchInput) -> AppResult<RecentKey> {
    Ok(match input {
        RecentSearchInput::Query { query } => {
            let query = normalize::clean(&query);
            if query.is_empty() {
                return Err(AppError::field("query", "Kata kunci masih kosong"));
            }
            if query.chars().count() > SEARCH_QUERY_MAX {
                return Err(AppError::field("query", format!("Maksimal {SEARCH_QUERY_MAX} karakter")));
            }
            RecentKey::Query(query)
        }
        RecentSearchInput::Track { id } => RecentKey::Item(RecentKind::Track, id.0),
        RecentSearchInput::Artist { id } => RecentKey::Item(RecentKind::Artist, id.0),
        RecentSearchInput::Album { id } => RecentKey::Item(RecentKind::Album, id.0),
        RecentSearchInput::Playlist { id } => RecentKey::Item(RecentKind::Playlist, id.0),
        RecentSearchInput::User { id } => RecentKey::Item(RecentKind::User, id.0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_becomes_prefix_terms() {
        let q = parse_query("  Senjá   di Braga ").unwrap();
        assert_eq!(q.text, "Senjá di Braga");
        assert_eq!(q.norm, "senja di braga");
        assert_eq!(q.tsquery, "senja:* & di:* & braga:*");
    }

    #[test]
    fn tsquery_syntax_is_stripped() {
        assert_eq!(parse_query("rock & roll's!").unwrap().tsquery, "rock:* & roll:* & s:*");
        assert_eq!(parse_query("a:*|b").unwrap().tsquery, "a:* & b:*");
        assert!(parse_query("   ").is_none());
        assert!(parse_query("&!:()").is_none());
    }

    #[test]
    fn long_query_is_truncated() {
        let q = parse_query(&"a".repeat(SEARCH_QUERY_MAX + 50)).unwrap();
        assert_eq!(q.text.chars().count(), SEARCH_QUERY_MAX);
    }

    #[test]
    fn top_prefers_exact_then_priority() {
        let q = "kala biru";
        assert_eq!(pick_top(q, &[Some("Lagu Kala Biru"), Some("Kala Biru"), None, None, None]), Some(1));
        assert_eq!(pick_top(q, &[Some("Kala Biru"), Some("Kala Biru"), None, None, None]), Some(0));
        assert_eq!(pick_top(q, &[None, None, Some("xyz"), None, None]), Some(2));
        assert_eq!(pick_top(q, &[None, None, None, None, None]), None);
    }

    #[test]
    fn recent_query_is_cleaned_and_validated() {
        assert_eq!(
            recent_key(RecentSearchInput::Query { query: "  senja   braga ".into() }).unwrap(),
            RecentKey::Query("senja braga".into())
        );
        assert!(matches!(recent_key(RecentSearchInput::Query { query: " ".into() }), Err(AppError::Validation(_))));
        assert!(recent_key(RecentSearchInput::Query { query: "x".repeat(SEARCH_QUERY_MAX + 1) }).is_err());
    }
}
