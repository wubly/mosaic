use std::sync::LazyLock;

use regex::Regex;

use crate::model::{Source, Track};

const MIN: u64 = 45_000;
const MAX: u64 = 12 * 60_000;

static TALK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\b(podcast|episode|ep\.?\s?\d+|interview|full (album|mixtape|show|set)|radio show|live ?stream|audiobook|asmr|sermon|mixtape)\b",
    )
    .expect("static regex")
});

fn clean(s: &str) -> String {
    let mut out = String::new();
    let mut gap = false;
    for c in s.to_lowercase().chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            if gap && !out.is_empty() {
                out.push(' ');
            }
            gap = false;
            out.push(c);
        } else {
            gap = true;
        }
    }
    out
}

pub fn fits_along(candidate: &Track, seed: Option<&Track>) -> bool {
    if candidate.source != Source::SoundCloud {
        return true;
    }
    let length = candidate.duration;
    let seed_len = seed.map_or(0.0, |s| s.duration as f64 * 1.5);
    let max = (MAX as f64).max(seed_len);

    if length != 0 && (length < MIN || length as f64 > max) {
        return false;
    }
    let seed_title = seed.map_or("", |s| s.title.as_str());
    if TALK.is_match(&candidate.title) && !TALK.is_match(seed_title) {
        return false;
    }
    match seed {
        None => true,
        Some(s) => clean(&candidate.title) != clean(&s.title) || candidate.id == s.id,
    }
}

pub fn filter_along(list: Vec<Track>, seed: Option<&Track>) -> Vec<Track> {
    list.into_iter().filter(|t| fits_along(t, seed)).collect()
}

#[cfg(test)]
#[path = "../tests/unit/relevance.rs"]
mod tests;
