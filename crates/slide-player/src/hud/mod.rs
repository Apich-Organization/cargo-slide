use slide_core::animation::blend_pixel_fast;
use slide_core::chart::ChartData;
use slide_core::chart::ChartTransform;
use slide_core::chart::ChartType;
use slide_core::chart::DEFAULT_CHART_COLORS;
use slide_core::chart::SeriesData;
use slide_core::model::Rect;
use slide_core::model::RenderMetrics;

pub const PALETTE_COLORS: [(&str, u32); 14] = [
    ("Cyan", 0xFF00E5FF),     // Neon Cyan
    ("Red", 0xFFFF3366),      // Crimson Neon Red
    ("Green", 0xFF00E676),    // Bright Emerald Green
    ("Yellow", 0xFFFFD600),   // Solar Yellow
    ("Purple", 0xFFD500F9),   // Electric Purple
    ("White", 0xFFFFFFFF),    // Crisp White
    ("Orange", 0xFFFF9100),   // Vivid Coral Orange
    ("Pink", 0xFFFF4081),     // Hot Pink
    ("Sky", 0xFF00B0FF),      // Deep Sky Blue
    ("Lime", 0xFF76FF03),     // Electric Lime
    ("Mint", 0xFF69F0AE),     // Pastel Mint
    ("Gold", 0xFFFFAB00),     // Amber Gold
    ("Violet", 0xFF7C4DFF),   // Neon Violet
    ("Charcoal", 0xFF1E293B), // Slate Charcoal
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BrushType {
    #[default]
    Pen, // Solid pen
    Highlighter, // Translucent marker
    Neon,        // Glowing luminous stroke
    Arrow,       // Directional arrow
}

impl BrushType {
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            | Self::Pen => "PEN",
            | Self::Highlighter => "HL",
            | Self::Neon => "NEON",
            | Self::Arrow => "ARRW",
        }
    }

    #[must_use]
    pub const fn cycle(&self) -> Self {
        match self {
            | Self::Pen => Self::Highlighter,
            | Self::Highlighter => Self::Neon,
            | Self::Neon => Self::Arrow,
            | Self::Arrow => Self::Pen,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresenterMode {
    Normal,
    Laser,
    Pen,
    Spotlight,
    Eraser,
}

#[derive(Debug, Clone)]
pub struct InkStroke {
    pub points: Vec<(usize, usize)>,
    pub color: u32,
    pub width: usize,
    pub brush_type: BrushType,
}

/// Color theme for Presenter HUD tools and overlays
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum HudTheme {
    /// Sleek dark theme (optimal for dark slides)
    #[default]
    Dark,
    /// High-contrast crisp light theme (optimal for white/light slides)
    Light,
}

impl HudTheme {
    /// Toggle between Dark and Light themes
    #[must_use]
    pub const fn toggle(self) -> Self {
        match self {
            | Self::Dark => Self::Light,
            | Self::Light => Self::Dark,
        }
    }

    /// Check if active theme is light
    #[must_use]
    pub const fn is_light(self) -> bool {
        matches!(self, Self::Light)
    }

    /// Short label for dock button
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            | Self::Dark => "DRK",
            | Self::Light => "LGT",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockAction {
    Prev,
    Next,
    ModeNormal,
    ModeLaser,
    ModePen,
    ModeSpotlight,
    ModeEraser,
    TogglePalette,
    ClearInk,
    ToggleMute,
    ToggleTimer,
    ToggleGrid,
    ToggleNotes,
    ToggleBlank,
    ToggleTheme,
    ToggleFullscreen,
    ToggleHelp,
}


pub mod chart_inspector;
pub mod overlays;
pub mod presenter_tools;
pub mod primitives;

pub use chart_inspector::*;
pub use overlays::*;
pub use presenter_tools::*;
pub use primitives::*;

#[cfg(test)]
mod tests {
    use super::*;
    use slide_core::chart::ChartData;
    use slide_core::chart::ChartType;
    use slide_core::chart::SeriesData;

    fn make_sample_chart() -> ChartData {
        let mut chart = ChartData::new(ChartType::Bar);
        chart.title = Some("Quarterly Performance".into());
        chart.categories = vec!["Q1".into(), "Q2".into(), "Q3".into(), "Q4".into()];
        chart.series.push(SeriesData {
            name: "Revenue".into(),
            values: vec![120.0, 200.0, 150.0, 310.0],
            color: Some("#38bdf8".into()),
        });
        chart.series.push(SeriesData {
            name: "Profit".into(),
            values: vec![40.0, 80.0, 60.0, 140.0],
            color: Some("#34d399".into()),
        });
        chart
    }

    #[test]
    fn test_chart_inspector_state() {
        let chart = make_sample_chart();
        let mut inspector = ChartInspectorState::new(chart, ChartType::Bar);

        assert_eq!(inspector.active_type, ChartType::Bar);
        inspector.cycle_type();
        assert_eq!(inspector.active_type, ChartType::Line);
        inspector.cycle_type();
        assert_eq!(inspector.active_type, ChartType::Area);

        // Toggle series
        inspector.toggle_series(1);
        assert!(inspector.hidden_series.contains(&1));
        inspector.toggle_series(1);
        assert!(!inspector.hidden_series.contains(&1));

        // Format cycle
        inspector.cycle_format();
        assert_eq!(
            inspector.chart_data.format,
            slide_core::chart::NumberFormat::Currency
        );

        // Filter by numeric query "> 150"
        inspector.search_query = "> 150".into();
        inspector.recompute_cache();
        let filtered = inspector.get_filtered_category_indices();
        // Series Revenue has 120, 200, 150, 310. Q2 (200) and Q4 (310) match.
        assert_eq!(filtered, &[1, 3]);

        // Filter by text query "Q1"
        inspector.search_query = "q1".into();
        inspector.recompute_cache();
        assert_eq!(inspector.get_filtered_category_indices(), &[0]);

        // Sorting by category descending
        inspector.search_query.clear();
        inspector.sort_column = Some(0);
        inspector.sort_ascending = false;
        inspector.recompute_cache();
        assert_eq!(inspector.get_filtered_category_indices(), &[3, 2, 1, 0]);

        // Clear filter
        inspector.clear_filter();
        assert!(inspector.search_query.is_empty());
        assert_eq!(inspector.get_filtered_category_indices().len(), 4);

        // Toast
        inspector.show_toast("Testing Toast");
        assert!(inspector.toast_message.is_some());
    }

    #[test]
    fn test_chart_inspector_hit_test() {
        let chart = make_sample_chart();
        let inspector = ChartInspectorState::new(chart, ChartType::Bar);
        let width = 1280;
        let height = 720;

        let (_modal_rect, _, close_btn, export_btn, _, _, _, right_pane) =
            get_inspector_layout(width, height);

        // Click outside modal
        let outside_action = hit_test_chart_inspector(&inspector, width, height, 5.0, 5.0);
        assert_eq!(outside_action, Some(InspectorAction::Close));

        // Click close button
        let close_action = hit_test_chart_inspector(
            &inspector,
            width,
            height,
            close_btn.x + close_btn.width * 0.5,
            close_btn.y + close_btn.height * 0.5,
        );
        assert_eq!(close_action, Some(InspectorAction::Close));

        // Click export button
        let export_action = hit_test_chart_inspector(
            &inspector,
            width,
            height,
            export_btn.x + export_btn.width * 0.5,
            export_btn.y + export_btn.height * 0.5,
        );
        assert_eq!(export_action, Some(InspectorAction::ExportCsv));

        // Table controls hit testing
        let (search_box, clear_btn, format_btn) = get_table_control_rects(right_pane);
        assert_eq!(
            hit_test_chart_inspector(
                &inspector,
                width,
                height,
                search_box.x + 2.0,
                search_box.y + 2.0
            ),
            Some(InspectorAction::FocusSearch)
        );
        assert_eq!(
            hit_test_chart_inspector(
                &inspector,
                width,
                height,
                clear_btn.x + 2.0,
                clear_btn.y + 2.0
            ),
            Some(InspectorAction::ClearFilter)
        );
        assert_eq!(
            hit_test_chart_inspector(
                &inspector,
                width,
                height,
                format_btn.x + 2.0,
                format_btn.y + 2.0
            ),
            Some(InspectorAction::CycleFormat)
        );
    }

    #[test]
    fn test_chart_visualizer_rendering_all_types() {
        let chart = make_sample_chart();
        let width = 800;
        let height = 600;
        let mut buffer = vec![0u32; width * height];
        let rect = Rect::new(50.0, 50.0, 700.0, 500.0);
        let empty_set = std::collections::HashSet::new();

        for &t in &[
            ChartType::Bar,
            ChartType::Line,
            ChartType::Area,
            ChartType::Pie,
            ChartType::Donut,
        ] {
            draw_chart_visualizer(
                &mut buffer,
                width,
                height,
                rect,
                &chart,
                t,
                &empty_set,
                Some(1),
                Some((200.0, 200.0)),
                Some((0, 1)),
            );
        }
    }

    #[test]
    fn test_draw_chart_inspector_full() {
        let chart = make_sample_chart();
        let mut inspector = ChartInspectorState::new(chart, ChartType::Bar);
        inspector.show_toast("Export Complete");

        let width = 1024;
        let height = 768;
        let mut buffer = vec![0u32; width * height];

        draw_chart_inspector(&mut buffer, width, height, &inspector, 500.0, 400.0);
    }

    #[test]
    fn test_truncate_text_to_width() {
        assert_eq!(truncate_text_to_width("Short", 100), "Short");
        assert_eq!(
            truncate_text_to_width("A very long category name exceeding max width", 70),
            "A very ..."
        );
        assert_eq!(truncate_text_to_width("Tiny", 14), "Ti");
        assert_eq!(truncate_text_to_width("Zero", 0), "");
        assert_eq!(truncate_text_to_width("ExactFit", 8 * 7), "ExactFit");
    }

    #[test]
    fn test_volume_slider_geometry_and_hover_zone() {
        for theme in [HudTheme::Dark, HudTheme::Light] {
            let (popup_rect, track_rect) = get_volume_slider_rects(1280, 720, false, theme);
            assert!(popup_rect.width >= 30.0);
            assert!(popup_rect.height >= 120.0);
            assert!(popup_rect.contains(track_rect.x, track_rect.y));

            let hover_rect = get_volume_slider_hover_rect(1280, 720, false, theme);
            // Hover rect must contain the popup
            assert!(hover_rect.contains(popup_rect.x, popup_rect.y));
            assert!(hover_rect.contains(
                popup_rect.x + popup_rect.width,
                popup_rect.y + popup_rect.height
            ));

            // Point right below popup (in former gap) must be inside hover rect
            let gap_y = popup_rect.y + popup_rect.height + 2.0;
            assert!(hover_rect.contains(popup_rect.x + popup_rect.width * 0.5, gap_y));

            // Hit testing volume slider
            let center_x = track_rect.x + track_rect.width * 0.5;
            let top_vol = hit_test_volume_slider(1280, 720, false, theme, center_x, track_rect.y);
            assert_eq!(top_vol, Some(1.0));
            let bottom_vol = hit_test_volume_slider(
                1280,
                720,
                false,
                theme,
                center_x,
                track_rect.y + track_rect.height,
            );
            assert_eq!(bottom_vol, Some(0.0));
        }
    }

    #[test]
    fn test_dynamic_table_column_widths() {
        let mut chart = make_sample_chart();
        let (cat_w_short, s_w_short) = get_table_column_widths(400.0, &chart, 2);
        assert!(cat_w_short >= 85.0);
        assert!(s_w_short > 0.0);

        chart.categories = vec![
            "United States Eastern Seaboard Region".into(),
            "Europe & Middle East Central Operations".into(),
        ];
        let (cat_w_long, s_w_long) = get_table_column_widths(400.0, &chart, 2);
        assert!(cat_w_long > cat_w_short);
        assert!(cat_w_long <= 400.0 - 68.0 * 2.0);
        assert!(s_w_long >= 68.0);
        assert!((cat_w_long + s_w_long * 2.0 - 400.0).abs() < 0.1);
    }

    #[test]
    fn test_series_chip_widths_expansion() {
        let chart = make_sample_chart();
        let series_strip = Rect::new(50.0, 48.0, 900.0, 28.0);
        let chips = get_series_chip_rects(series_strip, &chart.series);
        assert_eq!(chips.len(), chart.series.len());

        for (s_idx, chip_rect) in &chips {
            let s = &chart.series[*s_idx];
            // Verify that chip width expands comfortably so text NEVER gets truncated with "..."
            let max_px = (chip_rect.width - 20.0).max(10.0) as usize;
            let chip_text = truncate_text_to_width(&s.name, max_px);
            assert_eq!(
                chip_text, s.name,
                "Series chip label should not be truncated when space is available!"
            );
            // Verify that chip width has expanded into available space to the right
            assert!(
                chip_rect.width >= 100.0,
                "Chip width should expand into available space"
            );
        }
    }

    #[test]
    fn test_unicode_and_emoji_rendering_in_hud() {
        let mut buffer = vec![0u32; 100 * 50];
        let width = 100;
        let height = 50;

        // Test rendering SORT ▼ and SORT ▲
        draw_text(&mut buffer, width, height, 0, 0, "SORT ▼", 0xFFFFFFFF);
        let non_zero_count = buffer.iter().filter(|&&p| p != 0).count();
        assert!(non_zero_count > 0, "SORT ▼ must render visible pixels");

        // Verify draw_text_centered with UTF-8 non-ASCII characters
        let rect = Rect::new(0.0, 0.0, 80.0, 20.0);
        let mut centered_buf = vec![0u32; 80 * 20];
        draw_text_centered(&mut centered_buf, 80, 20, rect, "SORT ▼", 0xFFFFFFFF);
        let centered_pixels = centered_buf.iter().filter(|&&p| p != 0).count();
        assert!(centered_pixels > 0);

        // Test presentation emojis and symbols render properly
        let mut emoji_buf = vec![0u32; 100 * 20];
        draw_text(
            &mut emoji_buf,
            100,
            20,
            0,
            0,
            "📊 📈 🚀 ⚡ ✨ 🗄 💡",
            0xFFFFFFFF,
        );
        assert!(emoji_buf.iter().filter(|&&p| p != 0).count() > 0);

        // Test unmapped character fallback produces a single dot, not a hollow box
        let mut single_char_buf = vec![0u32; 10 * 10];
        draw_char(&mut single_char_buf, 10, 10, 0, 0, '龍', 0xFFFFFFFF);
        let dot_count = single_char_buf.iter().filter(|&&p| p != 0).count();
        assert_eq!(
            dot_count, 1,
            "Unmapped character fallback should be a single dot"
        );
    }

    #[test]
    fn test_spotlight_rendering_and_attenuation() {
        let width = 200;
        let height = 200;
        let mut buffer = vec![0xFFFFFFFFu32; width * height];

        render_spotlight(&mut buffer, width, height, 100, 100, 40);

        // Center pixel should remain un-attenuated (full brightness white)
        let center_pixel = buffer[100 * width + 100];
        assert_eq!(
            center_pixel, 0xFFFFFFFF,
            "Spotlight center should remain bright"
        );

        // Corner pixel should be darkened
        let corner_pixel = buffer[0];
        assert_ne!(
            corner_pixel, 0xFFFFFFFF,
            "Corner pixel must be dimmed by spotlight mask"
        );
    }

    #[test]
    fn test_presenter_clock_pacing_and_target_duration() {
        let width = 300;
        let height = 100;
        let mut buffer = vec![0u32; width * height];

        // Draw with a 10 min (600s) target duration at 5 min (300s) elapsed (50%)
        draw_presenter_clock(&mut buffer, width, height, 300, HudTheme::Dark, Some(600));
        let pixels_drawn = buffer.iter().filter(|&&p| p != 0).count();
        assert!(pixels_drawn > 0, "Presenter clock should render pixels");

        // Draw overtime at 700s with 600s target
        let mut overtime_buf = vec![0u32; width * height];
        draw_presenter_clock(
            &mut overtime_buf,
            width,
            height,
            700,
            HudTheme::Dark,
            Some(600),
        );
        assert!(overtime_buf.iter().filter(|&&p| p != 0).count() > 0);
    }

    #[test]
    fn test_slide_jump_dialog_rendering() {
        let width = 400;
        let height = 200;
        let mut buffer = vec![0u32; width * height];

        draw_slide_jump_dialog(
            &mut buffer,
            width,
            height,
            "12",
            5,
            20,
            HudTheme::Dark,
            Some("Slide 12: Architecture"),
        );
        let drawn_count = buffer.iter().filter(|&&p| p != 0).count();
        assert!(
            drawn_count > 100,
            "Jump dialog must render border, background, and text"
        );
    }

    #[test]
    fn test_draw_slide_grid_overlay_hundreds_of_slides() {
        let mut deck = slide_core::model::SlideDeck::new("Massive Deck");
        for i in 1..=200 {
            deck.slides.push(slide_core::model::Slide {
                page_number: i,
                svg_data: format!(
                    r#"<svg><g><a xlink:href="slide-meta:Slide Title Number {i}"><text>Slide Title Number {i}</text></a></g></svg>"#
                ),
                view_box: slide_core::model::Rect::new(0.0, 0.0, 1920.0, 1080.0),
                hotspots: vec![],
                animation: None,
                steps: vec![],
                notes: if i % 2 == 0 {
                    Some("A note".to_string())
                } else {
                    None
                },
            });
        }
        let width = 1280;
        let height = 720;
        let mut buffer = vec![0u32; width * height];

        // 1. Initial screen: scroll_row = 0
        let (rects_0, max_row) = draw_slide_grid_overlay(
            &mut buffer,
            width,
            height,
            &deck,
            0,
            None,
            HudTheme::Dark,
            0,
            None,
            None,
            "",
            1.0,
        );
        assert!(!rects_0.is_empty(), "Visible cards must be populated");
        assert!(
            max_row > 10,
            "With 200 slides and ~4-5 cols, max_row must be > 10, got {max_row}"
        );
        assert_eq!(rects_0[0].0, 0);

        // 2. Scrolled down screen: scroll_row = 15
        let (rects_15, max_row_15) = draw_slide_grid_overlay(
            &mut buffer,
            width,
            height,
            &deck,
            0,
            None,
            HudTheme::Light,
            15,
            None,
            None,
            "",
            1.0,
        );
        assert_eq!(max_row_15, max_row);
        assert!(!rects_15.is_empty());
        assert!(
            rects_15[0].0 >= 60,
            "Slide index on row 15 must be >= 60, got {}",
            rects_15[0].0
        );

        // 3. Search filtering
        let (filtered_rects, _) = draw_slide_grid_overlay(
            &mut buffer,
            width,
            height,
            &deck,
            0,
            None,
            HudTheme::Dark,
            0,
            None,
            None,
            "42",
            1.0,
        );
        assert!(!filtered_rects.is_empty());
        // Verify matching slide index
        assert!(
            filtered_rects
                .iter()
                .any(|(idx, _)| *idx == 41 || *idx == 141),
            "Search for 42 must match slide 42 (index 41) or 142 (index 141)"
        );

        // 4. Zoom scaling
        let (large_rects, _) = draw_slide_grid_overlay(
            &mut buffer,
            width,
            height,
            &deck,
            0,
            None,
            HudTheme::Dark,
            0,
            None,
            None,
            "",
            1.5,
        );
        assert!(!large_rects.is_empty());
        assert!(large_rects[0].1.width > rects_0[0].1.width);
    }
}
