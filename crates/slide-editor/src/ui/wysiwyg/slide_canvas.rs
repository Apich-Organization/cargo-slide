//! Canvas layout metadata for the GPUI Live Preview workspace.
//!
//! The actual GPUI rendering lives in `ui::gpui_editor`; this module keeps the
//! small geometry helpers shared by the stage and inspector.

/// Aspect ratio of the 16:9 presentation viewport.
pub const SLIDE_ASPECT_RATIO: f32 = 16.0 / 9.0;

/// Compute the fitted 16:9 slide preview width for an available content width.
#[must_use]
pub fn fitted_slide_width(
    available_width: f32,
    zoom_percent: u32,
) -> f32 {
    let zoom = (zoom_percent as f32 / 100.0).clamp(0.5, 2.0);
    (available_width * 0.92).clamp(320.0, 1080.0) * zoom
}
