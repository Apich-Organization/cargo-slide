//! Structured Typst AST & Document Engine powered by official `typst-syntax`.

pub mod ast_engine;
pub mod background;
pub mod block_mutations;
pub mod deck_theme;
pub mod layout_ops;
pub mod typst_utils;

pub use ast_engine::TypstDocumentEngine;
pub use ast_engine::WysiwygBlock;
pub use ast_engine::WysiwygSlide;
