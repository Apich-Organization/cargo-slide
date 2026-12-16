//! Left outline sidebar: slide list, thumbnail previews, and quick slide actions (GPUI).
use gpui::InteractiveElement as _;
use gpui::StyledImage as _;

use crate::app::Message;
use crate::app::SidebarViewMode;
use crate::app::SlideEditorApp;
use crate::ui::theme::RADIUS_SM;
use crate::ui::theme::with_alpha;
use crate::ui::widgets::Dispatcher;
use crate::ui::widgets::badge;
use crate::ui::widgets::ghost_icon_button;
use crate::ui::widgets::icon;
use crate::ui::widgets::icon_button;
use crate::ui::widgets::primary_icon_button;
use crate::ui::widgets::secondary_icon_button;
use crate::ui::widgets::section_label;
use crate::ui::widgets::segment_button;
use crate::ui::widgets::segmented_group;
use crate::ui::widgets::text_input;
use gpui::AnyElement;
use gpui::Entity;
use gpui::FontWeight;
use gpui::IntoElement;
use gpui::ParentElement as _;
use gpui::ScrollHandle;
use gpui::StatefulInteractiveElement as _;
use gpui::Styled;
use gpui::div;
use gpui::img;
use gpui::prelude::FluentBuilder as _;
use gpui::px;
use gpui_component::Disableable as _;
use gpui_component::Sizable as _;
use gpui_component::button::Button;
use gpui_component::button::ButtonVariants as _;
use gpui_component::input::InputState;
use gpui_kit_assets::IconName;

/// Render the left slide outline sidebar.
#[must_use]
pub fn render_sidebar(
    app: &SlideEditorApp,
    search_input: &Entity<InputState>,
    scroll_handle: &ScrollHandle,
    dispatch: &Dispatcher,
) -> AnyElement {
    let theme = app.theme;
    let total = app.doc.total_slides().max(app.engine.slides.len()).max(1);
    let query = app.sidebar_search_query.trim().to_lowercase();
    let show_thumbs = app.sidebar_view_mode == SidebarViewMode::Thumbnails;

    let header = div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .px(px(14.0))
        .pt(px(12.0))
        .pb(px(8.0))
        .child(section_label("SLIDES", theme))
        .child(
            div()
                .text_size(px(10.5))
                .text_color(theme.text_muted())
                .child(format!("{total} slides")),
        );

    let mut tabs = div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_2()
        .px(px(12.0))
        .pb(px(8.0))
        .child(
            segmented_group(theme)
                .child(segment_button(
                    "sidebar-mode-outline",
                    "Outline",
                    app.sidebar_view_mode == SidebarViewMode::Outline,
                    theme,
                    dispatch,
                    Message::ToggleSidebarViewMode,
                ))
                .child(segment_button(
                    "sidebar-mode-thumbs",
                    "Thumbnails",
                    show_thumbs,
                    theme,
                    dispatch,
                    Message::ToggleSidebarViewMode,
                )),
        );
    if show_thumbs {
        tabs = tabs.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(2.0))
                .child(
                    Button::new("sidebar-size-s")
                        .label("S")
                        .when(app.sidebar_card_size == 0, |b| b.secondary())
                        .when(app.sidebar_card_size != 0, |b| b.ghost())
                        .with_size(gpui_component::Size::XSmall)
                        .compact()
                        .rounded(px(RADIUS_SM))
                        .tooltip("Small thumbnails")
                        .on_click({
                            let d = dispatch.clone();
                            move |_, window, cx| {
                                d.send(Message::SetSidebarCardSize(0), window, cx);
                            }
                        }),
                )
                .child(
                    Button::new("sidebar-size-m")
                        .label("M")
                        .when(app.sidebar_card_size == 1, |b| b.secondary())
                        .when(app.sidebar_card_size != 1, |b| b.ghost())
                        .with_size(gpui_component::Size::XSmall)
                        .compact()
                        .rounded(px(RADIUS_SM))
                        .tooltip("Medium thumbnails")
                        .on_click({
                            let d = dispatch.clone();
                            move |_, window, cx| {
                                d.send(Message::SetSidebarCardSize(1), window, cx);
                            }
                        }),
                )
                .child(
                    Button::new("sidebar-size-l")
                        .label("L")
                        .when(app.sidebar_card_size == 2, |b| b.secondary())
                        .when(app.sidebar_card_size != 2, |b| b.ghost())
                        .with_size(gpui_component::Size::XSmall)
                        .compact()
                        .rounded(px(RADIUS_SM))
                        .tooltip("Large thumbnails")
                        .on_click({
                            let d = dispatch.clone();
                            move |_, window, cx| {
                                d.send(Message::SetSidebarCardSize(2), window, cx);
                            }
                        }),
                ),
        );
    }

    let search_box = div()
        .px(px(12.0))
        .pb(px(10.0))
        .child(text_input(search_input));

    let mut list = div()
        .id("sidebar-scrollable")
        .flex_1()
        .min_h(px(0.0))
        .overflow_y_scroll()
        .track_scroll(scroll_handle)
        .px(px(8.0))
        .pb(px(12.0))
        .flex()
        .flex_col()
        .gap(px(3.0));

    let thumb_h = match app.sidebar_card_size {
        | 0 => 62.0,
        | 1 => 92.0,
        | _ => 128.0,
    };

    let mut visible_count = 0usize;
    for idx in 0..total {
        let title = app
            .slide_titles
            .get(idx)
            .cloned()
            .unwrap_or_else(|| format!("Slide {}", idx + 1));
        if !query.is_empty() && !title.to_lowercase().contains(&query) {
            continue;
        }
        visible_count += 1;
        let is_active = idx == app.active_slide;
        let transition = app
            .engine
            .slides
            .get(idx)
            .and_then(|s| s.transition.clone());

        let mut card = div()
            .id(("sidebar-slide", idx))
            .w_full()
            .rounded(px(RADIUS_SM))
            .border_1()
            .border_color(if is_active {
                with_alpha(theme.accent(), 0.45)
            } else {
                with_alpha(theme.border_subtle(), 0.0)
            })
            .bg(if is_active {
                theme.accent_soft()
            } else {
                theme.bg_surface_solid()
            })
            .px(px(8.0))
            .py(px(6.0))
            .flex()
            .flex_col()
            .gap(px(5.0))
            .cursor_pointer()
            .hover(|s| {
                if is_active {
                    s.bg(theme.accent_soft_hover())
                } else {
                    s.bg(theme.hover_bg())
                }
            })
            .on_click({
                let d = dispatch.clone();
                move |_, window, cx| d.send(Message::SelectSlide(idx), window, cx)
            });

        let mut title_row = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.0))
            .child(
                div()
                    .min_w(px(20.0))
                    .h(px(18.0))
                    .px(px(4.0))
                    .rounded(px(4.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(if is_active {
                        theme.accent()
                    } else {
                        theme.bg_subtle()
                    })
                    .text_size(px(9.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if is_active {
                        gpui::rgb(0xffffff).into()
                    } else {
                        theme.text_muted()
                    })
                    .child(format!("{:02}", idx + 1)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(11.5))
                    .font_weight(if is_active {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(if is_active {
                        theme.text_primary()
                    } else {
                        theme.text_secondary()
                    })
                    .child(title),
            );
        if let Some(tr) = transition {
            title_row = title_row.child(badge(
                tr.to_uppercase(),
                theme.accent_cyan(),
                theme.bg_subtle(),
            ));
        }
        card = card.child(title_row);

        if show_thumbs {
            if let Some(img_handle) = app.slide_images.get(idx) {
                card = card.child(
                    div()
                        .w_full()
                        .h(px(thumb_h))
                        .rounded(px(5.0))
                        .overflow_hidden()
                        .bg(gpui::rgb(0xffffff))
                        .border_1()
                        .border_color(theme.border_subtle())
                        .child(
                            img(img_handle.to_render_image())
                                .w_full()
                                .h_full()
                                .object_fit(gpui::ObjectFit::Contain),
                        ),
                );
            }
        }

        if is_active {
            let actions = div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(1.0))
                .h(px(24.0))
                .pt(px(3.0))
                .border_t_1()
                .border_color(theme.border_subtle())
                .child(
                    icon_button(
                        "slide-up",
                        IconName::ArrowUp,
                        "Move slide up (Alt+↑)",
                        dispatch,
                        Message::MoveActiveSlideUp,
                    )
                    .disabled(idx == 0),
                )
                .child(
                    icon_button(
                        "slide-down",
                        IconName::ArrowDown,
                        "Move slide down (Alt+↓)",
                        dispatch,
                        Message::MoveActiveSlideDown,
                    )
                    .disabled(idx + 1 >= total),
                )
                .child(icon_button(
                    "slide-dup",
                    IconName::Copy,
                    "Duplicate slide (Ctrl+D)",
                    dispatch,
                    Message::DuplicateActiveSlide,
                ))
                .child(icon_button(
                    "slide-trans",
                    IconName::Sparkles,
                    "Slide transition",
                    dispatch,
                    Message::OpenTransitionModal(idx),
                ))
                .child(div().flex_1())
                .child(icon_button(
                    "slide-menu",
                    IconName::Ellipsis,
                    "Slide actions",
                    dispatch,
                    Message::OpenSlideContextMenu(idx),
                ));
            card = card.child(actions);
        }
        list = list.child(card);
    }

    if visible_count == 0 {
        list = list.child(
            div()
                .px_3()
                .py_8()
                .flex()
                .flex_col()
                .items_center()
                .gap_2()
                .child(icon(IconName::Search).text_color(theme.text_muted()))
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(theme.text_muted())
                        .child("No slides match your search."),
                ),
        );
    }

    let footer = div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .px(px(12.0))
        .py(px(10.0))
        .border_t_1()
        .border_color(theme.border_subtle())
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_1()
                .child(
                    primary_icon_button(
                        "sidebar-add-slide",
                        IconName::Plus,
                        "New Slide",
                        dispatch,
                        Message::InsertSlideAfterActive,
                    )
                    .flex_1(),
                )
                .child(icon_button(
                    "sidebar-duplicate",
                    IconName::Copy,
                    "Duplicate slide (Ctrl+D)",
                    dispatch,
                    Message::DuplicateActiveSlide,
                ))
                .child(icon_button(
                    "sidebar-delete",
                    IconName::Delete,
                    "Delete slide",
                    dispatch,
                    Message::DeleteActiveSlide,
                )),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap(px(6.0))
                .child(
                    secondary_icon_button(
                        "sidebar-templates",
                        IconName::LayoutTemplate,
                        "Templates",
                        dispatch,
                        Message::OpenTemplateLibraryModal,
                    )
                    .flex_1(),
                )
                .child(
                    ghost_icon_button(
                        "sidebar-health",
                        IconName::Stethoscope,
                        "Health",
                        "Deck health & pacing",
                        dispatch,
                        Message::OpenPresentationHealthModal,
                    )
                    .flex_1(),
                ),
        );

    div()
        .w(px(260.0))
        .h_full()
        .flex()
        .flex_col()
        .bg(theme.bg_surface_solid())
        .border_r_1()
        .border_color(theme.border_subtle())
        .child(header)
        .child(tabs)
        .child(search_box)
        .child(list)
        .child(footer)
        .into_any_element()
}
