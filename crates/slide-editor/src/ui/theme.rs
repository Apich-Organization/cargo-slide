//! Design-system palette and typography tokens for the GPUI editor.
//!
//! The palette is tuned for long editing sessions: calm neutral surfaces,
//! crisp hairline borders, and a single indigo accent that carries selection,
//! focus, and primary actions.

use gpui::Hsla;
use gpui::Rgba;
use gpui::rgb;
use gpui::rgba;
use gpui_component::Theme;
use gpui_component::ThemeMode;

// -------------------------------------------------------------------------
// Design System Tokens: Border Radii Hierarchy
// -------------------------------------------------------------------------

pub const RADIUS_XS: f32 = 4.0;
pub const RADIUS_SM: f32 = 6.0;
pub const RADIUS_MD: f32 = 10.0;
pub const RADIUS_LG: f32 = 14.0;
pub const RADIUS_XL: f32 = 20.0;
pub const RADIUS_FULL: f32 = 999.0;

/// Height of the custom window title bar in pixels.
pub const TITLEBAR_HEIGHT: f32 = 36.0;

/// Application color theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AppTheme {
    /// Crisp Titanium & Alabaster Light Mode
    #[default]
    Light,
    /// Deep Obsidian & Slate Dark Mode
    Dark,
}

impl AppTheme {
    #[must_use]
    pub const fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }

    #[must_use]
    pub const fn is_light(self) -> bool {
        matches!(self, Self::Light)
    }

    #[must_use]
    pub const fn toggle(self) -> Self {
        match self {
            | Self::Light => Self::Dark,
            | Self::Dark => Self::Light,
        }
    }

    /// Main canvas backdrop behind panels and cards.
    #[must_use]
    pub fn bg_canvas(self) -> Hsla {
        match self {
            | Self::Light => rgb(0xeff2f6).into(),
            | Self::Dark => rgb(0x0a0d13).into(),
        }
    }

    /// Translucent panel surface.
    #[must_use]
    pub fn bg_surface(self) -> Hsla {
        match self {
            | Self::Light => rgba(0xfffffff2).into(),
            | Self::Dark => rgba(0x121722f2).into(),
        }
    }

    /// Opaque panel surface (sidebars, toolbars).
    #[must_use]
    pub fn bg_surface_solid(self) -> Hsla {
        match self {
            | Self::Light => rgb(0xffffff).into(),
            | Self::Dark => rgb(0x121722).into(),
        }
    }

    /// Elevated card surface.
    #[must_use]
    pub fn bg_card(self) -> Hsla {
        match self {
            | Self::Light => rgb(0xffffff).into(),
            | Self::Dark => rgb(0x161c28).into(),
        }
    }

    /// Subtle filled surface (chips, inactive segments, inputs).
    #[must_use]
    pub fn bg_subtle(self) -> Hsla {
        match self {
            | Self::Light => rgb(0xedf1f6).into(),
            | Self::Dark => rgb(0x1c2331).into(),
        }
    }

    /// Popover / elevated surface.
    #[must_use]
    pub fn bg_elevated(self) -> Hsla {
        match self {
            | Self::Light => rgb(0xffffff).into(),
            | Self::Dark => rgb(0x1e2635).into(),
        }
    }

    /// Window title bar background.
    #[must_use]
    pub fn titlebar_bg(self) -> Hsla {
        match self {
            | Self::Light => rgb(0xf7f9fc).into(),
            | Self::Dark => rgb(0x0e121a).into(),
        }
    }

    /// Hairline border between panels and around controls.
    #[must_use]
    pub fn border_color(self) -> Hsla {
        match self {
            | Self::Light => rgba(0x0f172a1f).into(),
            | Self::Dark => rgba(0xffffff1f).into(),
        }
    }

    /// Very soft divider used inside cards and lists.
    #[must_use]
    pub fn border_subtle(self) -> Hsla {
        match self {
            | Self::Light => rgba(0x0f172a12).into(),
            | Self::Dark => rgba(0xffffff12).into(),
        }
    }

    /// Stronger border for emphasized controls.
    #[must_use]
    pub fn border_strong(self) -> Hsla {
        match self {
            | Self::Light => rgba(0x0f172a33).into(),
            | Self::Dark => rgba(0xffffff33).into(),
        }
    }

    /// Focus / selected border.
    #[must_use]
    pub fn border_active(self) -> Hsla {
        match self {
            | Self::Light => rgb(0x4f46e5).into(),
            | Self::Dark => rgb(0x818cf8).into(),
        }
    }

    #[must_use]
    pub fn text_primary(self) -> Hsla {
        match self {
            | Self::Light => rgb(0x0f172a).into(),
            | Self::Dark => rgb(0xf1f5f9).into(),
        }
    }

    #[must_use]
    pub fn text_secondary(self) -> Hsla {
        match self {
            | Self::Light => rgb(0x475569).into(),
            | Self::Dark => rgb(0xa3b0c2).into(),
        }
    }

    #[must_use]
    pub fn text_muted(self) -> Hsla {
        match self {
            | Self::Light => rgb(0x8a97ab).into(),
            | Self::Dark => rgb(0x6b7a90).into(),
        }
    }

    #[must_use]
    pub fn accent(self) -> Hsla {
        match self {
            | Self::Light => rgb(0x4f46e5).into(),
            | Self::Dark => rgb(0x6366f1).into(),
        }
    }

    #[must_use]
    pub fn accent_hover(self) -> Hsla {
        match self {
            | Self::Light => rgb(0x4338ca).into(),
            | Self::Dark => rgb(0x818cf8).into(),
        }
    }

    #[must_use]
    pub fn accent_cyan(self) -> Hsla {
        match self {
            | Self::Light => rgb(0x0284c7).into(),
            | Self::Dark => rgb(0x38bdf8).into(),
        }
    }

    #[must_use]
    pub fn accent_purple(self) -> Hsla {
        match self {
            | Self::Light => rgb(0x7c3aed).into(),
            | Self::Dark => rgb(0xa78bfa).into(),
        }
    }

    #[must_use]
    pub fn danger(self) -> Hsla {
        match self {
            | Self::Light => rgb(0xdc2626).into(),
            | Self::Dark => rgb(0xf87171).into(),
        }
    }

    #[must_use]
    pub fn warning(self) -> Hsla {
        match self {
            | Self::Light => rgb(0xd97706).into(),
            | Self::Dark => rgb(0xfbbf24).into(),
        }
    }

    #[must_use]
    pub fn success(self) -> Hsla {
        match self {
            | Self::Light => rgb(0x16a34a).into(),
            | Self::Dark => rgb(0x4ade80).into(),
        }
    }

    #[must_use]
    pub fn glass_highlight(self) -> Hsla {
        match self {
            | Self::Light => rgba(0xffffffb3).into(),
            | Self::Dark => rgba(0xffffff14).into(),
        }
    }

    #[must_use]
    pub fn backdrop(self) -> Hsla {
        match self {
            | Self::Light => rgba(0x0f172a59).into(),
            | Self::Dark => rgba(0x020617b8).into(),
        }
    }

    #[must_use]
    pub fn code_bg(self) -> Hsla {
        match self {
            | Self::Light => rgb(0xf6f8fb).into(),
            | Self::Dark => rgb(0x0d1119).into(),
        }
    }

    /// Accent tinted background for chips and selected rows.
    #[must_use]
    pub fn accent_soft(self) -> Hsla {
        match self {
            | Self::Light => rgba(0x4f46e514).into(),
            | Self::Dark => rgba(0x818cf824).into(),
        }
    }

    /// Stronger accent tint for hovered selected rows.
    #[must_use]
    pub fn accent_soft_hover(self) -> Hsla {
        match self {
            | Self::Light => rgba(0x4f46e521).into(),
            | Self::Dark => rgba(0x818cf833).into(),
        }
    }

    /// Generic hover wash for ghost controls and list rows.
    #[must_use]
    pub fn hover_bg(self) -> Hsla {
        match self {
            | Self::Light => rgba(0x0f172a0c).into(),
            | Self::Dark => rgba(0xffffff0d).into(),
        }
    }

    /// Generic pressed / active wash for ghost controls and list rows.
    #[must_use]
    pub fn active_bg(self) -> Hsla {
        match self {
            | Self::Light => rgba(0x0f172a17).into(),
            | Self::Dark => rgba(0xffffff17).into(),
        }
    }

    /// Soft danger tint for destructive buttons.
    #[must_use]
    pub fn danger_soft(self) -> Hsla {
        match self {
            | Self::Light => rgba(0xdc262614).into(),
            | Self::Dark => rgba(0xf8717124).into(),
        }
    }

    /// Subtle drop-shadow color.
    #[must_use]
    pub fn shadow_color(self) -> Rgba {
        match self {
            | Self::Light => rgba(0x0f172a1f),
            | Self::Dark => rgba(0x00000059),
        }
    }
}

/// Synchronize the `gpui-component` global theme with our palette.
pub fn sync_component_theme(
    theme: AppTheme,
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
    let bg = theme.bg_surface_solid();
    let card = theme.bg_card();
    let subtle = theme.bg_subtle();
    let border = theme.border_color();
    let text = theme.text_primary();
    let secondary_text = theme.text_secondary();
    let muted_text = theme.text_muted();
    let accent_soft = theme.accent_soft();
    let danger = theme.danger();
    let danger_hover = with_alpha(danger, 0.88);
    Theme::update(cx, |t| {
        t.background = bg;
        t.foreground = text;
        t.border = border;
        t.input = theme.border_color();
        t.muted = subtle;
        t.muted_foreground = muted_text;
        t.primary = accent;
        t.primary_hover = accent_hover;
        t.primary_active = accent_hover;
        t.primary_foreground = rgb(0xffffff).into();
        t.button = card;
        t.button_hover = subtle;
        t.button_active = theme.active_bg();
        t.button_foreground = text;
        t.button_primary = accent;
        t.button_primary_hover = accent_hover;
        t.button_primary_active = accent_hover;
        t.button_primary_foreground = rgb(0xffffff).into();
        t.button_secondary = subtle;
        t.button_secondary_hover = theme.active_bg();
        t.button_secondary_active = theme.active_bg();
        t.button_secondary_foreground = secondary_text;
        t.secondary = subtle;
        t.secondary_hover = theme.active_bg();
        t.secondary_active = theme.active_bg();
        t.secondary_foreground = secondary_text;
        t.danger = danger;
        t.danger_hover = danger_hover;
        t.danger_active = danger;
        t.danger_foreground = rgb(0xffffff).into();
        t.button_danger = danger;
        t.button_danger_hover = danger_hover;
        t.button_danger_active = danger;
        t.button_danger_foreground = rgb(0xffffff).into();
        t.accent = accent_soft;
        t.accent_foreground = text;
        t.ring = accent;
        t.caret = accent;
        t.selection = theme.accent_soft_hover();
        t.title_bar = theme.titlebar_bg();
        t.title_bar_border = theme.border_subtle();
        t.status_bar = bg;
        t.status_bar_border = theme.border_subtle();
        t.popover = theme.bg_elevated();
        t.popover_foreground = text;
        t.scrollbar = theme.bg_subtle();
        t.scrollbar_thumb = with_alpha(theme.text_muted(), 0.45);
        t.scrollbar_thumb_hover = with_alpha(theme.text_muted(), 0.7);
        t.radius = gpui::px(RADIUS_SM);
        t.radius_lg = gpui::px(RADIUS_MD);
        t.font_size = gpui::px(13.0);
    });
}

/// Parse a `#RRGGBB` / `RRGGBB` / `#RGB` hex color into an [`Hsla`] color.
#[must_use]
pub fn parse_hex_color(hex: &str) -> Option<Hsla> {
    let cleaned = hex.trim().trim_start_matches('#');
    let value = match cleaned.len() {
        | 3 => {
            let r = u8::from_str_radix(&cleaned[0..1], 16).ok()? * 17;
            let g = u8::from_str_radix(&cleaned[1..2], 16).ok()? * 17;
            let b = u8::from_str_radix(&cleaned[2..3], 16).ok()? * 17;
            (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b)
        },
        | 6 => u32::from_str_radix(cleaned, 16).ok()?,
        | 8 => u32::from_str_radix(&cleaned[0..6], 16).ok()?,
        | _ => return None,
    };
    Some(Rgba::from(rgb(value)).into())
}

/// Resolve a Typst color specification (`rgb(...)`, named colors, hex) into a color.
#[must_use]
pub fn parse_color_spec(
    spec: &str,
    theme: AppTheme,
) -> Option<Hsla> {
    let s = spec.trim().trim_matches('"').trim_matches('\'');
    if let Some(hex) = s.strip_prefix("rgb(").and_then(|v| v.strip_suffix(')')) {
        let inner = hex.trim().trim_matches('"').trim_matches('\'');
        if let Some(c) = parse_hex_color(inner) {
            return Some(c);
        }
    }
    if let Some(hex) = s.strip_prefix('#') {
        return parse_hex_color(hex);
    }
    match s.to_ascii_lowercase().as_str() {
        | "accent" | "slide-colors.accent" | "primary" | "indigo" => Some(theme.accent()),
        | "accent-cyan" | "cyan" | "info" => Some(theme.accent_cyan()),
        | "accent-purple" | "purple" | "violet" => Some(theme.accent_purple()),
        | "accent-orange" | "orange" | "warning" | "amber" => Some(theme.warning()),
        | "accent-green" | "green" | "success" | "emerald" => Some(theme.success()),
        | "accent-red" | "red" | "danger" | "error" => Some(theme.danger()),
        | "black" => Some(rgb(0x000000).into()),
        | "white" => Some(rgb(0xffffff).into()),
        | "gray" | "grey" => Some(theme.text_secondary()),
        | _ => parse_hex_color(s),
    }
}

/// Convert an [`Hsla`] color to an opaque RGBA tuple.
#[must_use]
pub fn hsla_to_rgba(color: Hsla) -> Rgba {
    Rgba::from(color)
}

/// Convert an [`Hsla`] with an explicit alpha.
#[must_use]
pub fn with_alpha(
    color: Hsla,
    alpha: f32,
) -> Hsla {
    let mut out = color;
    out.a = alpha;
    out
}

/// Helper to build a subtle translucent surface from the theme.
#[must_use]
pub fn surface_tint(
    theme: AppTheme,
    alpha: f32,
) -> Hsla {
    with_alpha(theme.bg_elevated(), alpha)
}
