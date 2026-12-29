//! Port of `NowPlaying.js` and `MiniPlayer.js`.

use crate::theme::text::text;
use iced::widget::{button, column, container, row, stack, Space};
use iced::{Alignment, Element, Length, Task};

use super::lyrics::Variant;
use crate::app::{App, Message};
use crate::theme::{alpha, mix, styles, Palette};
use crate::widgets::icon::{icon, Icon};
use crate::widgets::visualizer::{is_silent, smooth, visualizer, BARS};

pub const MINI_SIZE: iced::Size = iced::Size::new(460.0, 168.0);
pub const MINI_MIN: iced::Size = iced::Size::new(400.0, 160.0);
pub const NORMAL_MIN: iced::Size = iced::Size::new(980.0, 640.0);

impl App {
    /// Updates the bar levels from the analyser; returns whether anything is still moving.
    pub(crate) fn viz_tick(&mut self) {
        let want = self.ui.now_playing;
        if !want
            || self
                .now
                .saturating_duration_since(self.viz_last)
                .as_millis()
                < 32
        {
            return;
        }
        self.viz_last = self.now;
        let playing = self.player.playing;
        let mut data = [0u8; mosaic_audio::ANALYSER_BINS];
        if let Some(a) = &mut self.analyser {
            a.byte_frequency_data(&mut data);
        }
        for i in 0..BARS {
            let target = if playing {
                f32::from(data[crate::widgets::visualizer::bin_for(i).min(data.len() - 1)]) / 255.0
            } else {
                0.0
            };
            self.viz[i] = smooth(self.viz[i], target);
        }
    }

    pub(crate) fn viz_active(&self) -> bool {
        self.ui.now_playing && (self.player.playing || !is_silent(&self.viz))
    }

    pub(crate) fn toggle_mini(&mut self) -> Task<Message> {
        self.ui.mini = !self.ui.mini;
        let id = self.main;
        if self.ui.mini {
            self.normal_size = self.size;
            self.ui.now_playing = false;
            self.ui.youtube.video = None;
            // A maximized window ignores a resize, so it is restored first and maximized again
            // on the way back.
            let fit = iced::window::is_maximized(id).then(move |max| {
                let unmax = if max {
                    iced::window::maximize(id, false)
                } else {
                    Task::none()
                };
                Task::batch([
                    Task::done(Message::MiniFromMaximized(max)),
                    unmax.chain(iced::window::resize(id, MINI_SIZE)),
                ])
            });
            Task::batch([
                iced::window::set_min_size(id, Some(MINI_MIN)),
                fit,
                iced::window::set_level(id, iced::window::Level::AlwaysOnTop),
            ])
        } else {
            let size = if self.ui.mini_from_max {
                iced::window::maximize(id, true)
            } else {
                iced::window::resize(id, self.normal_size)
            };
            self.maximized = self.ui.mini_from_max;
            Task::batch([
                iced::window::set_level(id, iced::window::Level::Normal),
                iced::window::set_min_size(id, Some(NORMAL_MIN)),
                size,
            ])
        }
    }

    pub(crate) fn now_playing_view(&self, p: Palette) -> Element<'_, Message> {
        let Some(track) = &self.player.track else {
            return Space::new().into();
        };
        let art_size = (self.size.height * 0.44)
            .min((self.size.width - 128.0) / 2.15)
            .max(120.0);
        let left = column![
            self.art(&track.artwork, art_size, 28.0),
            self.playing_link(
                track,
                true,
                text(track.title.clone())
                    .size(crate::theme::sizes::px(28.0))
                    .line_height(iced::Pixels(36.0))
                    .align_x(iced::alignment::Horizontal::Center)
            ),
            self.playing_link(
                track,
                false,
                text(track.artist.clone())
                    .size(crate::theme::sizes::px(16.0))
                    .color(p.on_surface_variant)
            ),
            container(crate::views::track::provider_tag(
                track,
                13.0,
                p.on_surface_variant
            ))
            .padding([4, 0]),
            container(visualizer::<Message>(self.viz, p.primary, 64.0))
                .width(art_size)
                .padding(iced::Padding {
                    top: 12.0,
                    ..iced::Padding::ZERO
                }),
        ]
        .spacing(4)
        .align_x(Alignment::Center);
        let right = container(self.with_picker(self.lyrics_body(Variant::Large, p), p))
            .width(Length::Fill)
            .height(Length::Fill);
        let body = row![
            container(left)
                .width(Length::FillPortion(100))
                .center(Length::Fill),
            right,
        ]
        .spacing(56)
        .padding(iced::Padding {
            top: 16.0,
            right: 64.0,
            bottom: 0.0,
            left: 64.0,
        })
        .width(Length::Fill)
        .height(Length::Fill);
        let controls = container(container(self.controls_view(p)).max_width(720))
            .center_x(Length::Fill)
            .padding(iced::Padding {
                top: 8.0,
                right: 24.0,
                bottom: 28.0,
                left: 24.0,
            });
        let close = container(
            button(container(icon(Icon::ArrowDown, 30.0)).center(Length::Fill))
                .width(40)
                .height(40)
                .padding(0)
                .style(styles::icon_button(p, false))
                .on_press(Message::CloseNowPlaying),
        )
        .padding(iced::Padding {
            top: 48.0,
            left: 24.0,
            ..iced::Padding::ZERO
        });
        let content = column![body, controls].padding(iced::Padding {
            top: 40.0,
            ..iced::Padding::ZERO
        });
        stack![
            self.ambient_view(p),
            container(Space::new())
                .width(Length::Fill)
                .height(Length::Fill)
                .style(styles::fill(
                    alpha(mix(p.surface, iced::Color::TRANSPARENT, 0.62), 0.62),
                    0.0
                )),
            content,
            close,
        ]
        .into()
    }

    /// A compact card: artwork, what's playing, the transport and the seek wave. The whole card
    /// drags the window; expand and close sit in its corner.
    pub(crate) fn mini_view(&self, p: Palette) -> Element<'_, Message> {
        let corner = |glyph: Icon, tip: &str, msg: Message| {
            iced::widget::tooltip(
                button(container(icon(glyph, 16.0)).center(Length::Fill))
                    .width(28)
                    .height(28)
                    .padding(0)
                    .style(styles::icon_button(p, false))
                    .on_press(msg),
                container(text(tip.to_string()).size(crate::theme::sizes::px(12.0)))
                    .padding([4, 8])
                    .style(styles::popup(p, 8.0)),
                iced::widget::tooltip::Position::Bottom,
            )
        };
        let (art, title, artist): (Element<'_, Message>, String, String) = match &self.player.track
        {
            Some(t) => (
                self.art(&t.artwork, 116.0, 18.0),
                t.title.clone(),
                t.artist.clone(),
            ),
            None => (
                container(icon(Icon::MusicNote, 36.0).color(p.on_surface_variant))
                    .center(116)
                    .style(styles::fill(p.surface_container_high, p.look.radius * 18.0))
                    .into(),
                "Nothing playing".to_string(),
                "Pick a track in the full window".to_string(),
            ),
        };
        let head = row![
            column![
                text(title)
                    .size(crate::theme::sizes::px(16.0))
                    .wrapping(text::Wrapping::None),
                text(artist)
                    .size(crate::theme::sizes::px(13.0))
                    .color(p.on_surface_variant)
                    .wrapping(text::Wrapping::None),
            ]
            .spacing(2)
            .width(Length::Fill)
            .clip(true),
            corner(
                Icon::OpenInFull,
                "Back to the full window (I)",
                Message::ToggleMini
            ),
            corner(Icon::Close, "Close", Message::CloseRequested),
        ]
        .spacing(2)
        .align_y(Alignment::Start);
        let card = row![
            art,
            column![
                head,
                Space::new().height(Length::Fill),
                self.mini_controls(p)
            ]
            .spacing(4)
            .height(Length::Fill)
            .width(Length::Fill),
        ]
        .spacing(16)
        .align_y(Alignment::Center);
        let body = iced::widget::mouse_area(
            container(card)
                .padding(16)
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .on_press(Message::DragWindow);
        stack![self.ambient_view(p), body].into()
    }
}
