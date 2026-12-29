//! How a theme draws the controls: sliders, switches, text fields and scrollbars.

use iced::widget::{scrollable, text_input};
use iced::Color;
use serde::Deserialize;

use super::custom::opt_colour;
use super::look::Surface;

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Thumb {
    #[default]
    Pill,
    Round,
    None,
}

/// Sizes are in pixels and clamped where they're used.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Slider {
    pub thickness: f32,
    /// Height of the seek bar's wave; 0 is a straight line.
    pub wave: f32,
    pub wavelength: f32,
    pub thumb: Thumb,
    pub thumb_size: Option<f32>,
    #[serde(deserialize_with = "opt_colour")]
    pub color: Option<Color>,
    #[serde(deserialize_with = "opt_colour")]
    pub track_color: Option<Color>,
}

impl Default for Slider {
    fn default() -> Self {
        Slider {
            thickness: 4.0,
            wave: 3.5,
            wavelength: 28.0,
            thumb: Thumb::Pill,
            thumb_size: None,
            color: None,
            track_color: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Switch {
    /// Size of the whole switch, 1 being 52×32.
    pub scale: Option<f32>,
    /// Corner radius of the track and knob.
    pub radius: Option<f32>,
    #[serde(deserialize_with = "opt_colour")]
    pub on: Option<Color>,
    #[serde(deserialize_with = "opt_colour")]
    pub off: Option<Color>,
    #[serde(deserialize_with = "opt_colour")]
    pub knob_on: Option<Color>,
    #[serde(deserialize_with = "opt_colour")]
    pub knob_off: Option<Color>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Input {
    pub radius: Option<f32>,
    pub outline: Option<f32>,
    #[serde(deserialize_with = "opt_colour")]
    pub outline_color: Option<Color>,
    #[serde(deserialize_with = "opt_colour")]
    pub background: Option<Color>,
}

impl Input {
    pub fn surface(&self) -> Surface {
        Surface {
            radius: self.radius,
            outline: self.outline,
            outline_color: self.outline_color,
            shadow: None,
        }
    }

    /// For a field that draws its own box (rather than sitting in one).
    pub fn apply(&self, mut style: text_input::Style) -> text_input::Style {
        if let Some(radius) = self.radius {
            style.border.radius = radius.into();
        }
        if let Some(width) = self.outline {
            style.border.width = width;
        }
        if let Some(color) = self.outline_color {
            style.border.color = color;
        }
        if let Some(background) = self.background {
            style.background = background.into();
        }
        style
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Scrollbar {
    pub width: Option<f32>,
    pub radius: Option<f32>,
    #[serde(deserialize_with = "opt_colour")]
    pub color: Option<Color>,
}

impl Scrollbar {
    pub fn direction(&self) -> scrollable::Direction {
        let width = self.width.map_or(10.0, |w| w.clamp(0.0, 24.0));
        scrollable::Direction::Vertical(
            scrollable::Scrollbar::new()
                .width(width)
                .scroller_width(width),
        )
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Controls {
    pub slider: Slider,
    pub switch: Switch,
    pub input: Input,
    pub scrollbar: Scrollbar,
}
