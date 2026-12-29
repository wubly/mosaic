use std::collections::HashMap;
use std::time::{Duration, Instant};

use iced::Color;
use material_colors::color::Rgb;
use material_colors::image::extract_color;
#[allow(deprecated)]
use material_colors::palette::CorePalette;

use super::palette::Palette;

pub const DEFAULT_SEED: Rgb = Rgb {
    red: 0x67,
    green: 0x50,
    blue: 0xa4,
};
const TRANSITION: Duration = Duration::from_millis(900);

fn color(rgb: Rgb) -> Color {
    Color::from_rgb8(rgb.red, rgb.green, rgb.blue)
}

/// Port of `applyScheme`: Material You's dark scheme for `seed` (the tones come straight from
/// the JS). Artwork alone is always dark: a light scheme off bright artwork turned the whole
/// window white. Only a theme that asks for it gets [`light_palette_from_seed`].
#[allow(deprecated)] // `CorePalette` is what `themeFromSourceColor` builds on
pub fn palette_from_seed(seed: Rgb) -> Palette {
    let p = CorePalette::of(seed);
    let base = Palette::default();
    Palette {
        primary: color(p.primary.tone(80)),
        on_primary: color(p.primary.tone(20)),
        primary_container: color(p.primary.tone(30)),
        on_primary_container: color(p.primary.tone(90)),
        surface: color(p.neutral.tone(6)),
        on_surface: color(p.neutral.tone(90)),
        on_surface_variant: color(p.neutral_variant.tone(80)),
        surface_container: color(p.neutral.tone(12)),
        surface_container_high: color(p.neutral.tone(17)),
        surface_container_highest: color(p.neutral.tone(22)),
        outline: color(p.neutral_variant.tone(60)),
        outline_variant: color(p.neutral_variant.tone(30)),
        ..base
    }
}

/// Material You's light scheme for `seed`, for themes with `mode = "light"`.
#[allow(deprecated)]
pub fn light_palette_from_seed(seed: Rgb) -> Palette {
    let p = CorePalette::of(seed);
    Palette {
        primary: color(p.primary.tone(40)),
        on_primary: color(p.primary.tone(100)),
        primary_container: color(p.primary.tone(90)),
        on_primary_container: color(p.primary.tone(10)),
        surface: color(p.neutral.tone(98)),
        on_surface: color(p.neutral.tone(10)),
        on_surface_variant: color(p.neutral_variant.tone(30)),
        surface_container: color(p.neutral.tone(94)),
        surface_container_high: color(p.neutral.tone(92)),
        surface_container_highest: color(p.neutral.tone(90)),
        outline: color(p.neutral_variant.tone(50)),
        outline_variant: color(p.neutral_variant.tone(80)),
        error: color(p.error.tone(40)),
        error_container: color(p.error.tone(90)),
        on_error_container: color(p.error.tone(10)),
        ..Palette::default()
    }
}

/// `sourceColorFromImage` on RGBA pixels (callers downscale to ≤128 px first).
pub fn seed_from_rgba(rgba: &[u8]) -> Option<Rgb> {
    let pixels: Vec<Rgb> = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[3] == 255)
        .map(|p| Rgb {
            red: p[0],
            green: p[1],
            blue: p[2],
        })
        .collect();
    (!pixels.is_empty()).then(|| extract_color(&pixels))
}

/// CSS `ease`: cubic-bezier(.25, .1, .25, 1).
pub fn css_ease(t: f32) -> f32 {
    crate::anim::cubic_bezier(0.25, 0.1, 0.25, 1.0, t)
}

/// The palette currently on screen, animating between targets.
pub struct DynamicTheme {
    from: Palette,
    to: Palette,
    started: Instant,
    /// Seed colour per artwork, so a theme can be applied to it without decoding it again.
    cache: HashMap<String, Rgb>,
    animating: bool,
    pub current: Palette,
}

impl Default for DynamicTheme {
    fn default() -> Self {
        let base = Palette::default();
        DynamicTheme {
            from: base,
            to: base,
            started: Instant::now(),
            cache: HashMap::new(),
            animating: false,
            current: base,
        }
    }
}

impl DynamicTheme {
    pub fn cached(&self, key: &str) -> Option<Rgb> {
        self.cache.get(key).copied()
    }

    pub fn remember(&mut self, key: String, seed: Rgb) {
        self.cache.insert(key, seed);
    }

    pub fn transition_to(&mut self, target: Palette, now: Instant) {
        if target == self.to {
            return;
        }
        self.from = self.current;
        self.to = target;
        self.started = now;
        self.animating = !crate::anim::reduced_motion();
        if !self.animating {
            self.current = target;
        }
    }

    pub fn is_animating(&self) -> bool {
        self.animating
    }

    pub fn tick(&mut self, now: Instant) {
        if !self.animating {
            return;
        }
        let t =
            now.saturating_duration_since(self.started).as_secs_f32() / TRANSITION.as_secs_f32();
        if t >= 1.0 {
            self.current = self.to;
            self.animating = false;
        } else {
            self.current = self.from.lerp(&self.to, css_ease(t));
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/theme/dynamic.rs"]
mod tests;
