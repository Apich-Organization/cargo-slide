//! Typora-style WYSIWYG Live Preview widgets and parsers.

pub mod block_renderers;
pub mod block_view;
pub mod complex_modal;
pub mod rich_text;
pub mod slide_canvas;
pub mod transition_modal;
pub mod vector_stage;

pub use block_view::FormatAction;
pub use block_view::InsertBlockKind;
pub use block_view::block_kind_label;
pub use block_view::render_block_content;
pub use complex_modal::ComplexElementModal;
pub use complex_modal::ComplexModalState;
pub use rich_text::CalloutSegment;
pub use rich_text::parse_callout_segments;
pub use rich_text::render_callout_body;
pub use rich_text::render_rich_text;
