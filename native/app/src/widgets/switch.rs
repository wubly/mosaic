use iced::widget::{button, container, Space};
use iced::{Element, Length};

use crate::theme::{styles, Palette};

/// `.switch`: 52×32 track with a knob that grows when on.
pub fn switch<'a, Message: Clone + 'a>(
    on: bool,
    p: Palette,
    on_toggle: Message,
) -> Element<'a, Message> {
    let theme = p.look.controls.switch;
    let (knob, color) = if on {
        (24.0, theme.knob_on.unwrap_or(p.on_primary))
    } else {
        (16.0, theme.knob_off.unwrap_or(p.outline))
    };
    let scale = theme.scale.map_or(1.0, |s| s.clamp(0.5, 1.5));
    let radius = theme.radius.unwrap_or(p.look.radius * 16.0 * scale);
    let knob = knob * scale;
    let knob = container(Space::new().width(knob).height(knob))
        .style(styles::fill(color, radius.min(knob / 2.0)));
    let fill = if on {
        theme.on.unwrap_or(p.primary)
    } else {
        theme.off.unwrap_or(p.surface_container_highest)
    };
    let track = container(knob)
        .width(52.0 * scale)
        .height(32.0 * scale)
        .padding([0.0, if on { 3.0 } else { 6.0 } * scale])
        .align_x(if on {
            iced::alignment::Horizontal::Right
        } else {
            iced::alignment::Horizontal::Left
        })
        .align_y(iced::alignment::Vertical::Center)
        .style(move |_| container::Style {
            background: Some(fill.into()),
            border: iced::Border {
                color: if on { fill } else { p.outline },
                width: 2.0 * scale,
                radius: radius.into(),
            },
            ..container::Style::default()
        });
    button(track)
        .padding(0)
        .width(Length::Shrink)
        .style(styles::bare(p))
        .on_press(on_toggle)
        .into()
}
