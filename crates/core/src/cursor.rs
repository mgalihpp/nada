//! Opaque keyset cursors: `<unix_micros>_<uuid>` for time-ordered lists, `<offset>` for ranked ones.

use time::OffsetDateTime;
use uuid::Uuid;

use crate::error::{AppError, AppResult};

pub const DEFAULT_LIMIT: u32 = 20;

pub fn limit(requested: Option<u32>) -> i64 {
    i64::from(requested.unwrap_or(DEFAULT_LIMIT).clamp(1, api_types::validate::PAGE_LIMIT_MAX))
}

pub fn encode_time(at: OffsetDateTime, id: Uuid) -> String {
    format!("{}_{}", at.unix_timestamp_nanos() / 1000, id.simple())
}

pub fn decode_time(cursor: &str) -> AppResult<(OffsetDateTime, Uuid)> {
    let bad = || AppError::bad_request("invalid_cursor", "Cursor tidak valid");
    let (micros, id) = cursor.split_once('_').ok_or_else(bad)?;
    let micros: i128 = micros.parse().map_err(|_| bad())?;
    let at = OffsetDateTime::from_unix_timestamp_nanos(micros * 1000).map_err(|_| bad())?;
    Ok((at, Uuid::parse_str(id).map_err(|_| bad())?))
}

pub fn encode_offset(offset: i64) -> String {
    offset.to_string()
}

pub fn decode_offset(cursor: Option<&str>) -> AppResult<i64> {
    match cursor {
        None => Ok(0),
        Some(c) => c
            .parse::<i64>()
            .ok()
            .filter(|o| *o >= 0)
            .ok_or_else(|| AppError::bad_request("invalid_cursor", "Cursor tidak valid")),
    }
}

/// Builds `next_cursor` when a page came back full. Fetch `limit + 1` rows and pass them here.
pub fn split_page<T>(mut rows: Vec<T>, limit: i64, cursor_of: impl Fn(&T) -> String) -> (Vec<T>, Option<String>) {
    let limit = limit as usize;
    if rows.len() > limit {
        rows.truncate(limit);
        let next = rows.last().map(&cursor_of);
        (rows, next)
    } else {
        (rows, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_cursor_round_trips() {
        let at = OffsetDateTime::from_unix_timestamp(1_765_000_000).unwrap();
        let id = Uuid::now_v7();
        let (a, b) = decode_time(&encode_time(at, id)).unwrap();
        assert_eq!((a, b), (at, id));
        assert!(decode_time("garbage").is_err());
    }

    #[test]
    fn split_page_sets_cursor_only_when_more() {
        let (rows, next) = split_page(vec![1, 2, 3], 2, |n| n.to_string());
        assert_eq!((rows, next), (vec![1, 2], Some("2".into())));
        let (_, none) = split_page(vec![1], 2, |n| n.to_string());
        assert!(none.is_none());
    }
}
