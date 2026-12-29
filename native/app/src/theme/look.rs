//! The parts of a theme that aren't colours: shapes (carried in the [`Palette`], so every widget
//! style sees them) and where things sit.
//!
//! [`Palette`]: super::Palette

use iced::{border, Border, Color, Shadow, Vector};
use serde::Deserialize;

use super::controls::Controls;

/// Overrides for one kind of surface; `None` keeps what Mosaic draws by default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Surface {
    /// Corner radius in pixels.
    pub radius: Option<f32>,
    /// Outline width in pixels; 0 removes it.
    pub outline: Option<f32>,
    #[serde(deserialize_with = "super::custom::opt_colour")]
    pub outline_color: Option<Color>,
    /// Drop shadow blur in pixels; 0 removes it.
    pub shadow: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// Multiplies every corner radius that isn't set per surface.
    pub radius: f32,
    pub panel: Surface,
    pub card: Surface,
    pub popup: Surface,
    pub button: Surface,
    pub chip: Surface,
    /// Multiplies how strongly things light up under the pointer.
    pub hover: f32,
    pub controls: Controls,
}

impl Default for Look {
    fn default() -> Self {
        Look {
            radius: 1.0,
            panel: Surface::default(),
            card: Surface::default(),
            popup: Surface::default(),
            button: Surface::default(),
            chip: Surface::default(),
            hover: 1.0,
            controls: Controls::default(),
        }
    }
}

/// What a surface looks like before the theme: radius, outline width and colour, shadow blur.
pub struct Base {
    pub radius: f32,
    pub outline: f32,
    pub outline_color: Color,
    pub shadow: f32,
}

impl Look {
    pub fn surface(&self, s: Surface, base: Base) -> (Border, Shadow) {
        let width = s.outline.unwrap_or(base.outline);
        let blur = s.shadow.unwrap_or(base.shadow);
        let border = Border {
            color: s.outline_color.unwrap_or(base.outline_color),
            width,
            radius: s.radius.unwrap_or(base.radius * self.radius).into(),
        };
        let shadow = if blur > 0.0 {
            Shadow {
                color: Color::from_rgba8(0, 0, 0, 0.55),
                offset: Vector::new(0.0, blur * 0.3),
                blur_radius: blur,
            }
        } else {
            Shadow::default()
        };
        (border, shadow)
    }

    /// A plain rounded border following the theme's corners.
    pub fn rounded(&self, radius: f32) -> Border {
        border::rounded(radius * self.radius)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    #[default]
    Left,
    Right,
    Top,
    Bottom,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RailStyle {
    /// Icons over their labels.
    #[default]
    Stacked,
    /// A sidebar of rows: icon beside label. Only an upright rail; one lying down stays stacked.
    List,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Layout {
    /// Which edge the navigation rail sits on.
    pub rail: Side,
    pub rail_labels: bool,
    pub rail_style: RailStyle,
    /// Player bar: `top` or `bottom`.
    pub player: Side,
    /// Lyrics panel: `left` or `right`.
    pub lyrics: Side,
    /// Space between the panels.
    pub gap: f32,
    /// Space around the window's edge.
    pub margin: f32,
    /// Zooms the whole interface.
    pub scale: f32,
    /// Height of the window's title bar.
    pub titlebar: f32,
}

impl Default for Layout {
    fn default() -> Self {
        Layout {
            rail: Side::Left,
            rail_labels: true,
            rail_style: RailStyle::Stacked,
            player: Side::Bottom,
            lyrics: Side::Right,
            gap: 16.0,
            margin: 16.0,
            scale: 1.0,
            titlebar: 40.0,
        }
    }
}

impl Layout {
    /// Out-of-range numbers would hide the interface with no way back but editing the file.
    pub fn clamped(mut self) -> Self {
        let within = |v: f32, lo: f32, hi: f32, or: f32| {
            if v.is_finite() {
                v.clamp(lo, hi)
            } else {
                or
            }
        };
        self.gap = within(self.gap, 0.0, 48.0, 16.0);
        self.margin = within(self.margin, 0.0, 64.0, 16.0);
        self.scale = within(self.scale, 0.6, 2.0, 1.0);
        self.titlebar = within(self.titlebar, 28.0, 64.0, 40.0);
        self
    }

    pub fn rail_horizontal(&self) -> bool {
        matches!(self.rail, Side::Top | Side::Bottom)
    }

    pub fn rail_list(&self) -> bool {
        self.rail_style == RailStyle::List && !self.rail_horizontal()
    }

    /// The strip between two panels; never so thin that the resize handle can't be grabbed.
    pub fn handle(&self) -> f32 {
        self.gap.max(6.0)
    }
}
