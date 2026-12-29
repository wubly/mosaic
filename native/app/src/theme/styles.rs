//! One function per CSS class in `globals.css`.

use iced::widget::{button, container, scrollable, text};
use iced::{border, Background, Border, Color, Shadow, Theme};

use super::look::{Base, Surface};
use super::palette::{alpha, mix, Palette};

fn bg(c: Color) -> Option<Background> {
    Some(Background::Color(c))
}

/// A surface with no outline or shadow of its own unless the theme adds one.
fn flat(p: Palette, s: Surface, radius: f32) -> (Border, Shadow) {
    p.look.surface(
        s,
        Base {
            radius,
            outline: 0.0,
            // The stronger of the two, or it vanishes against a button’s own fill.
            outline_color: p.outline,
            shadow: 0.0,
        },
    )
}

/// Stand-in for `filter: brightness(x)`.
fn brighten(c: Color, amount: f32) -> Color {
    mix(Color::WHITE, c, amount)
}

pub fn primary(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (border, shadow) = flat(p, p.look.button, 20.0);
        let (background, text_color) = match status {
            button::Status::Disabled => (alpha(p.primary, 0.38), alpha(p.on_primary, 0.38)),
            button::Status::Hovered | button::Status::Pressed => {
                (brighten(p.primary, 0.08 * p.look.hover), p.on_primary)
            }
            button::Status::Active => (p.primary, p.on_primary),
        };
        button::Style {
            background: bg(background),
            text_color,
            border,
            shadow,
            ..button::Style::default()
        }
    }
}

pub fn tonal(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (border, shadow) = flat(p, p.look.button, 20.0);
        let base = mix(p.primary, p.surface_container_high, 0.18);
        let fill = match status {
            button::Status::Hovered | button::Status::Pressed => brighten(base, 0.1 * p.look.hover),
            _ => base,
        };
        button::Style {
            background: bg(fill),
            text_color: p.on_surface,
            border,
            shadow,
            ..button::Style::default()
        }
    }
}

pub fn ghost(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (border, shadow) = flat(p, p.look.button, 20.0);
        button::Style {
            background: matches!(status, button::Status::Hovered | button::Status::Pressed).then(
                || Background::Color(mix(p.primary, Color::TRANSPARENT, 0.08 * p.look.hover)),
            ),
            text_color: p.primary,
            border,
            shadow,
            ..button::Style::default()
        }
    }
}

/// `.icon`, `.icon.on`.
pub fn icon_button(p: Palette, on: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let (background, color) = if on {
            (Some(p.primary_container), p.on_primary_container)
        } else if hovered {
            (
                Some(mix(p.on_surface, Color::TRANSPARENT, 0.10 * p.look.hover)),
                p.on_surface,
            )
        } else {
            (None, p.on_surface_variant)
        };
        button::Style {
            background: background.map(Background::Color),
            text_color: color,
            border: p.look.rounded(20.0),
            ..button::Style::default()
        }
    }
}

/// Icon button tinted with the primary colour (`.icon.like.on-like`).
pub fn icon_button_accent(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let mut style = icon_button(p, false)(theme, status);
        style.text_color = p.primary;
        style
    }
}

pub fn chip(p: Palette, on: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let (background, color) = if on {
            (Some(p.primary_container), p.on_primary_container)
        } else if hovered {
            (
                Some(mix(p.on_surface, Color::TRANSPARENT, 0.10 * p.look.hover)),
                p.on_surface,
            )
        } else {
            (None, p.on_surface_variant)
        };
        let (border, shadow) = flat(p, p.look.chip, 16.0);
        button::Style {
            background: background.map(Background::Color),
            text_color: color,
            border,
            shadow,
            ..button::Style::default()
        }
    }
}

/// A button that only shows a hover wash.
pub fn plain(p: Palette, radius: f32) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| button::Style {
        background: matches!(status, button::Status::Hovered | button::Status::Pressed)
            .then(|| Background::Color(mix(p.on_surface, Color::TRANSPARENT, 0.08 * p.look.hover))),
        text_color: p.on_surface,
        border: p.look.rounded(radius),
        ..button::Style::default()
    }
}

/// Rail item: no chrome of its own; the pill is drawn by the rail.
pub fn bare(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, _| button::Style {
        background: None,
        text_color: p.on_surface,
        border: Border::default(),
        ..button::Style::default()
    }
}

pub fn window_button(p: Palette, close: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let background = hovered.then(|| {
            if close {
                Background::Color(Color::from_rgb8(0xc4, 0x2b, 0x1c))
            } else {
                Background::Color(alpha(p.on_surface, 0.1 * p.look.hover))
            }
        });
        button::Style {
            background,
            text_color: if close && hovered {
                Color::WHITE
            } else {
                p.on_surface_variant
            },
            border: Border::default(),
            ..button::Style::default()
        }
    }
}

/// A card in a colour of its own.
pub fn boxed(p: Palette, color: Color, radius: f32) -> impl Fn(&Theme) -> container::Style {
    let (border, shadow) = flat(p, p.look.card, radius);
    move |_| container::Style {
        background: bg(color),
        border,
        shadow,
        ..container::Style::default()
    }
}

/// A group of rows on a slightly raised card (Settings and the like).
pub fn section(p: Palette) -> impl Fn(&Theme) -> container::Style {
    boxed(p, p.surface_container, 24.0)
}

/// The box around a text field that doesn't draw its own.
pub fn field(p: Palette, color: Color, radius: f32) -> impl Fn(&Theme) -> container::Style {
    let input = p.look.controls.input;
    let (border, _) = flat(p, input.surface(), radius);
    move |_| container::Style {
        background: bg(input.background.unwrap_or(color)),
        border,
        ..container::Style::default()
    }
}

/// `.glass`: translucent surface; the ambient image behind it is already blurred.
pub fn glass(p: Palette) -> impl Fn(&Theme) -> container::Style {
    let (border, shadow) = p.look.surface(
        p.look.panel,
        Base {
            radius: 28.0,
            outline: 1.0,
            outline_color: alpha(p.on_surface, 13.0 / 255.0),
            shadow: 0.0,
        },
    );
    move |_| container::Style {
        background: bg(mix(p.surface, Color::TRANSPARENT, p.panel_opacity)),
        border,
        shadow,
        text_color: Some(p.on_surface),
        ..container::Style::default()
    }
}

pub fn surface(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: bg(p.surface),
        text_color: Some(p.on_surface),
        ..container::Style::default()
    }
}

pub fn card(p: Palette, radius: f32) -> impl Fn(&Theme) -> container::Style {
    let (border, shadow) = p.look.surface(
        p.look.card,
        Base {
            radius,
            outline: 0.0,
            outline_color: p.outline_variant,
            shadow: 0.0,
        },
    );
    move |_| container::Style {
        background: bg(p.surface_container_high),
        border,
        shadow,
        text_color: Some(p.on_surface),
        ..container::Style::default()
    }
}

pub fn popup(p: Palette, radius: f32) -> impl Fn(&Theme) -> container::Style {
    let (border, shadow) = p.look.surface(
        p.look.popup,
        Base {
            radius,
            outline: 1.0,
            outline_color: alpha(p.on_surface, 18.0 / 255.0),
            shadow: 40.0,
        },
    );
    move |_| container::Style {
        background: bg(p.surface_container_high),
        border,
        shadow,
        text_color: Some(p.on_surface),
        ..container::Style::default()
    }
}

pub fn error_box(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: bg(p.error_container),
        text_color: Some(p.on_error_container),
        border: p.look.rounded(12.0),
        ..container::Style::default()
    }
}

pub fn kbd(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: bg(p.surface_container_highest),
        border: Border {
            color: p.outline_variant,
            width: 1.0,
            radius: (6.0 * p.look.radius).into(),
        },
        text_color: Some(p.on_surface),
        ..container::Style::default()
    }
}

pub fn fill(color: Color, radius: f32) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: bg(color),
        border: border::rounded(radius),
        ..container::Style::default()
    }
}

pub fn muted(p: Palette) -> impl Fn(&Theme) -> text::Style {
    move |_| text::Style {
        color: Some(p.on_surface_variant),
    }
}

pub fn colored(color: Color) -> impl Fn(&Theme) -> text::Style {
    move |_| text::Style { color: Some(color) }
}

pub fn error_text(p: Palette) -> impl Fn(&Theme) -> text::Style {
    colored(p.error)
}

/// 10 px scrollbar, thumb `#ffffff1f`, radius 5.
/// A carousel's sideways scrollbar: hidden until the pointer is over the row, faint then, and
/// solid while it's grabbed or hovered itself.
pub fn carousel_scrollbar(p: Palette) -> impl Fn(&Theme, scrollable::Status) -> scrollable::Style {
    move |theme, status| {
        let mut style = scrollable::default(theme, status);
        let alpha = match status {
            scrollable::Status::Active { .. } => 0.0,
            scrollable::Status::Hovered {
                is_horizontal_scrollbar_hovered: true,
                ..
            }
            | scrollable::Status::Dragged {
                is_horizontal_scrollbar_dragged: true,
                ..
            } => 0.45,
            _ => 0.16,
        };
        let rail = scrollable::Rail {
            background: None,
            border: Border::default(),
            scroller: scrollable::Scroller {
                background: Background::Color(crate::theme::alpha(p.on_surface, alpha)),
                border: border::rounded(3),
            },
        };
        style.vertical_rail = rail;
        style.horizontal_rail = rail;
        style.container = container::Style::default();
        style
    }
}

pub fn scrollbar(p: Palette) -> impl Fn(&Theme, scrollable::Status) -> scrollable::Style {
    move |theme, status| {
        let mut style = scrollable::default(theme, status);
        let bar = p.look.controls.scrollbar;
        let rail = scrollable::Rail {
            background: None,
            border: Border::default(),
            scroller: scrollable::Scroller {
                background: Background::Color(
                    bar.color.unwrap_or(alpha(p.on_surface, 31.0 / 255.0)),
                ),
                border: border::rounded(bar.radius.unwrap_or(5.0 * p.look.radius)),
            },
        };
        style.vertical_rail = rail;
        style.horizontal_rail = rail;
        style.container = container::Style::default();
        style
    }
}
