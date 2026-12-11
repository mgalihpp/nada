//! "Untuk kamu" and autoplay ranking. The database picks candidates (listed, not liked, not
//! played today) and measures signals; this module only turns signals into an order.

use uuid::Uuid;

/// At most this many picks per artist before other artists get a turn.
pub const PER_ARTIST: usize = 2;

/// Signals for one candidate track, all from the viewer's point of view.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Candidate {
    pub track_id: Uuid,
    pub artist_id: Option<Uuid>,
    /// Plays by listeners who share tracks with the viewer, weighted by how much they share.
    pub co_listen: f64,
    /// Viewer's plays and likes of this artist.
    pub artist_affinity: f64,
    /// Viewer's plays and likes in this category.
    pub category_affinity: f64,
    pub followed_artist: bool,
    /// Times the viewer skipped this track.
    pub skips: i64,
    pub plays_7d: i64,
    pub age_days: f64,
    pub seed_artist: bool,
    pub seed_category: bool,
}

pub fn score(c: &Candidate) -> f64 {
    let log = |x: f64| (1.0 + x.max(0.0)).ln();
    3.0 * log(c.co_listen)
        + 2.0 * log(c.artist_affinity)
        + 1.0 * log(c.category_affinity)
        + if c.followed_artist { 2.0 } else { 0.0 }
        + if c.seed_artist { 6.0 } else { 0.0 }
        + if c.seed_category { 3.0 } else { 0.0 }
        + 1.5 * (-c.age_days.max(0.0) / 30.0).exp()
        + 0.5 * log(c.plays_7d as f64)
        - 2.5 * c.skips.max(0) as f64
}

/// Best first, ties broken by id so the order is stable, with at most [`PER_ARTIST`] picks
/// per artist until every artist had its share.
pub fn rank(candidates: Vec<Candidate>, limit: usize) -> Vec<Uuid> {
    let mut scored: Vec<(f64, Candidate)> = candidates.into_iter().map(|c| (score(&c), c)).collect();
    scored.sort_by(|(a, ca), (b, cb)| b.total_cmp(a).then(ca.track_id.cmp(&cb.track_id)));

    let mut picked = Vec::with_capacity(limit.min(scored.len()));
    let mut per_artist: std::collections::HashMap<Uuid, usize> = std::collections::HashMap::new();
    let mut overflow = Vec::new();
    for (_, c) in scored {
        let n = c.artist_id.map(|a| per_artist.entry(a).or_default());
        match n {
            Some(n) if *n >= PER_ARTIST => overflow.push(c.track_id),
            Some(n) => {
                *n += 1;
                picked.push(c.track_id);
            }
            None => picked.push(c.track_id),
        }
    }
    picked.extend(overflow);
    picked.truncate(limit);
    picked
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cand(f: impl FnOnce(&mut Candidate)) -> Candidate {
        let mut c = Candidate { track_id: Uuid::now_v7(), age_days: 365.0, ..Default::default() };
        f(&mut c);
        c
    }

    #[test]
    fn personal_signals_beat_raw_popularity() {
        let popular = cand(|c| c.plays_7d = 50);
        let co = cand(|c| c.co_listen = 5.0);
        let liked_artist = cand(|c| c.artist_affinity = 4.0);
        let order = rank(vec![popular.clone(), co.clone(), liked_artist.clone()], 3);
        assert_eq!(order, vec![co.track_id, liked_artist.track_id, popular.track_id]);
    }

    #[test]
    fn skips_push_a_track_down() {
        let skipped = cand(|c| {
            c.co_listen = 5.0;
            c.skips = 3;
        });
        let plain = cand(|_| {});
        assert_eq!(rank(vec![skipped.clone(), plain.clone()], 2), vec![plain.track_id, skipped.track_id]);
    }

    #[test]
    fn seed_artist_wins_autoplay() {
        let seed = cand(|c| c.seed_artist = true);
        let other = cand(|c| c.co_listen = 3.0);
        assert_eq!(rank(vec![other, seed.clone()], 1), vec![seed.track_id]);
    }

    #[test]
    fn one_artist_cannot_fill_the_shelf() {
        let artist = Uuid::now_v7();
        let mut list: Vec<Candidate> = (0..4)
            .map(|_| {
                cand(|c| {
                    c.artist_id = Some(artist);
                    c.artist_affinity = 9.0;
                })
            })
            .collect();
        let other = cand(|c| c.artist_id = Some(Uuid::now_v7()));
        list.push(other.clone());
        let order = rank(list, 5);
        assert_eq!(order.len(), 5);
        assert_eq!(order[2], other.track_id);
        assert_eq!(rank(Vec::new(), 5), Vec::<Uuid>::new());
    }
}
