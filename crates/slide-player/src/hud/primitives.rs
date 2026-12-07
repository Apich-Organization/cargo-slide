use super::*;
#[must_use]
pub fn truncate_text_to_width(
    text: &str,
    max_px: usize,
) -> String {
    let char_step = 7usize;
    let max_chars = max_px.saturating_div(char_step);
    if max_chars == 0 {
        return String::new();
    }
    let total_chars = text.chars().count();
    if total_chars <= max_chars {
        return text.to_string();
    }
    if max_chars <= 3 {
        return text.chars().take(max_chars).collect();
    }
    let take_count = max_chars.saturating_sub(3);
    let mut truncated: String = text.chars().take(take_count).collect();
    truncated.push_str("...");
    truncated
}

/// Draw a line of text at (x, y) with right boundary clipping (`max_x`)
pub fn draw_text_clipped(
    buffer: &mut [u32],
    width: usize,
    height: usize,
    mut x: usize,
    y: usize,
    text: &str,
    color: u32,
    max_x: usize,
) {
    let char_w = 6usize;
    for ch in text.chars() {
        if x.saturating_add(char_w) >= max_x || x.saturating_add(char_w) >= width {
            break;
        }
        draw_char(buffer, width, height, x, y, ch, color);
        x = x.saturating_add(char_w).saturating_add(1);
    }
}

/// Draw a line of text at (x, y)
pub fn draw_text(
    buffer: &mut [u32],
    width: usize,
    height: usize,
    mut x: usize,
    y: usize,
    text: &str,
    color: u32,
) {
    let char_w = 6;
    for ch in text.chars() {
        draw_char(buffer, width, height, x, y, ch, color);
        x += char_w + 1;
    }
}

/// Draw text centered within a given bounding box
pub fn draw_text_centered(
    buffer: &mut [u32],
    width: usize,
    height: usize,
    rect: Rect,
    text: &str,
    color: u32,
) {
    let char_w = 6;
    let char_h = 7;
    let text_w = text.chars().count().saturating_mul(char_w + 1);
    let start_x = rect.x as usize + (rect.width as usize).saturating_sub(text_w) / 2;
    let start_y = rect.y as usize + (rect.height as usize).saturating_sub(char_h) / 2;
    draw_text(buffer, width, height, start_x, start_y, text, color);
}

/// Draw text centered around a coordinate point (cx, cy)
pub fn draw_text_at_center(
    buffer: &mut [u32],
    width: usize,
    height: usize,
    cx: usize,
    cy: usize,
    text: &str,
    color: u32,
) {
    let char_w = 6;
    let char_h = 7;
    let text_w = text.chars().count().saturating_mul(char_w + 1);
    let start_x = cx.saturating_sub(text_w / 2);
    let start_y = cy.saturating_sub(char_h / 2);
    draw_text(buffer, width, height, start_x, start_y, text, color);
}

/// Minimal 5x7 bitmap font for HUD numerals & basic symbols
pub(crate) fn draw_char(
    buffer: &mut [u32],
    width: usize,
    height: usize,
    x: usize,
    y: usize,
    ch: char,
    color: u32,
) {
    let upper = ch.to_ascii_uppercase();
    let bitmap: [u8; 7] = match upper {
        | '0' => {
            [
                0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110,
            ]
        },
        | '1' => {
            [
                0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
            ]
        },
        | '2' => {
            [
                0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111,
            ]
        },
        | '3' => {
            [
                0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110,
            ]
        },
        | '4' => {
            [
                0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010,
            ]
        },
        | '5' => {
            [
                0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110,
            ]
        },
        | '6' => {
            [
                0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110,
            ]
        },
        | '7' => {
            [
                0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000,
            ]
        },
        | '8' => {
            [
                0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110,
            ]
        },
        | '9' => {
            [
                0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100,
            ]
        },
        | 'A' => {
            [
                0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
            ]
        },
        | 'B' => {
            [
                0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110,
            ]
        },
        | 'C' => {
            [
                0b01111, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b01111,
            ]
        },
        | 'D' => {
            [
                0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110,
            ]
        },
        | 'E' => {
            [
                0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111,
            ]
        },
        | 'F' => {
            [
                0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000,
            ]
        },
        | 'G' => {
            [
                0b01111, 0b10000, 0b10000, 0b10111, 0b10001, 0b10001, 0b01111,
            ]
        },
        | 'H' => {
            [
                0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
            ]
        },
        | 'I' => {
            [
                0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
            ]
        },
        | 'J' => {
            [
                0b00111, 0b00010, 0b00010, 0b00010, 0b10010, 0b10010, 0b01100,
            ]
        },
        | 'K' => {
            [
                0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001,
            ]
        },
        | 'L' => {
            [
                0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111,
            ]
        },
        | 'M' => {
            [
                0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001,
            ]
        },
        | 'N' => {
            [
                0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001,
            ]
        },
        | 'O' => {
            [
                0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
            ]
        },
        | 'P' => {
            [
                0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000,
            ]
        },
        | 'Q' => {
            [
                0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10001, 0b01101,
            ]
        },
        | 'R' => {
            [
                0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001,
            ]
        },
        | 'S' => {
            [
                0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110,
            ]
        },
        | 'T' => {
            [
                0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100,
            ]
        },
        | 'U' => {
            [
                0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
            ]
        },
        | 'V' => {
            [
                0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100,
            ]
        },
        | 'W' => {
            [
                0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001,
            ]
        },
        | 'X' => {
            [
                0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001,
            ]
        },
        | 'Y' => {
            [
                0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100,
            ]
        },
        | 'Z' => {
            [
                0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111,
            ]
        },
        | '<' => {
            [
                0b00010, 0b00100, 0b01000, 0b10000, 0b01000, 0b00100, 0b00010,
            ]
        },
        | '>' => {
            [
                0b01000, 0b00100, 0b00010, 0b00001, 0b00010, 0b00100, 0b01000,
            ]
        },
        | '[' => {
            [
                0b11110, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11110,
            ]
        },
        | ']' => {
            [
                0b01111, 0b00001, 0b00001, 0b00001, 0b00001, 0b00001, 0b01111,
            ]
        },
        | '%' => {
            [
                0b11001, 0b11010, 0b00100, 0b01000, 0b01011, 0b10011, 0b00000,
            ]
        },
        | '/' => {
            [
                0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b00000, 0b00000,
            ]
        },
        | '\\' => {
            [
                0b10000, 0b01000, 0b00100, 0b00010, 0b00001, 0b00000, 0b00000,
            ]
        },
        | '-' => {
            [
                0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000,
            ]
        },
        | '+' => {
            [
                0b00000, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0b00000,
            ]
        },
        | '=' => {
            [
                0b00000, 0b11111, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000,
            ]
        },
        | '.' => {
            [
                0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b01100, 0b01100,
            ]
        },
        | ',' => {
            [
                0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b01100, 0b00100,
            ]
        },
        | ':' => {
            [
                0b00000, 0b01100, 0b01100, 0b00000, 0b01100, 0b01100, 0b00000,
            ]
        },
        | '?' => {
            [
                0b01110, 0b10001, 0b00010, 0b00100, 0b00100, 0b00000, 0b00100,
            ]
        },
        | '(' => {
            [
                0b00100, 0b01000, 0b10000, 0b10000, 0b10000, 0b01000, 0b00100,
            ]
        },
        | ')' => {
            [
                0b00100, 0b00010, 0b00001, 0b00001, 0b00001, 0b00010, 0b00100,
            ]
        },
        | '$' => {
            [
                0b00100, 0b01111, 0b10100, 0b01110, 0b00101, 0b11110, 0b00100,
            ]
        },
        | '#' => {
            [
                0b01010, 0b01010, 0b11111, 0b01010, 0b11111, 0b01010, 0b01010,
            ]
        },
        | '|' => {
            [
                0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100,
            ]
        },
        | '*' => {
            [
                0b00000, 0b10101, 0b01110, 0b11111, 0b01110, 0b10101, 0b00000,
            ]
        },
        | '^' => {
            [
                0b00100, 0b01010, 0b10001, 0b00000, 0b00000, 0b00000, 0b00000,
            ]
        },
        | '!' => {
            [
                0b00100, 0b00100, 0b00100, 0b00100, 0b00000, 0b00100, 0b00000,
            ]
        },
        | ' ' => [0; 7],
        | '▼' | '▽' => {
            [
                0b00000, 0b11111, 0b11111, 0b01110, 0b01110, 0b00100, 0b00000,
            ]
        },
        | '▲' | '△' => {
            [
                0b00000, 0b00100, 0b01110, 0b01110, 0b11111, 0b11111, 0b00000,
            ]
        },
        | '▶' | '▷' => {
            [
                0b00000, 0b11000, 0b11110, 0b11111, 0b11110, 0b11000, 0b00000,
            ]
        },
        | '◀' | '◁' => {
            [
                0b00000, 0b00011, 0b01111, 0b11111, 0b01111, 0b00011, 0b00000,
            ]
        },
        | '↑' => {
            [
                0b00100, 0b01110, 0b10101, 0b00100, 0b00100, 0b00100, 0b00000,
            ]
        },
        | '↓' => {
            [
                0b00000, 0b00100, 0b00100, 0b00100, 0b10101, 0b01110, 0b00100,
            ]
        },
        | '←' => {
            [
                0b00000, 0b00100, 0b01000, 0b11111, 0b01000, 0b00100, 0b00000,
            ]
        },
        | '→' => {
            [
                0b00000, 0b00100, 0b00010, 0b11111, 0b00010, 0b00100, 0b00000,
            ]
        },
        | '•' | '·' => {
            [
                0b00000, 0b00000, 0b01110, 0b01110, 0b01110, 0b00000, 0b00000,
            ]
        },
        | '✓' | '✔' => {
            [
                0b00000, 0b00001, 0b00011, 0b10010, 0b01100, 0b00100, 0b00000,
            ]
        },
        | '✗' | '✕' | '✖' => {
            [
                0b10001, 0b11011, 0b01110, 0b00100, 0b01110, 0b11011, 0b10001,
            ]
        },
        | '_' => {
            [
                0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b11111,
            ]
        },
        | ';' => {
            [
                0b00000, 0b01100, 0b01100, 0b00000, 0b01100, 0b00100, 0b01000,
            ]
        },
        | '~' => {
            [
                0b00000, 0b01001, 0b10110, 0b00000, 0b00000, 0b00000, 0b00000,
            ]
        },
        | '&' => {
            [
                0b01100, 0b10010, 0b01100, 0b10010, 0b10101, 0b10010, 0b01101,
            ]
        },
        | '@' => {
            [
                0b01110, 0b10001, 0b10111, 0b10101, 0b10110, 0b10000, 0b01111,
            ]
        },
        | '"' | '“' | '”' => {
            [
                0b10100, 0b10100, 0b10100, 0b00000, 0b00000, 0b00000, 0b00000,
            ]
        },
        | '\'' | '`' | '‘' | '’' => {
            [
                0b00100, 0b00100, 0b01000, 0b00000, 0b00000, 0b00000, 0b00000,
            ]
        },
        | '{' => {
            [
                0b00010, 0b00100, 0b00100, 0b01000, 0b00100, 0b00100, 0b00010,
            ]
        },
        | '}' => {
            [
                0b01000, 0b00100, 0b00100, 0b00010, 0b00100, 0b00100, 0b01000,
            ]
        },
        | '€' => {
            [
                0b01110, 0b10001, 0b11100, 0b10000, 0b11100, 0b10001, 0b01110,
            ]
        },
        | '£' => {
            [
                0b00110, 0b01001, 0b01000, 0b11100, 0b01000, 0b01001, 0b11111,
            ]
        },
        | '¥' => {
            [
                0b10001, 0b01010, 0b00100, 0b11111, 0b00100, 0b11111, 0b00100,
            ]
        },
        | '°' => {
            [
                0b01100, 0b10010, 0b01100, 0b00000, 0b00000, 0b00000, 0b00000,
            ]
        },
        | '📊' => {
            [
                0b00001, 0b00001, 0b00101, 0b00101, 0b10101, 0b10101, 0b11111,
            ]
        },
        | '📈' => {
            [
                0b00011, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111,
            ]
        },
        | '🔍' | '🔎' => {
            [
                0b01110, 0b10001, 0b10001, 0b01110, 0b00010, 0b00100, 0b01000,
            ]
        },
        | '🚀' => {
            [
                0b00100, 0b01110, 0b01110, 0b11111, 0b10101, 0b01010, 0b00100,
            ]
        },
        | '⚡' => {
            [
                0b00010, 0b00110, 0b01110, 0b11111, 0b00111, 0b00110, 0b00100,
            ]
        },
        | '✨' => {
            [
                0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0b00000, 0b00000,
            ]
        },
        | '🗄' | '💾' => {
            [
                0b11111, 0b10001, 0b11111, 0b10001, 0b11111, 0b10001, 0b11111,
            ]
        },
        | '📦' => {
            [
                0b01110, 0b10101, 0b11111, 0b10101, 0b10101, 0b10001, 0b11111,
            ]
        },
        | '🎨' => {
            [
                0b01110, 0b10101, 0b11011, 0b10101, 0b10001, 0b01110, 0b00000,
            ]
        },
        | '📄' => {
            [
                0b11100, 0b10010, 0b11110, 0b10010, 0b11110, 0b10000, 0b11111,
            ]
        },
        | '💡' => {
            [
                0b01110, 0b10001, 0b10001, 0b01110, 0b01110, 0b00100, 0b01110,
            ]
        },
        | '⏮' => {
            [
                0b10110, 0b10111, 0b10111, 0b10101, 0b10111, 0b10111, 0b10110,
            ]
        },
        | '⏭' => {
            [
                0b01101, 0b11101, 0b11101, 0b10101, 0b11101, 0b11101, 0b01101,
            ]
        },
        | '🎬' => {
            [
                0b10101, 0b01010, 0b11111, 0b10001, 0b10001, 0b10001, 0b11111,
            ]
        },
        | '🎉' => {
            [
                0b00001, 0b00011, 0b00111, 0b01111, 0b11110, 0b11100, 0b11000,
            ]
        },
        | _ => {
            if ch.is_whitespace() || ch.is_control() {
                [0; 7]
            } else {
                [
                    0b00000, 0b00000, 0b00000, 0b00100, 0b00000, 0b00000, 0b00000,
                ]
            }
        },
    };

    for (row, bits) in bitmap.iter().enumerate() {
        let py = y.saturating_add(row);
        if py >= height {
            break;
        }
        let row_start = py.saturating_mul(width);
        for col in 0..5 {
            let px = x.saturating_add(col);
            if px >= width {
                break;
            }
            let shift = 4usize.saturating_sub(col);
            if (bits & (1 << shift)) != 0
                && let Some(pixel) = buffer.get_mut(row_start.saturating_add(px))
            {
                *pixel = color;
            }
        }
    }
}


/// Fast rectangular fill with solid color
pub fn fill_rect(
    buffer: &mut [u32],
    width: usize,
    height: usize,
    x: usize,
    y: usize,
    w: usize,
    h: usize,
    color: u32,
) {
    let x2 = (x.saturating_add(w)).min(width);
    let y2 = (y.saturating_add(h)).min(height);
    let start_x = x.min(width);
    if start_x < x2 {
        for py in y.min(height)..y2 {
            let row = py.saturating_mul(width);
            let start = row.saturating_add(start_x);
            let end = row.saturating_add(x2);
            if let Some(slice) = buffer.get_mut(start..end) {
                slice.fill(color);
            }
        }
    }
}

/// Fast rectangular fill with alpha blending
pub fn fill_rect_alpha(
    buffer: &mut [u32],
    width: usize,
    height: usize,
    x: usize,
    y: usize,
    w: usize,
    h: usize,
    color: u32,
    alpha_256: u32,
) {
    let x2 = (x.saturating_add(w)).min(width);
    let y2 = (y.saturating_add(h)).min(height);
    let start_x = x.min(width);
    if start_x < x2 {
        for py in y.min(height)..y2 {
            let row = py.saturating_mul(width);
            let start = row.saturating_add(start_x);
            let end = row.saturating_add(x2);
            if let Some(slice) = buffer.get_mut(start..end) {
                for pixel in slice {
                    *pixel = blend_pixel_fast(*pixel, color, alpha_256);
                }
            }
        }
    }
}

/// Draw 1px rectangle outline
pub fn draw_rect_outline(
    buffer: &mut [u32],
    width: usize,
    height: usize,
    x: usize,
    y: usize,
    w: usize,
    h: usize,
    color: u32,
) {
    if w == 0 || h == 0 || x >= width || y >= height {
        return;
    }
    let x2 = (x + w - 1).min(width.saturating_sub(1));
    let y2 = (y + h - 1).min(height.saturating_sub(1));
    for px in x..=x2 {
        buffer[y * width + px] = color;
        buffer[y2 * width + px] = color;
    }
    for py in y..=y2 {
        buffer[py * width + x] = color;
        buffer[py * width + x2] = color;
    }
}

/// Draw horizontal dashed line
pub fn draw_dashed_hline(
    buffer: &mut [u32],
    width: usize,
    height: usize,
    x1: usize,
    x2: usize,
    y: usize,
    color: u32,
    dash_len: usize,
    gap_len: usize,
) {
    if y >= height {
        return;
    }
    let row = y * width;
    let mut px = x1;
    while px < x2 && px < width {
        let seg_end = (px + dash_len).min(x2).min(width);
        for x in px..seg_end {
            buffer[row + x] = color;
        }
        px += dash_len + gap_len;
    }
}
