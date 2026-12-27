//! LRCLIB's Lyricsfile: YAML with a start time for every word.

use mosaic_core::lyrics_timing::{LyricLine, LyricWord};
use serde::Deserialize;

#[derive(Deserialize)]
struct File {
    #[serde(default)]
    lines: Option<Vec<Line>>,
}

#[derive(Deserialize)]
struct Line {
    #[serde(default)]
    text: String,
    start_ms: f64,
    end_ms: Option<f64>,
    #[serde(default)]
    words: Option<Vec<Word>>,
}

#[derive(Deserialize)]
struct Word {
    #[serde(default)]
    text: String,
    start_ms: f64,
    end_ms: Option<f64>,
}

/// Scripts written without spaces, where every fragment stands on its own and a line may
/// break after any of them.
fn unspaced(c: char) -> bool {
    matches!(u32::from(c),
        0x0E00..=0x0EFF | 0x2E80..=0x9FFF | 0xF900..=0xFAFF | 0xFF00..=0xFFEF | 0x20000..=0x3FFFF)
}

fn letters(s: &str) -> impl Iterator<Item = char> + '_ {
    s.chars().filter(|c| !c.is_whitespace())
}

/// Turns timed fragments into words. A fragment ends its word only when whitespace follows, so
/// the syllables of one word are put back together.
fn join(line: &Line) -> Option<Vec<LyricWord>> {
    let fragments = line.words.as_ref()?;
    let mut out: Vec<LyricWord> = Vec::new();
    for f in fragments {
        let text = f.text.trim();
        if f.text.starts_with(char::is_whitespace) || text.is_empty() {
            if let Some(last) = out.last_mut() {
                last.gap = true;
            }
        }
        if text.is_empty() {
            continue;
        }
        let gap = f.text.ends_with(char::is_whitespace);
        let end = f.end_ms.map(|ms| ms / 1000.0);
        let first = text.chars().next().is_some_and(unspaced);
        match out.last_mut() {
            Some(last) if !last.gap && !first && !last.w.ends_with(unspaced) => {
                last.w.push_str(text);
                last.gap = gap;
                last.end = end;
            }
            _ => out.push(LyricWord {
                t: f.start_ms / 1000.0,
                w: text.to_string(),
                end,
                gap,
            }),
        }
    }
    let last = out.last_mut()?;
    last.end = last.end.or(line.end_ms.map(|ms| ms / 1000.0));
    // Words that don't add up to the line would show different lyrics than the line has.
    let whole = out.iter().flat_map(|w| letters(&w.w));
    whole.eq(letters(&line.text)).then_some(out)
}

/// The lines of a Lyricsfile, or `None` when it can't be read or no line has word timings.
pub fn parse_lyricsfile(yaml: &str) -> Option<Vec<LyricLine>> {
    let file: File = serde_saphyr::from_str(yaml)
        .map_err(|e| tracing::debug!("unreadable lyricsfile: {e}"))
        .ok()?;
    let mut lines: Vec<LyricLine> = file
        .lines?
        .iter()
        .filter(|l| !l.text.trim().is_empty())
        .map(|l| LyricLine {
            t: l.start_ms / 1000.0,
            text: l.text.split_whitespace().collect::<Vec<_>>().join(" "),
            words: join(l),
        })
        .collect();
    lines.sort_by(|a, b| a.t.total_cmp(&b.t));
    lines.iter().any(|l| l.words.is_some()).then_some(lines)
}

#[cfg(test)]
#[path = "../../tests/unit/lyrics/lyricsfile.rs"]
mod tests;
