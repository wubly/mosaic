//! Port of `PlayerBar.js` and `Controls.js`.

use crate::theme::text::text;
use iced::widget::{button, column, container, row, tooltip};
use iced::{Alignment, Element, Length};
use mosaic_core::format::fmt_secs;
use mosaic_core::model::Repeat;

use super::artwork_of;
use crate::app::{App, Message};
use crate::player::PlayerInput;
use crate::theme::items::BarItem;
use crate::theme::{styles, Palette};
use crate::widgets::appear;
use crate::widgets::icon::{icon, outlined, Icon};
use crate::widgets::spinner::spinner;
use crate::widgets::wavy_slider::{flat_slider, wavy_slider};

fn tip<'a>(
    content: impl Into<Element<'a, Message>>,
    label: String,
    p: Palette,
) -> Element<'a, Message> {
    tooltip(
        content,
        container(text(label).size(crate::theme::sizes::px(12.0)))
            .padding([4, 8])
            .style(styles::popup(p, 8.0)),
        tooltip::Position::Top,
    )
    .gap(6)
    .into()
}

fn icon_btn<'a>(
    glyph: impl Into<Element<'a, Message>>,
    label: String,
    on: bool,
    p: Palette,
    msg: Message,
) -> Element<'a, Message> {
    tip(
        button(container(glyph).center(Length::Fill))
            .width(40)
            .height(40)
            .padding(0)
            .style(styles::icon_button(p, on))
            .on_press(msg),
        label,
        p,
    )
}

/// What the seek bar shows: positions relative to the silence trim (`Controls.js`).
pub fn shown_times(current: f64, duration: f64, offset: f64, tail: f64) -> (f64, f64) {
    let shown_duration = (duration - offset - tail).max(0.0);
    let cap = if shown_duration > 0.0 {
        shown_duration
    } else {
        f64::INFINITY
    };
    ((current - offset).max(0.0).min(cap), shown_duration)
}

impl App {
    /// Current position with the engine's 100 ms steps smoothed while playing.
    pub(crate) fn display_position(&self) -> f64 {
        let t = self.player.time;
        if self.player.playing && !self.player.loading {
            let ahead = self
                .now
                .saturating_duration_since(self.pos_at)
                .as_secs_f64()
                .min(0.5);
            let end = if t.duration > 0.0 {
                t.duration
            } else {
                f64::INFINITY
            };
            (t.current + ahead * self.settings().speed).min(end)
        } else {
            t.current
        }
    }

    pub(crate) fn player_bar(&self, p: Palette) -> Element<'_, Message> {
        if let Some(r) = self.remote() {
            return self.remote_bar(r, p);
        }
        let bar_h = self.settings().bar_height as f32;
        let Some(track) = self.player.track.clone() else {
            return self.idle_bar(p);
        };

        let thumb = (bar_h - 36.0).clamp(44.0, 120.0);
        // Full controls need 84 px (56 transport + 28 seek); below that, the compact set.
        let compact = bar_h - 16.0 < 84.0;
        let liked = self.store.is_liked(&track.id);
        // A new track slides its cover and title into place.
        let track_key = appear::key_of(&track.id);
        self.bar_frame(p, |item| match item {
            BarItem::Cover => {
                let thumb_btn = button(self.art(artwork_of(&track), thumb, 16.0))
                    .padding(0)
                    .style(styles::bare(p))
                    .on_press(Message::OpenNowPlaying);
                // The bar stays under Now Playing, still hovered; its tooltip would hang over it.
                let thumb_btn: Element<'_, Message> = if self.ui.now_playing {
                    thumb_btn.into()
                } else {
                    tip(thumb_btn, "Open Now Playing (F)".into(), p)
                };
                Some(appear::enter(thumb_btn, track_key, 0, 10, true))
            }
            BarItem::Title => {
                let artist: Element<'_, Message> = if self.player.error.is_empty() {
                    let name = text(track.artist.clone())
                        .size(crate::theme::sizes::px(14.0))
                        .style(styles::muted(p))
                        .wrapping(text::Wrapping::None);
                    if track.artist_id.is_some() && self.has_pages(&track.source) {
                        // The name leads to the artist's page.
                        iced::widget::mouse_area(name)
                            .interaction(iced::mouse::Interaction::Pointer)
                            .on_press(Message::GoPlayingArtist)
                            .into()
                    } else {
                        name.into()
                    }
                } else {
                    let error = &self.player.error;
                    tip(
                        crate::widgets::marquee::marquee(
                            text(error.as_str())
                                .size(crate::theme::sizes::px(14.0))
                                .style(styles::error_text(p))
                                .wrapping(text::Wrapping::None)
                                .into(),
                            appear::key_of(error),
                        ),
                        error.clone(),
                        p,
                    )
                };
                Some(appear::enter(
                    container(column![
                        container(
                            self.playing_link(
                                &track,
                                true,
                                text(track.title.clone())
                                    .size(crate::theme::sizes::px(16.0))
                                    .wrapping(text::Wrapping::None)
                            )
                        )
                        .clip(true),
                        container(
                            row![
                                crate::views::track::provider_tag(
                                    &track,
                                    12.0,
                                    p.on_surface_variant
                                ),
                                text("·")
                                    .size(crate::theme::sizes::px(12.0))
                                    .color(p.on_surface_variant),
                                artist,
                            ]
                            .spacing(6)
                            .align_y(Alignment::Center)
                        )
                        .clip(true),
                    ])
                    .width(Length::Shrink),
                    track_key,
                    1,
                    10,
                    false,
                ))
            }
            BarItem::Like => Some(icon_btn(
                appear::pop(
                    if liked {
                        icon(Icon::Favorite, 22.0)
                    } else {
                        outlined(Icon::Favorite, 22.0)
                    },
                    appear::key_of(&track.id),
                    u64::from(liked),
                ),
                if liked {
                    "Unlike (L)".into()
                } else {
                    "Like (L)".into()
                },
                false,
                p,
                Message::ToggleLike,
            )),
            BarItem::Video => (track.source == mosaic_core::model::Source::YouTube).then(|| {
                icon_btn(
                    icon(Icon::Fullscreen, 22.0),
                    "Watch the video".into(),
                    false,
                    p,
                    Message::Youtube(crate::views::youtube::Msg::Watch(Box::new(track.clone()))),
                )
            }),
            BarItem::Tune => Some(icon_btn(
                icon(
                    if self.player.sleep != crate::player::Sleep::Off {
                        Icon::Bedtime
                    } else {
                        Icon::Tune
                    },
                    22.0,
                ),
                "Equalizer, speed & sleep timer".into(),
                self.tune_button_on(),
                p,
                Message::Tune(crate::views::tune::Msg::Toggle),
            )),
            BarItem::Mini => Some(icon_btn(
                icon(Icon::PictureInPicture, 20.0),
                "Mini player (I)".into(),
                false,
                p,
                Message::ToggleMini,
            )),
            BarItem::Lyrics => {
                let lyrics_open = self.settings().lyrics_open;
                Some(icon_btn(
                    if lyrics_open {
                        icon(Icon::Lyrics, 22.0)
                    } else {
                        outlined(Icon::Lyrics, 22.0)
                    },
                    "Lyrics (Y)".into(),
                    lyrics_open,
                    p,
                    Message::ToggleLyrics,
                ))
            }
            BarItem::Devices => self.devices_button(p),
            BarItem::Volume => Some(self.volume_control(p)),
            BarItem::Seek => Some(self.seek_row(p)),
            other => self.transport_item(other, p, compact),
        })
    }

    fn volume_control<'a>(&'a self, p: Palette) -> Element<'a, Message> {
        let volume = self.settings().volume;
        let volume_glyph = if volume == 0.0 {
            Icon::VolumeOff
        } else if volume < 0.5 {
            Icon::VolumeDown
        } else {
            Icon::VolumeUp
        };
        let mute_label = if volume == 0.0 {
            "Unmute (M)"
        } else {
            "Mute (M)"
        };
        let volume_row = row![
            icon_btn(
                icon(volume_glyph, 22.0),
                mute_label.into(),
                false,
                p,
                Message::Player(PlayerInput::SetVolume(if volume == 0.0 {
                    0.8
                } else {
                    0.0
                })),
            ),
            container(flat_slider(volume as f32, p, Message::VolumeFraction)).width(104),
        ]
        .spacing(4)
        .align_y(Alignment::Center);

        container(volume_row)
            .padding(iced::Padding {
                left: 8.0,
                ..iced::Padding::ZERO
            })
            .into()
    }

    /// The player bar's three zones, filled with what the theme lists for each. `item` returns
    /// `None` for what doesn't apply right now.
    pub(crate) fn bar_frame<'a>(
        &'a self,
        p: Palette,
        mut item: impl FnMut(BarItem) -> Option<Element<'a, Message>>,
    ) -> Element<'a, Message> {
        use iced::alignment::Horizontal;
        let bar_h = self.settings().bar_height as f32;
        let items = self.themes.items();
        let mut zones = row![].spacing(24).align_y(Alignment::Center);
        for (list, align) in [
            (items.player_left, Horizontal::Left),
            (items.player_center, Horizontal::Center),
            (items.player_right, Horizontal::Right),
        ] {
            if list.is_empty() {
                continue;
            }
            let spacing = if list.contains(&BarItem::Title) || list.contains(&BarItem::Cover) {
                12.0
            } else if list.contains(&BarItem::Play) {
                6.0
            } else {
                4.0
            };
            let mut buttons = row![].spacing(spacing).align_y(Alignment::Center);
            let mut seek = None;
            let mut any = false;
            for kind in &list {
                let Some(element) = item(*kind) else {
                    continue;
                };
                if *kind == BarItem::Seek {
                    seek = Some(element);
                } else {
                    buttons = buttons.push(element);
                    any = true;
                }
            }
            // The seek bar needs the room; other zones share what's left evenly.
            let portion = if seek.is_some() { 13 } else { 10 };
            let mut zone = column![].align_x(align);
            if any {
                zone = zone.push(buttons);
            }
            if let Some(seek) = seek {
                zone = zone.push(seek);
            }
            zones = zones.push(
                container(zone)
                    .width(Length::FillPortion(portion))
                    .align_x(align)
                    .clip(true),
            );
        }
        container(zones)
            .padding([8, 24])
            .width(Length::Fill)
            .height(bar_h)
            .center_y(bar_h)
            .style(styles::glass(p))
            .into()
    }

    fn idle_bar(&self, p: Palette) -> Element<'_, Message> {
        let disabled = |glyph: Icon, size: f32| -> Element<'_, Message> {
            button(container(icon(glyph, size)).center(Length::Fill))
                .width(48)
                .height(48)
                .padding(0)
                .style(styles::icon_button(p, false))
                .into()
        };
        self.bar_frame(p, |item| match item {
            BarItem::Cover => Some(
                container(icon(Icon::MusicNote, 24.0).color(p.on_surface_variant))
                    .center(56)
                    .style(styles::fill(
                        p.surface_container_highest,
                        p.look.radius * 16.0,
                    ))
                    .into(),
            ),
            BarItem::Title => Some(
                column![
                    text("Nothing playing").size(crate::theme::sizes::px(16.0)),
                    text("Pick a track to get started")
                        .size(crate::theme::sizes::px(14.0))
                        .style(styles::muted(p)),
                ]
                .into(),
            ),
            BarItem::Previous => Some(disabled(Icon::SkipPrevious, 30.0)),
            BarItem::Play => Some(disabled(Icon::PlayArrow, 32.0)),
            BarItem::Next => Some(disabled(Icon::SkipNext, 30.0)),
            BarItem::Seek => {
                let time = || {
                    text("0:00")
                        .size(crate::theme::sizes::px(12.0))
                        .style(styles::muted(p))
                };
                Some(
                    row![
                        container(time())
                            .width(36)
                            .align_x(iced::alignment::Horizontal::Right),
                        flat_slider(0.0, p, |_| Message::Nop),
                        container(time()).width(36),
                    ]
                    .spacing(12)
                    .align_y(Alignment::Center)
                    .into(),
                )
            }
            BarItem::Volume => Some(self.volume_control(p)),
            _ => None,
        })
    }

    pub(crate) fn controls_view(&self, p: Palette) -> Element<'_, Message> {
        self.controls(p, false)
    }

    /// The mini player's transport and seek wave, sized for its card.
    pub(crate) fn mini_controls(&self, p: Palette) -> Element<'_, Message> {
        self.controls(p, true)
    }

    fn controls(&self, p: Palette, compact: bool) -> Element<'_, Message> {
        use BarItem as B;
        let transport = [B::Shuffle, B::Previous, B::Play, B::Next, B::Repeat]
            .into_iter()
            .filter_map(|item| self.transport_item(item, p, compact));
        column![
            row![]
                .spacing(6)
                .align_y(Alignment::Center)
                .extend(transport),
            self.seek_row(p)
        ]
        .spacing(0)
        .align_x(Alignment::Center)
        .width(Length::Fill)
        .into()
    }

    fn transport_item<'a>(
        &'a self,
        item: BarItem,
        p: Palette,
        compact: bool,
    ) -> Option<Element<'a, Message>> {
        let s = self.settings();
        let skip = |glyph: Icon, label: &str, input: PlayerInput| {
            let size = if compact { 40.0 } else { 48.0 };
            tip(
                button(container(icon(glyph, 30.0).color(p.on_surface)).center(Length::Fill))
                    .width(size)
                    .height(size)
                    .padding(0)
                    .style(styles::icon_button(p, false))
                    .on_press(Message::Player(input)),
                label.into(),
                p,
            )
        };
        Some(match item {
            BarItem::Shuffle if !compact => icon_btn(
                icon(Icon::Shuffle, 22.0),
                "Shuffle (S)".into(),
                s.shuffle,
                p,
                Message::Player(PlayerInput::ToggleShuffle),
            ),
            BarItem::Previous => skip(Icon::SkipPrevious, "Previous", PlayerInput::Prev),
            BarItem::Play => container(self.play_button(p, compact))
                .padding([0, 4])
                .into(),
            BarItem::Next => skip(Icon::SkipNext, "Next", PlayerInput::Next),
            BarItem::Repeat if !compact => icon_btn(
                icon(
                    if s.repeat == Repeat::One {
                        Icon::RepeatOne
                    } else {
                        Icon::Repeat
                    },
                    22.0,
                ),
                format!("Repeat: {} (R)", repeat_name(s.repeat)),
                s.repeat != Repeat::Off,
                p,
                Message::Player(PlayerInput::CycleRepeat),
            ),
            _ => return None,
        })
    }

    fn play_button(&self, p: Palette, compact: bool) -> Element<'_, Message> {
        let pl = &self.player;
        let radius = self.anim.value("play-radius", 18.0);
        let (pw, ph) = if compact { (52.0, 44.0) } else { (64.0, 56.0) };
        let pop_key = u64::from(pl.playing) | (u64::from(pl.loading) << 1);
        let glyph: Element<'_, Message> = if pl.loading {
            spinner(
                26.0,
                self.now
                    .saturating_duration_since(self.epoch)
                    .as_secs_f32()
                    .fract(),
                p.on_primary,
            )
        } else if pl.playing {
            icon(Icon::Pause, 32.0).color(p.on_primary).into()
        } else {
            icon(Icon::PlayArrow, 32.0).color(p.on_primary).into()
        };
        let glyph = appear::pop(glyph, 0, pop_key);
        tip(
            button(container(glyph).center(Length::Fill))
                .width(pw)
                .height(ph)
                .padding(0)
                .style(move |_, status| button::Style {
                    background: Some(
                        if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                            crate::theme::mix(iced::Color::WHITE, p.primary, 0.08 * p.look.hover)
                        } else {
                            p.primary
                        }
                        .into(),
                    ),
                    text_color: p.on_primary,
                    border: p.look.rounded(radius),
                    ..button::Style::default()
                })
                .on_press(Message::Player(PlayerInput::Toggle)),
            if pl.playing {
                "Pause".into()
            } else {
                "Play".into()
            },
            p,
        )
    }

    fn seek_row(&self, p: Palette) -> Element<'_, Message> {
        let t = self.player.time;
        let (current, duration) =
            shown_times(self.display_position(), t.duration, t.offset, t.tail);
        let fraction = if duration > 0.0 {
            (current / duration) as f32
        } else {
            0.0
        };
        let amp = self.anim.value("seek-amp", 1.0);
        let moving = self.player.playing && !self.player.loading && duration > 0.0;
        let motion = Some(crate::widgets::wavy_slider::Motion {
            at: self.now,
            rate: if moving {
                (self.settings().speed / duration) as f32
            } else {
                0.0
            },
            epoch: self.epoch,
        });
        row![
            container(
                text(fmt_secs(current))
                    .size(crate::theme::sizes::px(12.0))
                    .style(styles::muted(p))
            )
            .width(36)
            .align_x(iced::alignment::Horizontal::Right),
            wavy_slider(fraction, amp, motion, p, Message::SeekFraction),
            container(
                text(fmt_secs(duration))
                    .size(crate::theme::sizes::px(12.0))
                    .style(styles::muted(p))
            )
            .width(36),
        ]
        .spacing(12)
        .align_y(Alignment::Center)
        .into()
    }
}

fn repeat_name(r: Repeat) -> &'static str {
    match r {
        Repeat::Off => "off",
        Repeat::All => "all",
        Repeat::One => "one",
    }
}

#[cfg(test)]
#[path = "../../tests/unit/views/player_bar.rs"]
mod tests;
