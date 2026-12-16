//! Binary launcher for Slide Editor (`slide-editor`) built on GPUI v0.3.

#![allow(
    missing_docs,
    clippy::pedantic,
    clippy::nursery,
    clippy::single_call_fn,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]

use clap::Parser;
use slide_editor::ui::gpui_editor::open_editor_window;
use slide_editor::ui::theme::AppTheme;
use slide_editor::ui::theme::sync_component_theme;
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(
    name = "slide-editor",
    bin_name = "slide-editor",
    version,
    about = "Typora-style WYSIWYG live-preview desktop editor for Typst presentations and documents"
)]
struct Args {
    /// Path to .typ or .slide presentation file to edit
    file: Option<PathBuf>,

    /// Start directly in dark mode
    #[arg(long)]
    dark: bool,
}

fn main() {
    let args = Args::parse();
    let initial_file = args.file.map(|p| {
        if p.is_absolute() {
            p
        } else if let Ok(can) = p.canonicalize() {
            can
        } else if let Ok(cwd) = std::env::current_dir() {
            cwd.join(p)
        } else {
            p
        }
    });
    let dark_mode = args.dark;

    gpui_platform::application()
        .with_assets(gpui_kit_assets::AllAssets)
        .with_quit_mode(gpui::QuitMode::LastWindowClosed)
        .run(move |cx: &mut gpui::App| {
            gpui_component::init(cx);
            sync_component_theme(
                if dark_mode {
                    AppTheme::Dark
                } else {
                    AppTheme::Light
                },
                cx,
            );
            open_editor_window(cx, initial_file.clone(), dark_mode);
            cx.activate(true);
        });
}
