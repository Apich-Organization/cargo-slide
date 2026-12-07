//! Flagship Typora-style Live Preview canvas with true Typst layout and 2D composition.

use crate::app::Message;
use crate::ui::wysiwyg::slide_canvas::CanvasViewProps;
use crate::ui::wysiwyg::slide_canvas::view_slide_canvas_props;
use iced::Element;

/// Render the Live Preview mode using `CanvasViewProps`
#[must_use]
pub fn view_live_preview<'a>(props: CanvasViewProps<'a>) -> Element<'a, Message> {
    view_slide_canvas_props(props)
}
