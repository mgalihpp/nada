//! Playlist rules: input validation and the fractional position math behind append and reorder.
//!
//! Positions are numbers spaced [`POSITION_STEP`] apart. A move takes the midpoint of its new
//! neighbours, so it touches one row. When the gap gets smaller than [`MIN_GAP`] the whole
//! playlist is renumbered.

use api_types::validate as v;
use api_types::{CreatePlaylistRequest, FieldError, TrackId, UpdatePlaylistRequest};

use crate::error::{AppError, AppResult};

pub const POSITION_STEP: f64 = 1024.0;
/// Postgres stores positions as `numeric` but they travel as `float8`, so keep this coarse.
pub const MIN_GAP: f64 = 1e-4;
pub const MAX_TRACKS_PER_REQUEST: usize = 500;

pub fn validate_create(req: &CreatePlaylistRequest) -> AppResult<()> {
    AppError::check(v::collect([
        v::required_text("title", &req.title, v::TITLE_MAX),
        req.description.as_deref().and_then(|d| v::optional_text("description", d, v::DESCRIPTION_MAX)),
        too_many(req.track_ids.len()),
    ]))
}

pub fn validate_update(req: &UpdatePlaylistRequest) -> AppResult<()> {
    AppError::check(v::collect([
        req.title.as_deref().and_then(|t| v::required_text("title", t, v::TITLE_MAX)),
        req.description.as_deref().and_then(|d| v::optional_text("description", d, v::DESCRIPTION_MAX)),
    ]))
}

/// Checks a track list request. `positions`, when present, restores removed tracks to where
/// they were (the Undo after a removal), so it must pair one finite number with each id.
pub fn validate_tracks(track_ids: &[TrackId], positions: &[f64]) -> AppResult<()> {
    AppError::check(v::collect([
        track_ids.is_empty().then(|| FieldError::new("track_ids", "Pilih minimal satu lagu")),
        too_many(track_ids.len()),
        (!positions.is_empty() && positions.len() != track_ids.len())
            .then(|| FieldError::new("positions", "Jumlah posisi harus sama dengan jumlah lagu")),
        positions.iter().any(|p| !p.is_finite()).then(|| FieldError::new("positions", "Posisi tidak valid")),
    ]))
}

fn too_many(n: usize) -> Option<FieldError> {
    (n > MAX_TRACKS_PER_REQUEST)
        .then(|| FieldError::new("track_ids", format!("Maksimal {MAX_TRACKS_PER_REQUEST} lagu sekali tambah")))
}

/// Drops repeated ids (and their positions), keeping the first, so one request adds a
/// track once.
pub fn dedupe(track_ids: &[TrackId], positions: &[f64]) -> (Vec<TrackId>, Vec<f64>) {
    let mut ids = Vec::with_capacity(track_ids.len());
    let mut kept = Vec::with_capacity(positions.len());
    for (i, id) in track_ids.iter().enumerate() {
        if !ids.contains(id) {
            ids.push(*id);
            kept.extend(positions.get(i));
        }
    }
    (ids, kept)
}

/// Positions for `n` tracks appended after the current last position.
pub fn append_positions(last: Option<f64>, n: usize) -> Vec<f64> {
    let start = last.unwrap_or(0.0);
    (1..=n).map(|i| start + POSITION_STEP * i as f64).collect()
}

#[derive(Debug, Clone, PartialEq)]
pub enum Reorder {
    /// The track already sits there.
    Unchanged,
    /// Give the moved track this position; nothing else changes.
    Move(f64),
    /// The gap ran out: write every track's new position.
    Renumber(Vec<(TrackId, f64)>),
}

/// Moves `track` to sit right after `after` (first when `None`). `order` is the playlist as
/// stored, sorted by position.
pub fn reorder(order: &[(TrackId, f64)], track: TrackId, after: Option<TrackId>) -> AppResult<Reorder> {
    if after == Some(track) {
        return Err(AppError::field("after", "Lagu tidak bisa dipindah ke sesudah dirinya sendiri"));
    }
    let from = order.iter().position(|(id, _)| *id == track).ok_or(AppError::NotFound("Lagu di playlist"))?;
    let rest: Vec<(TrackId, f64)> = order.iter().copied().filter(|(id, _)| *id != track).collect();
    let to = match after {
        None => 0,
        Some(a) => rest.iter().position(|(id, _)| *id == a).ok_or(AppError::NotFound("Lagu di playlist"))? + 1,
    };
    if to == from {
        return Ok(Reorder::Unchanged);
    }
    let prev = to.checked_sub(1).map(|i| rest[i].1);
    let next = rest.get(to).map(|(_, p)| *p);
    let position = match (prev, next) {
        (None, None) => POSITION_STEP,
        (None, Some(n)) => n - POSITION_STEP,
        (Some(p), None) => p + POSITION_STEP,
        (Some(p), Some(n)) if n - p >= 2.0 * MIN_GAP => p + (n - p) / 2.0,
        (Some(_), Some(_)) => {
            let mut ids: Vec<TrackId> = rest.iter().map(|(id, _)| *id).collect();
            ids.insert(to, track);
            return Ok(Reorder::Renumber(renumber(&ids)));
        }
    };
    Ok(Reorder::Move(position))
}

pub fn renumber(ids: &[TrackId]) -> Vec<(TrackId, f64)> {
    ids.iter().zip(append_positions(None, ids.len())).map(|(id, p)| (*id, p)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn ids(n: usize) -> Vec<TrackId> {
        (0..n).map(|_| TrackId(Uuid::now_v7())).collect()
    }

    fn apply(order: &mut Vec<(TrackId, f64)>, track: TrackId, after: Option<TrackId>) {
        match reorder(order, track, after).unwrap() {
            Reorder::Unchanged => {}
            Reorder::Move(p) => order.iter_mut().filter(|(id, _)| *id == track).for_each(|e| e.1 = p),
            Reorder::Renumber(all) => *order = all,
        }
        order.sort_by(|a, b| a.1.total_cmp(&b.1));
    }

    fn sequence(order: &[(TrackId, f64)]) -> Vec<TrackId> {
        order.iter().map(|(id, _)| *id).collect()
    }

    #[test]
    fn append_continues_after_last() {
        assert_eq!(append_positions(None, 2), vec![1024.0, 2048.0]);
        assert_eq!(append_positions(Some(10.0), 1), vec![1034.0]);
    }

    #[test]
    fn moves_to_front_middle_and_end() {
        let t = ids(4);
        let mut order = renumber(&t);
        apply(&mut order, t[3], None);
        assert_eq!(sequence(&order), vec![t[3], t[0], t[1], t[2]]);
        apply(&mut order, t[3], Some(t[1]));
        assert_eq!(sequence(&order), vec![t[0], t[1], t[3], t[2]]);
        apply(&mut order, t[0], Some(t[2]));
        assert_eq!(sequence(&order), vec![t[1], t[3], t[2], t[0]]);
    }

    #[test]
    fn midpoint_touches_one_row() {
        let t = ids(3);
        let order = renumber(&t);
        assert_eq!(reorder(&order, t[2], Some(t[0])).unwrap(), Reorder::Move(1536.0));
        assert_eq!(reorder(&order, t[1], Some(t[0])).unwrap(), Reorder::Unchanged);
        assert_eq!(reorder(&order, t[0], None).unwrap(), Reorder::Unchanged);
    }

    #[test]
    fn renumbers_when_gap_runs_out() {
        let t = ids(3);
        let mut order = renumber(&t);
        let mut renumbered = false;
        for i in 0..80 {
            let (mover, after) = if i % 2 == 0 { (t[2], t[0]) } else { (t[1], t[0]) };
            if let Reorder::Renumber(_) = reorder(&order, mover, Some(after)).unwrap() {
                renumbered = true;
            }
            apply(&mut order, mover, Some(after));
            assert_eq!(order[0].0, t[0]);
            assert_eq!(order[1].0, mover, "move {i} landed right after the first track");
        }
        assert!(renumbered, "80 halvings of 1024 must exhaust the gap");
        let gaps: Vec<f64> = order.windows(2).map(|w| w[1].1 - w[0].1).collect();
        assert!(gaps.iter().all(|g| *g >= MIN_GAP), "{gaps:?}");
    }

    #[test]
    fn rejects_unknown_and_self() {
        let t = ids(2);
        let order = renumber(&t);
        assert!(matches!(reorder(&order, TrackId(Uuid::now_v7()), None), Err(AppError::NotFound(_))));
        assert!(matches!(reorder(&order, t[0], Some(TrackId(Uuid::now_v7()))), Err(AppError::NotFound(_))));
        assert!(matches!(reorder(&order, t[0], Some(t[0])), Err(AppError::Validation(_))));
    }

    #[test]
    fn dedupe_keeps_first_with_its_position() {
        let t = ids(2);
        assert_eq!(dedupe(&[t[0], t[1], t[0]], &[]), (vec![t[0], t[1]], vec![]));
        assert_eq!(dedupe(&[t[1], t[1], t[0]], &[5.0, 6.0, 7.0]), (vec![t[1], t[0]], vec![5.0, 7.0]));
    }

    #[test]
    fn track_request_rules() {
        let t = ids(2);
        assert!(validate_tracks(&t, &[]).is_ok());
        assert!(validate_tracks(&t, &[1.0, 2.0]).is_ok());
        assert!(validate_tracks(&[], &[]).is_err());
        assert!(validate_tracks(&t, &[1.0]).is_err());
        assert!(validate_tracks(&t, &[1.0, f64::NAN]).is_err());
    }
}
