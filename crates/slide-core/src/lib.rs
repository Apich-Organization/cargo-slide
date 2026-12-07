//! # `slide-core`
//!
//! Core data models, Typst compiler bridge, SVG parser, chart & SQL processing,
//! animation traits, and structured logging for `cargo-slide`.
//!
//! ## Modules
//! - [`model`]: Presentation models (`Slide`, `SlideDeck`, `Hotspot`, `StepFragment`).
//! - [`compiler`]: Typst CLI invocation, slide overflow detection, and PDF compilation.
//! - [`svg`]: SVG DOM parsing, link hotspot extraction, and vector normalization.
//! - [`chart`]: CSV/JSON/SQLite data querying, in-memory SQL execution, and chart models.
//! - [`animation`]: `SlideAnimation` and `ComponentAnimation` traits and easing functions.
//! - [`logger`]: Human-readable and structured JSON event logging.
//! - [`error`]: Unified error types and result aliases.

#![warn(
    dead_code,
    warnings,
    unsafe_code,
    clippy::dbg_macro,
    clippy::todo,
    clippy::unnecessary_safety_comment
)]
#![allow(
    clippy::inline_always,
    unused_doc_comments,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::empty_line_after_doc_comments,
    clippy::pedantic,
    clippy::nursery
)]

pub mod animation;
pub mod chart;
pub mod compiler;
pub mod error;
pub mod export;
pub mod font;
pub mod logger;
pub mod model;
pub mod modules;
pub mod pacing;
pub mod package;
pub mod security;
pub mod svg;
pub mod watcher;
