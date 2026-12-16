//! Bottom status bar with slide counter, compiler status, and document stats (GPUI).
use gpui::prelude::FluentBuilder as _;

use crate::app::CompilationStatus;
use crate::app::EditorMode;
use crate::app::Message;
use crate::document::DocumentFormat;
use crate::ui::theme::AppTheme;
use crate::ui::widgets::Dispatcher;
use crate::ui::widgets::badge;
use crate::ui::widgets::icon_button;
use gpui::AnyElement;
use gpui::FontWeight;
use gpui::InteractiveElement as _;
use gpui::IntoElement;
use gpui::ParentElement as _;
use gpui::StatefulInteractiveElement as _;
use gpui::Styled;
use gpui::div;
use gpui::px;
use gpui::relative;
use gpui_kit_assets::IconName;

/// Properties for the status bar.
pub struct StatusBarProps<'a> {
    pub theme: AppTheme,
    pub active_slide: usize,
    pub total_slides: usize,
    pub format: DocumentFormat,
    pub mode: EditorMode,
    pub status: &'a CompilationStatus,
    pub chars: usize,
    pub words: usize,
    pub zoom_percent: u32,
    pub speaking_wpm: u32,
    pub window_width: f32,
    pub is_dirty: bool,
}

/// Render the bottom status bar.
#[must_use]
pub fn render_statusbar(
    props: StatusBarProps<'_>,
    dispatch: &Dispatcher,
) -> AnyElement {
    let theme = props.theme;
    let compact = props.window_width < 900.0;
    let muted = theme.text_muted();

    let (status_color, status_text, status_detail) = match props.status {
        | CompilationStatus::Ready => (theme.success(), "Ready", None),
        | CompilationStatus::Compiling => (theme.warning(), "Compiling…", None),
        | CompilationStatus::Error(diag) => {
            (
                theme.danger(),
                "Compile error",
                Some(diag.message.lines().next().unwrap_or("").to_string()),
            )
        },
    };

    let left = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .min_w(px(0.0))
        .child(
            div()
                .text_size(px(11.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.text_secondary())
                .whitespace_nowrap()
                .child(format!(
                    "Slide {} / {}",
                    props.active_slide + 1,
                    props.total_slides.max(1)
                )),
        )
        .when(!compact, |this| {
            this.child(div().w(px(1.0)).h(px(12.0)).bg(theme.border_color()))
                .child(badge(
                    match props.format {
                        | DocumentFormat::Typst => "Typst",
                        | DocumentFormat::SlidePackage => "Package",
                    },
                    theme.text_secondary(),
                    theme.bg_subtle(),
                ))
                .child(badge(
                    match props.mode {
                        | EditorMode::LivePreview => "Live Preview",
                        | EditorMode::FocusMode => "Focus",
                        | EditorMode::SourceMode => "Source",
                    },
                    theme.accent(),
                    theme.accent_soft(),
                ))
        })
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(5.0))
                .min_w(px(0.0))
                .child(
                    div()
                        .w(px(6.0))
                        .h(px(6.0))
                        .rounded(px(999.0))
                        .bg(status_color),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(status_color)
                        .whitespace_nowrap()
                        .child(status_text),
                )
                .when_some(status_detail, |this, detail| {
                    this.child(
                        div()
                            .max_w(px(240.0))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(10.5))
                            .text_color(theme.danger())
                            .child(detail),
                    )
                }),
        );

    let mut right = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .flex_shrink_0()
        .text_size(px(10.5))
        .text_color(muted);

    if !compact {
        right = right
            .child(format!("{} words", props.words))
            .child(format!("{} chars", props.chars))
            .child(div().w(px(1.0)).h(px(12.0)).bg(theme.border_color()))
            .child(
                div()
                    .id("status-pace")
                    .h(px(20.0))
                    .px(px(7.0))
                    .rounded(px(5.0))
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .text_size(px(10.5))
                    .text_color(theme.text_secondary())
                    .cursor_pointer()
                    .hover(|s| s.bg(theme.hover_bg()))
                    .on_click({
                        let d = dispatch.clone();
                        move |_, window, cx| {
                            d.send(Message::CycleSpeakingPace, window, cx);
                        }
                    })
                    .child(format!("{} wpm", props.speaking_wpm)),
            )
            .child(div().w(px(1.0)).h(px(12.0)).bg(theme.border_color()));
    }

    right = right
        .child(icon_button(
            "status-zoom-out",
            IconName::Minus,
            "Zoom out (Ctrl+-)",
            dispatch,
            Message::ZoomOut,
        ))
        .child(
            div()
                .id("status-zoom-reset")
                .h(px(20.0))
                .px(px(6.0))
                .rounded(px(5.0))
                .flex()
                .items_center()
                .text_size(px(10.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.text_secondary())
                .cursor_pointer()
                .hover(|s| s.bg(theme.hover_bg()))
                .on_click({
                    let d = dispatch.clone();
                    move |_, window, cx| {
                        d.send(Message::ResetZoom, window, cx);
                    }
                })
                .child(format!("{}%", props.zoom_percent)),
        )
        .child(icon_button(
            "status-zoom-in",
            IconName::Plus,
            "Zoom in (Ctrl+=)",
            dispatch,
            Message::ZoomIn,
        ));

    let _ = relative;
    div()
        .w_full()
        .h(px(26.0))
        .flex_shrink_0()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .px(px(12.0))
        .bg(theme.bg_surface_solid())
        .border_t_1()
        .border_color(theme.border_subtle())
        .child(left)
        .child(right)
        .into_any_element()
}

/// Compatibility wrapper for the layout smoke test.
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn view_statusbar(
    theme: AppTheme,
    active_slide: usize,
    total_slides: usize,
    format: DocumentFormat,
    mode: EditorMode,
    status: &CompilationStatus,
    chars: usize,
    words: usize,
    zoom_percent: u32,
    speaking_wpm: u32,
    window_width: f32,
    is_dirty: bool,
) -> AnyElement {
    render_statusbar(
        StatusBarProps {
            theme,
            active_slide,
            total_slides,
            format,
            mode,
            status,
            chars,
            words,
            zoom_percent,
            speaking_wpm,
            window_width,
            is_dirty,
        },
        &Dispatcher::noop(),
    )
}
