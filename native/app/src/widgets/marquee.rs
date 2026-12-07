use std::time::{Duration, Instant};

use iced::advanced::renderer::{self, Renderer as _};
use iced::advanced::widget::{tree, Tree};
use iced::advanced::{layout, Clipboard, Layout, Shell, Widget};
use iced::{mouse, window, Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector};

const PAUSE: Duration = Duration::from_secs(1);
const SPEED: f32 = 36.0;

pub fn marquee<'a, Message: 'a>(content: Element<'a, Message>, key: u64) -> Element<'a, Message> {
    Element::new(Marquee { content, key })
}

struct Marquee<'a, Message> {
    content: Element<'a, Message>,
    key: u64,
}

#[derive(Default)]
struct State {
    key: u64,
    start: Option<Instant>,
    offset: f32,
}

impl<Message> Widget<Message, Theme, Renderer> for Marquee<'_, Message> {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        let state = tree.state.downcast_mut::<State>();
        if state.key != self.key {
            *state = State {
                key: self.key,
                ..State::default()
            };
        }
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let natural =
            layout::Limits::new(Size::ZERO, Size::new(f32::INFINITY, limits.max().height));
        let child = self
            .content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, &natural);
        let size = limits.resolve(Length::Shrink, Length::Shrink, child.size());
        layout::Node::with_children(size, vec![child])
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        _: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let Event::Window(window::Event::RedrawRequested(now)) = event else {
            return;
        };
        let bounds = layout.bounds();
        let child = layout.children().next().expect("marquee text");
        let overflow = child.bounds().width - bounds.width;
        let state = tree.state.downcast_mut::<State>();
        if overflow <= 0.0
            || bounds.intersection(viewport).is_none()
            || crate::anim::reduced_motion()
        {
            state.start = None;
            state.offset = 0.0;
            return;
        }

        let start = *state.start.get_or_insert(*now);
        let speed = SPEED / crate::anim::slow_motion();
        let travel = overflow / speed;
        let pause = PAUSE.as_secs_f32();
        let phase = now.saturating_duration_since(start).as_secs_f32() % (2.0 * (travel + pause));
        let (offset, delay) = if phase < pause {
            (0.0, Duration::from_secs_f32(pause - phase))
        } else if phase < pause + travel {
            ((phase - pause) * speed, crate::app::FRAME)
        } else if phase < 2.0 * pause + travel {
            (
                overflow,
                Duration::from_secs_f32(2.0 * pause + travel - phase),
            )
        } else {
            ((2.0 * (pause + travel) - phase) * speed, crate::app::FRAME)
        };
        state.offset = offset;
        shell.request_redraw_at(*now + delay);
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let Some(clip) = layout.bounds().intersection(viewport) else {
            return;
        };
        let child = layout.children().next().expect("marquee text");
        let overflow = (child.bounds().width - layout.bounds().width).max(0.0);
        let offset = tree.state.downcast_ref::<State>().offset.min(overflow);
        renderer.with_layer(clip, |renderer| {
            renderer.with_translation(Vector::new(-offset, 0.0), |renderer| {
                self.content.as_widget().draw(
                    &tree.children[0],
                    renderer,
                    theme,
                    style,
                    child,
                    cursor,
                    &child.bounds(),
                );
            });
        });
    }
}
