//! The main panel's scrollbar.
//!
//! A page's own `scrollable` (tagged [`PAGE_SCROLL`]) hides iced's rail; this wrapper sits around
//! the whole panel and draws a thin thumb for it along the panel's full height, so the bar runs
//! past a sticky header up to the top, and stays clear of the panel's rounded corners. It grows
//! while hovered or dragged, and dragging it or clicking its track scrolls the page.

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad};
use iced::advanced::widget::operation::scrollable::Scrollable;
use iced::advanced::widget::{tree, Id, Operation, Tree, Widget};
use iced::advanced::{overlay, Clipboard, Renderer as _, Shell};
use iced::widget::scrollable::AbsoluteOffset;
use iced::{border, mouse, Color, Element, Event, Length, Rectangle, Size, Theme, Vector};

use crate::theme::controls::Scrollbar;

/// The id a page's main vertical scrollable carries so the bar can find it.
pub const PAGE_SCROLL: &str = "page-scroll";

/// Gap between the thumb and the panel's right edge.
const MARGIN: f32 = 8.0;
/// Gap above and below the track: enough that the thumb clears the panel's 28 px corners.
const INSET: f32 = 24.0;
const THIN: f32 = 4.0;
const WIDE: f32 = 8.0;
/// Width of the strip along the right edge that reacts to the pointer.
const HIT: f32 = 16.0;
const MIN_THUMB: f32 = 36.0;

pub struct PageBar<'a, Message> {
    content: Element<'a, Message>,
    color: Color,
    look: Scrollbar,
}

pub fn page_bar<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    color: Color,
    look: Scrollbar,
) -> Element<'a, Message> {
    Element::new(PageBar {
        content: content.into(),
        color,
        look,
    })
}

#[derive(Default)]
struct State {
    hovered: bool,
    /// While dragging: where in the thumb it was grabbed.
    grab: Option<f32>,
    /// The thumb's top and height as last measured, since `draw` can't run an operation.
    thumb: Option<(f32, f32)>,
}

#[derive(Clone, Copy)]
struct Probe {
    viewport: Rectangle,
    content: Rectangle,
    offset: f32,
}

struct Op {
    found: Option<Probe>,
    set: Option<f32>,
}

impl Operation for Op {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        if self.found.is_none() {
            operate(self);
        }
    }

    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        content: Rectangle,
        translation: Vector,
        state: &mut dyn Scrollable,
    ) {
        if self.found.is_some() || id != Some(&Id::new(PAGE_SCROLL)) {
            return;
        }
        self.found = Some(Probe {
            viewport: bounds,
            content,
            offset: translation.y,
        });
        if let Some(y) = self.set {
            state.scroll_to(AbsoluteOffset {
                x: None,
                y: Some(y),
            });
        }
    }
}

/// Where the track and thumb sit for a page, if it scrolls at all.
struct Geometry {
    track: Rectangle,
    thumb_y: f32,
    thumb_h: f32,
    max_offset: f32,
}

impl Geometry {
    fn new(bounds: Rectangle, probe: Probe) -> Option<Self> {
        let max_offset = probe.content.height - probe.viewport.height;
        if max_offset <= 0.5 {
            return None;
        }
        let track = Rectangle {
            x: bounds.x + bounds.width - HIT,
            y: bounds.y + INSET,
            width: HIT,
            height: (bounds.height - 2.0 * INSET).max(0.0),
        };
        let ratio = probe.viewport.height / probe.content.height;
        let thumb_h = (track.height * ratio).clamp(MIN_THUMB.min(track.height), track.height);
        let frac = (probe.offset / max_offset).clamp(0.0, 1.0);
        Some(Self {
            thumb_y: track.y + frac * (track.height - thumb_h),
            track,
            thumb_h,
            max_offset,
        })
    }

    /// The page offset that puts the thumb's top at `y`.
    fn offset_at(&self, y: f32) -> f32 {
        let room = (self.track.height - self.thumb_h).max(1.0);
        ((y - self.track.y) / room).clamp(0.0, 1.0) * self.max_offset
    }
}

impl<Message> PageBar<'_, Message> {
    fn probe(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        set: Option<f32>,
    ) -> Option<Probe> {
        let mut op = Op { found: None, set };
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, &mut op);
        op.found
    }

    fn geometry(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
    ) -> Option<Geometry> {
        let probe = self.probe(tree, layout, renderer, None)?;
        Geometry::new(layout.bounds(), probe)
    }
}

impl<Message> Widget<Message, Theme, iced::Renderer> for PageBar<'_, Message> {
    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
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
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
        let state = tree.state.downcast_ref::<State>();
        let Some(thumb) = state.thumb else {
            return;
        };
        let active = state.hovered || state.grab.is_some();
        // A theme's width is for the grabbed thumb's neighbourhood: 10 is the default.
        let zoom = self.look.width.map_or(1.0, |w| w.clamp(0.0, 24.0) / 10.0);
        let width = zoom * if active { WIDE } else { THIN };
        let alpha = if state.grab.is_some() {
            0.5
        } else if state.hovered {
            0.34
        } else {
            0.2
        };
        let bounds = layout.bounds();
        let rect = Rectangle {
            x: bounds.x + bounds.width - MARGIN - width,
            y: thumb.0,
            width,
            height: thumb.1,
        };
        renderer.with_layer(bounds, |r| {
            r.fill_quad(
                Quad {
                    bounds: rect,
                    border: border::rounded(self.look.radius.unwrap_or(width / 2.0)),
                    ..Quad::default()
                },
                self.look.color.unwrap_or(Color {
                    a: self.color.a * alpha,
                    ..self.color
                }),
            );
        });
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let dragging = tree.state.downcast_ref::<State>().grab.is_some();
        let pointer = matches!(
            event,
            Event::Mouse(mouse::Event::CursorMoved { .. })
                | Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
        );
        // A drag owns the pointer until it's let go.
        if !(dragging && pointer) {
            self.content.as_widget_mut().update(
                &mut tree.children[0],
                event,
                layout,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
        }

        let geometry = self.geometry(tree, layout, renderer);
        let thumb = geometry.as_ref().map(|g| (g.thumb_y, g.thumb_h));
        let state = tree.state.downcast_mut::<State>();
        let mut redraw = state.thumb != thumb;
        state.thumb = thumb;
        let Some(g) = geometry else {
            state.hovered = false;
            state.grab = None;
            if redraw {
                shell.request_redraw();
            }
            return;
        };
        let over = cursor.position().filter(|p| g.track.contains(*p));

        match event {
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                if let Some(grab) = state.grab {
                    let _ =
                        self.probe(tree, layout, renderer, Some(g.offset_at(position.y - grab)));
                    shell.capture_event();
                    redraw = true;
                } else if state.hovered != over.is_some() {
                    state.hovered = over.is_some();
                    redraw = true;
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
                if !shell.is_event_captured() =>
            {
                if let Some(p) = over {
                    let on_thumb = p.y >= g.thumb_y && p.y <= g.thumb_y + g.thumb_h;
                    state.grab = Some(if on_thumb {
                        p.y - g.thumb_y
                    } else {
                        g.thumb_h / 2.0
                    });
                    if !on_thumb {
                        // Clicking the track jumps the thumb's middle there.
                        let y = g.offset_at(p.y - g.thumb_h / 2.0);
                        let _ = self.probe(tree, layout, renderer, Some(y));
                    }
                    shell.capture_event();
                    redraw = true;
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if dragging => {
                state.grab = None;
                state.hovered = over.is_some();
                redraw = true;
            }
            Event::Mouse(mouse::Event::CursorLeft) if state.hovered => {
                state.hovered = false;
                redraw = true;
            }
            _ => {}
        }
        if redraw {
            shell.request_redraw();
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        let state = tree.state.downcast_ref::<State>();
        if state.grab.is_some() || state.hovered {
            return mouse::Interaction::Idle;
        }
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, iced::Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}
