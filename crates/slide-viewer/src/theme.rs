//! Design-system palette for the Slide Viewer GPUI launcher.

use gpui::Hsla;
use gpui::rgb;
use gpui::rgba;
use gpui_component::Theme;
use gpui_component::ThemeMode;

/// Launcher color theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ViewerTheme {
    #[default]
    Dark,
    Light,
}

impl ViewerTheme {
    #[must_use]
    pub const fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }

    #[must_use]
    pub const fn toggle(self) -> Self {
        match self {
            | Self::Dark => Self::Light,
            | Self::Light => Self::Dark,
        }
    }

    #[must_use]
    pub fn bg_canvas(self) -> Hsla {
        match self {
            | Self::Dark => rgb(0x0b0e14).into(),
            | Self::Light => rgb(0xf3f5f8).into(),
        }
    }

    #[must_use]
    pub fn bg_surface(self) -> Hsla {
        match self {
            | Self::Dark => rgb(0x141925).into(),
            | Self::Light => rgb(0xffffff).into(),
        }
    }

    #[must_use]
    pub fn bg_card(self) -> Hsla {
        match self {
            | Self::Dark => rgb(0x19202e).into(),
            | Self::Light => rgb(0xffffff).into(),
        }
    }

    #[must_use]
    pub fn bg_card_active(self) -> Hsla {
        match self {
            | Self::Dark => rgb(0x232d42).into(),
            | Self::Light => rgb(0xeef2ff).into(),
        }
    }

    #[must_use]
    pub fn bg_subtle(self) -> Hsla {
        match self {
            | Self::Dark => rgb(0x222b3c).into(),
            | Self::Light => rgb(0xecf0f5).into(),
        }
    }

    #[must_use]
    pub fn accent(self) -> Hsla {
        match self {
            | Self::Dark => rgb(0x38bdf8).into(),
            | Self::Light => rgb(0x0284c7).into(),
        }
    }

    #[must_use]
    pub fn accent_hover(self) -> Hsla {
        match self {
            | Self::Dark => rgb(0x7dd3fc).into(),
            | Self::Light => rgb(0x0369a1).into(),
        }
    }

    #[must_use]
    pub fn accent_purple(self) -> Hsla {
        match self {
            | Self::Dark => rgb(0xa78bfa).into(),
            | Self::Light => rgb(0x7c3aed).into(),
        }
    }

    #[must_use]
    pub fn success(self) -> Hsla {
        match self {
            | Self::Dark => rgb(0x4ade80).into(),
            | Self::Light => rgb(0x16a34a).into(),
        }
    }

    #[must_use]
    pub fn warning(self) -> Hsla {
        match self {
            | Self::Dark => rgb(0xfbbf24).into(),
            | Self::Light => rgb(0xd97706).into(),
        }
    }

    #[must_use]
    pub fn text_primary(self) -> Hsla {
        match self {
            | Self::Dark => rgb(0xf8fafc).into(),
            | Self::Light => rgb(0x0f172a).into(),
        }
    }

    #[must_use]
    pub fn text_secondary(self) -> Hsla {
        match self {
            | Self::Dark => rgb(0x94a3b8).into(),
            | Self::Light => rgb(0x475569).into(),
        }
    }

    #[must_use]
    pub fn text_muted(self) -> Hsla {
        match self {
            | Self::Dark => rgb(0x64748b).into(),
            | Self::Light => rgb(0x94a3b8).into(),
        }
    }

    #[must_use]
    pub fn border_color(self) -> Hsla {
        match self {
            | Self::Dark => rgba(0xffffff24).into(),
            | Self::Light => rgba(0x0f172a24).into(),
        }
    }

    /// Window title bar background.
    #[must_use]
    pub fn titlebar_bg(self) -> Hsla {
        match self {
            | Self::Dark => rgb(0x0e121a).into(),
            | Self::Light => rgb(0xf7f9fc).into(),
        }
    }

    #[must_use]
    pub fn border_subtle(self) -> Hsla {
        match self {
            | Self::Dark => rgba(0xffffff14).into(),
            | Self::Light => rgba(0x0f172a14).into(),
        }
    }

    #[must_use]
    pub fn border_active(self) -> Hsla {
        match self {
            | Self::Dark => rgb(0x38bdf8).into(),
            | Self::Light => rgb(0x0284c7).into(),
        }
    }

    #[must_use]
    pub fn accent_soft(self) -> Hsla {
        match self {
            | Self::Dark => rgba(0x38bdf826).into(),
            | Self::Light => rgba(0x0284c71f).into(),
        }
    }

    #[must_use]
    pub fn backdrop(self) -> Hsla {
        match self {
            | Self::Dark => rgba(0x020617cc).into(),
            | Self::Light => rgba(0x0f172a66).into(),
        }
    }
}


/// Synchronize the `gpui-component` global theme with the viewer palette so
/// buttons, inputs, checkboxes, and scrollbars match the surrounding surface.
pub fn sync_viewer_component_theme(
    theme: ViewerTheme,
    cx: &mut gpui::App,
) {
    Theme::change(
        if theme.is_dark() {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        },
        None,
        cx,
    );
    let accent = theme.accent();
    let accent_hover = theme.accent_hover();
    let bg = theme.bg_surface();
    let card = theme.bg_card();
    let subtle = theme.bg_subtle();
    let active = theme.bg_card_active();
    let border = theme.border_color();
    let text = theme.text_primary();
    let secondary = theme.text_secondary();
    let muted = theme.text_muted();
    let accent_soft = theme.accent_soft();
    let accent_fg: Hsla = if theme.is_dark() {
        rgb(0x06121f).into()
    } else {
        rgb(0xffffff).into()
    };
    Theme::update(cx, |t| {
        t.background = bg;
        t.foreground = text;
        t.border = border;
        t.input = card;
        t.muted = subtle;
        t.muted_foreground = muted;
        t.primary = accent;
        t.primary_hover = accent_hover;
        t.primary_active = accent_hover;
        t.primary_foreground = accent_fg;
        t.button = card;
        t.button_hover = active;
        t.button_active = active;
        t.button_foreground = text;
        t.button_primary = accent;
        t.button_primary_hover = accent_hover;
        t.button_primary_active = accent_hover;
        t.button_primary_foreground = accent_fg;
        t.button_secondary = subtle;
        t.button_secondary_hover = active;
        t.button_secondary_active = active;
        t.button_secondary_foreground = text;
        t.secondary = subtle;
        t.secondary_hover = active;
        t.secondary_active = active;
        t.secondary_foreground = secondary;
        t.accent = accent_soft;
        t.accent_foreground = text;
        t.ring = accent;
        t.caret = accent;
        t.selection = accent_soft;
        t.title_bar = theme.titlebar_bg();
        t.title_bar_border = theme.border_subtle();
        t.popover = card;
        t.popover_foreground = text;
        t.scrollbar = subtle;
        t.scrollbar_thumb = rgba(0x94a3b880).into();
        t.scrollbar_thumb_hover = rgba(0x94a3b8cc).into();
        t.radius = gpui::px(6.0);
        t.radius_lg = gpui::px(10.0);
        t.font_size = gpui::px(13.0);
    });
}
