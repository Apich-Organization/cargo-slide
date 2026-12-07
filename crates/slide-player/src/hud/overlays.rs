use super::*;
/// Extract a human-readable title preview from SVG text elements
#[must_use]
pub fn extract_slide_title_preview(svg_data: &str) -> Option<String> {
    slide_core::svg::extract_title_from_svg(svg_data)
}

/// Draw floating presenter timer & wall-clock HUD at the top right
pub fn draw_presenter_clock(
    buffer: &mut [u32],
    width: usize,
    height: usize,
    elapsed_secs: u64,
    theme: HudTheme,
    target_duration_secs: Option<u64>,
) {
    let mins = elapsed_secs / 60;
    let secs = elapsed_secs % 60;
    let elapsed_str = format!("{:02}:{:02}", mins, secs);

    let (system_time_str, tz_display) = {
        let local_now = chrono::Local::now();
        let time = local_now.format("%H:%M:%S").to_string();
        let tz = local_now.format("%Z").to_string();
        let offset = local_now.offset();
        let tz_str =
            if tz.is_empty() || tz == "+00:00" || tz.starts_with('+') || tz.starts_with('-') {
                format!("UTC{offset}")
            } else {
                format!("{tz} (UTC{offset})")
            };
        (time, tz_str)
    };

    let (pace_ratio, timer_segment, alert_state) = if let Some(target) = target_duration_secs {
        let ratio = if target > 0 {
            elapsed_secs as f32 / target as f32
        } else {
            1.0
        };
        let target_str = format!("{:02}:{:02}", target / 60, target % 60);
        if elapsed_secs > target {
            let over = elapsed_secs - target;
            (
                1.0f32,
                format!(
                    "TIMER: {elapsed_str} / {target_str} [OVER +{:02}:{:02}]",
                    over / 60,
                    over % 60
                ),
                2,
            )
        } else if ratio >= 0.8 {
            (ratio, format!("TIMER: {elapsed_str} / {target_str}"), 1)
        } else {
            (ratio, format!("TIMER: {elapsed_str} / {target_str}"), 0)
        }
    } else {
        (0.0f32, format!("TIMER: {elapsed_str}"), 0)
    };

    let clock_text = format!("{timer_segment} • CLOCK: {system_time_str} [{tz_display}]");

    let char_w = 6usize;
    let char_h = 8usize;
    let padding = 8usize;
    let text_w = clock_text.len().saturating_mul(char_w.saturating_add(1));
    let box_w = text_w.saturating_add(padding.saturating_mul(2));
    let box_h = char_h.saturating_add(padding.saturating_mul(2));

    let start_x = width.saturating_sub(box_w.saturating_add(16));
    let start_y = 16usize;

    let (bg_r, bg_g, bg_b, mut text_color, mut border_color) = if theme.is_light() {
        (0xf4, 0xf6, 0xf8, 0xFF0969da, 0xFFd0d7de)
    } else {
        (0x16, 0x1b, 0x22, 0xFF58a6ff, 0xFF30363d)
    };

    if alert_state == 2 {
        text_color = 0xFFf85149;
        border_color = 0xFFf85149;
    } else if alert_state == 1 {
        text_color = 0xFFf0883e;
        border_color = 0xFFf0883e;
    }

    for y in start_y..(start_y.saturating_add(box_h)).min(height) {
        let row_start = y.saturating_mul(width);
        for x in start_x..(start_x.saturating_add(box_w)).min(width) {
            let idx = row_start.saturating_add(x);
            if let Some(px) = buffer.get_mut(idx) {
                let bg = *px;
                let r = (((bg >> 16) & 0xFF) * 15 + bg_r * 85) / 100;
                let g = (((bg >> 8) & 0xFF) * 15 + bg_g * 85) / 100;
                let b = ((bg & 0xFF) * 15 + bg_b * 85) / 100;
                *px = (0xFF << 24) | (r << 16) | (g << 8) | b;
            }
        }
    }

    for x in start_x..(start_x.saturating_add(box_w)).min(width) {
        let top_idx = start_y.saturating_mul(width).saturating_add(x);
        if let Some(px) = buffer.get_mut(top_idx) {
            *px = border_color;
        }
        let bot_y = (start_y.saturating_add(box_h).saturating_sub(1)).min(height.saturating_sub(1));
        let bot_idx = bot_y.saturating_mul(width).saturating_add(x);
        if let Some(px) = buffer.get_mut(bot_idx) {
            *px = border_color;
        }
    }
    for y in start_y..(start_y.saturating_add(box_h)).min(height) {
        let left_idx = y.saturating_mul(width).saturating_add(start_x);
        if let Some(px) = buffer.get_mut(left_idx) {
            *px = border_color;
        }
        let right_x =
            (start_x.saturating_add(box_w).saturating_sub(1)).min(width.saturating_sub(1));
        let right_idx = y.saturating_mul(width).saturating_add(right_x);
        if let Some(px) = buffer.get_mut(right_idx) {
            *px = border_color;
        }
    }

    // Bottom pace progress bar
    if target_duration_secs.is_some() {
        let bar_len = ((box_w as f32) * pace_ratio.clamp(0.0, 1.0)).round() as usize;
        let bar_y1 = start_y
            .saturating_add(box_h)
            .saturating_sub(2)
            .min(height.saturating_sub(1));
        let bar_y2 = start_y
            .saturating_add(box_h)
            .saturating_sub(1)
            .min(height.saturating_sub(1));
        for by in bar_y1..=bar_y2 {
            let row = by.saturating_mul(width);
            for bx in start_x..(start_x.saturating_add(bar_len)).min(width) {
                if let Some(px) = buffer.get_mut(row.saturating_add(bx)) {
                    *px = border_color;
                }
            }
        }
    }

    let mut cur_x = start_x.saturating_add(padding);
    let cur_y = start_y.saturating_add(padding);
    for ch in clock_text.chars() {
        draw_char(buffer, width, height, cur_x, cur_y, ch, text_color);
        cur_x = cur_x.saturating_add(char_w.saturating_add(1));
    }
}

/// Draw interactive slide jump prompt dialog with optional search preview
pub fn draw_slide_jump_dialog(
    buffer: &mut [u32],
    width: usize,
    height: usize,
    input_str: &str,
    current_slide: usize,
    total_slides: usize,
    theme: HudTheme,
    matched_preview: Option<&str>,
) {
    let dialog_w = 400usize.min(width.saturating_sub(40));
    let dialog_h = 92usize;
    let x = (width.saturating_sub(dialog_w)) / 2;
    let y = (height.saturating_sub(dialog_h)) / 2;

    let (bg, border, text_col, sub_col, preview_col) = if theme.is_light() {
        (0xFFf6f8fa, 0xFF0969da, 0xFF1f2328, 0xFF57606a, 0xFF1a7f37)
    } else {
        (0xFF161b22, 0xFF58a6ff, 0xFFf0f6fc, 0xFF8b949e, 0xFF34d399)
    };

    fill_rect(buffer, width, height, x, y, dialog_w, dialog_h, bg);
    draw_rect_outline(buffer, width, height, x, y, dialog_w, dialog_h, border);

    let title = format!(
        "JUMP TO SLIDE  (Current: {} / {})",
        current_slide, total_slides
    );
    draw_text(buffer, width, height, x + 16, y + 12, &title, border);

    let prompt = format!(
        "Search (# or title): [ {}_ ]",
        if input_str.is_empty() {
            " "
        } else {
            input_str
        }
    );
    let prompt_display = truncate_text_to_width(&prompt, dialog_w.saturating_sub(32));
    draw_text(
        buffer,
        width,
        height,
        x + 16,
        y + 32,
        &prompt_display,
        text_col,
    );

    if let Some(preview) = matched_preview {
        let preview_msg = format!("Found: {preview}");
        let preview_display = truncate_text_to_width(&preview_msg, dialog_w.saturating_sub(32));
        draw_text(
            buffer,
            width,
            height,
            x + 16,
            y + 50,
            &preview_display,
            preview_col,
        );
    } else {
        let hint_sub = "Type slide number or title keywords...";
        draw_text(buffer, width, height, x + 16, y + 50, hint_sub, sub_col);
    }

    let hint = "Enter to jump  •  Esc to cancel";
    draw_text(buffer, width, height, x + 16, y + 70, hint, sub_col);
}

/// Type alias for rendered raster slide thumbnail cache `(width, height, ARGB pixels)`
pub type GridThumbnailCache = std::collections::HashMap<usize, (usize, usize, Vec<u32>)>;

/// Draw interactive slide navigator grid overlay with scrolling, true thumbnails, search filter, and zoom scaling
#[allow(clippy::too_many_lines, clippy::too_many_arguments)]
pub fn draw_slide_grid_overlay(
    buffer: &mut [u32],
    width: usize,
    height: usize,
    deck: &slide_core::model::SlideDeck,
    current_idx: usize,
    hovered_idx: Option<usize>,
    theme: HudTheme,
    scroll_row: usize,
    renderer: Option<&crate::renderer::SvgRenderer>,
    mut thumbnail_cache: Option<&mut GridThumbnailCache>,
    search_query: &str,
    scale: f32,
) -> (Vec<(usize, Rect)>, usize) {
    let backdrop_alpha = 0.88f32;
    let (bg_r, bg_g, bg_b) = if theme.is_light() {
        (245u32, 247u32, 250u32)
    } else {
        (13u32, 17u32, 23u32)
    };

    for px in buffer.iter_mut() {
        let pr = (*px >> 16) & 0xFF;
        let pg = (*px >> 8) & 0xFF;
        let pb = *px & 0xFF;
        let out_r =
            ((bg_r as f32 * backdrop_alpha + pr as f32 * (1.0 - backdrop_alpha)) as u32).min(255);
        let out_g =
            ((bg_g as f32 * backdrop_alpha + pg as f32 * (1.0 - backdrop_alpha)) as u32).min(255);
        let out_b =
            ((bg_b as f32 * backdrop_alpha + pb as f32 * (1.0 - backdrop_alpha)) as u32).min(255);
        *px = (0xFF << 24) | (out_r << 16) | (out_g << 8) | out_b;
    }

    let mut click_rects = Vec::new();
    let total = deck.total_slides();
    if total == 0 {
        return (click_rects, 0);
    }

    let query = search_query.trim().to_lowercase();
    let matching_indices: Vec<usize> = if query.is_empty() {
        (0..total).collect()
    } else {
        (0..total)
            .filter(|&idx| {
                let slide_num = idx + 1;
                let num_str = format!("{slide_num}");
                let badge = format!("#{slide_num}");
                if badge.contains(&query) || num_str.contains(&query) {
                    return true;
                }
                if let Some(slide) = deck.slides.get(idx) {
                    let title = slide.extract_title().to_lowercase();
                    if title.contains(&query) {
                        return true;
                    }
                    if let Some(notes) = slide.notes.as_ref()
                        && notes.to_lowercase().contains(&query)
                    {
                        return true;
                    }
                }
                false
            })
            .collect()
    };
    let filtered_total = matching_indices.len();

    let title = "SLIDE NAVIGATOR (Jump to Slide)";
    let eff_scale = scale.clamp(0.6, 1.8);
    let subtitle = if query.is_empty() {
        format!(
            "{}/{} Slides • Scale: {:.1}x • Type to filter • +/-: Zoom • Click to jump • Esc: Close",
            current_idx.saturating_add(1),
            total,
            eff_scale,
        )
    } else {
        format!(
            "Filtered: {}/{} Matches • Scale: {:.1}x • Backspace: Edit • Esc: Clear filter",
            filtered_total, total, eff_scale,
        )
    };
    let title_color = if theme.is_light() {
        0xFF0969da
    } else {
        0xFF58a6ff
    };
    let sub_color = if theme.is_light() {
        0xFF57606a
    } else {
        0xFF8b949e
    };

    draw_text_at_center(buffer, width, height, width / 2, 20, title, title_color);

    // Search bar input pill
    let pill_w = 460usize.min(width.saturating_sub(40));
    let pill_h = 24usize;
    let pill_x = (width.saturating_sub(pill_w)) / 2;
    let pill_y = 38usize;
    let pill_bg = if theme.is_light() {
        0xFFf1f5f9
    } else {
        0xFF21262d
    };
    let pill_border = if theme.is_light() {
        0xFFcbd5e1
    } else {
        0xFF30363d
    };
    fill_rect(
        buffer, width, height, pill_x, pill_y, pill_w, pill_h, pill_bg,
    );
    draw_rect_outline(
        buffer,
        width,
        height,
        pill_x,
        pill_y,
        pill_w,
        pill_h,
        pill_border,
    );
    let search_display = if query.is_empty() {
        "Search: (type keyword or slide #)...".to_string()
    } else {
        format!("Search: \"{search_query}\"|")
    };
    let search_text_color = if query.is_empty() {
        sub_color
    } else if theme.is_light() {
        0xFF0969da
    } else {
        0xFF58a6ff
    };
    draw_text(
        buffer,
        width,
        height,
        pill_x + 10,
        pill_y + 5,
        &search_display,
        search_text_color,
    );

    draw_text_at_center(buffer, width, height, width / 2, 70, &subtitle, sub_color);

    if filtered_total == 0 {
        draw_text_at_center(
            buffer,
            width,
            height,
            width / 2,
            height / 2,
            &format!("No slides match \"{query}\". Press Esc or Backspace to clear filter."),
            sub_color,
        );
        return (click_rects, 0);
    }

    let card_w = (180.0 * eff_scale).round();
    let card_h = (135.0 * eff_scale).round();
    let gap_x = (16.0 * eff_scale).round().max(8.0);
    let gap_y = (16.0 * eff_scale).round().max(8.0);
    let thumb_w = (card_w - 4.0).max(40.0) as usize;
    let thumb_h = (card_h - 32.0).max(30.0) as usize;

    // Available width considering scrollbar margin on the right and padding on the left
    let available_w = (width.saturating_sub(60)) as f32;
    let calc_cols = ((available_w + gap_x) / (card_w + gap_x)).floor() as usize;
    let cols = calc_cols.clamp(1, 10).min(filtered_total);

    let total_grid_w = (cols as f32) * card_w + ((cols.saturating_sub(1)) as f32) * gap_x;
    let start_x = ((width.saturating_sub(30) as f32 - total_grid_w) / 2.0).max(20.0);
    let start_y = 92.0f32;

    let available_h = (height.saturating_sub(115)) as f32;
    let visible_rows = ((available_h + gap_y) / (card_h + gap_y)).floor() as usize;
    let visible_rows = visible_rows.max(1);

    let total_rows = (filtered_total.saturating_add(cols).saturating_sub(1)) / cols;
    let max_scroll_row = total_rows.saturating_sub(visible_rows);
    let eff_scroll_row = scroll_row.min(max_scroll_row);

    let start_pos = eff_scroll_row.saturating_mul(cols).min(filtered_total);
    let end_pos = (eff_scroll_row
        .saturating_add(visible_rows)
        .saturating_add(1)
        .saturating_mul(cols))
    .min(filtered_total)
    .max(start_pos);

    for (rel_i, &idx) in matching_indices[start_pos..end_pos].iter().enumerate() {
        let match_pos = start_pos + rel_i;
        let slide = match deck.slides.get(idx) {
            | Some(s) => s,
            | None => continue,
        };

        let row_abs = match_pos / cols;
        let row_rel = row_abs.saturating_sub(eff_scroll_row);
        let col = match_pos % cols;

        let x = start_x + (col as f32) * (card_w + gap_x);
        let y = start_y + (row_rel as f32) * (card_h + gap_y);

        if (y + card_h) as usize >= height.saturating_sub(15) {
            break;
        }

        let rect = Rect::new(x, y, card_w, card_h);
        click_rects.push((idx, rect));

        let is_current = idx == current_idx;
        let is_hovered = hovered_idx == Some(idx);

        let (card_bg_r, card_bg_g, card_bg_b, border_color) = if is_current {
            if theme.is_light() {
                (220u32, 240u32, 255u32, 0xFF0969da)
            } else {
                (31u32, 45u32, 61u32, 0xFF388bfd)
            }
        } else if is_hovered {
            if theme.is_light() {
                (246u32, 248u32, 250u32, 0xFF54aeff)
            } else {
                (33u32, 38u32, 45u32, 0xFF58a6ff)
            }
        } else if theme.is_light() {
            (255u32, 255u32, 255u32, 0xFFd0d7de)
        } else {
            (22u32, 27u32, 34u32, 0xFF30363d)
        };

        let xi = x as usize;
        let yi = y as usize;
        let wi = card_w as usize;
        let hi = card_h as usize;

        // Card fill
        for cy in yi..(yi.saturating_add(hi)).min(height) {
            let row_offset = cy.saturating_mul(width);
            for cx in xi..(xi.saturating_add(wi)).min(width) {
                let idx_px = row_offset.saturating_add(cx);
                if let Some(px) = buffer.get_mut(idx_px) {
                    *px = (0xFF << 24) | (card_bg_r << 16) | (card_bg_g << 8) | card_bg_b;
                }
            }
        }

        // Card border (2px for current / hovered, 1px otherwise)
        let border_thickness = if is_current || is_hovered {
            2
        } else {
            1
        };
        for bt in 0..border_thickness {
            let top_y = yi.saturating_add(bt);
            if top_y < height {
                let row = top_y.saturating_mul(width);
                for cx in xi..(xi.saturating_add(wi)).min(width) {
                    if let Some(px) = buffer.get_mut(row.saturating_add(cx)) {
                        *px = border_color;
                    }
                }
            }
            let bot_y = (yi.saturating_add(hi).saturating_sub(1).saturating_sub(bt))
                .min(height.saturating_sub(1));
            let bot_row = bot_y.saturating_mul(width);
            for cx in xi..(xi.saturating_add(wi)).min(width) {
                if let Some(px) = buffer.get_mut(bot_row.saturating_add(cx)) {
                    *px = border_color;
                }
            }
            for cy in yi..(yi.saturating_add(hi)).min(height) {
                let row = cy.saturating_mul(width);
                let left_x = xi.saturating_add(bt);
                if left_x < width
                    && let Some(px) = buffer.get_mut(row.saturating_add(left_x))
                {
                    *px = border_color;
                }
                let right_x = (xi.saturating_add(wi).saturating_sub(1).saturating_sub(bt))
                    .min(width.saturating_sub(1));
                if let Some(px) = buffer.get_mut(row.saturating_add(right_x)) {
                    *px = border_color;
                }
            }
        }

        // Thumbnail rendering in top area: [xi + 2 .. xi + 2 + thumb_w, yi + 2 .. yi + 2 + thumb_h]
        let thumb_x = xi.saturating_add(2);
        let thumb_y = yi.saturating_add(2);

        let mut has_thumb = false;
        if let Some(ref cache) = thumbnail_cache
            && let Some((tw, th, pixels)) = cache.get(&idx)
            && *tw == thumb_w
            && *th == thumb_h
        {
            for ty in 0..thumb_h {
                let by = thumb_y.saturating_add(ty);
                if by >= height {
                    break;
                }
                let brow = by.saturating_mul(width);
                let prow = ty.saturating_mul(thumb_w);
                for tx in 0..thumb_w {
                    let bx = thumb_x.saturating_add(tx);
                    if bx >= width {
                        break;
                    }
                    if let Some(&px) = pixels.get(prow.saturating_add(tx))
                        && let Some(dest_px) = buffer.get_mut(brow.saturating_add(bx))
                    {
                        *dest_px = px;
                    }
                }
            }
            has_thumb = true;
        }

        if !has_thumb
            && let Some(r) = renderer
            && let Ok((surface, _)) = r.render_svg(&slide.svg_data, thumb_w, thumb_h)
        {
            for ty in 0..thumb_h {
                let by = thumb_y.saturating_add(ty);
                if by >= height {
                    break;
                }
                let brow = by.saturating_mul(width);
                let prow = ty.saturating_mul(thumb_w);
                for tx in 0..thumb_w {
                    let bx = thumb_x.saturating_add(tx);
                    if bx >= width {
                        break;
                    }
                    if let Some(&px) = surface.pixels.get(prow.saturating_add(tx))
                        && let Some(dest_px) = buffer.get_mut(brow.saturating_add(bx))
                    {
                        *dest_px = px;
                    }
                }
            }
            if let Some(ref mut cache) = thumbnail_cache {
                cache.insert(idx, (thumb_w, thumb_h, surface.pixels));
            }
            has_thumb = true;
        }

        if !has_thumb {
            let preview_bg = if theme.is_light() {
                0xFFf6f8fa
            } else {
                0xFF161b22
            };
            let preview_bar1 = if is_current {
                if theme.is_light() {
                    0xFF0969da
                } else {
                    0xFF58a6ff
                }
            } else if theme.is_light() {
                0xFFafb8c1
            } else {
                0xFF484f58
            };
            let preview_bar2 = if theme.is_light() {
                0xFFd0d7de
            } else {
                0xFF30363d
            };

            fill_rect(
                buffer, width, height, thumb_x, thumb_y, thumb_w, thumb_h, preview_bg,
            );
            fill_rect(
                buffer,
                width,
                height,
                thumb_x.saturating_add(10),
                thumb_y.saturating_add(14),
                thumb_w.saturating_sub(36),
                6,
                preview_bar1,
            );
            fill_rect(
                buffer,
                width,
                height,
                thumb_x.saturating_add(10),
                thumb_y.saturating_add(28),
                thumb_w.saturating_sub(56),
                4,
                preview_bar2,
            );
            fill_rect(
                buffer,
                width,
                height,
                thumb_x.saturating_add(10),
                thumb_y.saturating_add(38),
                thumb_w.saturating_sub(42),
                4,
                preview_bar2,
            );
            fill_rect(
                buffer,
                width,
                height,
                thumb_x.saturating_add(10),
                thumb_y.saturating_add(48),
                thumb_w.saturating_sub(68),
                4,
                preview_bar2,
            );
        }

        // Footer label bar
        let footer_y = yi.saturating_add(thumb_h).saturating_add(2);
        let footer_h = (hi.saturating_sub(thumb_h).saturating_sub(4)).max(20);
        let footer_bg = if is_current {
            if theme.is_light() {
                0xFFe0f2fe
            } else {
                0xFF1e293b
            }
        } else if is_hovered {
            if theme.is_light() {
                0xFFf1f5f9
            } else {
                0xFF21262d
            }
        } else if theme.is_light() {
            0xFFffffff
        } else {
            0xFF161b22
        };
        fill_rect(
            buffer,
            width,
            height,
            xi.saturating_add(2),
            footer_y,
            wi.saturating_sub(4),
            footer_h,
            footer_bg,
        );

        // Slide number badge: #1
        let p_badge = format!("#{}", idx.saturating_add(1));
        let badge_color = if is_current {
            if theme.is_light() {
                0xFF0969da
            } else {
                0xFF58a6ff
            }
        } else if theme.is_light() {
            0xFF57606a
        } else {
            0xFF8b949e
        };
        draw_text(
            buffer,
            width,
            height,
            xi.saturating_add(6),
            footer_y.saturating_add(7),
            &p_badge,
            badge_color,
        );

        // Slide Title from slide.extract_title()
        let title_str = slide.extract_title();
        let max_text_w = wi.saturating_sub(if slide.has_notes() { 66 } else { 44 });
        let title_clipped = truncate_text_to_width(&title_str, max_text_w);
        let title_color = if is_current {
            if theme.is_light() {
                0xFF0969da
            } else {
                0xFF58a6ff
            }
        } else if theme.is_light() {
            0xFF1f2328
        } else {
            0xFFf0f6fc
        };
        draw_text(
            buffer,
            width,
            height,
            xi.saturating_add(36),
            footer_y.saturating_add(7),
            &title_clipped,
            title_color,
        );

        // Speaker notes indicator
        if slide.has_notes() {
            let note_color = if theme.is_light() {
                0xFF1a7f37
            } else {
                0xFF3fb950
            };
            draw_text(
                buffer,
                width,
                height,
                xi.saturating_add(wi).saturating_sub(26),
                footer_y.saturating_add(7),
                "[N]",
                note_color,
            );
        }
    }

    // Vertical scrollbar indicator when slides overflow window height
    if total_rows > visible_rows {
        let track_x = width.saturating_sub(18);
        let track_y = start_y as usize;
        let track_w = 6usize;
        let track_h = ((visible_rows as f32 * (card_h + gap_y) - gap_y) as usize)
            .min(height.saturating_sub(track_y + 15));
        let track_bg = if theme.is_light() {
            0xFFe2e8f0
        } else {
            0xFF21262d
        };
        fill_rect(
            buffer, width, height, track_x, track_y, track_w, track_h, track_bg,
        );

        let thumb_h = ((track_h as f32 * (visible_rows as f32 / total_rows as f32)) as usize)
            .clamp(24, track_h);
        let thumb_offset = if max_scroll_row > 0 {
            ((track_h.saturating_sub(thumb_h)) as f32
                * (eff_scroll_row as f32 / max_scroll_row as f32)) as usize
        } else {
            0
        };
        let thumb_y = track_y.saturating_add(thumb_offset);
        let thumb_col = if theme.is_light() {
            0xFF0969da
        } else {
            0xFF58a6ff
        };
        fill_rect(
            buffer, width, height, track_x, thumb_y, track_w, thumb_h, thumb_col,
        );
    }

    (click_rects, max_scroll_row)
}

/// Draw speaker notes card in presentation mode
pub fn draw_speaker_notes_overlay(
    buffer: &mut [u32],
    width: usize,
    height: usize,
    current_slide: usize,
    total_slides: usize,
    notes: Option<&str>,
    theme: HudTheme,
    scroll_offset: usize,
) {
    let max_w = width.saturating_sub(40);
    let max_h = height.saturating_sub(100);
    let wi = 440usize.min(max_w);
    let hi = 210usize.min(max_h);
    let xi = width.saturating_sub(wi).saturating_sub(20);
    let yi = height.saturating_sub(hi).saturating_sub(60);

    let (bg_r, bg_g, bg_b, border_color, text_color, title_color) = if theme.is_light() {
        (255u32, 255u32, 255u32, 0xFFd0d7de, 0xFF24292f, 0xFF0969da)
    } else {
        (22u32, 27u32, 34u32, 0xFF30363d, 0xFFc9d1d9, 0xFF58a6ff)
    };

    // Draw background
    for cy in yi..(yi.saturating_add(hi)).min(height) {
        let row_offset = cy.saturating_mul(width);
        for cx in xi..(xi.saturating_add(wi)).min(width) {
            let idx_px = row_offset.saturating_add(cx);
            if let Some(px) = buffer.get_mut(idx_px) {
                let bg = *px;
                let r = (((bg >> 16) & 0xFF) * 10 + bg_r * 90) / 100;
                let g = (((bg >> 8) & 0xFF) * 10 + bg_g * 90) / 100;
                let b = ((bg & 0xFF) * 10 + bg_b * 90) / 100;
                *px = (0xFF << 24) | (r << 16) | (g << 8) | b;
            }
        }
    }

    // Border
    for cx in xi..(xi.saturating_add(wi)).min(width) {
        let top_i = yi.saturating_mul(width).saturating_add(cx);
        if let Some(px) = buffer.get_mut(top_i) {
            *px = border_color;
        }
        let bot_y = (yi.saturating_add(hi).saturating_sub(1)).min(height.saturating_sub(1));
        let bot_i = bot_y.saturating_mul(width).saturating_add(cx);
        if let Some(px) = buffer.get_mut(bot_i) {
            *px = border_color;
        }
    }
    for cy in yi..(yi.saturating_add(hi)).min(height) {
        let left_i = cy.saturating_mul(width).saturating_add(xi);
        if let Some(px) = buffer.get_mut(left_i) {
            *px = border_color;
        }
        let right_x = (xi.saturating_add(wi).saturating_sub(1)).min(width.saturating_sub(1));
        let right_i = cy.saturating_mul(width).saturating_add(right_x);
        if let Some(px) = buffer.get_mut(right_i) {
            *px = border_color;
        }
    }

    let notes_content = notes.unwrap_or(
        "No speaker notes defined for this slide.\n(Add notes using // [note]: ... in Typst source)",
    );

    let (n_words, n_cjk) = slide_core::pacing::count_words_and_cjk(notes_content);
    let total_words = n_words.saturating_add((n_cjk.saturating_mul(10)) / 17);
    let header = if notes.is_some() && total_words > 0 {
        let est_sec = ((total_words as f32 / 130.0) * 60.0).round() as usize;
        format!(
            "NOTES • {}/{} • ~{}s ({} w)",
            current_slide,
            total_slides,
            est_sec.max(5),
            total_words
        )
    } else {
        format!("NOTES • {}/{}", current_slide, total_slides)
    };

    draw_text(
        buffer,
        width,
        height,
        xi.saturating_add(12),
        yi.saturating_add(10),
        &header,
        title_color,
    );

    let div_y = yi.saturating_add(26);
    for x in xi.saturating_add(8)..(xi.saturating_add(wi)).saturating_sub(8) {
        if div_y < height {
            let idx = div_y.saturating_mul(width).saturating_add(x);
            if let Some(px) = buffer.get_mut(idx) {
                *px = border_color;
            }
        }
    }
    let max_line_w = wi.saturating_sub(24);
    let char_w = 7;
    let chars_per_line = (max_line_w / char_w).max(10);

    let mut wrapped_lines: Vec<String> = Vec::new();
    for raw_line in notes_content.lines() {
        let words: Vec<&str> = raw_line.split_whitespace().collect();
        if words.is_empty() {
            wrapped_lines.push(String::new());
            continue;
        }
        let mut cur_buf = String::new();
        for word in words {
            if cur_buf.len().saturating_add(word.len()).saturating_add(1) > chars_per_line {
                wrapped_lines.push(cur_buf);
                cur_buf = word.to_string();
            } else {
                if !cur_buf.is_empty() {
                    cur_buf.push(' ');
                }
                cur_buf.push_str(word);
            }
        }
        if !cur_buf.is_empty() {
            wrapped_lines.push(cur_buf);
        }
    }

    let total_lines = wrapped_lines.len();
    let effective_scroll = scroll_offset.min(total_lines.saturating_sub(1));

    if effective_scroll > 0 {
        draw_text(
            buffer,
            width,
            height,
            xi.saturating_add(wi).saturating_sub(44),
            yi.saturating_add(10),
            "^ UP",
            title_color,
        );
    }

    let mut line_y = yi.saturating_add(34);
    let mut rendered_count = 0;
    for line in wrapped_lines.iter().skip(effective_scroll) {
        if line_y.saturating_add(14) >= yi.saturating_add(hi).saturating_sub(6) {
            break;
        }
        draw_text(
            buffer,
            width,
            height,
            xi.saturating_add(12),
            line_y,
            line,
            text_color,
        );
        line_y = line_y.saturating_add(16);
        rendered_count += 1;
    }

    if effective_scroll + rendered_count < total_lines {
        draw_text(
            buffer,
            width,
            height,
            xi.saturating_add(wi).saturating_sub(58),
            (yi + hi).saturating_sub(16),
            "v MORE",
            title_color,
        );
    }
}

/// Fill buffer with pure black or white screen with a subtle resume tip
pub fn draw_blank_screen(
    buffer: &mut [u32],
    width: usize,
    height: usize,
    is_white: bool,
) {
    let fill_color = if is_white {
        0xFFFFFFFF
    } else {
        0xFF000000
    };
    buffer.fill(fill_color);

    let tip = if is_white {
        "Screen blanked (White) • Press 'W' or Space to resume"
    } else {
        "Screen blanked (Black) • Press 'B' or Space to resume"
    };
    let text_color = if is_white {
        0xFF888888
    } else {
        0xFF555555
    };
    draw_text_at_center(
        buffer,
        width,
        height,
        width / 2,
        height.saturating_sub(40),
        tip,
        text_color,
    );
}

/// Draw a sleek presentation progress / kiosk auto-advance bar along the bottom window edge
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn draw_kiosk_countdown_bar(
    buffer: &mut [u32],
    width: usize,
    height: usize,
    progress: f32,
    color: u32,
) {
    let bar_h = 3usize;
    let fill_w = ((progress.clamp(0.0, 1.0) * width as f32).round() as usize).min(width);
    let start_y = height.saturating_sub(bar_h);

    for y in start_y..height {
        let row = y * width;
        for x in 0..fill_w {
            buffer[row + x] = color;
        }
    }
}

/// Draw a presenter shortcut help overlay in the center of the screen
pub fn draw_help_overlay(
    buffer: &mut [u32],
    width: usize,
    height: usize,
    theme: HudTheme,
) {
    let lines = [
        "CARGO SLIDE PRESENTER SHORTCUTS",
        "-----------------------------------------",
        "Space / Right / Click: Next step / slide",
        "Backspace / Left     : Prev step / slide",
        "F11 / F              : Toggle Fullscreen",
        "1 .. 9               : Jump to slide 1..9",
        "J                    : Numbered slide jump dialog",
        "Home / End           : First / Last slide",
        "O / Dock [TIM]       : Toggle Presenter Timer & Clock",
        "G / Tab / Dock [GRD] : Toggle Slide Grid Navigator",
        "N / Dock [NOT]       : Toggle Speaker Notes Card",
        "B / . / Dock [BLK]   : Toggle Blackout screen",
        "W                    : Toggle Whiteout screen",
        "A                    : Toggle Kiosk auto-advance",
        "Shift + [ / ]        : Adjust Kiosk interval (+/- 2s)",
        "F12 / Ctrl+S         : Capture slide PNG snapshot",
        "S / Dock [SPOT]      : Toggle Presentation Spotlight",
        "L                    : Toggle Laser pointer (with trail)",
        "P                    : Toggle Whiteboard Pen",
        "[ / ]                : Adjust Pen / Spotlight radius",
        "K / Dock [COL]       : Open Color Palette (1..7 keys)",
        "C / X / U            : Clear / Undo ink strokes",
        "T / Dock [THM]       : Toggle Light / Dark HUD theme",
        "+ / - / Wheel        : Volume adjust (+/- 5%)",
        "M                    : Mute / Unmute audio",
        "Bottom Dock          : Interactive presentation controls",
        "R                    : Live reload slides",
        "H / ?                : Toggle this help",
        "Esc / Q              : Exit presentation",
    ];

    let char_w = 6;
    let line_height = 14;
    let padding = 18;

    let max_line_len = lines.iter().map(|l| l.len()).max().unwrap_or(20);
    let box_w = max_line_len * (char_w + 1) + padding * 2;
    let box_h = lines.len() * line_height + padding * 2;

    let start_x = (width.saturating_sub(box_w)) / 2;
    let start_y = (height.saturating_sub(box_h)) / 2;

    let (bg_r, bg_g, bg_b, border_color, title_color, divider_color, body_color) =
        if theme.is_light() {
            (
                0xf4, 0xf6, 0xf8, 0xFF0969da, 0xFF0969da, 0xFFd0d7de, 0xFF1f2328,
            )
        } else {
            (
                0x10, 0x14, 0x1d, 0xFF58a6ff, 0xFF58a6ff, 0xFF30363d, 0xFFc9d1d9,
            )
        };

    // Modal background
    for y in start_y..(start_y + box_h).min(height) {
        let row_start = y * width;
        for x in start_x..(start_x + box_w).min(width) {
            let bg = buffer[row_start + x];
            let r = (((bg >> 16) & 0xFF) * 8 + bg_r * 92) / 100;
            let g = (((bg >> 8) & 0xFF) * 8 + bg_g * 92) / 100;
            let b = ((bg & 0xFF) * 8 + bg_b * 92) / 100;
            buffer[row_start + x] = (0xFF << 24) | (r << 16) | (g << 8) | b;
        }
    }

    // Modal border
    let end_x = (start_x + box_w).min(width.saturating_sub(1));
    let end_y = (start_y + box_h).min(height.saturating_sub(1));
    for x in start_x..=end_x {
        buffer[start_y * width + x] = border_color;
        buffer[end_y * width + x] = border_color;
    }
    for y in start_y..=end_y {
        buffer[y * width + start_x] = border_color;
        buffer[y * width + end_x] = border_color;
    }

    // Draw text lines
    for (i, line) in lines.iter().enumerate() {
        let y = start_y + padding + i * line_height;
        let color = if i == 0 {
            title_color
        } else if i == 1 {
            divider_color
        } else {
            body_color
        };

        draw_text(buffer, width, height, start_x + padding, y, line, color);
    }
}
