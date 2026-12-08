use chrono::{Datelike, Duration, NaiveDate};
use indexmap::IndexMap;
use std::collections::HashMap;

use crate::model::PlayStat;

pub const DAYS_SHOWN: usize = 14;

#[derive(Clone, Debug)]
pub struct ArtistStat {
    pub name: String,
    pub count: u64,
    pub seconds: f64,
    pub top: PlayStat,
}

#[derive(Clone, Debug)]
pub struct DayStat {
    pub date: NaiveDate,
    pub seconds: f64,
}

#[derive(Clone, Debug)]
pub struct Summary {
    pub seconds: f64,
    pub plays: u64,
    pub tracks: Vec<PlayStat>,
    pub artists: Vec<ArtistStat>,
    pub artist_count: usize,
    pub recent: Vec<DayStat>,
    pub week: f64,
    pub streak: u32,
}

pub fn day_key(date: NaiveDate) -> String {
    format!("{:04}-{:02}-{:02}", date.year(), date.month(), date.day())
}

pub fn summarize(
    plays: &IndexMap<String, PlayStat>,
    days: &HashMap<String, f64>,
    today: NaiveDate,
) -> Summary {
    let mut artists: IndexMap<String, ArtistStat> = IndexMap::new();
    for p in plays.values() {
        let a = artists
            .entry(p.track.artist.clone())
            .or_insert_with(|| ArtistStat {
                name: p.track.artist.clone(),
                count: 0,
                seconds: 0.0,
                top: p.clone(),
            });
        a.count += p.count;
        a.seconds += p.seconds;
        if p.count > a.top.count {
            a.top = p.clone();
        }
    }

    let recent: Vec<DayStat> = (0..DAYS_SHOWN)
        .rev()
        .map(|i| {
            let date = today - Duration::days(i as i64);
            DayStat {
                date,
                seconds: days.get(&day_key(date)).copied().unwrap_or(0.0),
            }
        })
        .collect();

    let mut streak = 0;
    for (i, d) in recent.iter().enumerate().rev() {
        if d.seconds > 0.0 {
            streak += 1;
        } else if i != recent.len() - 1 {
            break;
        }
    }

    let mut tracks: Vec<PlayStat> = plays.values().cloned().collect();
    tracks.sort_by(|a, b| b.count.cmp(&a.count).then(b.seconds.total_cmp(&a.seconds)));
    tracks.truncate(6);

    let mut top_artists: Vec<ArtistStat> = artists.values().cloned().collect();
    top_artists.sort_by(|a, b| b.count.cmp(&a.count).then(b.seconds.total_cmp(&a.seconds)));
    top_artists.truncate(6);

    Summary {
        seconds: plays.values().map(|p| p.seconds).sum(),
        plays: plays.values().map(|p| p.count).sum(),
        tracks,
        artists: top_artists,
        artist_count: artists.len(),
        week: recent.iter().rev().take(7).map(|d| d.seconds).sum(),
        recent,
        streak,
    }
}

#[cfg(test)]
#[path = "../tests/unit/stats.rs"]
mod tests;
