//! Top navigation bar, mode switcher, and quick formatting tools.

use crate::app::EditorMode;
use crate::app::Message;
use crate::document::DocumentFormat;
use crate::ui::theme::AppTheme;
use crate::ui::theme::RADIUS_FULL;
use crate::ui::theme::RADIUS_XS;
use crate::ui::theme::{
    self,
};
use iced::Alignment;
use iced::Element;
use iced::Length;
use iced::widget::Space;
use iced::widget::button;
use iced::widget::container;
use iced::widget::row;
use iced::widget::scrollable;
use iced::widget::text;
use iced::widget::tooltip;

/// Baseline reference window width for 1.0x proportional scaling
pub const BASE_WINDOW_WIDTH: f32 = 1280.0;

/// Breakpoint widths for responsive toolbar layout
const COMPACT_BREAKPOINT: f32 = 1180.0;
const NARROW_BREAKPOINT: f32 = 920.0;
const TINY_BREAKPOINT: f32 = 680.0;

/// Render the primary top toolbar with responsive layout and proportional scaling
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn view_toolbar<'a>(
    theme: AppTheme,
    title: &'a str,
    format: DocumentFormat,
    is_dirty: bool,
    mode: EditorMode,
    sidebar_visible: bool,
    inspector_visible: bool,
    can_undo: bool,
    can_redo: bool,
    window_width: f32,
    has_editable_source: bool,
) -> Element<'a, Message> {
    let is_compact = window_width < COMPACT_BREAKPOINT;
    let is_narrow = window_width < NARROW_BREAKPOINT;
    let is_tiny = window_width < TINY_BREAKPOINT;

    // Continuous proportional scale factor based on window width
    let scale = (window_width / BASE_WINDOW_WIDTH).clamp(0.48, 1.15);

    // Dynamic proportional sizing helpers (returning f32 for iced Pixels / Padding)
    let scale_font =
        |base: f32, min: f32, max: f32| -> f32 { (base * scale).clamp(min, max).round() };
    let scale_pad = |base: f32, min: f32| -> f32 { (base * scale).max(min).round() };
    let scale_spacing = |base: f32, min: f32| -> f32 { (base * scale).max(min).round() };

    let tb_font = scale_font(if is_compact { 11.0 } else { 12.0 }, 7.5, 13.0);
    let tb_pad_v = scale_pad(if is_compact { 4.0 } else { 5.0 }, 2.0);
    let tb_pad_h = scale_pad(if is_compact { 7.0 } else { 10.0 }, 3.0);
    let tb_pad = [tb_pad_v, tb_pad_h];
    let tb_spacing = scale_spacing(if is_compact { 3.0 } else { 6.0 }, 1.0);

    // 1. Left section: Outline toggle, document title, format badge
    let outline_label = if is_narrow {
        if sidebar_visible { "<" } else { ">" }
    } else if sidebar_visible {
        "< Outline"
    } else {
        "> Outline"
    };
    let outline_font = scale_font(12.0, 7.5, 13.0);
    let outline_pad = [
        tb_pad_v,
        if is_narrow {
            scale_pad(6.0, 2.0)
        } else {
            scale_pad(11.0, 3.0)
        },
    ];
    let outline_btn = button(text(outline_label).size(outline_font))
        .style(move |_theme, _status| theme::subtle_button_style(theme, sidebar_visible))
        .padding(outline_pad)
        .on_press(Message::ToggleSidebar);

    let display_title = if is_narrow {
        let max_chars = if is_tiny { 8 } else { 16 };
        if title.chars().count() > max_chars {
            let truncated: String = title.chars().take(max_chars.saturating_sub(3)).collect();
            format!("{truncated}...")
        } else {
            title.to_string()
        }
    } else {
        title.to_string()
    };
    let doc_title_font = scale_font(if is_narrow { 11.0 } else { 13.0 }, 8.0, 14.0);
    let doc_title = text(display_title)
        .size(doc_title_font)
        .color(theme.text_primary());

    let badge_bg = match format {
        | DocumentFormat::Typst => theme.accent(),
        | DocumentFormat::SlidePackage => theme.success(),
    };

    let badge_font = scale_font(9.0, 6.0, 10.0);
    let badge_pad = [scale_pad(2.0, 1.0), scale_pad(7.0, 2.0)];
    let format_badge = container(
        text(format.extension().to_uppercase())
            .size(badge_font)
            .color(iced::Color::WHITE),
    )
    .padding(badge_pad)
    .style(move |_| {
        container::Style {
            background: Some(iced::Background::Color(badge_bg)),
            border: iced::border::rounded(RADIUS_FULL),
            ..container::Style::default()
        }
    });

    let mut left_bar = row![outline_btn, doc_title]
        .spacing(scale_spacing(if is_narrow { 4.0 } else { 10.0 }, 2.0))
        .align_y(Alignment::Center);

    if is_dirty {
        let dot_size = (7.0 * scale).clamp(3.5, 7.0);
        let dirty_dot = container(
            Space::new()
                .width(Length::Fixed(dot_size))
                .height(Length::Fixed(dot_size)),
        )
        .style(move |_| {
            container::Style {
                background: Some(iced::Background::Color(theme.warning())),
                border: iced::border::rounded(RADIUS_FULL),
                shadow: iced::Shadow {
                    color: theme.warning().scale_alpha(0.4),
                    offset: iced::Vector::ZERO,
                    blur_radius: 4.0,
                },
                ..container::Style::default()
            }
        });
        left_bar = left_bar.push(dirty_dot);
    }

    if !is_tiny {
        left_bar = left_bar.push(format_badge);
    }

    // 2. Center section: Segmented Mode Switcher
    let (live_label, focus_label, source_label) = if is_narrow {
        ("Live", "Focus", "Source")
    } else {
        ("Live Preview", "Focus Mode", "Source Code")
    };

    let mode_font = scale_font(if is_narrow { 11.0 } else { 12.0 }, 7.5, 13.0);
    let mode_pad_h = if is_narrow {
        scale_pad(8.0, 3.0)
    } else {
        scale_pad(14.0, 4.0)
    };
    let mode_btn_pad = [tb_pad_v, mode_pad_h];

    let live_btn = button(text(live_label).size(mode_font))
        .style(move |_theme, _status| {
            theme::segmented_button_style(theme, mode == EditorMode::LivePreview)
        })
        .padding(mode_btn_pad)
        .on_press(Message::SwitchMode(EditorMode::LivePreview));

    let focus_btn = button(text(focus_label).size(mode_font))
        .style(move |_theme, _status| {
            theme::segmented_button_style(theme, mode == EditorMode::FocusMode)
        })
        .padding(mode_btn_pad)
        .on_press(Message::SwitchMode(EditorMode::FocusMode));

    let source_btn = button(text(source_label).size(mode_font))
        .style(move |_theme, _status| {
            theme::segmented_button_style(theme, mode == EditorMode::SourceMode)
        })
        .padding(mode_btn_pad)
        .on_press(Message::SwitchMode(EditorMode::SourceMode));

    let segmented_bar = container(
        row![live_btn, focus_btn, source_btn]
            .spacing(scale_spacing(2.0, 1.0))
            .align_y(Alignment::Center),
    )
    .padding([scale_pad(2.0, 1.0), scale_pad(2.0, 1.0)])
    .style(move |_| theme::segmented_pill_container_style(theme));

    let mode_switcher: Element<'a, Message> = if has_editable_source {
        segmented_bar.into()
    } else {
        container(
            row![
                container(
                    text("VECTOR")
                        .size(scale_font(9.0, 6.0, 10.0))
                        .color(iced::Color::WHITE),
                )
                .padding([scale_pad(1.0, 1.0), scale_pad(6.0, 2.0)])
                .style(move |_| {
                    container::Style {
                        background: Some(iced::Background::Color(theme.accent())),
                        border: iced::border::rounded(RADIUS_FULL),
                        ..container::Style::default()
                    }
                }),
                text("Protected Presentation (Read-Only)")
                    .size(scale_font(12.0, 8.0, 13.0))
                    .color(theme.text_primary()),
            ]
            .spacing(scale_spacing(6.0, 2.0))
            .align_y(Alignment::Center),
        )
        .padding([scale_pad(3.0, 1.0), scale_pad(10.0, 3.0)])
        .style(move |_| theme::segmented_pill_container_style(theme))
        .into()
    };

    // 3. Right section: Quick actions with responsive labels and proportional scaling
    let new_window_btn = button(
        text(if is_compact {
            "+ Win"
        } else {
            "+ Window"
        })
        .size(tb_font),
    )
    .style(move |_theme, _status| theme::subtle_button_style(theme, false))
    .padding(tb_pad)
    .on_press(Message::NewWindow(None));

    let new_btn = button(text("New").size(tb_font))
        .style(move |_theme, _status| theme::subtle_button_style(theme, false))
        .padding(tb_pad)
        .on_press(Message::NewDocument);

    let open_btn = button(text("Open").size(tb_font))
        .style(move |_theme, _status| theme::subtle_button_style(theme, false))
        .padding(tb_pad)
        .on_press(Message::OpenDocumentDialog);

    let save_btn = button(text("Save").size(tb_font))
        .style(move |_theme, _status| {
            if is_dirty {
                theme::primary_button_style(theme)
            } else {
                theme::subtle_button_style(theme, false)
            }
        })
        .padding([
            tb_pad_v,
            if is_compact {
                scale_pad(8.0, 3.0)
            } else {
                scale_pad(12.0, 4.0)
            },
        ])
        .on_press(Message::SaveDocument);

    let export_btn = button(
        text(if is_compact {
            "Exp"
        } else {
            "Export"
        })
        .size(tb_font),
    )
    .style(move |_theme, _status| theme::subtle_button_style(theme, false))
    .padding(tb_pad)
    .on_press(Message::OpenExportDialog);

    let present_btn = if is_narrow {
        button(text("Play").size(tb_font).color(iced::Color::WHITE))
            .style(move |_theme, _status| theme::primary_button_style(theme))
            .padding([tb_pad_v, scale_pad(10.0, 3.0)])
            .on_press(Message::PlayPresentation)
    } else {
        button(
            row![
                container(
                    text("PLAY")
                        .size(scale_font(9.0, 6.0, 10.0))
                        .color(iced::Color::WHITE)
                )
                .padding([scale_pad(1.0, 1.0), scale_pad(5.0, 2.0)])
                .style(move |_| {
                    container::Style {
                        background: Some(iced::Background::Color(theme.accent_hover())),
                        border: iced::border::rounded(RADIUS_XS),
                        ..container::Style::default()
                    }
                }),
                text("Present").size(tb_font).color(iced::Color::WHITE),
            ]
            .spacing(scale_spacing(6.0, 2.0))
            .align_y(Alignment::Center),
        )
        .style(move |_theme, _status| theme::primary_button_style(theme))
        .padding([tb_pad_v, scale_pad(13.0, 4.0)])
        .on_press(Message::PlayPresentation)
    };

    let theme_btn = button(
        text(match theme {
            | AppTheme::Light => {
                if is_compact {
                    "D"
                } else {
                    "Dark"
                }
            },
            | AppTheme::Dark => {
                if is_compact {
                    "L"
                } else {
                    "Light"
                }
            },
        })
        .size(tb_font),
    )
    .style(move |_theme, _status| theme::subtle_button_style(theme, false))
    .padding(tb_pad)
    .on_press(Message::ToggleTheme);

    let undo_btn = button(
        text(if is_compact {
            "↶"
        } else {
            "↶ Undo"
        })
        .size(tb_font)
        .color(if can_undo {
            theme.text_primary()
        } else {
            theme.text_muted()
        }),
    )
    .style(move |_theme, _status| theme::subtle_button_style(theme, false))
    .padding([
        tb_pad_v,
        if is_compact {
            scale_pad(6.0, 2.0)
        } else {
            scale_pad(9.0, 3.0)
        },
    ])
    .on_press_maybe(if can_undo {
        Some(Message::Undo)
    } else {
        None
    });

    let redo_btn = button(
        text(if is_compact {
            "↷"
        } else {
            "↷ Redo"
        })
        .size(tb_font)
        .color(if can_redo {
            theme.text_primary()
        } else {
            theme.text_muted()
        }),
    )
    .style(move |_theme, _status| theme::subtle_button_style(theme, false))
    .padding([
        tb_pad_v,
        if is_compact {
            scale_pad(6.0, 2.0)
        } else {
            scale_pad(9.0, 3.0)
        },
    ])
    .on_press_maybe(if can_redo {
        Some(Message::Redo)
    } else {
        None
    });

    // Helper to wrap buttons with tooltips for better UX and shortcut discovery
    let tooltip_font = scale_font(11.0, 7.5, 12.0);
    let tooltip_pad = [scale_pad(4.0, 2.0), scale_pad(8.0, 3.0)];
    let tooltip_gap = scale_spacing(4.0, 1.0);
    let make_tooltip = |widget: Element<'a, Message>, hint: &'static str| -> Element<'a, Message> {
        tooltip(
            widget,
            container(text(hint).size(tooltip_font))
                .padding(tooltip_pad)
                .style(move |_| theme::tooltip_container_style(theme)),
            tooltip::Position::Bottom,
        )
        .gap(tooltip_gap)
        .into()
    };

    // Build right bar — progressively hide less-important items at narrow widths
    let mut right_bar = row![].spacing(tb_spacing).align_y(Alignment::Center);

    // Always-visible core actions
    right_bar = right_bar.push(make_tooltip(save_btn.into(), "Save Document (Ctrl+S)"));
    if has_editable_source {
        right_bar = right_bar.push(make_tooltip(undo_btn.into(), "Undo (Ctrl+Z)"));
        right_bar = right_bar.push(make_tooltip(
            redo_btn.into(),
            "Redo (Ctrl+Y / Ctrl+Shift+Z)",
        ));
    }

    if !is_tiny {
        right_bar = right_bar.push(make_tooltip(
            new_window_btn.into(),
            "New Window (Ctrl+Shift+N)",
        ));
        right_bar = right_bar.push(make_tooltip(new_btn.into(), "New Document (Ctrl+N)"));
        right_bar = right_bar.push(make_tooltip(open_btn.into(), "Open Document (Ctrl+O)"));
    }

    if !is_narrow && has_editable_source {
        let templates_btn = button(text("Templates").size(tb_font))
            .style(move |_theme, _status| theme::subtle_button_style(theme, false))
            .padding(tb_pad)
            .on_press(Message::OpenTemplateLibraryModal);
        right_bar = right_bar.push(make_tooltip(templates_btn.into(), "Templates"));

        let find_btn = button(text("Find").size(tb_font))
            .style(move |_theme, _status| theme::subtle_button_style(theme, false))
            .padding(tb_pad)
            .on_press(Message::OpenSearchModal);
        right_bar = right_bar.push(make_tooltip(find_btn.into(), "Find (Ctrl+F)"));

        let font_btn = button(text("Font").size(tb_font))
            .style(move |_theme, _status| theme::subtle_button_style(theme, false))
            .padding(tb_pad)
            .on_press(Message::OpenFontModal);
        right_bar = right_bar.push(make_tooltip(font_btn.into(), "Select Font"));

        let header_footer_btn = button(text("Header/Footer").size(tb_font))
            .style(move |_theme, _status| theme::subtle_button_style(theme, false))
            .padding(tb_pad)
            .on_press(Message::OpenHeaderFooterModal);
        right_bar = right_bar.push(make_tooltip(header_footer_btn.into(), "Header/Footer"));
    }

    right_bar = right_bar.push(make_tooltip(export_btn.into(), "Export (Ctrl+E)"));
    right_bar = right_bar.push(make_tooltip(present_btn.into(), "Play Presentation (F5)"));

    if has_editable_source && mode == EditorMode::LivePreview {
        let insp_label = if is_compact {
            "Insp"
        } else {
            "Inspector"
        };
        let inspector_btn = button(text(insp_label).size(tb_font))
            .style(move |_theme, _status| theme::subtle_button_style(theme, inspector_visible))
            .padding(tb_pad)
            .on_press(Message::ToggleInspector);
        right_bar = right_bar.push(make_tooltip(inspector_btn.into(), "Toggle Inspector"));
    }

    if !is_tiny {
        right_bar = right_bar.push(make_tooltip(theme_btn.into(), "Toggle Theme"));
    }

    let row_pad_v = scale_pad(6.0, 2.0);
    let row_pad_h = if is_narrow {
        scale_pad(8.0, 2.0)
    } else {
        scale_pad(16.0, 4.0)
    };

    let main_row = row![
        left_bar,
        Space::new().width(Length::Fill),
        mode_switcher,
        Space::new().width(Length::Fill),
        right_bar
    ]
    .align_y(Alignment::Center)
    .padding([row_pad_v, row_pad_h]);

    container(main_row)
        .width(Length::Fill)
        .style(move |_| theme::header_container_style(theme))
        .into()
}

/// Render the quick formatting toolbar (floating capsule island with micro-shadows)
/// Wrapped in a horizontal scrollable so buttons never clip at narrow window widths.
#[must_use]
pub fn view_formatting_bar<'a>(
    theme: AppTheme,
    active_slide: usize,
    window_width: f32,
) -> Element<'a, Message> {
    let is_compact = window_width < COMPACT_BREAKPOINT;
    let is_narrow = window_width < NARROW_BREAKPOINT;
    let scale = (window_width / BASE_WINDOW_WIDTH).clamp(0.48, 1.15);

    let scale_font =
        |base: f32, min: f32, max: f32| -> f32 { (base * scale).clamp(min, max).round() };
    let scale_pad = |base: f32, min: f32| -> f32 { (base * scale).max(min).round() };
    let scale_spacing = |base: f32, min: f32| -> f32 { (base * scale).max(min).round() };

    let btn_size = scale_font(if is_compact { 10.0 } else { 11.0 }, 7.5, 12.0);
    let btn_pad: [f32; 2] = [
        scale_pad(if is_compact { 2.0 } else { 3.0 }, 1.0),
        scale_pad(if is_compact { 6.0 } else { 8.0 }, 2.0),
    ];
    let group_spacing = scale_spacing(if is_compact { 3.0 } else { 4.0 }, 1.0);

    let make_btn = |label: &'static str, msg: Message| {
        button(text(label).size(btn_size))
            .style(move |_theme, _status| theme::chip_button_style(theme, false))
            .padding(btn_pad)
            .on_press(msg)
    };

    let divider_h = (14.0 * scale).clamp(8.0, 16.0);
    let divider = move || {
        container(
            Space::new()
                .width(Length::Fixed(1.0))
                .height(Length::Fixed(divider_h)),
        )
        .style(move |_| {
            container::Style {
                background: Some(iced::Background::Color(theme.border_color())),
                ..container::Style::default()
            }
        })
    };

    let slide_group = row![
        button(text("+ Slide").size(btn_size))
            .style(move |_theme, _status| theme::primary_button_style(theme))
            .padding([
                scale_pad(if is_compact { 2.0 } else { 3.0 }, 1.0),
                scale_pad(if is_compact { 7.0 } else { 10.0 }, 2.0)
            ])
            .on_press(Message::InsertSlide),
        button(
            text(if is_compact {
                "Trans"
            } else {
                "Transition"
            })
            .size(btn_size)
        )
        .style(move |_theme, _status| theme::chip_button_style(theme, false))
        .padding(btn_pad)
        .on_press(Message::OpenTransitionModal(active_slide)),
    ]
    .spacing(group_spacing)
    .align_y(Alignment::Center);

    let mut heading_group = row![
        make_btn("H1", Message::InsertSnippet("= Heading 1\n")),
        make_btn("H2", Message::InsertSnippet("== Heading 2\n")),
    ]
    .spacing(group_spacing)
    .align_y(Alignment::Center);

    if !is_narrow {
        heading_group =
            heading_group.push(make_btn("H3", Message::InsertSnippet("=== Heading 3\n")));
    }

    let text_group = row![
        make_btn("Bold", Message::InsertSnippet("*bold text*")),
        make_btn("Italic", Message::InsertSnippet("_italic text_")),
        make_btn("Font", Message::OpenInlineFontModal),
        make_btn("Math", Message::InsertSnippet("$ E = m c^2 $")),
        make_btn(
            "Code",
            Message::InsertSnippet("```rust\nfn main() {\n    // Code\n}\n```\n")
        ),
    ]
    .spacing(group_spacing)
    .align_y(Alignment::Center);

    let mut block_group = row![
        make_btn("2-Col", Message::InsertSnippet("#grid(\n  columns: (1fr, 1fr),\n  gutter: 16pt,\n  [\n    *Left Column*\n    Content\n  ],\n  [\n    *Right Column*\n    Content\n  ],\n)\n")),
        make_btn("List", Message::InsertSnippet("- List item\n")),
        make_btn("Table", Message::InsertSnippet("#table(\n  columns: (1fr, 1fr),\n  [Header 1], [Header 2],\n  [Item 1], [Item 2],\n)\n")),
    ]
    .spacing(group_spacing)
    .align_y(Alignment::Center);

    if !is_narrow {
        block_group = block_group.push(make_btn(
            "Chart",
            Message::InsertSnippet(
                "#chart-bar(\n  title: \"Metrics\",\n  (\"A\", 40),\n  (\"B\", 80),\n)\n",
            ),
        ));
        block_group = block_group.push(make_btn(
            "Callout",
            Message::InsertSnippet("#callout(title: \"Note\")[\n  Key takeaway here.\n]\n"),
        ));
    }

    let bar = row![
        slide_group,
        divider(),
        heading_group,
        divider(),
        text_group,
        divider(),
        block_group,
    ]
    .spacing(scale_spacing(if is_compact { 5.0 } else { 8.0 }, 2.0))
    .align_y(Alignment::Center);

    let floating_capsule = container(bar)
        .padding([
            scale_pad(if is_compact { 3.0 } else { 4.0 }, 1.0),
            scale_pad(if is_compact { 8.0 } else { 12.0 }, 2.0),
        ])
        .style(move |_| theme::floating_capsule_style(theme));

    // Wrap in a horizontal scrollable to prevent clipping at narrow widths
    let scrollable_capsule = scrollable(
        container(floating_capsule)
            .width(Length::Shrink)
            .align_x(Alignment::Center),
    )
    .direction(scrollable::Direction::Horizontal(
        scrollable::Scrollbar::new().width(0).scroller_width(0),
    ))
    .width(Length::Fill);

    container(scrollable_capsule)
        .width(Length::Fill)
        .align_x(Alignment::Center)
        .padding([
            scale_pad(4.0, 2.0),
            if is_narrow {
                scale_pad(8.0, 2.0)
            } else {
                scale_pad(16.0, 4.0)
            },
        ])
        .into()
}
