use super::*;
/// Draw a smoothly animated highlight rectangle around active/hovered hotspot
pub fn draw_hotspot_highlight(
    buffer: &mut [u32],
    width: usize,
    height: usize,
    screen_rect: Rect,
    color: u32,
    alpha: f32,
) {
    if alpha <= 0.005 {
        return;
    }
    let a = alpha.clamp(0.0, 1.0);

    let x1 = (screen_rect.x as usize).min(width.saturating_sub(1));
    let y1 = (screen_rect.y as usize).min(height.saturating_sub(1));
    let x2 = ((screen_rect.x + screen_rect.width) as usize).min(width.saturating_sub(1));
    let y2 = ((screen_rect.y + screen_rect.height) as usize).min(height.saturating_sub(1));

    if x2 <= x1 || y2 <= y1 {
        return;
    }

    let cr = (color >> 16) & 0xFF;
    let cg = (color >> 8) & 0xFF;
    let cb = color & 0xFF;

    #[inline]
    fn blend_px(
        bg: u32,
        r: u32,
        g: u32,
        b: u32,
        alpha: f32,
    ) -> u32 {
        let bg_r = (bg >> 16) & 0xFF;
        let bg_g = (bg >> 8) & 0xFF;
        let bg_b = bg & 0xFF;
        let out_r = ((r as f32 * alpha + bg_r as f32 * (1.0 - alpha)) as u32).min(255);
        let out_g = ((g as f32 * alpha + bg_g as f32 * (1.0 - alpha)) as u32).min(255);
        let out_b = ((b as f32 * alpha + bg_b as f32 * (1.0 - alpha)) as u32).min(255);
        (out_r << 16) | (out_g << 8) | out_b
    }

    // 1. Subtle interior card tint fill (opacity = a * 0.08)
    let fill_alpha = a * 0.08;
    for y in (y1 + 2)..(y2.saturating_sub(1)) {
        let row = y * width;
        for x in (x1 + 2)..(x2.saturating_sub(1)) {
            let idx = row + x;
            buffer[idx] = blend_px(buffer[idx], cr, cg, cb, fill_alpha);
        }
    }

    // 2. 1px soft outer glow fringe (opacity = a * 0.35)
    let glow_alpha = a * 0.35;
    if y1 > 0 {
        let row = (y1 - 1) * width;
        for x in x1..=x2 {
            buffer[row + x] = blend_px(buffer[row + x], cr, cg, cb, glow_alpha);
        }
    }
    if y2 + 1 < height {
        let row = (y2 + 1) * width;
        for x in x1..=x2 {
            buffer[row + x] = blend_px(buffer[row + x], cr, cg, cb, glow_alpha);
        }
    }
    if x1 > 0 {
        for y in y1..=y2 {
            let idx = y * width + (x1 - 1);
            buffer[idx] = blend_px(buffer[idx], cr, cg, cb, glow_alpha);
        }
    }
    if x2 + 1 < width {
        for y in y1..=y2 {
            let idx = y * width + (x2 + 1);
            buffer[idx] = blend_px(buffer[idx], cr, cg, cb, glow_alpha);
        }
    }

    // 3. 2px crisp border (opacity = a * 0.90)
    let border_alpha = a * 0.90;
    for x in x1..=x2 {
        let idx1 = y1 * width + x;
        let idx2 = y2 * width + x;
        buffer[idx1] = blend_px(buffer[idx1], cr, cg, cb, border_alpha);
        buffer[idx2] = blend_px(buffer[idx2], cr, cg, cb, border_alpha);
        if y1 + 1 < height {
            let idx3 = (y1 + 1) * width + x;
            buffer[idx3] = blend_px(buffer[idx3], cr, cg, cb, border_alpha);
        }
        if y2 > 0 {
            let idx4 = (y2 - 1) * width + x;
            buffer[idx4] = blend_px(buffer[idx4], cr, cg, cb, border_alpha);
        }
    }
    for y in y1..=y2 {
        let idx1 = y * width + x1;
        let idx2 = y * width + x2;
        buffer[idx1] = blend_px(buffer[idx1], cr, cg, cb, border_alpha);
        buffer[idx2] = blend_px(buffer[idx2], cr, cg, cb, border_alpha);
        if x1 + 1 < width {
            let idx3 = y * width + (x1 + 1);
            buffer[idx3] = blend_px(buffer[idx3], cr, cg, cb, border_alpha);
        }
        if x2 > 0 {
            let idx4 = y * width + (x2 - 1);
            buffer[idx4] = blend_px(buffer[idx4], cr, cg, cb, border_alpha);
        }
    }
}

/// Draw the simulated glowing laser pointer with active color
pub fn render_laser_pointer(
    buffer: &mut [u32],
    width: usize,
    height: usize,
    cx: usize,
    cy: usize,
    color: u32,
) {
    let radius: isize = 13;
    let r_sq = radius * radius;
    let cx_i = cx as isize;
    let cy_i = cy as isize;

    let cr = (color >> 16) & 0xFF;
    let cg = (color >> 8) & 0xFF;
    let cb = color & 0xFF;

    for dy in -radius..=radius {
        let py = cy_i + dy;
        if py < 0 || py >= height as isize {
            continue;
        }
        let py_u = py as usize;
        let row_offset = py_u * width;

        for dx in -radius..=radius {
            let dist_sq = dx * dx + dy * dy;
            if dist_sq > r_sq {
                continue;
            }
            let px = cx_i + dx;
            if px < 0 || px >= width as isize {
                continue;
            }
            let px_u = px as usize;
            let dist = (dist_sq as f32).sqrt();

            let (lr, lg, lb, alpha) = if dist <= 2.5 {
                (255, 255, 255, 1.0f32) // Glowing brilliant core
            } else if dist <= 5.5 {
                (cr, cg, cb, 0.90f32) // Vibrant colored core
            } else {
                let falloff = (1.0 - (dist - 5.5) / (radius as f32 - 5.5)).max(0.0);
                (cr, cg, cb, falloff * falloff * 0.70) // Smooth outer aura
            };

            let bg = buffer[row_offset + px_u];
            let bg_r = (bg >> 16) & 0xFF;
            let bg_g = (bg >> 8) & 0xFF;
            let bg_b = bg & 0xFF;

            let out_r = ((1.0 - alpha) * bg_r as f32 + alpha * lr as f32).min(255.0) as u32;
            let out_g = ((1.0 - alpha) * bg_g as f32 + alpha * lg as f32).min(255.0) as u32;
            let out_b = ((1.0 - alpha) * bg_b as f32 + alpha * lb as f32).min(255.0) as u32;

            buffer[row_offset + px_u] = (0xFF << 24) | (out_r << 16) | (out_g << 8) | out_b;
        }
    }
}

/// Draw presentation spotlight focusing audience attention around the cursor
pub fn render_spotlight(
    buffer: &mut [u32],
    width: usize,
    height: usize,
    cx: usize,
    cy: usize,
    radius: usize,
) {
    let r_inner = radius as f32;
    let r_outer = r_inner + 28.0;
    let r_inner_sq = r_inner * r_inner;
    let r_outer_sq = r_outer * r_outer;

    const DARK_ALPHA: f32 = 0.68;

    for y in 0..height {
        let dy = (y as f32) - (cy as f32);
        let dy_sq = dy * dy;
        let row = y * width;
        for x in 0..width {
            let dx = (x as f32) - (cx as f32);
            let dist_sq = dx * dx + dy_sq;

            let dim_factor = if dist_sq <= r_inner_sq {
                0.0
            } else if dist_sq >= r_outer_sq {
                DARK_ALPHA
            } else {
                let dist = dist_sq.sqrt();
                let t = (dist - r_inner) / (r_outer - r_inner);
                DARK_ALPHA * t.clamp(0.0, 1.0)
            };

            if dim_factor > 0.005 {
                let idx = row + x;
                if let Some(px) = buffer.get_mut(idx) {
                    let cur = *px;
                    let r = ((cur >> 16) & 0xFF) as f32 * (1.0 - dim_factor);
                    let g = ((cur >> 8) & 0xFF) as f32 * (1.0 - dim_factor);
                    let b = (cur & 0xFF) as f32 * (1.0 - dim_factor);
                    *px = (0xFF << 24) | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32);
                }
            }
        }
    }
}

/// Draw fading laser motion blur / phosphorescent trailing tail
pub fn render_laser_trail(
    buffer: &mut [u32],
    width: usize,
    height: usize,
    trail: &[(usize, usize, f32)], // (x, y, freshness factor 0.0..1.0)
    color: u32,
) {
    if trail.len() < 2 {
        return;
    }

    for window in trail.windows(2) {
        let (x0, y0, f0) = window[0];
        let (x1, y1, f1) = window[1];
        let avg_f = (f0 + f1) * 0.5;
        let radius = (1.5 + avg_f * 3.5).round() as isize;
        let alpha = avg_f * avg_f * 0.75;

        draw_thick_line_alpha(
            buffer,
            width,
            height,
            x0 as isize,
            y0 as isize,
            x1 as isize,
            y1 as isize,
            radius,
            color,
            alpha,
        );
    }
}

/// Draw a continuous thick line segment with alpha blending
fn draw_thick_line_alpha(
    buffer: &mut [u32],
    width: usize,
    height: usize,
    mut x0: isize,
    mut y0: isize,
    x1: isize,
    y1: isize,
    radius: isize,
    color: u32,
    alpha: f32,
) {
    let dx = (x1 - x0).abs();
    let dy = -(y1 - y0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;

    loop {
        draw_disk_alpha(buffer, width, height, x0, y0, radius, color, alpha);
        if x0 == x1 && y0 == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x0 += sx;
        }
        if e2 <= dx {
            err += dx;
            y0 += sy;
        }
    }
}

/// Draw a disk stamp with alpha blending
fn draw_disk_alpha(
    buffer: &mut [u32],
    width: usize,
    height: usize,
    cx: isize,
    cy: isize,
    r: isize,
    color: u32,
    alpha: f32,
) {
    let r_sq = r * r;
    let cr = (color >> 16) & 0xFF;
    let cg = (color >> 8) & 0xFF;
    let cb = color & 0xFF;

    for dy in -r..=r {
        let py = cy + dy;
        if py < 0 || py >= height as isize {
            continue;
        }
        let row_offset = (py as usize) * width;
        for dx in -r..=r {
            if dx * dx + dy * dy <= r_sq {
                let px = cx + dx;
                if px >= 0 && px < width as isize {
                    let idx = row_offset + px as usize;
                    let bg = buffer[idx];
                    let bg_r = (bg >> 16) & 0xFF;
                    let bg_g = (bg >> 8) & 0xFF;
                    let bg_b = bg & 0xFF;

                    let out_r = ((1.0 - alpha) * bg_r as f32 + alpha * cr as f32) as u32;
                    let out_g = ((1.0 - alpha) * bg_g as f32 + alpha * cg as f32) as u32;
                    let out_b = ((1.0 - alpha) * bg_b as f32 + alpha * cb as f32) as u32;

                    buffer[idx] = (0xFF << 24) | (out_r << 16) | (out_g << 8) | out_b;
                }
            }
        }
    }
}

/// Draw a disk / circle stamp for ink strokes
pub(crate) fn draw_disk(
    buffer: &mut [u32],
    width: usize,
    height: usize,
    cx: isize,
    cy: isize,
    r: isize,
    color: u32,
) {
    let r_sq = r * r;
    for dy in -r..=r {
        let py = cy + dy;
        if py < 0 || py >= height as isize {
            continue;
        }
        let row_offset = (py as usize) * width;
        for dx in -r..=r {
            if dx * dx + dy * dy <= r_sq {
                let px = cx + dx;
                if px >= 0 && px < width as isize {
                    buffer[row_offset + px as usize] = color;
                }
            }
        }
    }
}

/// Draw a continuous thick line segment between two points
pub(crate) fn draw_thick_line(
    buffer: &mut [u32],
    width: usize,
    height: usize,
    mut x0: isize,
    mut y0: isize,
    x1: isize,
    y1: isize,
    radius: isize,
    color: u32,
) {
    let dx = (x1 - x0).abs();
    let dy = -(y1 - y0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;

    loop {
        draw_disk(buffer, width, height, x0, y0, radius, color);
        if x0 == x1 && y0 == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x0 += sx;
        }
        if e2 <= dx {
            err += dx;
            y0 += sy;
        }
    }
}

/// Draw a circle outline using midpoint circle algorithm
pub fn draw_circle_outline(
    buffer: &mut [u32],
    width: usize,
    height: usize,
    cx: isize,
    cy: isize,
    radius: isize,
    color: u32,
) {
    if radius <= 0 {
        return;
    }
    let mut x = radius;
    let mut y = 0isize;
    let mut err = 0isize;

    while x >= y {
        let pts = [
            (cx + x, cy + y),
            (cx + y, cy + x),
            (cx - y, cy + x),
            (cx - x, cy + y),
            (cx - x, cy - y),
            (cx - y, cy - x),
            (cx + y, cy - x),
            (cx + x, cy - y),
        ];
        for (px, py) in pts {
            if px >= 0 && px < width as isize && py >= 0 && py < height as isize {
                buffer[py as usize * width + px as usize] = color;
            }
        }
        y += 1;
        err += 1 + 2 * y;
        if 2 * (err - x) + 1 > 0 {
            x -= 1;
            err += 1 - 2 * x;
        }
    }
}

/// Draw an arrow head at (x1, y1) pointing away from (x0, y0)
#[allow(clippy::similar_names)]
fn draw_arrow_head(
    buffer: &mut [u32],
    width: usize,
    height: usize,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    head_len: f32,
    color: u32,
) {
    let dx = x1 - x0;
    let dy = y1 - y0;
    let dist = (dx * dx + dy * dy).sqrt();
    if dist < 1.0 {
        return;
    }
    let angle = dy.atan2(dx);
    let wing_angle = 2.5f32; // ~143 degrees back
    let left_x = x1 + head_len * (angle + wing_angle).cos();
    let left_y = y1 + head_len * (angle + wing_angle).sin();
    let right_x = x1 + head_len * (angle - wing_angle).cos();
    let right_y = y1 + head_len * (angle - wing_angle).sin();

    let r = 2isize;
    draw_thick_line(
        buffer,
        width,
        height,
        x1 as isize,
        y1 as isize,
        left_x as isize,
        left_y as isize,
        r,
        color,
    );
    draw_thick_line(
        buffer,
        width,
        height,
        x1 as isize,
        y1 as isize,
        right_x as isize,
        right_y as isize,
        r,
        color,
    );
}

/// Render whiteboard pen strokes onto the screen
pub fn render_ink_strokes(
    buffer: &mut [u32],
    width: usize,
    height: usize,
    strokes: &[InkStroke],
) {
    for stroke in strokes {
        let r = (stroke.width / 2).max(1) as isize;
        if stroke.points.is_empty() {
            continue;
        }

        match stroke.brush_type {
            | BrushType::Pen => {
                if stroke.points.len() == 1 {
                    let (x, y) = stroke.points[0];
                    draw_disk(
                        buffer,
                        width,
                        height,
                        x as isize,
                        y as isize,
                        r,
                        stroke.color,
                    );
                } else {
                    for window in stroke.points.windows(2) {
                        draw_thick_line(
                            buffer,
                            width,
                            height,
                            window[0].0 as isize,
                            window[0].1 as isize,
                            window[1].0 as isize,
                            window[1].1 as isize,
                            r,
                            stroke.color,
                        );
                    }
                }
            },
            | BrushType::Highlighter => {
                let hl_r = (r * 3).max(6);
                if stroke.points.len() == 1 {
                    let (x, y) = stroke.points[0];
                    draw_disk_alpha(
                        buffer,
                        width,
                        height,
                        x as isize,
                        y as isize,
                        hl_r,
                        stroke.color,
                        0.38,
                    );
                } else {
                    for window in stroke.points.windows(2) {
                        draw_thick_line_alpha(
                            buffer,
                            width,
                            height,
                            window[0].0 as isize,
                            window[0].1 as isize,
                            window[1].0 as isize,
                            window[1].1 as isize,
                            hl_r,
                            stroke.color,
                            0.38,
                        );
                    }
                }
            },
            | BrushType::Neon => {
                let halo_r = (r * 3).max(6);
                if stroke.points.len() == 1 {
                    let (x, y) = stroke.points[0];
                    draw_disk_alpha(
                        buffer,
                        width,
                        height,
                        x as isize,
                        y as isize,
                        halo_r,
                        stroke.color,
                        0.32,
                    );
                    draw_disk(
                        buffer,
                        width,
                        height,
                        x as isize,
                        y as isize,
                        r.max(2),
                        0xFFFFFFFF,
                    );
                } else {
                    // 1. Soft luminous outer glow
                    for window in stroke.points.windows(2) {
                        draw_thick_line_alpha(
                            buffer,
                            width,
                            height,
                            window[0].0 as isize,
                            window[0].1 as isize,
                            window[1].0 as isize,
                            window[1].1 as isize,
                            halo_r,
                            stroke.color,
                            0.32,
                        );
                    }
                    // 2. Colored body line
                    for window in stroke.points.windows(2) {
                        draw_thick_line(
                            buffer,
                            width,
                            height,
                            window[0].0 as isize,
                            window[0].1 as isize,
                            window[1].0 as isize,
                            window[1].1 as isize,
                            r,
                            stroke.color,
                        );
                    }
                    // 3. Crisp white core line
                    for window in stroke.points.windows(2) {
                        draw_thick_line(
                            buffer,
                            width,
                            height,
                            window[0].0 as isize,
                            window[0].1 as isize,
                            window[1].0 as isize,
                            window[1].1 as isize,
                            (r / 2).max(1),
                            0xFFFFFFFF,
                        );
                    }
                }
            },
            | BrushType::Arrow => {
                if stroke.points.len() == 1 {
                    let (x, y) = stroke.points[0];
                    draw_disk(
                        buffer,
                        width,
                        height,
                        x as isize,
                        y as isize,
                        r,
                        stroke.color,
                    );
                } else {
                    for window in stroke.points.windows(2) {
                        draw_thick_line(
                            buffer,
                            width,
                            height,
                            window[0].0 as isize,
                            window[0].1 as isize,
                            window[1].0 as isize,
                            window[1].1 as isize,
                            r,
                            stroke.color,
                        );
                    }
                    let len = stroke.points.len();
                    let (x0, y0) = stroke.points[len.saturating_sub(4)];
                    let (x1, y1) = stroke.points[len - 1];
                    draw_arrow_head(
                        buffer,
                        width,
                        height,
                        x0 as f32,
                        y0 as f32,
                        x1 as f32,
                        y1 as f32,
                        (r * 4).max(12) as f32,
                        stroke.color,
                    );
                }
            },
        }
    }
}

/// Calculate dock bounds and individual button bounds
pub fn get_dock_rects(
    screen_w: usize,
    screen_h: usize,
    is_fullscreen: bool,
    theme: HudTheme,
) -> (Rect, Vec<(DockAction, Rect, &'static str)>) {
    let dock_w = 750.0f32.min((screen_w as f32 - 40.0).max(400.0));
    let dock_h = 36.0f32;
    let dock_x = ((screen_w as f32) - dock_w) / 2.0;
    let dock_y = (screen_h as f32) - 48.0;

    let dock_rect = Rect::new(dock_x, dock_y, dock_w, dock_h);

    let full_label = if is_fullscreen {
        "WIN"
    } else {
        "FULL"
    };

    let items_def = [
        (DockAction::Prev, "<"),
        (DockAction::Next, ">"),
        (DockAction::ModeNormal, "PTR"),
        (DockAction::ModeLaser, "LSR"),
        (DockAction::ModePen, "PEN"),
        (DockAction::ModeEraser, "ERA"),
        (DockAction::ModeSpotlight, "SPOT"),
        (DockAction::TogglePalette, "COL"),
        (DockAction::ClearInk, "CLR"),
        (DockAction::ToggleMute, "VOL"),
        (DockAction::ToggleTimer, "TIM"),
        (DockAction::ToggleGrid, "GRD"),
        (DockAction::ToggleNotes, "NOT"),
        (DockAction::ToggleBlank, "BLK"),
        (DockAction::ToggleTheme, theme.label()),
        (DockAction::ToggleFullscreen, full_label),
        (DockAction::ToggleHelp, "?"),
    ];

    let pad_x = 8.0f32;
    let pad_y = 5.0f32;
    let gap = 4.0f32;
    let total_gaps = (items_def.len() - 1) as f32 * gap;
    let btn_w = (dock_w - pad_x * 2.0 - total_gaps) / (items_def.len() as f32);
    let btn_h = dock_h - pad_y * 2.0;

    let mut item_rects = Vec::new();
    let mut cur_x = dock_x + pad_x;

    for (action, label) in items_def {
        let btn_rect = Rect::new(cur_x, dock_y + pad_y, btn_w, btn_h);
        item_rects.push((action, btn_rect, label));
        cur_x += btn_w + gap;
    }

    (dock_rect, item_rects)
}

/// Check if a mouse coordinate hits any dock action
pub fn hit_test_dock(
    screen_w: usize,
    screen_h: usize,
    is_fullscreen: bool,
    theme: HudTheme,
    mx: f32,
    my: f32,
) -> Option<DockAction> {
    let (dock_rect, items) = get_dock_rects(screen_w, screen_h, is_fullscreen, theme);
    if !dock_rect.contains(mx, my) {
        return None;
    }
    for (action, rect, _) in items {
        if rect.contains(mx, my) {
            return Some(action);
        }
    }
    None
}

/// Draw the floating interactive dock
pub fn render_dock(
    buffer: &mut [u32],
    width: usize,
    height: usize,
    mode: PresenterMode,
    is_muted: bool,
    volume: u32,
    hovered: Option<DockAction>,
    mouse_near: bool,
    is_fullscreen: bool,
    active_color: u32,
    palette_open: bool,
    theme: HudTheme,
    timer_active: bool,
    grid_active: bool,
    notes_active: bool,
    blank_active: bool,
) {
    let (dock_rect, items) = get_dock_rects(width, height, is_fullscreen, theme);

    let alpha = if mouse_near {
        0.95f32
    } else {
        0.50f32
    };

    let start_x = dock_rect.x as usize;
    let start_y = dock_rect.y as usize;
    let end_x = ((dock_rect.x + dock_rect.width) as usize).min(width.saturating_sub(1));
    let end_y = ((dock_rect.y + dock_rect.height) as usize).min(height.saturating_sub(1));

    let (bg_r, bg_g, bg_b) = if theme.is_light() {
        (0xf4, 0xf6, 0xf8)
    } else {
        (0x16, 0x1b, 0x22)
    };

    // Draw dock background
    for y in start_y..=end_y {
        let row_offset = y * width;
        for x in start_x..=end_x {
            let bg = buffer[row_offset + x];
            let r = (((bg >> 16) & 0xFF) as f32 * (1.0 - alpha) + bg_r as f32 * alpha) as u32;
            let g = (((bg >> 8) & 0xFF) as f32 * (1.0 - alpha) + bg_g as f32 * alpha) as u32;
            let b = ((bg & 0xFF) as f32 * (1.0 - alpha) + bg_b as f32 * alpha) as u32;
            buffer[row_offset + x] = (0xFF << 24) | (r << 16) | (g << 8) | b;
        }
    }

    // Dock outline border
    let border_color = if theme.is_light() {
        if mouse_near {
            0xFF0969da
        } else {
            0xFFd0d7de
        }
    } else {
        if mouse_near {
            0xFF388bfd
        } else {
            0xFF30363d
        }
    };
    for x in start_x..=end_x {
        buffer[start_y * width + x] = border_color;
        buffer[end_y * width + x] = border_color;
    }
    for y in start_y..=end_y {
        buffer[y * width + start_x] = border_color;
        buffer[y * width + end_x] = border_color;
    }

    // Render each dock button
    for (action, rect, default_label) in items {
        let is_active = match action {
            | DockAction::ModeNormal => mode == PresenterMode::Normal,
            | DockAction::ModeLaser => mode == PresenterMode::Laser,
            | DockAction::ModePen => mode == PresenterMode::Pen,
            | DockAction::ModeEraser => mode == PresenterMode::Eraser,
            | DockAction::ModeSpotlight => mode == PresenterMode::Spotlight,
            | DockAction::TogglePalette => palette_open,
            | DockAction::ToggleTheme => theme.is_light(),
            | DockAction::ToggleTimer => timer_active,
            | DockAction::ToggleGrid => grid_active,
            | DockAction::ToggleNotes => notes_active,
            | DockAction::ToggleBlank => blank_active,
            | _ => false,
        };
        let is_hovered = hovered == Some(action);

        let bx1 = rect.x as usize;
        let by1 = rect.y as usize;
        let bx2 = ((rect.x + rect.width) as usize).min(width.saturating_sub(1));
        let by2 = ((rect.y + rect.height) as usize).min(height.saturating_sub(1));

        // Background color for button
        if is_active {
            let active_bg = if theme.is_light() {
                0xFF0969da
            } else {
                0xFF1f6feb
            };
            for y in by1..=by2 {
                let row = y * width;
                for x in bx1..=bx2 {
                    buffer[row + x] = active_bg;
                }
            }
        } else if is_hovered {
            let hover_bg = if theme.is_light() {
                0xFFe2e8f0
            } else {
                0xFF30363d
            };
            for y in by1..=by2 {
                let row = y * width;
                for x in bx1..=bx2 {
                    buffer[row + x] = hover_bg;
                }
            }
        }

        // Custom label / badge for volume
        let label_owned;
        let label = if action == DockAction::ToggleMute {
            if is_muted {
                "MUT"
            } else {
                label_owned = format!("{}%", volume.min(100));
                &label_owned
            }
        } else {
            default_label
        };

        let text_color = if is_active {
            0xFFffffff
        } else if action == DockAction::TogglePalette {
            active_color
        } else if is_hovered {
            if theme.is_light() {
                0xFF0969da
            } else {
                0xFF58a6ff
            }
        } else if action == DockAction::ToggleMute && is_muted {
            if theme.is_light() {
                0xFFcf222e
            } else {
                0xFFf85149
            }
        } else {
            if theme.is_light() {
                0xFF1f2328
            } else {
                0xFFc9d1d9
            }
        };

        draw_text_centered(buffer, width, height, rect, label, text_color);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaletteAction {
    Color(usize),
    Brush(BrushType),
    Width(usize),
    Undo,
}

#[derive(Debug, Clone)]
pub struct PaletteLayout {
    pub popup_rect: Rect,
    pub color_chips: Vec<(usize, Rect)>,
    pub brush_chips: Vec<(BrushType, Rect)>,
    pub width_chips: Vec<(usize, Rect)>,
    pub undo_btn: Rect,
}

/// Calculate bounds for the floating color palette and brush controls popup
#[must_use]
pub fn get_palette_layout(
    screen_w: usize,
    screen_h: usize,
    is_fullscreen: bool,
    theme: HudTheme,
) -> PaletteLayout {
    let (_, dock_items) = get_dock_rects(screen_w, screen_h, is_fullscreen, theme);
    let col_btn = dock_items
        .iter()
        .find(|(a, _, _)| *a == DockAction::TogglePalette)
        .map(|(_, r, _)| *r)
        .unwrap_or(Rect::new(
            screen_w as f32 / 2.0,
            screen_h as f32 - 48.0,
            36.0,
            26.0,
        ));

    let vol_btn_x = dock_items
        .iter()
        .find(|(a, _, _)| *a == DockAction::ToggleMute)
        .map(|(_, r, _)| r.x)
        .unwrap_or(col_btn.x + 120.0);

    let popup_w = 264.0f32;
    let popup_h = 104.0f32;
    let max_x = vol_btn_x - 8.0 - popup_w;
    let desired_x = col_btn.x + col_btn.width / 2.0 - popup_w / 2.0;
    let popup_x = desired_x.clamp(10.0, max_x.max(10.0));
    let popup_y = col_btn.y - popup_h - 8.0;
    let popup_rect = Rect::new(popup_x, popup_y, popup_w, popup_h);

    let pad_x = 8.0f32;
    let mut color_chips = Vec::new();
    let row1_y = popup_y + 8.0;
    let row2_y = popup_y + 27.0;
    let chip_w = 28.0f32;
    let chip_gap = (popup_w - pad_x * 2.0 - 7.0 * chip_w) / 6.0;

    for i in 0..7 {
        let x = popup_x + pad_x + (i as f32) * (chip_w + chip_gap);
        color_chips.push((i, Rect::new(x, row1_y, chip_w, 16.0)));
    }
    for i in 0..7 {
        let x = popup_x + pad_x + (i as f32) * (chip_w + chip_gap);
        color_chips.push((i + 7, Rect::new(x, row2_y, chip_w, 16.0)));
    }

    let mut brush_chips = Vec::new();
    let row3_y = popup_y + 49.0;
    let b_types = [
        BrushType::Pen,
        BrushType::Highlighter,
        BrushType::Neon,
        BrushType::Arrow,
    ];
    let b_w = (popup_w - pad_x * 2.0 - 3.0 * 6.0) / 4.0;
    for (i, b) in b_types.into_iter().enumerate() {
        let x = popup_x + pad_x + (i as f32) * (b_w + 6.0);
        brush_chips.push((b, Rect::new(x, row3_y, b_w, 22.0)));
    }

    let mut width_chips = Vec::new();
    let row4_y = popup_y + 75.0;
    let w_sizes = [2usize, 4, 8, 14];
    let total_w_items = 5.0f32;
    let w_btn_w = (popup_w - pad_x * 2.0 - 4.0 * 5.0) / total_w_items;
    for (i, &w) in w_sizes.iter().enumerate() {
        let x = popup_x + pad_x + (i as f32) * (w_btn_w + 5.0);
        width_chips.push((w, Rect::new(x, row4_y, w_btn_w, 20.0)));
    }
    let undo_x = popup_x + pad_x + 4.0 * (w_btn_w + 5.0);
    let undo_btn = Rect::new(undo_x, row4_y, w_btn_w, 20.0);

    PaletteLayout {
        popup_rect,
        color_chips,
        brush_chips,
        width_chips,
        undo_btn,
    }
}

/// Check if mouse clicked on any palette or brush control
#[must_use]
pub fn hit_test_palette(
    screen_w: usize,
    screen_h: usize,
    is_fullscreen: bool,
    theme: HudTheme,
    mx: f32,
    my: f32,
) -> Option<PaletteAction> {
    let layout = get_palette_layout(screen_w, screen_h, is_fullscreen, theme);
    if !layout.popup_rect.contains(mx, my) {
        return None;
    }
    for (idx, rect) in layout.color_chips {
        if rect.contains(mx, my) {
            return Some(PaletteAction::Color(idx));
        }
    }
    for (b, rect) in layout.brush_chips {
        if rect.contains(mx, my) {
            return Some(PaletteAction::Brush(b));
        }
    }
    for (w, rect) in layout.width_chips {
        if rect.contains(mx, my) {
            return Some(PaletteAction::Width(w));
        }
    }
    if layout.undo_btn.contains(mx, my) {
        return Some(PaletteAction::Undo);
    }
    None
}

fn draw_filled_rect_border(
    buffer: &mut [u32],
    width: usize,
    height: usize,
    rect: Rect,
    fill_color: u32,
    border_color: u32,
) {
    let x1 = (rect.x as usize).min(width.saturating_sub(1));
    let y1 = (rect.y as usize).min(height.saturating_sub(1));
    let x2 = ((rect.x + rect.width) as usize).min(width.saturating_sub(1));
    let y2 = ((rect.y + rect.height) as usize).min(height.saturating_sub(1));
    for y in y1..=y2 {
        let row = y * width;
        for x in x1..=x2 {
            if x == x1 || x == x2 || y == y1 || y == y2 {
                buffer[row + x] = border_color;
            } else {
                buffer[row + x] = fill_color;
            }
        }
    }
}

/// Render the elegant floating color palette and brush toolbox popup
pub fn render_palette_popup(
    buffer: &mut [u32],
    width: usize,
    height: usize,
    is_fullscreen: bool,
    active_color_idx: usize,
    active_brush: BrushType,
    active_width: usize,
    hovered_action: Option<PaletteAction>,
    theme: HudTheme,
) {
    let layout = get_palette_layout(width, height, is_fullscreen, theme);

    let x1 = layout.popup_rect.x as usize;
    let y1 = layout.popup_rect.y as usize;
    let x2 =
        ((layout.popup_rect.x + layout.popup_rect.width) as usize).min(width.saturating_sub(1));
    let y2 =
        ((layout.popup_rect.y + layout.popup_rect.height) as usize).min(height.saturating_sub(1));

    let (bg_color, border_color) = if theme.is_light() {
        (0xF8f4f6f8, 0xFF0969da)
    } else {
        (0xF2161b22, 0xFF58a6ff)
    };

    // Glassmorphic background
    for y in y1..=y2 {
        let row = y * width;
        for x in x1..=x2 {
            buffer[row + x] = bg_color;
        }
    }

    // Border
    for x in x1..=x2 {
        buffer[y1 * width + x] = border_color;
        buffer[y2 * width + x] = border_color;
    }
    for y in y1..=y2 {
        buffer[y * width + x1] = border_color;
        buffer[y * width + x2] = border_color;
    }

    // Row 1 & 2: Draw color chips
    for (i, rect) in layout.color_chips {
        let cx = (rect.x + rect.width / 2.0) as isize;
        let cy = (rect.y + rect.height / 2.0) as isize;
        let color = PALETTE_COLORS[i].1;

        let is_hovered = hovered_action == Some(PaletteAction::Color(i));
        let r: isize = if is_hovered { 7 } else { 6 };
        draw_disk(buffer, width, height, cx, cy, r, color);

        if i == active_color_idx {
            let ring_col = if theme.is_light() {
                0xFF0969da
            } else {
                0xFFFFFFFF
            };
            draw_circle_ring(buffer, width, height, cx, cy, 9, ring_col);
            draw_circle_ring(buffer, width, height, cx, cy, 10, color);
        }
    }

    // Row 3: Draw brush type chips
    for (b, rect) in layout.brush_chips {
        let is_active = b == active_brush;
        let is_hovered = hovered_action == Some(PaletteAction::Brush(b));
        let fill = if is_active {
            if theme.is_light() {
                0xFF0969da
            } else {
                0xFF1f6feb
            }
        } else if is_hovered {
            if theme.is_light() {
                0xFFe2e8f0
            } else {
                0xFF30363d
            }
        } else {
            if theme.is_light() {
                0xFFf1f5f9
            } else {
                0xFF21262d
            }
        };
        let border = if is_active {
            if theme.is_light() {
                0xFF0969da
            } else {
                0xFF58a6ff
            }
        } else if is_hovered {
            if theme.is_light() {
                0xFF0969da
            } else {
                0xFF8b949e
            }
        } else {
            if theme.is_light() {
                0xFFd0d7de
            } else {
                0xFF30363d
            }
        };
        let text_color = if is_active {
            0xFFffffff
        } else if is_hovered {
            if theme.is_light() {
                0xFF0969da
            } else {
                0xFF58a6ff
            }
        } else {
            if theme.is_light() {
                0xFF1f2328
            } else {
                0xFFc9d1d9
            }
        };
        draw_filled_rect_border(buffer, width, height, rect, fill, border);
        draw_text_centered(buffer, width, height, rect, b.name(), text_color);
    }

    // Row 4: Draw width chips
    for (w, rect) in layout.width_chips {
        let is_active = w == active_width;
        let is_hovered = hovered_action == Some(PaletteAction::Width(w));
        let fill = if is_active {
            if theme.is_light() {
                0xFF0969da
            } else {
                0xFF1f6feb
            }
        } else if is_hovered {
            if theme.is_light() {
                0xFFe2e8f0
            } else {
                0xFF30363d
            }
        } else {
            if theme.is_light() {
                0xFFf1f5f9
            } else {
                0xFF21262d
            }
        };
        let border = if is_active {
            if theme.is_light() {
                0xFF0969da
            } else {
                0xFF58a6ff
            }
        } else if is_hovered {
            if theme.is_light() {
                0xFF0969da
            } else {
                0xFF8b949e
            }
        } else {
            if theme.is_light() {
                0xFFd0d7de
            } else {
                0xFF30363d
            }
        };
        let text_color = if is_active {
            0xFFffffff
        } else if is_hovered {
            if theme.is_light() {
                0xFF0969da
            } else {
                0xFF58a6ff
            }
        } else {
            if theme.is_light() {
                0xFF1f2328
            } else {
                0xFFc9d1d9
            }
        };
        let label = format!("{w}p");
        draw_filled_rect_border(buffer, width, height, rect, fill, border);
        draw_text_centered(buffer, width, height, rect, &label, text_color);
    }

    // Undo button
    let is_undo_hovered = hovered_action == Some(PaletteAction::Undo);
    let undo_fill = if is_undo_hovered {
        if theme.is_light() {
            0xFFfee2e2
        } else {
            0xFF30363d
        }
    } else {
        if theme.is_light() {
            0xFFf1f5f9
        } else {
            0xFF21262d
        }
    };
    let undo_border = if is_undo_hovered {
        if theme.is_light() {
            0xFFcf222e
        } else {
            0xFFf85149
        }
    } else {
        if theme.is_light() {
            0xFFd0d7de
        } else {
            0xFF30363d
        }
    };
    let undo_text = if is_undo_hovered {
        if theme.is_light() {
            0xFFcf222e
        } else {
            0xFFf85149
        }
    } else {
        if theme.is_light() {
            0xFFe11d48
        } else {
            0xFFf87171
        }
    };
    draw_filled_rect_border(
        buffer,
        width,
        height,
        layout.undo_btn,
        undo_fill,
        undo_border,
    );
    draw_text_centered(buffer, width, height, layout.undo_btn, "UND", undo_text);
}

/// Draw an unfilled circle ring
fn draw_circle_ring(
    buffer: &mut [u32],
    width: usize,
    height: usize,
    cx: isize,
    cy: isize,
    radius: isize,
    color: u32,
) {
    let r_min_sq = (radius - 1) * (radius - 1);
    let r_max_sq = radius * radius;

    for dy in -radius..=radius {
        let py = cy + dy;
        if py < 0 || py >= height as isize {
            continue;
        }
        let row_offset = (py as usize) * width;
        for dx in -radius..=radius {
            let dist_sq = dx * dx + dy * dy;
            if dist_sq >= r_min_sq && dist_sq <= r_max_sq {
                let px = cx + dx;
                if px >= 0 && px < width as isize {
                    buffer[row_offset + px as usize] = color;
                }
            }
        }
    }
}

/// Calculate bounds for floating volume slider popup
pub fn get_volume_slider_rects(
    screen_w: usize,
    screen_h: usize,
    is_fullscreen: bool,
    theme: HudTheme,
) -> (Rect, Rect) {
    let (_, dock_items) = get_dock_rects(screen_w, screen_h, is_fullscreen, theme);
    let vol_btn = dock_items
        .iter()
        .find(|(a, _, _)| *a == DockAction::ToggleMute)
        .map(|(_, r, _)| *r)
        .unwrap_or(Rect::new(
            screen_w as f32 / 2.0,
            screen_h as f32 - 48.0,
            36.0,
            26.0,
        ));

    let popup_w = 34.0f32;
    let popup_h = 132.0f32;
    let popup_x = vol_btn.x + (vol_btn.width - popup_w) / 2.0;
    let popup_y = vol_btn.y - popup_h - 4.0;

    let popup_rect = Rect::new(popup_x, popup_y, popup_w, popup_h);

    let track_w = 8.0f32;
    let track_h = 88.0f32;
    let track_x = popup_x + (popup_w - track_w) / 2.0;
    let track_y = popup_y + 24.0;
    let track_rect = Rect::new(track_x, track_y, track_w, track_h);

    (popup_rect, track_rect)
}

/// Bounding hover/interaction zone seamlessly bridging the volume dock button and popup slider
pub fn get_volume_slider_hover_rect(
    screen_w: usize,
    screen_h: usize,
    is_fullscreen: bool,
    theme: HudTheme,
) -> Rect {
    let (popup_rect, _) = get_volume_slider_rects(screen_w, screen_h, is_fullscreen, theme);
    let (_, dock_items) = get_dock_rects(screen_w, screen_h, is_fullscreen, theme);
    let vol_btn = dock_items
        .iter()
        .find(|(a, _, _)| *a == DockAction::ToggleMute)
        .map(|(_, r, _)| *r)
        .unwrap_or(Rect::new(
            popup_rect.x,
            popup_rect.y + popup_rect.height,
            popup_rect.width,
            30.0,
        ));

    let left = popup_rect.x.min(vol_btn.x) - 10.0;
    let right = (popup_rect.x + popup_rect.width).max(vol_btn.x + vol_btn.width) + 10.0;
    let top = popup_rect.y - 10.0;
    let bottom = vol_btn.y + vol_btn.height + 6.0;

    Rect::new(
        left,
        top,
        (right - left).max(20.0),
        (bottom - top).max(20.0),
    )
}

/// Check if mouse interacted with vertical volume slider track
pub fn hit_test_volume_slider(
    screen_w: usize,
    screen_h: usize,
    is_fullscreen: bool,
    theme: HudTheme,
    mx: f32,
    my: f32,
) -> Option<f32> {
    let (popup_rect, track_rect) =
        get_volume_slider_rects(screen_w, screen_h, is_fullscreen, theme);
    let test_x_min = popup_rect.x - 10.0;
    let test_x_max = popup_rect.x + popup_rect.width + 10.0;
    let test_y_min = popup_rect.y - 6.0;
    let test_y_max = popup_rect.y + popup_rect.height + 6.0;

    if mx < test_x_min || mx > test_x_max || my < test_y_min || my > test_y_max {
        return None;
    }
    // Fraction: bottom is 0.0, top is 1.0
    let norm = 1.0 - ((my - track_rect.y) / track_rect.height).clamp(0.0, 1.0);
    Some(norm)
}

/// Render the interactive volume slider popup
pub fn render_volume_slider_popup(
    buffer: &mut [u32],
    width: usize,
    height: usize,
    is_fullscreen: bool,
    volume: f32,
    is_muted: bool,
    theme: HudTheme,
) {
    let (popup_rect, track_rect) = get_volume_slider_rects(width, height, is_fullscreen, theme);

    let x1 = popup_rect.x as usize;
    let y1 = popup_rect.y as usize;
    let x2 = ((popup_rect.x + popup_rect.width) as usize).min(width.saturating_sub(1));
    let y2 = ((popup_rect.y + popup_rect.height) as usize).min(height.saturating_sub(1));

    let (bg_color, border_color, active_text, track_bg) = if theme.is_light() {
        (0xF6f4f6f8, 0xFF0969da, 0xFF0969da, 0xFFd0d7de)
    } else {
        (0xF0161b22, 0xFF58a6ff, 0xFF58a6ff, 0xFF30363d)
    };

    // Background
    for y in y1..=y2 {
        let row = y.saturating_mul(width);
        for x in x1..=x2 {
            buffer[row.saturating_add(x)] = bg_color;
        }
    }
    // Border
    for x in x1..=x2 {
        buffer[y1.saturating_mul(width).saturating_add(x)] = border_color;
        buffer[y2.saturating_mul(width).saturating_add(x)] = border_color;
    }
    for y in y1..=y2 {
        buffer[y.saturating_mul(width).saturating_add(x1)] = border_color;
        buffer[y.saturating_mul(width).saturating_add(x2)] = border_color;
    }

    // Top indicator text: "MUT" or "85%"
    let pct_str = if is_muted {
        "MUT".to_string()
    } else {
        format!("{}%", (volume.clamp(0.0, 1.0) * 100.0).round() as u32)
    };
    let text_col = if is_muted {
        0xFFcf222e
    } else {
        active_text
    };
    let text_x = (popup_rect.x + (popup_rect.width - pct_str.len() as f32 * 7.0) * 0.5) as usize;
    draw_text(
        buffer,
        width,
        height,
        text_x,
        y1.saturating_add(7),
        &pct_str,
        text_col,
    );

    // Draw track
    let tx1 = track_rect.x as usize;
    let ty1 = track_rect.y as usize;
    let tx2 = ((track_rect.x + track_rect.width) as usize).min(width.saturating_sub(1));
    let ty2 = ((track_rect.y + track_rect.height) as usize).min(height.saturating_sub(1));

    let fill_h = if is_muted {
        0
    } else {
        (track_rect.height * volume.clamp(0.0, 1.0)).round() as usize
    };
    let fill_start_y = ty2.saturating_sub(fill_h);

    for y in ty1..=ty2 {
        let row = y.saturating_mul(width);
        for x in tx1..=tx2 {
            if y >= fill_start_y && !is_muted {
                buffer[row.saturating_add(x)] = 0xFF1f883d; // Green fill
            } else {
                buffer[row.saturating_add(x)] = track_bg; // Inactive track
            }
        }
    }

    // Draw thumb knob
    let thumb_y = if is_muted {
        ty2
    } else {
        fill_start_y
    };
    let thumb_x = (track_rect.x + track_rect.width / 2.0) as isize;
    let thumb_color = if theme.is_light() {
        0xFF0969da
    } else {
        0xFFFFFFFF
    };
    draw_disk(
        buffer,
        width,
        height,
        thumb_x,
        thumb_y as isize,
        6,
        thumb_color,
    );
}

/// Draw volume toast HUD overlay when volume changes
pub fn draw_volume_toast(
    buffer: &mut [u32],
    width: usize,
    height: usize,
    volume_pct: u32,
    is_muted: bool,
    alpha: f32,
    theme: HudTheme,
) {
    if alpha <= 0.01 {
        return;
    }

    let card_w = 180usize;
    let card_h = 42usize;
    let card_x = width.saturating_sub(card_w + 20);
    let card_y = 20usize;

    let x2 = (card_x + card_w).min(width.saturating_sub(1));
    let y2 = (card_y + card_h).min(height.saturating_sub(1));

    let (bg_r, bg_g, bg_b, text_color, inactive_bar) = if theme.is_light() {
        (0xf4, 0xf6, 0xf8, 0xFF1f2328, 0xFFd0d7de)
    } else {
        (0x16, 0x1b, 0x22, 0xFFFFFFFF, 0xFF30363d)
    };

    // Draw card background with alpha
    for y in card_y..=y2 {
        let row = y * width;
        for x in card_x..=x2 {
            let bg = buffer[row + x];
            let r = (((bg >> 16) & 0xFF) as f32 * (1.0 - alpha) + bg_r as f32 * alpha) as u32;
            let g = (((bg >> 8) & 0xFF) as f32 * (1.0 - alpha) + bg_g as f32 * alpha) as u32;
            let b = ((bg & 0xFF) as f32 * (1.0 - alpha) + bg_b as f32 * alpha) as u32;
            buffer[row + x] = (0xFF << 24) | (r << 16) | (g << 8) | b;
        }
    }

    // Border
    let border_col = if is_muted {
        if theme.is_light() {
            0xFFcf222e
        } else {
            0xFFf85149
        }
    } else {
        if theme.is_light() {
            0xFF0969da
        } else {
            0xFF58a6ff
        }
    };
    for x in card_x..=x2 {
        buffer[card_y * width + x] = border_col;
        buffer[y2 * width + x] = border_col;
    }
    for y in card_y..=y2 {
        buffer[y * width + card_x] = border_col;
        buffer[y * width + x2] = border_col;
    }

    // Text & meter
    let text = if is_muted {
        "VOLUME: MUTED".to_string()
    } else {
        format!("VOLUME: {}%", volume_pct)
    };
    draw_text(
        buffer,
        width,
        height,
        card_x + 12,
        card_y + 8,
        &text,
        text_color,
    );

    // Progress bar inside toast
    let bar_x1 = card_x + 12;
    let bar_y1 = card_y + 24;
    let bar_w = card_w - 24;
    let bar_h = 8;
    let fill_w = if is_muted {
        0
    } else {
        (bar_w as f32 * (volume_pct as f32 / 100.0)).round() as usize
    };

    for dy in 0..bar_h {
        let y = bar_y1 + dy;
        if y >= height {
            break;
        }
        let row = y * width;
        for dx in 0..bar_w {
            let x = bar_x1 + dx;
            if x >= width {
                break;
            }
            if dx <= fill_w && !is_muted {
                buffer[row + x] = 0xFF1f883d;
            } else {
                buffer[row + x] = inactive_bar;
            }
        }
    }
}

/// Draw generic floating toast notification HUD overlay at top-center
pub fn draw_hud_toast(
    buffer: &mut [u32],
    width: usize,
    height: usize,
    message: &str,
    theme: HudTheme,
) {
    if message.trim().is_empty() {
        return;
    }
    let char_w = 7;
    let padding_x = 24;
    let toast_w =
        (message.chars().count() * char_w + padding_x * 2).clamp(180, width.saturating_sub(40));
    let toast_h = 32usize;
    let toast_x = (width.saturating_sub(toast_w)) / 2;
    let toast_y = 20usize;

    let (bg_r, bg_g, bg_b, border_color, text_color) = if theme.is_light() {
        (255u32, 255u32, 255u32, 0xFF0969da, 0xFF0969da)
    } else {
        (22u32, 27u32, 34u32, 0xFF58a6ff, 0xFFf0f6fc)
    };

    // Semi-transparent background
    for cy in toast_y..(toast_y + toast_h).min(height) {
        let row = cy * width;
        for cx in toast_x..(toast_x + toast_w).min(width) {
            let idx = row + cx;
            if let Some(px) = buffer.get_mut(idx) {
                let bg = *px;
                let r = (((bg >> 16) & 0xFF) * 8 + bg_r * 92) / 100;
                let g = (((bg >> 8) & 0xFF) * 8 + bg_g * 92) / 100;
                let b = ((bg & 0xFF) * 8 + bg_b * 92) / 100;
                *px = (0xFF << 24) | (r << 16) | (g << 8) | b;
            }
        }
    }

    // Border
    let end_x = (toast_x + toast_w).min(width.saturating_sub(1));
    let end_y = (toast_y + toast_h).min(height.saturating_sub(1));
    for x in toast_x..=end_x {
        if let Some(px) = buffer.get_mut(toast_y * width + x) {
            *px = border_color;
        }
        if let Some(px) = buffer.get_mut(end_y * width + x) {
            *px = border_color;
        }
    }
    for y in toast_y..=end_y {
        if let Some(px) = buffer.get_mut(y * width + toast_x) {
            *px = border_color;
        }
        if let Some(px) = buffer.get_mut(y * width + end_x) {
            *px = border_color;
        }
    }

    // Centered text
    let toast_rect = slide_core::model::Rect::new(
        toast_x as f32,
        toast_y as f32,
        toast_w as f32,
        toast_h as f32,
    );
    draw_text_centered(buffer, width, height, toast_rect, message, text_color);
}

/// Simple pixel-based badge for slide index and substep counter
pub fn draw_page_badge(
    buffer: &mut [u32],
    width: usize,
    height: usize,
    current_slide: usize,
    total_slides: usize,
    current_step: usize,
    total_steps: usize,
    theme: HudTheme,
) {
    let badge_str = if total_steps > 0 {
        format!(
            "{} / {}  [STEP {}/{}]",
            current_slide, total_slides, current_step, total_steps
        )
    } else {
        format!("{} / {}", current_slide, total_slides)
    };

    let char_w = 6;
    let char_h = 8;
    let padding = 8;

    let text_w = badge_str.chars().count() * (char_w + 1);
    let box_w = text_w + padding * 2;
    let box_h = char_h + padding * 2;

    let start_x = width.saturating_sub(box_w + 16);
    let start_y = height.saturating_sub(box_h + 16);

    let (bg_r, bg_g, bg_b, text_color, border_color) = if theme.is_light() {
        (0xf4, 0xf6, 0xf8, 0xFF0969da, 0xFFd0d7de)
    } else {
        (0x16, 0x1b, 0x22, 0xFF58a6ff, 0xFF30363d)
    };

    // Draw semi-transparent background box
    for y in start_y..(start_y + box_h).min(height) {
        let row_start = y * width;
        for x in start_x..(start_x + box_w).min(width) {
            let bg = buffer[row_start + x];
            let r = (((bg >> 16) & 0xFF) * 15 + bg_r * 85) / 100;
            let g = (((bg >> 8) & 0xFF) * 15 + bg_g * 85) / 100;
            let b = ((bg & 0xFF) * 15 + bg_b * 85) / 100;
            buffer[row_start + x] = (0xFF << 24) | (r << 16) | (g << 8) | b;
        }
    }

    // Border around badge
    for x in start_x..(start_x + box_w).min(width) {
        buffer[start_y * width + x] = border_color;
        let bottom_y = (start_y + box_h - 1).min(height - 1);
        buffer[bottom_y * width + x] = border_color;
    }
    for y in start_y..(start_y + box_h).min(height) {
        buffer[y * width + start_x] = border_color;
        let right_x = (start_x + box_w - 1).min(width - 1);
        buffer[y * width + right_x] = border_color;
    }

    let mut cur_x = start_x + padding;
    let cur_y = start_y + padding;

    for ch in badge_str.chars() {
        draw_char(buffer, width, height, cur_x, cur_y, ch, text_color);
        cur_x += char_w + 1;
    }
}
