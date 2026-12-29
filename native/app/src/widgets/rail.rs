use crate::theme::text::text;
use iced::widget::{button, column, container, row, stack, Space};
use iced::{Alignment, Element, Length};

use super::icon::{icon, outlined, Icon};
use crate::theme::items::RailItem;
use crate::theme::look::{Layout, Side};
use crate::theme::sizes::px;
use crate::theme::{styles, Palette};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum View {
    Discover,
    Library,
    Playlists,
    Local,
    Queue,
    SoundCloud,
    Spotify,
    YouTube,
    Monochrome,
    Settings,
}

impl View {
    pub fn label(self) -> &'static str {
        match self {
            View::Discover => "Home",
            View::Library => "Library",
            View::Playlists => "Playlists",
            View::Local => "Device",
            View::Queue => "Queue",
            View::SoundCloud => "SoundCloud",
            View::Spotify => "Spotify",
            View::Monochrome => "Monochrome",
            View::YouTube => "YouTube",
            View::Settings => "Settings",
        }
    }

    /// (outlined, filled) glyphs, as in `Rail.js`.
    fn glyphs(self) -> (Icon, Icon) {
        match self {
            View::Discover => (Icon::Explore, Icon::Explore),
            View::Library => (Icon::LibraryMusic, Icon::LibraryMusic),
            View::Playlists => (Icon::PlaylistPlay, Icon::PlaylistPlay),
            View::Local => (Icon::Folder, Icon::FolderOpen),
            View::Queue => (Icon::QueueMusic, Icon::QueueMusic),
            View::SoundCloud => (Icon::GraphicEq, Icon::GraphicEq),
            View::Spotify => (Icon::Album, Icon::Album),
            View::Monochrome => (Icon::MusicNote, Icon::MusicNote),
            View::YouTube => (Icon::PlayArrow, Icon::PlayArrow),
            View::Settings => (Icon::Settings, Icon::Settings),
        }
    }
}

const GAP: f32 = 2.0;
/// Space between the general items and the platforms.
const SPLIT: f32 = 14.0;
const PAD_TOP: f32 = 12.0;
const PAD_BOTTOM: f32 = 4.0;
const PAD_SIDE: f32 = 4.0;
const PILL_INSET: f32 = 6.0;

/// Width of a sidebar row, and the height of a section title.
const LIST_W: f32 = 168.0;
const HEADING_H: f32 = 26.0;

fn item_size(l: &Layout) -> (f32, f32) {
    if l.rail_list() {
        (LIST_W, 32.0)
    } else if l.rail_labels {
        (72.0, 60.0)
    } else {
        (56.0, 44.0)
    }
}

/// How wide the rail is when upright, or how tall when it lies along the top or bottom.
pub fn thickness(l: &Layout) -> f32 {
    let (w, h) = item_size(l);
    if l.rail_horizontal() {
        h
    } else {
        w + 8.0
    }
}

impl View {
    /// The rail item that shows as selected for this view.
    fn rail_item(self) -> View {
        match self {
            View::Playlists => View::Library,
            v => v,
        }
    }
}

fn view_of(item: RailItem) -> Option<View> {
    Some(match item {
        RailItem::Home => View::Discover,
        RailItem::Library => View::Library,
        RailItem::Queue => View::Queue,
        RailItem::SoundCloud => View::SoundCloud,
        RailItem::Spotify => View::Spotify,
        RailItem::YouTube => View::YouTube,
        RailItem::Monochrome => View::Monochrome,
        RailItem::Device => View::Local,
        RailItem::Settings => View::Settings,
        RailItem::Divider | RailItem::Spacer | RailItem::Heading(_) => return None,
    })
}

/// The items before the spacer, and those pushed to the far end by it.
fn split(items: &[RailItem]) -> (&[RailItem], &[RailItem]) {
    match items.iter().position(|i| *i == RailItem::Spacer) {
        Some(at) => (&items[..at], &items[at + 1..]),
        None => (items, &[]),
    }
}

/// Where the active pill starts along the rail (down an upright one, across a lying one), for the
/// spring target. A view the theme hides puts it out of sight.
pub fn pill_offset(view: View, length: f32, l: &Layout, items: &[RailItem]) -> f32 {
    let view = view.rail_item();
    let (w, h) = item_size(l);
    let (size, pad, end_pad, inset) = if l.rail_horizontal() {
        (w, PAD_SIDE, PAD_SIDE, (w - 56.0) / 2.0)
    } else if l.rail_list() {
        (h, PAD_TOP, PAD_BOTTOM, 0.0)
    } else {
        (h, PAD_TOP, PAD_BOTTOM, PILL_INSET)
    };
    let advance = |i: RailItem| match i {
        RailItem::Divider => SPLIT,
        RailItem::Spacer => 0.0,
        RailItem::Heading(_) if l.rail_horizontal() => 0.0,
        RailItem::Heading(_) => HEADING_H + GAP,
        _ => size + GAP,
    };
    let (head, tail) = split(items);
    let mut at = pad;
    for item in head {
        if view_of(*item) == Some(view) {
            return at + inset;
        }
        at += advance(*item);
    }
    let mut at = length - end_pad + GAP;
    for item in tail.iter().rev() {
        at -= advance(*item);
        if view_of(*item) == Some(view) {
            return at + inset;
        }
    }
    -100.0
}

fn item<'a, Message: Clone + 'a>(
    view: View,
    active: bool,
    badge: usize,
    p: Palette,
    l: &Layout,
    on_press: Message,
) -> Element<'a, Message> {
    let (plain, filled) = view.glyphs();
    if l.rail_list() {
        let (glyph, ink) = if active {
            (icon(filled, 18.0).color(p.primary), p.on_primary_container)
        } else {
            (
                outlined(plain, 18.0).color(p.on_surface_variant),
                p.on_surface,
            )
        };
        let mut content = row![glyph].spacing(10).align_y(Alignment::Center);
        if l.rail_labels {
            content = content.push(text(view.label()).size(px(14.0)).color(ink));
        }
        if badge > 0 {
            content = content.push(Space::new().width(Length::Fill)).push(
                text(badge.min(999).to_string())
                    .size(px(12.0))
                    .color(p.on_surface_variant),
            );
        }
        return button(container(content).center_y(Length::Fill))
            .padding([0, 10])
            .width(LIST_W)
            .height(item_size(l).1)
            .style(styles::bare(p))
            .on_press(on_press)
            .into();
    }
    let glyph = if active {
        icon(filled, 24.0).color(p.on_primary_container)
    } else {
        outlined(plain, 24.0).color(p.on_surface_variant)
    };
    let mut pill = stack![container(glyph).center(Length::Fill)]
        .width(56)
        .height(32);
    if badge > 0 {
        let label = if badge > 99 {
            "99+".to_string()
        } else {
            badge.to_string()
        };
        pill = pill.push(
            container(
                container(
                    text(label)
                        .size(crate::theme::sizes::px(11.0))
                        .line_height(1.0)
                        .color(p.on_primary),
                )
                .padding([2, 4])
                .style(styles::fill(p.primary, p.look.radius * 8.0)),
            )
            .align_right(Length::Fill)
            .padding(iced::Padding {
                top: -2.0,
                right: 2.0,
                ..iced::Padding::ZERO
            }),
        );
    }
    let label_color = if active {
        p.on_surface
    } else {
        p.on_surface_variant
    };
    let mut content = column![pill]
        .spacing(6)
        .width(Length::Fill)
        .align_x(Alignment::Center);
    if l.rail_labels {
        content = content.push(
            text(view.label())
                .size(crate::theme::sizes::px(12.0))
                .color(label_color),
        );
    }
    let (w, h) = item_size(l);
    button(content)
        .padding([6, 0])
        .width(w)
        .height(h)
        .style(styles::bare(p))
        .on_press(on_press)
        .into()
}

pub fn view<'a, Message: Clone + 'a>(
    current: View,
    queue_count: usize,
    pill_at: f32,
    p: Palette,
    l: &Layout,
    items: &[RailItem],
    on_select: impl Fn(View) -> Message,
) -> Element<'a, Message> {
    let current = current.rail_item();
    let horizontal = matches!(l.rail, Side::Top | Side::Bottom);
    let thick = thickness(l);
    let entry = |i: RailItem| -> Element<'a, Message> {
        let half = (SPLIT - GAP * 2.0) / 2.0;
        let line = |w: f32, h: f32| {
            container(Space::new().width(w).height(h)).style(styles::fill(p.outline_variant, 0.0))
        };
        match view_of(i) {
            Some(v) => {
                let badge = if v == View::Queue { queue_count } else { 0 };
                item(v, v == current, badge, p, l, on_select(v))
            }
            None if matches!(i, RailItem::Heading(_)) => match i {
                RailItem::Heading(title) if !horizontal => {
                    container(text(title).size(px(12.0)).color(p.on_surface_variant))
                        .width(thick - 8.0)
                        .height(HEADING_H)
                        .padding([0, 10])
                        .align_y(Alignment::End)
                        .into()
                }
                _ => Space::new().into(),
            },
            None if horizontal => container(line(1.0, 32.0)).padding([0.0, half]).into(),
            None => container(line(32.0, 1.0)).padding([half, 0.0]).into(),
        }
    };
    let (head, tail) = split(items);
    let head = head.iter().copied().map(entry);
    let tail = tail
        .iter()
        .copied()
        .filter(|i| *i != RailItem::Spacer)
        .map(entry);
    let (pill_w, pill_h) = if l.rail_list() {
        (LIST_W, item_size(l).1)
    } else {
        (56.0, 32.0)
    };
    let pill = container(Space::new().width(pill_w).height(pill_h))
        .style(styles::fill(p.primary_container, p.look.radius * 16.0));
    // A spring can't go below the rail, so a hidden view's pill is simply not drawn.
    let pill: Element<'a, Message> = if pill_at < -50.0 {
        Space::new().into()
    } else {
        pill.into()
    };
    let pill_at = pill_at.max(0.0);
    let (pill, nav): (Element<'a, Message>, Element<'a, Message>) = if horizontal {
        let row_of = || row![].spacing(GAP).align_y(Alignment::Center);
        (
            column![
                Space::new().height(PILL_INSET),
                row![Space::new().width(pill_at), pill]
            ]
            .into(),
            row![
                row_of().extend(head),
                Space::new().width(Length::Fill),
                row_of().extend(tail)
            ]
            .padding([0.0, PAD_SIDE])
            .width(Length::Fill)
            .into(),
        )
    } else {
        let column_of = || column![].spacing(GAP).align_x(Alignment::Center);
        (
            column![
                Space::new().height(pill_at),
                row![Space::new().width((thick - pill_w) / 2.0), pill],
            ]
            .into(),
            column![
                column_of().extend(head),
                Space::new().height(Length::Fill),
                column_of().extend(tail)
            ]
            .padding(iced::Padding {
                top: PAD_TOP,
                bottom: PAD_BOTTOM,
                ..iced::Padding::ZERO
            })
            .align_x(Alignment::Center)
            .width(thick)
            .height(Length::Fill)
            .into(),
        )
    };
    let (width, height) = if horizontal {
        (Length::Fill, Length::Fixed(thick))
    } else {
        (Length::Fixed(thick), Length::Fill)
    };
    stack![pill, nav].width(width).height(height).into()
}
