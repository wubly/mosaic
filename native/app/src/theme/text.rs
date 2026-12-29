//! iced's `text`, with the theme's size and weight. Views import this one; `.size()` calls go
//! through `sizes::px`.

pub use iced::widget::text::{self};

use iced::widget::text::IntoFragment;

pub fn text<'a>(content: impl IntoFragment<'a>) -> iced::widget::Text<'a> {
    iced::widget::text(content)
        .size(super::sizes::px(16.0))
        .font(super::sizes::body())
}
