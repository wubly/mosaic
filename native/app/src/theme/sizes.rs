//! Text and list sizes a theme scales. Views read these while laying out, so they live in
//! atomics rather than being passed to every one of them.

use std::sync::atomic::{AtomicU16, AtomicU32, Ordering};

use iced::font::Weight;
use iced::Font;
use serde::Deserialize;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Thickness {
    Light,
    #[default]
    Normal,
    Medium,
    Bold,
}

impl Thickness {
    pub fn weight(self) -> Weight {
        match self {
            Thickness::Light => Weight::Light,
            Thickness::Normal => Weight::Normal,
            Thickness::Medium => Weight::Medium,
            Thickness::Bold => Weight::Bold,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Sizes {
    pub text: f32,
    pub weight: Thickness,
    /// Page titles, in pixels before `text` scales them.
    pub heading: f32,
    pub heading_weight: Thickness,
    /// Track rows.
    pub row: f32,
    /// Artwork tiles.
    pub tile: f32,
}

impl Default for Sizes {
    fn default() -> Self {
        Sizes {
            text: 1.0,
            weight: Thickness::Normal,
            heading: 28.0,
            heading_weight: Thickness::Normal,
            row: 1.0,
            tile: 1.0,
        }
    }
}

const ONE: u32 = 1.0_f32.to_bits();
static TEXT: AtomicU32 = AtomicU32::new(ONE);
static ROW: AtomicU32 = AtomicU32::new(ONE);
static TILE: AtomicU32 = AtomicU32::new(ONE);
static HEADING: AtomicU32 = AtomicU32::new(28.0_f32.to_bits());
static WEIGHT: AtomicU16 = AtomicU16::new(1);
static HEADING_WEIGHT: AtomicU16 = AtomicU16::new(1);

const ALL: [Thickness; 4] = [
    Thickness::Light,
    Thickness::Normal,
    Thickness::Medium,
    Thickness::Bold,
];

fn load(a: &AtomicU32) -> f32 {
    f32::from_bits(a.load(Ordering::Relaxed))
}

fn weight_of(a: &AtomicU16) -> Weight {
    ALL[usize::from(a.load(Ordering::Relaxed)) % ALL.len()].weight()
}

/// Puts `s` in force, within limits that keep fixed-height rows readable. `true` when text now
/// measures differently.
pub fn apply(s: Sizes) -> bool {
    let within = |v: f32, lo: f32, hi: f32| if v.is_finite() { v.clamp(lo, hi) } else { lo };
    let index = |t: Thickness| ALL.iter().position(|a| *a == t).unwrap_or(1) as u16;
    let store = |a: &AtomicU32, v: f32| a.swap(v.to_bits(), Ordering::Relaxed) != v.to_bits();
    let mut changed = store(&TEXT, within(s.text, 0.8, 1.3));
    changed |= store(&HEADING, within(s.heading, 16.0, 56.0));
    changed |= WEIGHT.swap(index(s.weight), Ordering::Relaxed) != index(s.weight);
    HEADING_WEIGHT.store(index(s.heading_weight), Ordering::Relaxed);
    store(&ROW, within(s.row, 0.9, 1.8));
    store(&TILE, within(s.tile, 0.7, 1.6));
    changed
}

/// A text size, scaled.
pub fn px(size: f32) -> f32 {
    size * load(&TEXT)
}

pub fn row_scale() -> f32 {
    load(&ROW)
}

/// The height of a row in the track lists (54 px by default).
pub fn row_h() -> f32 {
    54.0 * row_scale()
}

pub fn tile(width: f32) -> f32 {
    width * load(&TILE)
}

pub fn heading() -> f32 {
    px(load(&HEADING))
}

pub fn heading_weight() -> Weight {
    weight_of(&HEADING_WEIGHT)
}

/// The font ordinary text is drawn in.
pub fn body() -> Font {
    Font {
        weight: weight_of(&WEIGHT),
        ..Font::DEFAULT
    }
}
