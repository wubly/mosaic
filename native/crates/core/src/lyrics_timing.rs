#[derive(Clone, Debug, PartialEq)]
pub struct LyricWord {
    pub t: f64,
    pub w: String,
    /// When the word stops being sung, if known.
    pub end: Option<f64>,
    /// Whether a space follows.
    pub gap: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LyricLine {
    pub t: f64,
    pub text: String,
    pub words: Option<Vec<LyricWord>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WordTiming {
    pub w: String,
    pub s: f64,
    pub e: f64,
    /// Whether a space follows.
    pub gap: bool,
}

impl WordTiming {
    /// How much of the word has been sung at `t`, from 0 to 1.
    pub fn progress(&self, t: f64) -> f64 {
        if t < self.s {
            0.0
        } else if self.e <= self.s {
            1.0
        } else {
            clamp01((t - self.s) / (self.e - self.s))
        }
    }
}

pub fn clamp01(n: f64) -> f64 {
    n.clamp(0.0, 1.0)
}

fn js_len(s: &str) -> usize {
    s.encode_utf16().count()
}

pub fn build_timings(lines: &[LyricLine]) -> Vec<Vec<WordTiming>> {
    lines
        .iter()
        .enumerate()
        .map(|(i, line)| {
            let next = lines.get(i + 1).map_or(line.t + 6.0, |l| l.t);

            if let Some(words) = line.words.as_ref().filter(|w| !w.is_empty()) {
                return words
                    .iter()
                    .enumerate()
                    .map(|(k, word)| WordTiming {
                        w: word.w.clone(),
                        s: word.t,
                        e: word.end.unwrap_or_else(|| {
                            words
                                .get(k + 1)
                                .map_or_else(|| next.min(word.t + 0.8), |n| n.t)
                        }),
                        gap: word.gap && k + 1 < words.len(),
                    })
                    .collect();
            }

            let words: Vec<&str> = line.text.split(' ').collect();
            let singing = (next - line.t - 0.15)
                .max(0.4)
                .min((js_len(&line.text) as f64 / 9.0).max(1.0));
            let weight: f64 = words.iter().map(|w| (js_len(w) + 1) as f64).sum();

            let mut at = line.t;
            let last = words.len() - 1;
            words
                .into_iter()
                .enumerate()
                .map(|(k, w)| {
                    let span = ((js_len(w) + 1) as f64 / weight) * singing;
                    let timing = WordTiming {
                        w: w.to_string(),
                        s: at,
                        e: at + span,
                        gap: k < last,
                    };
                    at += span;
                    timing
                })
                .collect()
        })
        .collect()
}

#[cfg(test)]
#[path = "../tests/unit/lyrics_timing.rs"]
mod tests;
