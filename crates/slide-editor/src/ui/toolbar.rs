//! Top navigation bar, mode switcher, and insert/format tools (GPUI).

use crate::app::EditorMode;
use crate::app::Message;
use crate::document::DocumentFormat;
use crate::ui::theme::AppTheme;
use crate::ui::theme::RADIUS_SM;
use crate::ui::widgets::Dispatcher;
use crate::ui::widgets::ghost_icon_button;
use crate::ui::widgets::icon;
use crate::ui::widgets::primary_icon_button;
use crate::ui::widgets::segment_button;
use crate::ui::widgets::segmented_group;
use crate::ui::widgets::v_divider;
use gpui::AnyElement;
use gpui::ElementId;
use gpui::FontWeight;
use gpui::IntoElement;
use gpui::ParentElement as _;
use gpui::SharedString;
use gpui::Styled;
use gpui::div;
use gpui::prelude::FluentBuilder as _;
use gpui::px;
use gpui_component::Disableable as _;
use gpui_component::Sizable as _;
use gpui_component::button::Button;
use gpui_component::button::ButtonVariants as _;
use gpui_kit_assets::IconName;

/// Baseline reference window width for responsive layout.
pub const BASE_WINDOW_WIDTH: f32 = 1280.0;

const COMPACT_BREAKPOINT: f32 = 1120.0;
const NARROW_BREAKPOINT: f32 = 900.0;

/// Properties for rendering the primary toolbar.
pub struct ToolbarProps<'a> {
    pub theme: AppTheme,
    pub title: &'a str,
    pub format: DocumentFormat,
    pub is_dirty: bool,
    pub mode: EditorMode,
    pub sidebar_visible: bool,
    pub inspector_visible: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    pub window_width: f32,
    pub has_editable_source: bool,
}

fn toolbar_icon_button(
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

fn toolbar_labeled_button(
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

/// Render the primary top toolbar with responsive layout.
#[must_use]
pub fn render_toolbar(
    props: ToolbarProps<'_>,
    dispatch: &Dispatcher,
) -> AnyElement {
    let theme = props.theme;
    let width = props.window_width;
    let compact = width < COMPACT_BREAKPOINT;
    let narrow = width < NARROW_BREAKPOINT;

    // Left cluster: sidebar toggle + mode switcher
    let sidebar_btn = toolbar_icon_button(
        "toolbar-sidebar-toggle",
        IconName::PanelLeft,
        "Toggle outline sidebar (Ctrl+B)",
        dispatch,
        Message::ToggleSidebar,
    )
    .when(props.sidebar_visible, |b| b.secondary())
    .when(!props.sidebar_visible, |b| b.ghost());

    let live_label = if compact {
        "Preview"
    } else {
        "Live Preview"
    };
    let mode_switcher = segmented_group(theme)
        .child(segment_button(
            "mode-live",
            live_label,
            props.mode == EditorMode::LivePreview,
            theme,
            dispatch,
            Message::SwitchMode(EditorMode::LivePreview),
        ))
        .child(segment_button(
            "mode-focus",
            "Focus",
            props.mode == EditorMode::FocusMode,
            theme,
            dispatch,
            Message::SwitchMode(EditorMode::FocusMode),
        ))
        .child(segment_button(
            "mode-source",
            "Source",
            props.mode == EditorMode::SourceMode,
            theme,
            dispatch,
            Message::SwitchMode(EditorMode::SourceMode),
        ));

    let left = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .flex_shrink_0()
        .child(sidebar_btn)
        .child(mode_switcher);

    // Right cluster: history, tools, file actions, present, panels
    let undo_btn = toolbar_icon_button(
        "toolbar-undo",
        IconName::Undo2,
        "Undo (Ctrl+Z)",
        dispatch,
        Message::Undo,
    )
    .disabled(!props.can_undo);
    let redo_btn = toolbar_icon_button(
        "toolbar-redo",
        IconName::Redo2,
        "Redo (Ctrl+Y)",
        dispatch,
        Message::Redo,
    )
    .disabled(!props.can_redo);

    let palette_btn = toolbar_icon_button(
        "toolbar-palette",
        IconName::Command,
        "Command palette (Ctrl+K)",
        dispatch,
        Message::OpenCommandPalette,
    );
    let search_btn = toolbar_icon_button(
        "toolbar-search",
        IconName::Search,
        "Find and replace (Ctrl+F)",
        dispatch,
        Message::OpenSearchModal,
    );

    let new_btn = if compact {
        toolbar_icon_button(
            "toolbar-new",
            IconName::FilePlus,
            "New document (Ctrl+N)",
            dispatch,
            Message::NewDocument,
        )
    } else {
        toolbar_labeled_button(
            "toolbar-new",
            IconName::FilePlus,
            "New",
            "New document (Ctrl+N)",
            dispatch,
            Message::NewDocument,
        )
    };

    let open_btn = if compact {
        toolbar_icon_button(
            "toolbar-open",
            IconName::FolderOpen,
            "Open or import a .typ / .slide file (Ctrl+O)",
            dispatch,
            Message::OpenDocumentDialog,
        )
    } else {
        toolbar_labeled_button(
            "toolbar-open",
            IconName::FolderOpen,
            "Open",
            "Open or import a .typ / .slide file (Ctrl+O)",
            dispatch,
            Message::OpenDocumentDialog,
        )
    };

    let save_dispatch = dispatch.clone();
    let save_btn = Button::new("toolbar-save")
        .icon(icon(IconName::Save))
        .label("Save")
        .when(props.is_dirty, |b| b.primary())
        .when(!props.is_dirty, |b| b.secondary())
        .with_size(gpui_component::Size::Small)
        .rounded(px(RADIUS_SM))
        .tooltip("Save document (Ctrl+S)")
        .on_click(move |_, window, cx| {
            save_dispatch.send(Message::SaveDocument, window, cx);
        });

    let export_btn = toolbar_labeled_button(
        "toolbar-export",
        IconName::Download,
        "Export",
        "Export presentation (Ctrl+E)",
        dispatch,
        Message::OpenExportDialog,
    );

    let present_dispatch = dispatch.clone();
    let present_btn = Button::new("toolbar-present")
        .icon(icon(IconName::Play))
        .label(if narrow { "Play" } else { "Present" })
        .primary()
        .with_size(gpui_component::Size::Small)
        .rounded(px(RADIUS_SM))
        .tooltip("Play presentation (F5)")
        .on_click(move |_, window, cx| {
            present_dispatch.send(Message::PlayPresentation, window, cx);
        });

    let background_btn = toolbar_icon_button(
        "toolbar-background",
        IconName::PaintBucket,
        "Slide background (fill, gradient, image, frame)",
        dispatch,
        Message::OpenBackgroundModal,
    );

    let inspector_btn = toolbar_icon_button(
        "toolbar-inspector",
        IconName::PanelRight,
        "Toggle inspector",
        dispatch,
        Message::ToggleInspector,
    )
    .when(props.inspector_visible, |b| b.secondary())
    .when(!props.inspector_visible, |b| b.ghost())
    .disabled(!props.has_editable_source);

    let theme_btn = toolbar_icon_button(
        "toolbar-theme",
        if theme.is_dark() {
            IconName::Sun
        } else {
            IconName::Moon
        },
        "Toggle editor light / dark theme",
        dispatch,
        Message::ToggleTheme,
    );

    let right = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_1()
        .flex_shrink_0()
        .child(undo_btn)
        .child(redo_btn)
        .child(v_divider(theme))
        .child(palette_btn)
        .child(search_btn)
        .child(v_divider(theme))
        .child(new_btn)
        .child(open_btn)
        .child(save_btn)
        .child(export_btn)
        .child(div().w(px(2.0)))
        .child(present_btn)
        .child(v_divider(theme))
        .child(background_btn)
        .when(!compact, |this| this.child(inspector_btn))
        .child(theme_btn);

    div()
        .w_full()
        .h(px(46.0))
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .px(px(12.0))
        .bg(theme.bg_surface_solid())
        .border_b_1()
        .border_color(theme.border_subtle())
        .child(left)
        .child(div().flex_1().min_w(px(8.0)))
        .child(right)
        .into_any_element()
}

/// Compatibility wrapper for layout smoke tests (no event handlers).
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn view_toolbar(
    theme: AppTheme,
    title: &str,
    format: DocumentFormat,
    is_dirty: bool,
    mode: EditorMode,
    sidebar_visible: bool,
    inspector_visible: bool,
    can_undo: bool,
    can_redo: bool,
    window_width: f32,
    has_editable_source: bool,
) -> AnyElement {
    render_toolbar(
        ToolbarProps {
            theme,
            title,
            format,
            is_dirty,
            mode,
            sidebar_visible,
            inspector_visible,
            can_undo,
            can_redo,
            window_width,
            has_editable_source,
        },
        &Dispatcher::noop(),
    )
}

fn strip_divider(theme: AppTheme) -> AnyElement {
    div()
        .w(px(1.0))
        .h(px(16.0))
        .mx(px(3.0))
        .flex_shrink_0()
        .bg(theme.border_color())
        .into_any_element()
}

fn strip_chip(
    id: &'static str,
    label: &'static str,
    tooltip: &'static str,
    _theme: AppTheme,
    dispatch: &Dispatcher,
    msg: Message,
) -> AnyElement {
    let d = dispatch.clone();
    Button::new(id)
        .label(label)
        .ghost()
        .with_size(gpui_component::Size::Small)
        .compact()
        .rounded(px(RADIUS_SM))
        .text_size(px(11.0))
        .font_weight(FontWeight::MEDIUM)
        .tooltip(tooltip)
        .on_click(move |_, window, cx| d.send(msg.clone(), window, cx))
        .into_any_element()
}

/// Render the insert / format strip (visible in editable source modes).
///
/// Buttons wrap onto multiple rows at narrow widths instead of clipping, so
/// every action stays reachable at any window size.
#[must_use]
pub fn render_formatting_bar(
    theme: AppTheme,
    active_slide: usize,
    window_width: f32,
    dispatch: &Dispatcher,
) -> AnyElement {
    let compact = window_width < COMPACT_BREAKPOINT;

    let add_slide = primary_icon_button(
        "fmt-add-slide",
        IconName::Plus,
        "Slide",
        dispatch,
        Message::InsertSlide,
    )
    .tooltip("Insert a new slide");

    let transition = ghost_icon_button(
        "fmt-transition",
        IconName::Sparkles,
        if compact {
            "Trans"
        } else {
            "Transition"
        },
        "Slide transition",
        dispatch,
        Message::OpenTransitionModal(active_slide),
    );

    let mut strip = div()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .justify_center()
        .gap(px(3.0))
        .child(add_slide)
        .child(transition)
        .child(strip_divider(theme))
        .child(strip_chip(
            "fmt-h1",
            "H1",
            "Insert heading 1",
            theme,
            dispatch,
            Message::InsertSnippet("= Heading 1\n"),
        ))
        .child(strip_chip(
            "fmt-h2",
            "H2",
            "Insert heading 2",
            theme,
            dispatch,
            Message::InsertSnippet("== Heading 2\n"),
        ))
        .child(strip_chip(
            "fmt-h3",
            "H3",
            "Insert heading 3",
            theme,
            dispatch,
            Message::InsertSnippet("=== Heading 3\n"),
        ))
        .child(strip_divider(theme))
        .child(ghost_icon_button(
            "fmt-bold",
            IconName::Bold,
            "Bold",
            "Wrap in *bold*",
            dispatch,
            Message::InsertSnippet("*bold text*"),
        ))
        .child(ghost_icon_button(
            "fmt-italic",
            IconName::Italic,
            "Italic",
            "Wrap in _italic_",
            dispatch,
            Message::InsertSnippet("_italic text_"),
        ))
        .child(ghost_icon_button(
            "fmt-font",
            IconName::Type,
            "Font",
            "Apply font to selection",
            dispatch,
            Message::OpenInlineFontModal,
        ))
        .child(ghost_icon_button(
            "fmt-math",
            IconName::Sigma,
            "Math",
            "Insert inline equation",
            dispatch,
            Message::InsertSnippet("$ E = m c^2 $"),
        ))
        .child(ghost_icon_button(
            "fmt-code",
            IconName::Code,
            "Code",
            "Insert code block",
            dispatch,
            Message::InsertSnippet("```rust\nfn main() {\n    // Code\n}\n```\n"),
        ))
        .child(strip_divider(theme))
        .child(ghost_icon_button(
            "fmt-two-col",
            IconName::Columns2,
            "2-Col",
            "Insert two-column grid",
            dispatch,
            Message::InsertSnippet(
                "#grid(\n  columns: (1fr, 1fr),\n  gutter: 16pt,\n  [\n    *Left Column*\n    Content\n  ],\n  [\n    *Right Column*\n    Content\n  ],\n)\n",
            ),
        ))
        .child(ghost_icon_button(
            "fmt-list",
            IconName::List,
            "List",
            "Insert bullet list item",
            dispatch,
            Message::InsertSnippet("- List item\n"),
        ))
        .child(ghost_icon_button(
            "fmt-table",
            IconName::Table,
            "Table",
            "Insert table",
            dispatch,
            Message::InsertSnippet(
                "#table(\n  columns: (1fr, 1fr),\n  [Header 1], [Header 2],\n  [Item 1], [Item 2],\n)\n",
            ),
        ))
        .child(ghost_icon_button(
            "fmt-chart",
            IconName::ChartBar,
            "Chart",
            "Insert bar chart",
            dispatch,
            Message::InsertSnippet(
                "#chart-bar(\n  title: \"Metrics\",\n  (\"A\", 40),\n  (\"B\", 80),\n)\n",
            ),
        ))
        .child(ghost_icon_button(
            "fmt-callout",
            IconName::MessageSquare,
            "Callout",
            "Insert callout",
            dispatch,
            Message::InsertSnippet("#callout(title: \"Note\")[\n  Key takeaway here.\n]\n"),
        ))
        .child(ghost_icon_button(
            "fmt-image",
            IconName::ImagePlus,
            "Image",
            "Import an image into the active slide",
            dispatch,
            Message::ImportImage,
        ))
        .child(strip_divider(theme))
        .child(ghost_icon_button(
            "fmt-video",
            IconName::Film,
            "Video",
            "Insert video element",
            dispatch,
            Message::InsertSnippet(
                "#video(\"assets/demo.mp4\", caption: \"Hardware Video Playback\")\n",
            ),
        ))
        .child(ghost_icon_button(
            "fmt-audio",
            IconName::Music,
            "Audio",
            "Insert audio player",
            dispatch,
            Message::InsertSnippet(
                "#audio-player(\"assets/soundtrack.mp3\", title: \"Background Music\")\n",
            ),
        ))
        .child(strip_divider(theme))
        .child(ghost_icon_button(
            "fmt-header-footer",
            IconName::PanelBottom,
            "Header/Footer",
            "Configure running header and footer",
            dispatch,
            Message::OpenHeaderFooterModal,
        ))
        .child(ghost_icon_button(
            "fmt-templates",
            IconName::LayoutTemplate,
            "Templates",
            "Open template library",
            dispatch,
            Message::OpenTemplateLibraryModal,
        ))
        .child(ghost_icon_button(
            "fmt-health",
            IconName::Stethoscope,
            "Health",
            "Presentation health and pacing",
            dispatch,
            Message::OpenPresentationHealthModal,
        ));

    if compact {
        strip = strip.gap(px(2.0));
    }

    div()
        .w_full()
        .flex()
        .justify_center()
        .bg(theme.bg_surface_solid())
        .border_b_1()
        .border_color(theme.border_subtle())
        .px(px(10.0))
        .py(px(6.0))
        .child(strip)
        .into_any_element()
}

/// Compatibility wrapper for the formatting bar layout smoke test.
#[must_use]
pub fn view_formatting_bar(
    theme: AppTheme,
    active_slide: usize,
    window_width: f32,
) -> AnyElement {
    render_formatting_bar(theme, active_slide, window_width, &Dispatcher::noop())
}
