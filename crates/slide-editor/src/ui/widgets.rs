//! Shared GPUI widget helpers and styling primitives for the editor UI.
use gpui::InteractiveElement as _;

use crate::app::Message;
use crate::ui::theme::AppTheme;
use crate::ui::theme::RADIUS_FULL;
use crate::ui::theme::RADIUS_LG;
use crate::ui::theme::RADIUS_MD;
use crate::ui::theme::RADIUS_SM;
use crate::ui::theme::RADIUS_XS;
use crate::ui::theme::with_alpha;
use gpui::AnyElement;
use gpui::App;
use gpui::ClickEvent;
use gpui::Div;
use gpui::ElementId;
use gpui::Entity;
use gpui::FontWeight;
use gpui::Hsla;
use gpui::IntoElement;
use gpui::MouseButton;
use gpui::ParentElement as _;
use gpui::SharedString;
use gpui::StatefulInteractiveElement as _;
use gpui::Styled;
use gpui::Window;
use gpui::div;
use gpui::prelude::FluentBuilder as _;
use gpui::px;
use gpui::relative;
use gpui_component::ActiveTheme as _;
use gpui_component::Icon;
use gpui_component::Sizable as _;
use gpui_component::button::Button;
use gpui_component::button::ButtonVariants as _;
use gpui_component::input::Input;
use gpui_component::input::InputState;
use gpui_kit_assets::IconName;
use std::rc::Rc;

/// Message dispatcher shared by all widget builders.
#[derive(Clone)]
pub struct Dispatcher(Rc<dyn Fn(Message, &mut Window, &mut App)>);

impl Dispatcher {
    #[must_use]
    pub fn new(f: impl Fn(Message, &mut Window, &mut App) + 'static) -> Self {
        Self(Rc::new(f))
    }

    #[must_use]
    pub fn noop() -> Self {
        Self(Rc::new(|_, _, _| {}))
    }

    pub fn send(
        &self,
        msg: Message,
        window: &mut Window,
        cx: &mut App,
    ) {
        (self.0)(msg, window, cx);
    }

    /// Wrap a message into an element click handler.
    #[must_use]
    pub fn click(
        &self,
        msg: Message,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        let this = self.clone();
        move |_, window, cx| this.send(msg.clone(), window, cx)
    }
}

/// Lucide icon sized for inline use in compact controls.
#[must_use]
pub fn icon(name: IconName) -> Icon {
    Icon::new(name).with_size(px(15.0))
}

/// Larger Lucide icon for hero / empty states.
#[must_use]
pub fn icon_lg(name: IconName) -> Icon {
    Icon::new(name).with_size(px(18.0))
}

/// Primary action button (filled accent).
#[must_use]
pub fn primary_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    dispatch: &Dispatcher,
    msg: Message,
) -> Button {
    let d = dispatch.clone();
    Button::new(id)
        .label(label)
        .primary()
        .with_size(gpui_component::Size::Small)
        .rounded(px(RADIUS_SM))
        .on_click(move |_, window, cx| d.send(msg.clone(), window, cx))
}

/// Primary action button with a leading icon.
#[must_use]
pub fn primary_icon_button(
    id: impl Into<ElementId>,
    name: IconName,
    label: impl Into<SharedString>,
    dispatch: &Dispatcher,
    msg: Message,
) -> Button {
    let d = dispatch.clone();
    Button::new(id)
        .icon(icon(name))
        .label(label)
        .primary()
        .with_size(gpui_component::Size::Small)
        .rounded(px(RADIUS_SM))
        .on_click(move |_, window, cx| d.send(msg.clone(), window, cx))
}

/// Secondary / tinted button.
#[must_use]
pub fn secondary_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    dispatch: &Dispatcher,
    msg: Message,
) -> Button {
    let d = dispatch.clone();
    Button::new(id)
        .label(label)
        .secondary()
        .with_size(gpui_component::Size::Small)
        .rounded(px(RADIUS_SM))
        .on_click(move |_, window, cx| d.send(msg.clone(), window, cx))
}

/// Secondary button with a leading icon.
#[must_use]
pub fn secondary_icon_button(
    id: impl Into<ElementId>,
    name: IconName,
    label: impl Into<SharedString>,
    dispatch: &Dispatcher,
    msg: Message,
) -> Button {
    let d = dispatch.clone();
    Button::new(id)
        .icon(icon(name))
        .label(label)
        .secondary()
        .with_size(gpui_component::Size::Small)
        .rounded(px(RADIUS_SM))
        .on_click(move |_, window, cx| d.send(msg.clone(), window, cx))
}

/// Subtle ghost button used in toolbars and cards.
#[must_use]
pub fn ghost_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    dispatch: &Dispatcher,
    msg: Message,
) -> Button {
    let d = dispatch.clone();
    Button::new(id)
        .label(label)
        .ghost()
        .with_size(gpui_component::Size::Small)
        .rounded(px(RADIUS_SM))
        .on_click(move |_, window, cx| d.send(msg.clone(), window, cx))
}

/// Ghost button with a leading icon and tooltip.
#[must_use]
pub fn ghost_icon_button(
    id: impl Into<ElementId>,
    name: IconName,
    label: impl Into<SharedString>,
    tooltip: impl Into<SharedString>,
    dispatch: &Dispatcher,
    msg: Message,
) -> Button {
    let d = dispatch.clone();
    Button::new(id)
        .icon(icon(name))
        .label(label)
        .ghost()
        .with_size(gpui_component::Size::Small)
        .rounded(px(RADIUS_SM))
        .tooltip(tooltip)
        .on_click(move |_, window, cx| d.send(msg.clone(), window, cx))
}

/// Danger button.
#[must_use]
pub fn danger_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    dispatch: &Dispatcher,
    msg: Message,
) -> Button {
    let d = dispatch.clone();
    Button::new(id)
        .label(label)
        .danger()
        .with_size(gpui_component::Size::Small)
        .rounded(px(RADIUS_SM))
        .on_click(move |_, window, cx| d.send(msg.clone(), window, cx))
}

/// Compact chip / filter button with an active state.
#[must_use]
pub fn chip_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    dispatch: &Dispatcher,
    msg: Message,
) -> Button {
    let d = dispatch.clone();
    Button::new(id)
        .label(label)
        .when(active, |b| b.primary())
        .when(!active, |b| b.ghost())
        .with_size(gpui_component::Size::Small)
        .rounded(px(RADIUS_FULL))
        .on_click(move |_, window, cx| d.send(msg.clone(), window, cx))
}

/// Icon-only compact button with a tooltip (24×24).
#[must_use]
pub fn icon_button(
    id: impl Into<ElementId>,
    name: IconName,
    tooltip: impl Into<SharedString>,
    dispatch: &Dispatcher,
    msg: Message,
) -> Button {
    let d = dispatch.clone();
    Button::new(id)
        .icon(icon(name))
        .ghost()
        .with_size(gpui_component::Size::Small)
        .compact()
        .rounded(px(RADIUS_SM))
        .tooltip(tooltip)
        .on_click(move |_, window, cx| d.send(msg.clone(), window, cx))
}

/// Compact icon-only button in a secondary tinted style.
#[must_use]
pub fn icon_button_secondary(
    id: impl Into<ElementId>,
    name: IconName,
    tooltip: impl Into<SharedString>,
    dispatch: &Dispatcher,
    msg: Message,
) -> Button {
    let d = dispatch.clone();
    Button::new(id)
        .icon(icon(name))
        .secondary()
        .with_size(gpui_component::Size::Small)
        .compact()
        .rounded(px(RADIUS_SM))
        .tooltip(tooltip)
        .on_click(move |_, window, cx| d.send(msg.clone(), window, cx))
}

/// Legacy glyph tool button retained for call sites that pass a text glyph.
#[must_use]
pub fn tool_button(
    id: impl Into<ElementId>,
    glyph: impl Into<SharedString>,
    tooltip: impl Into<SharedString>,
    dispatch: &Dispatcher,
    msg: Message,
) -> Button {
    let d = dispatch.clone();
    Button::new(id)
        .label(glyph)
        .ghost()
        .with_size(gpui_component::Size::Small)
        .compact()
        .rounded(px(RADIUS_SM))
        .tooltip(tooltip)
        .on_click(move |_, window, cx| d.send(msg.clone(), window, cx))
}

/// Small badge / tag element.
#[must_use]
pub fn badge(
    label: impl Into<SharedString>,
    fg: Hsla,
    bg: Hsla,
) -> Div {
    div()
        .px(px(6.0))
        .py(px(1.0))
        .rounded(px(RADIUS_XS))
        .bg(bg)
        .text_color(fg)
        .text_size(px(9.5))
        .font_weight(FontWeight::MEDIUM)
        .line_height(relative(1.4))
        .whitespace_nowrap()
        .child(label.into())
}

/// Section label (small, muted, slightly spaced uppercase).
#[must_use]
pub fn section_label(
    label: impl Into<SharedString>,
    theme: AppTheme,
) -> Div {
    div()
        .text_size(px(10.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme.text_muted())
        .child(label.into())
}

/// 1px horizontal divider.
#[must_use]
pub fn divider(theme: AppTheme) -> Div {
    div().w_full().h(px(1.0)).bg(theme.border_subtle())
}

/// 1px vertical divider.
#[must_use]
pub fn v_divider(theme: AppTheme) -> Div {
    div()
        .h(px(18.0))
        .w(px(1.0))
        .flex_shrink_0()
        .bg(theme.border_color())
}

/// Base card container.
#[must_use]
pub fn card(theme: AppTheme) -> Div {
    div()
        .bg(theme.bg_card())
        .border_1()
        .border_color(theme.border_color())
        .rounded(px(RADIUS_MD))
}

/// Small stat pill used in the inspector and status bar.
#[must_use]
pub fn stat_pill(
    label: impl Into<SharedString>,
    value: impl Into<SharedString>,
    theme: AppTheme,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .px_3()
        .py_2()
        .rounded(px(RADIUS_SM))
        .bg(theme.bg_subtle())
        .border_1()
        .border_color(theme.border_subtle())
        .child(
            div()
                .text_size(px(9.5))
                .text_color(theme.text_muted())
                .child(label.into()),
        )
        .child(
            div()
                .text_size(px(13.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.text_primary())
                .child(value.into()),
        )
}

/// Styled GPUI-component input bound to an `InputState`.
#[must_use]
pub fn text_input(state: &Entity<InputState>) -> Input {
    Input::new(state).small().w_full()
}

/// Segmented control container (pill track holding segment buttons).
#[must_use]
pub fn segmented_group(theme: AppTheme) -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(2.0))
        .p(px(2.0))
        .rounded(px(RADIUS_FULL))
        .bg(theme.bg_subtle())
        .border_1()
        .border_color(theme.border_subtle())
}

/// A single segment inside a [`segmented_group`]. Active segments render as a
/// raised white/accent pill; inactive segments are quiet text with hover wash.
#[must_use]
pub fn segment_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    theme: AppTheme,
    dispatch: &Dispatcher,
    msg: Message,
) -> gpui::Stateful<Div> {
    let d = dispatch.clone();
    let label: SharedString = label.into();
    div()
        .id(id)
        .h(px(24.0))
        .px(px(10.0))
        .rounded(px(RADIUS_FULL))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .text_size(px(11.5))
        .font_weight(if active {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::NORMAL
        })
        .when(active, |this| {
            this.bg(theme.bg_card())
                .text_color(theme.accent())
                .border_1()
                .border_color(theme.border_subtle())
                .shadow_xs()
        })
        .when(!active, |this| {
            this.text_color(theme.text_secondary())
                .hover(|s| s.bg(theme.hover_bg()).text_color(theme.text_primary()))
        })
        .on_click(move |_, window, cx| {
            d.send(msg.clone(), window, cx);
        })
        .child(label)
}

/// Modal overlay shell: dimmed backdrop + centered card with a fixed header and
/// a scrollable body that always reaches its last row.
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn modal_shell(
    id: impl Into<ElementId>,
    theme: AppTheme,
    width: f32,
    title: impl Into<SharedString>,
    subtitle: Option<String>,
    dispatch: &Dispatcher,
    close_msg: Message,
    content: impl IntoElement,
) -> AnyElement {
    let id: ElementId = id.into();
    let body_id = id.clone();
    let d_close = dispatch.clone();
    let close_msg_header = close_msg.clone();
    let close_msg_backdrop = close_msg;
    let header = div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .flex_shrink_0()
        .px(px(20.0))
        .py(px(14.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .min_w(px(0.0))
                .child(
                    div()
                        .text_size(px(14.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.text_primary())
                        .child(title.into()),
                )
                .when_some(subtitle, |this, sub| {
                    this.child(
                        div()
                            .text_size(px(11.0))
                            .text_color(theme.text_secondary())
                            .child(sub),
                    )
                }),
        )
        .child(
            Button::new((id.clone(), "close"))
                .icon(icon(IconName::X))
                .ghost()
                .with_size(gpui_component::Size::Small)
                .compact()
                .rounded(px(RADIUS_SM))
                .tooltip("Close (Esc)")
                .on_click(move |_, window, cx| d_close.send(close_msg_header.clone(), window, cx)),
        );

    let body = div()
        .id(body_id)
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .overflow_y_scroll()
        .px(px(20.0))
        .pb(px(18.0))
        .pt(px(2.0))
        .child(content);

    let card = div()
        .id(id)
        .w(px(width))
        .max_w(relative(0.94))
        .max_h(relative(0.86))
        .overflow_hidden()
        .bg(theme.bg_card())
        .border_1()
        .border_color(theme.border_color())
        .rounded(px(RADIUS_LG))
        .shadow_lg()
        .flex()
        .flex_col()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(header)
        .child(div().flex_shrink_0().px(px(20.0)).child(divider(theme)))
        .child(body);

    let d_backdrop = dispatch.clone();
    div()
        .id("modal-backdrop")
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(theme.backdrop())
        .occlude()
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            d_backdrop.send(close_msg_backdrop.clone(), window, cx);
        })
        .child(card)
        .into_any_element()
}

/// Soft tinted accent surface.
#[must_use]
pub fn soft_surface(
    theme: AppTheme,
    color: Hsla,
) -> Hsla {
    with_alpha(
        color,
        if theme.is_dark() {
            0.16
        } else {
            0.10
        },
    )
}

/// Theme-aware active row background.
#[must_use]
pub fn selected_row_bg(theme: AppTheme) -> Hsla {
    theme.accent_soft()
}

/// Access the gpui-component active theme (kept for convenience).
#[must_use]
pub fn component_theme(cx: &App) -> &gpui_component::Theme {
    cx.theme()
}
