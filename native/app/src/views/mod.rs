pub mod catalog;
pub mod common;
pub mod connect;
pub mod discover;
pub mod import;
pub mod library;
pub mod local;
pub mod lyrics;
pub mod now_playing;
pub mod onboarding;
pub mod palette;
pub mod platform;
pub mod player_bar;
pub mod queue;
pub mod reorder;
pub mod settings;
pub mod spotify;
pub mod track;
pub mod tune;
pub mod youtube;

use iced::widget::{container, image, Space};
use iced::{ContentFit, Element, Length};

use crate::app::{App, Message};
use crate::widgets::icon::{icon, Icon};

impl App {
    /// Artwork at `size` logical pixels: the cached image, or a gradient placeholder.
    pub(crate) fn art(&self, src: &str, size: f32, radius: f32) -> Element<'_, Message> {
        self.art_sized(src, size, size, radius)
    }

    pub(crate) fn art_sized(&self, src: &str, w: f32, h: f32, radius: f32) -> Element<'_, Message> {
        let p = self.palette();
        let radius = radius * p.look.radius;
        let p = self.palette();
        let size = w.max(h);
        match self.images.art(
            src,
            (size * self.scale * self.themes.layout().scale).ceil() as u32,
            self.now,
        ) {
            Some((handle, opacity)) => image(handle)
                .width(w)
                .height(h)
                .content_fit(ContentFit::Cover)
                .border_radius(radius)
                .opacity(opacity)
                .into(),
            None => container(if size >= 40.0 {
                Element::from(
                    icon(Icon::MusicNote, (size * 0.4).min(32.0)).color(p.on_surface_variant),
                )
            } else {
                Space::new().into()
            })
            .center_x(Length::Fixed(w))
            .center_y(Length::Fixed(h))
            .style(move |_| container::Style {
                background: Some(iced::Background::Gradient(
                    iced::gradient::Linear::new(std::f32::consts::FRAC_PI_4 * 3.0)
                        .add_stop(0.0, p.primary_container)
                        .add_stop(1.0, p.surface_container_high)
                        .into(),
                )),
                border: iced::border::rounded(radius),
                ..container::Style::default()
            })
            .into(),
        }
    }
}

pub fn artwork_of(track: &mosaic_core::model::Track) -> &str {
    if track.thumb.is_empty() {
        &track.artwork
    } else {
        &track.thumb
    }
}
