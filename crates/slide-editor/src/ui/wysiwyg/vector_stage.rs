//! Vector stage geometry helpers for the GPUI Live Preview workspace.

/// Normalized hotspot rectangle used by the interactive vector stage overlay.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StageHotspot {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub block_index: usize,
}

/// Compute a hotspot rectangle from a slide-space bounding box.
#[must_use]
pub fn hotspot_from_bounds(
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    slide_width: f32,
    slide_height: f32,
    block_index: usize,
) -> StageHotspot {
    let sw = slide_width.max(1.0);
    let sh = slide_height.max(1.0);
    StageHotspot {
        x: (x / sw).clamp(0.0, 1.0),
        y: (y / sh).clamp(0.0, 1.0),
        width: (width / sw).clamp(0.0, 1.0),
        height: (height / sh).clamp(0.0, 1.0),
        block_index,
    }
}
