//! Clean visual GPUI renderers for structured Typst components
//! (tables, grids, callouts, boxes, charts, title slides, and media).
use gpui::prelude::FluentBuilder as _;

use crate::ui::theme::AppTheme;
use crate::ui::theme::RADIUS_MD;
use crate::ui::theme::RADIUS_SM;
use crate::ui::wysiwyg::complex_modal::ComplexElementModal;
use crate::ui::wysiwyg::complex_modal::ComplexModalState;
use crate::ui::wysiwyg::rich_text::render_callout_body;
use crate::ui::wysiwyg::rich_text::render_rich_text;
use gpui::AnyElement;
use gpui::FontWeight;
use gpui::IntoElement;
use gpui::ParentElement as _;
use gpui::Styled;
use gpui::div;
use gpui::px;
use gpui::relative;

/// Render a preview of a complex element from its parsed modal state.
#[must_use]
pub fn render_complex_block(
    theme: AppTheme,
    modal: &ComplexElementModal,
) -> AnyElement {
    let text = theme.text_primary();
    let muted = theme.text_secondary();
    match &modal.state {
        | ComplexModalState::Table {
            cols,
            has_header,
            header_cells,
            rows,
            ..
        } => {
            let mut col = div().w_full().flex().flex_col().gap(px(2.0));
            if *has_header && !header_cells.is_empty() {
                let mut row_el = div().flex().flex_row().gap(px(2.0)).w_full();
                for cell in header_cells {
                    row_el = row_el.child(
                        div()
                            .flex_1()
                            .min_w(px(40.0))
                            .px_2()
                            .py_1()
                            .bg(theme.accent_soft())
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.accent())
                            .child(cell.clone()),
                    );
                }
                col = col.child(row_el);
            }
            for r in rows {
                let mut row_el = div().flex().flex_row().gap(px(2.0)).w_full();
                for c in 0..(*cols).max(r.len()) {
                    row_el = row_el.child(
                        div()
                            .flex_1()
                            .min_w(px(40.0))
                            .px_2()
                            .py_1()
                            .bg(theme.bg_subtle())
                            .rounded(px(3.0))
                            .text_size(px(11.0))
                            .text_color(text)
                            .child(r.get(c).cloned().unwrap_or_default()),
                    );
                }
                col = col.child(row_el);
            }
            col.into_any_element()
        },
        | ComplexModalState::Chart {
            title, items, unit, ..
        } => {
            let max = items
                .iter()
                .map(|(_, v)| v.abs())
                .fold(0.0_f32, f32::max)
                .max(1.0);
            let mut col = div()
                .w_full()
                .rounded(px(RADIUS_SM))
                .bg(theme.bg_subtle())
                .border_1()
                .border_color(theme.border_subtle())
                .p_3()
                .flex()
                .flex_col()
                .gap_2();
            if !title.is_empty() {
                col = col.child(
                    div()
                        .text_size(px(11.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(text)
                        .child(title.clone()),
                );
            }
            for (label, value) in items {
                let pct = (value.abs() / max * 100.0).clamp(4.0, 100.0);
                col = col.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .w(px(88.0))
                                .text_size(px(10.5))
                                .text_color(muted)
                                .child(label.clone()),
                        )
                        .child(
                            div()
                                .flex_1()
                                .h(px(8.0))
                                .rounded(px(4.0))
                                .bg(theme.bg_elevated())
                                .child(
                                    div()
                                        .h_full()
                                        .w(relative(pct / 100.0))
                                        .rounded(px(4.0))
                                        .bg(theme.accent()),
                                ),
                        )
                        .child(
                            div()
                                .w(px(56.0))
                                .text_size(px(10.5))
                                .text_color(text)
                                .child(if unit.is_empty() {
                                    format!("{value:.1}")
                                } else {
                                    format!("{value:.1} {unit}")
                                }),
                        ),
                );
            }
            col.into_any_element()
        },
        | ComplexModalState::Grid { columns, .. } => {
            let mut row_el = div().w_full().flex().flex_row().gap_3().items_start();
            for column in columns {
                row_el = row_el.child(
                    div()
                        .flex_1()
                        .min_w(px(80.0))
                        .rounded(px(RADIUS_SM))
                        .bg(theme.bg_subtle())
                        .p_2()
                        .child(render_rich_text(column, 11.5, text, theme)),
                );
            }
            row_el.into_any_element()
        },
        | ComplexModalState::Callout {
            title,
            body,
            stroke_color,
        } => {
            let accent = crate::ui::theme::parse_color_spec(stroke_color, theme)
                .unwrap_or_else(|| theme.accent());
            div()
                .w_full()
                .rounded(px(RADIUS_SM))
                .bg(crate::ui::theme::with_alpha(accent, 0.10))
                .border_l_2()
                .border_color(accent)
                .px_3()
                .py_2()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .when(!title.is_empty(), |this| {
                    this.child(
                        div()
                            .text_size(px(11.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(accent)
                            .child(title.clone()),
                    )
                })
                .child(render_callout_body(body, theme, accent, 11.5))
                .into_any_element()
        },
        | ComplexModalState::BoxBlock {
            content,
            fill,
            stroke,
            radius,
            ..
        } => {
            let fill_color = crate::ui::theme::parse_color_spec(fill, theme)
                .map(|c| crate::ui::theme::with_alpha(c, 0.14))
                .unwrap_or_else(|| theme.bg_subtle());
            let stroke_color = crate::ui::theme::parse_color_spec(stroke, theme)
                .unwrap_or_else(|| theme.border_color());
            let r = radius
                .trim_end_matches("pt")
                .trim_end_matches("px")
                .parse::<f32>()
                .unwrap_or(6.0);
            div()
                .w_full()
                .rounded(px(r))
                .bg(fill_color)
                .border_1()
                .border_color(stroke_color)
                .p_3()
                .child(render_rich_text(content, 12.0, text, theme))
                .into_any_element()
        },
        | ComplexModalState::Link { url, label } => {
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(theme.accent_cyan())
                        .child(format!("↗ {label}")),
                )
                .child(
                    div()
                        .text_size(px(10.0))
                        .text_color(theme.text_muted())
                        .child(url.clone()),
                )
                .into_any_element()
        },
        | ComplexModalState::TitleSlide {
            title,
            subtitle,
            author,
            date,
            version,
            institution,
            ..
        } => {
            div()
                .w_full()
                .flex()
                .flex_col()
                .items_center()
                .gap_1()
                .py_3()
                .child(
                    div()
                        .text_size(px(20.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(text)
                        .child(title.clone()),
                )
                .when(!subtitle.is_empty(), |this| {
                    this.child(
                        div()
                            .text_size(px(13.0))
                            .text_color(muted)
                            .child(subtitle.clone()),
                    )
                })
                .when(!author.is_empty() || !date.is_empty(), |this| {
                    this.child(
                        div().text_size(px(11.0)).text_color(muted).child(
                            [
                                author.clone(),
                                institution.clone(),
                                date.clone(),
                                version.clone(),
                            ]
                            .into_iter()
                            .filter(|s| !s.is_empty())
                            .collect::<Vec<_>>()
                            .join(" · "),
                        ),
                    )
                })
                .into_any_element()
        },
        | ComplexModalState::Badge {
            label,
            fill,
            text_color,
        } => {
            let bg = crate::ui::theme::parse_color_spec(fill, theme)
                .unwrap_or_else(|| theme.accent_soft());
            let fg = crate::ui::theme::parse_color_spec(text_color, theme)
                .unwrap_or_else(|| theme.accent());
            div()
                .child(
                    div()
                        .px_3()
                        .py_1()
                        .rounded(px(999.0))
                        .bg(bg)
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(fg)
                        .child(label.clone()),
                )
                .into_any_element()
        },
        | ComplexModalState::Video {
            source,
            caption,
            duration,
            ..
        } => {
            div()
                .w_full()
                .rounded(px(RADIUS_MD))
                .bg(theme.code_bg())
                .border_1()
                .border_color(theme.border_subtle())
                .p_4()
                .flex()
                .flex_col()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .w(px(44.0))
                        .h(px(44.0))
                        .rounded(px(999.0))
                        .bg(theme.accent_soft())
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_color(theme.accent())
                        .child("▶"),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(text)
                        .child(if caption.is_empty() {
                            source.clone()
                        } else {
                            caption.clone()
                        }),
                )
                .child(
                    div()
                        .text_size(px(10.0))
                        .text_color(theme.text_muted())
                        .child(format!("{source} · {duration}")),
                )
                .into_any_element()
        },
        | ComplexModalState::Audio {
            source,
            is_player,
            title,
            artist,
            autoplay,
            loop_playback,
            volume,
            ..
        } => {
            div()
                .w_full()
                .rounded(px(RADIUS_SM))
                .bg(theme.bg_subtle())
                .border_1()
                .border_color(theme.border_subtle())
                .px_3()
                .py_2()
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .w(px(28.0))
                        .h(px(28.0))
                        .rounded(px(999.0))
                        .bg(theme.accent_soft())
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_color(theme.accent())
                        .child("♪"),
                )
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap(px(1.0))
                        .child(div().text_size(px(11.5)).text_color(text).child(
                            if title.is_empty() {
                                source.clone()
                            } else {
                                title.clone()
                            },
                        ))
                        .child(
                            div()
                                .text_size(px(10.0))
                                .text_color(theme.text_muted())
                                .child(format!(
                                    "{} · {} · {}",
                                    if artist.is_empty() {
                                        "Audio"
                                    } else {
                                        artist
                                    },
                                    if *is_player {
                                        "player"
                                    } else {
                                        "inline"
                                    },
                                    format_args!(
                                        "{}{}vol {:.0}%",
                                        if *autoplay {
                                            "autoplay · "
                                        } else {
                                            ""
                                        },
                                        if *loop_playback {
                                            "loop · "
                                        } else {
                                            ""
                                        },
                                        volume * 100.0
                                    )
                                )),
                        ),
                )
                .into_any_element()
        },
    }
}
