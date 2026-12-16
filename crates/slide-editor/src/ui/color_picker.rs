//! Reusable visual color picker dialog (palette grid + hue strip + shades +
//! alpha + hex fine-tuning). Rendered as an overlay above modals.

use crate::app::ColorPickerEdit;
use crate::app::ColorTarget;
use crate::app::Message;
use crate::app::SlideEditorApp;
use crate::model::background::BackgroundColor;
use crate::ui::modals::ModalInputs;
use crate::ui::theme::RADIUS_SM;
use crate::ui::widgets::Dispatcher;
use crate::ui::widgets::danger_button;
use crate::ui::widgets::modal_shell;
use crate::ui::widgets::primary_button;
use crate::ui::widgets::secondary_button;
use crate::ui::widgets::section_label;
use crate::ui::widgets::text_input;
use gpui::AnyElement;
use gpui::Hsla;
use gpui::InteractiveElement as _;
use gpui::ParentElement as _;
use gpui::StatefulInteractiveElement as _;
use gpui::Styled;
use gpui::div;
use gpui::px;

const PALETTE_PRESETS: &[(&str, &str)] = &[
    ("Slate", "#0f172a"),
    ("Navy", "#1e293b"),
    ("Indigo", "#4f46e5"),
    ("Ocean", "#0ea5e9"),
    ("Cyan", "#06b6d4"),
    ("Emerald", "#059669"),
    ("Amber", "#d97706"),
    ("Rose", "#e11d48"),
    ("Violet", "#7c3aed"),
    ("White", "#ffffff"),
];

fn hsla_from_color(color: &BackgroundColor) -> Hsla {
    let (r, g, b) = color.rgb();
    let a = ((f32::from(color.alpha.min(100)) / 100.0) * 255.0).round() as u32;
    gpui::rgba((u32::from(r) << 24) | (u32::from(g) << 16) | (u32::from(b) << 8) | (a & 0xff))
        .into()
}

fn swatch_click(
    dispatch: &Dispatcher,
    color: BackgroundColor,
) -> impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static {
    let d = dispatch.clone();
    move |_, window, cx| {
        d.send(
            Message::ColorPicker(ColorPickerEdit::SetColor(color.clone())),
            window,
            cx,
        );
    }
}

/// Render the visual color picker overlay when open.
#[must_use]
pub fn render_color_picker(
    app: &SlideEditorApp,
    inputs: &ModalInputs<'_>,
    dispatch: &Dispatcher,
) -> Option<AnyElement> {
    let state = app.color_picker.as_ref()?;
    let theme = app.theme;
    let current = &state.color;
    let current_hex = current.css_hex();
    let (cr, cg, cb) = current.rgb();
    let alpha = current.alpha.min(100);
    let hue = state.hue.rem_euclid(360.0);

    // Header preview
    let preview = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .w_full()
        .child(
            div()
                .w(px(72.0))
                .h(px(48.0))
                .flex_shrink_0()
                .rounded(px(10.0))
                .bg(hsla_from_color(current))
                .border_1()
                .border_color(theme.border_strong()),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .text_size(px(15.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.text_primary())
                        .child(format!("{current_hex} · {alpha}%")),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(theme.text_muted())
                        .child(format!(
                            "RGB({cr}, {cg}, {cb}) · Typst {}",
                            current.to_typst()
                        )),
                ),
        );

    // Hue strip (12 visual hue swatches)
    let mut hue_row = div().flex().flex_row().items_center().gap(px(4.0));
    for idx in 0..12 {
        let h = idx as f32 * 30.0;
        let color = BackgroundColor::from_hsv(h, 0.82, 0.98, 100);
        let active = {
            let diff = (hue - h).abs() % 360.0;
            diff < 15.0 || (360.0 - diff) < 15.0
        };
        let d = dispatch.clone();
        hue_row = hue_row.child(
            div()
                .id(("cp-hue", idx as usize))
                .w(px(27.0))
                .h(px(24.0))
                .rounded(px(6.0))
                .bg(hsla_from_color(&color))
                .border_2()
                .border_color(if active {
                    theme.accent()
                } else {
                    theme.border_subtle()
                })
                .cursor_pointer()
                .hover(|s| s.border_color(theme.accent()))
                .on_click(move |_, window, cx| {
                    d.send(Message::ColorPicker(ColorPickerEdit::SetHue(h)), window, cx);
                }),
        );
    }

    // Shades grid: 8 saturation columns × 5 value rows for the active hue
    let saturations = [1.0_f32, 0.88, 0.76, 0.64, 0.52, 0.40, 0.28, 0.14];
    let values = [1.0_f32, 0.84, 0.68, 0.52, 0.36];
    let mut shades = div().flex().flex_col().gap(px(4.0));
    for (row_idx, val) in values.iter().enumerate() {
        let mut row = div().flex().flex_row().gap(px(4.0));
        for (col_idx, sat) in saturations.iter().enumerate() {
            let color = BackgroundColor::from_hsv(hue, *sat, *val, alpha);
            let active = color.css_hex().eq_ignore_ascii_case(&current_hex);
            let idx = row_idx * saturations.len() + col_idx;
            row = row.child(
                div()
                    .id(("cp-shade", idx))
                    .w(px(44.0))
                    .h(px(22.0))
                    .rounded(px(5.0))
                    .bg(hsla_from_color(&color))
                    .border_2()
                    .border_color(if active {
                        theme.accent()
                    } else {
                        theme.border_subtle()
                    })
                    .cursor_pointer()
                    .hover(|s| s.border_color(theme.accent()))
                    .on_click(swatch_click(dispatch, color)),
            );
        }
        shades = shades.child(row);
    }

    // Neutral grayscale strip
    let mut neutrals = div().flex().flex_row().items_center().gap(px(4.0));
    for idx in 0..9 {
        let v = 1.0 - (idx as f32 / 8.0);
        let color = BackgroundColor::from_hsv(0.0, 0.0, v, alpha);
        let active = color.css_hex().eq_ignore_ascii_case(&current_hex);
        neutrals = neutrals.child(
            div()
                .id(("cp-neutral", idx as usize))
                .w(px(38.0))
                .h(px(20.0))
                .rounded(px(5.0))
                .bg(hsla_from_color(&color))
                .border_2()
                .border_color(if active {
                    theme.accent()
                } else {
                    theme.border_subtle()
                })
                .cursor_pointer()
                .hover(|s| s.border_color(theme.accent()))
                .on_click(swatch_click(dispatch, color)),
        );
    }

    // Curated presets
    let mut presets = div()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(px(5.0));
    for (idx, (_name, hex)) in PALETTE_PRESETS.iter().enumerate() {
        let color = BackgroundColor::with_alpha(hex, alpha);
        let active = color.css_hex().eq_ignore_ascii_case(&current_hex);
        presets = presets.child(
            div()
                .id(("cp-preset", idx))
                .w(px(26.0))
                .h(px(24.0))
                .rounded(px(6.0))
                .bg(hsla_from_color(&color))
                .border_2()
                .border_color(if active {
                    theme.accent()
                } else {
                    theme.border_strong()
                })
                .cursor_pointer()
                .hover(|s| s.border_color(theme.accent()))
                .on_click(swatch_click(dispatch, color)),
        );
    }

    // Custom hex + alpha inputs
    let mut custom_row = div().flex().flex_row().items_center().gap(px(6.0)).w_full();
    if let Some(hex_state) = inputs.inputs.get("cp_hex") {
        custom_row = custom_row.child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .flex_1()
                .min_w(px(0.0))
                .child(section_label("HEX", theme))
                .child(text_input(hex_state)),
        );
    }
    if let Some(alpha_state) = inputs.inputs.get("cp_alpha") {
        custom_row = custom_row.child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .w(px(64.0))
                .child(section_label("ALPHA", theme))
                .child(text_input(alpha_state)),
        );
    }
    custom_row = custom_row.child(
        div()
            .pt(px(16.0))
            .text_size(px(10.0))
            .text_color(theme.text_muted())
            .child("%"),
    );
    let mut alpha_row = div().flex().flex_row().items_center().gap(px(4.0));
    alpha_row = alpha_row.child(
        div()
            .text_size(px(10.0))
            .text_color(theme.text_muted())
            .child("Opacity:"),
    );
    for pct in [0_u8, 25, 50, 75, 100] {
        let d = dispatch.clone();
        alpha_row = alpha_row.child(
            div()
                .id(("cp-alpha-quick", usize::from(pct)))
                .h(px(22.0))
                .px(px(8.0))
                .rounded(px(RADIUS_SM))
                .border_1()
                .border_color(if alpha == pct {
                    theme.accent()
                } else {
                    theme.border_subtle()
                })
                .bg(if alpha == pct {
                    theme.accent_soft()
                } else {
                    theme.bg_subtle()
                })
                .flex()
                .items_center()
                .text_size(px(10.0))
                .text_color(if alpha == pct {
                    theme.accent()
                } else {
                    theme.text_secondary()
                })
                .cursor_pointer()
                .hover(|s| s.bg(theme.hover_bg()))
                .on_click(move |_, window, cx| {
                    d.send(
                        Message::ColorPicker(ColorPickerEdit::SetAlpha(pct)),
                        window,
                        cx,
                    );
                })
                .child(format!("{pct}%")),
        );
    }

    let can_clear = state.has_existing
        && matches!(
            state.target,
            ColorTarget::SlideTextColor | ColorTarget::ElementTextColor { .. }
        );
    let mut footer = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .w_full()
        .pt(px(4.0));
    if can_clear {
        footer = footer.child(danger_button(
            "cp-clear",
            "Remove color",
            dispatch,
            Message::ColorPicker(ColorPickerEdit::Clear),
        ));
    }
    footer = footer
        .child(div().flex_1())
        .child(secondary_button(
            "cp-cancel",
            "Cancel",
            dispatch,
            Message::ColorPicker(ColorPickerEdit::Cancel),
        ))
        .child(primary_button(
            "cp-apply",
            "Apply color",
            dispatch,
            Message::ColorPicker(ColorPickerEdit::Apply),
        ));

    let content = div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .w_full()
        .child(preview)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(5.0))
                .child(section_label("HUE", theme))
                .child(hue_row),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(5.0))
                .child(section_label("SHADES", theme))
                .child(shades),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(5.0))
                .child(section_label("NEUTRALS", theme))
                .child(neutrals),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(5.0))
                .child(section_label("PRESETS", theme))
                .child(presets),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .w_full()
                .child(custom_row)
                .child(alpha_row),
        )
        .child(div().w_full().h(px(1.0)).bg(theme.border_subtle()))
        .child(footer);

    Some(modal_shell(
        "modal-color-picker",
        theme,
        460.0,
        state.title.clone(),
        Some("Pick a color from the visual palette or fine-tune hex & opacity.".to_string()),
        dispatch,
        Message::ColorPicker(ColorPickerEdit::Cancel),
        content,
    ))
}
