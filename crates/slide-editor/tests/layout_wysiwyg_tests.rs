use slide_editor::app::Message;
use slide_editor::app::SlideEditorApp;
use slide_editor::app::StageViewMode;
use slide_editor::compiler_bridge::CompilerBridge;
use slide_editor::model::ast_engine::TypstDocumentEngine;
use slide_editor::model::ast_engine::WysiwygBlock;
use slide_editor::model::layout_ops::ColumnRatioPreset;
use slide_editor::model::layout_ops::HorizontalAlign;
use slide_editor::model::layout_ops::LayoutPreset;
use slide_editor::model::layout_ops::adjust_grid_column_weight;
use slide_editor::model::layout_ops::extract_grid_column_specs;
use slide_editor::model::layout_ops::set_block_alignment;
use slide_editor::model::layout_ops::set_grid_column_ratio;
use slide_editor::model::layout_ops::set_grid_column_width;
use slide_editor::model::layout_ops::set_grid_gutter;
use slide_editor::model::layout_ops::split_block_into_columns;
use slide_editor::model::layout_ops::swap_grid_columns;
use slide_editor::model::layout_ops::unwrap_grid_to_vertical;
use slide_editor::model::layout_ops::wrap_blocks_into_columns;

#[test]
fn test_layout_ops_round_trip() {
    let source = "= Heading\n\nParagraph content.";
    let engine = TypstDocumentEngine::from_source(source.to_string());
    let blocks = &engine.slides[0].blocks;
    let first = blocks[0].range();
    let second = blocks[1].range();

    let combined = wrap_blocks_into_columns(source, first, second, ColumnRatioPreset::Equal2)
        .expect("should combine two blocks");
    assert!(combined.contains("#grid("));
    assert!(combined.contains("columns: (1fr, 1fr)"));
    assert!(combined.contains("= Heading"));
    assert!(combined.contains("Paragraph content."));

    let updated_ratio = set_grid_column_ratio(&combined, ColumnRatioPreset::WideLeft);
    assert!(updated_ratio.contains("columns: (2fr, 1fr)"));

    let updated_gutter = set_grid_gutter(&updated_ratio, 24);
    assert!(updated_gutter.contains("gutter: 24pt"));

    let swapped = swap_grid_columns(&updated_gutter, 0, 1).expect("should swap columns");
    let p_pos = swapped.find("Paragraph content.").unwrap();
    let h_pos = swapped.find("= Heading").unwrap();
    assert!(p_pos < h_pos, "second column should now appear first");

    let unwrapped = unwrap_grid_to_vertical(&swapped).expect("should unwrap grid");
    assert!(!unwrapped.contains("#grid("));
    assert!(unwrapped.contains("Paragraph content."));
    assert!(unwrapped.contains("= Heading"));
}

#[test]
fn test_split_and_align_ops() {
    let split = split_block_into_columns("= Key Point", ColumnRatioPreset::WideRight);
    assert!(split.contains("columns: (1fr, 2fr)"));
    assert!(split.contains("= Key Point"));
    assert!(split.contains("Right Column"));

    let aligned = set_block_alignment("Hello world", HorizontalAlign::Center);
    assert!(aligned.contains("#align(center)"));
    let re_aligned = set_block_alignment(&aligned, HorizontalAlign::Right);
    assert!(re_aligned.contains("#align(right)"));
    assert!(!re_aligned.contains("#align(center)"));
}

#[test]
fn test_grid_and_columns_preserved_as_multi_column_block() {
    let src_grid = "#slide(title: [Two Cols])[\n  #grid(columns: (1fr, 1fr), [\n    Left\n  ], [\n    Right\n  ])\n]";
    let engine_grid = TypstDocumentEngine::from_source(src_grid.to_string());
    assert_eq!(engine_grid.slides.len(), 1);
    assert!(
        engine_grid.slides[0]
            .blocks
            .iter()
            .any(WysiwygBlock::is_multi_column),
        "#grid should be preserved as multi-column block"
    );

    let src_cols = "#slide(title: [Two Cols])[\n  #columns(2, [\n    Left\n  ])\n]";
    let engine_cols = TypstDocumentEngine::from_source(src_cols.to_string());
    assert!(
        engine_cols.slides[0]
            .blocks
            .iter()
            .any(WysiwygBlock::is_multi_column),
        "#columns should be preserved as multi-column block"
    );
}

#[test]
fn test_all_layout_presets_compile() {
    let compiler = CompilerBridge::new();
    for preset in LayoutPreset::ALL {
        let doc = format!("#import \"slide.typ\": *\n{}", preset.typst_snippet());
        let res = compiler.compile_source(&doc, None);
        assert!(
            res.is_ok(),
            "LayoutPreset::{:?} failed to compile: {:?}",
            preset,
            res.err()
        );
    }
}

#[test]
fn test_app_stage_inspector_and_2d_layout_messages() {
    let mut app = SlideEditorApp::new(None, false);
    assert_eq!(app.stage_view_mode, StageViewMode::SplitCompose);
    assert!(app.inspector_visible);

    let _ = app.update(Message::SetStageViewMode(StageViewMode::VisualStage));
    assert_eq!(app.stage_view_mode, StageViewMode::VisualStage);

    let _ = app.update(Message::ToggleInspector);
    assert!(!app.inspector_visible);

    let _ = app.update(Message::HoverBlock(Some((0, 0))));
    assert_eq!(app.hovered_block, Some((0, 0)));

    let _ = app.update(Message::SelectBlockFromStage {
        slide_idx: 0,
        block_idx: 0,
    });
    assert_eq!(app.selected_block, Some((0, 0)));

    let before_len = app.doc.source_text.len();
    let _ = app.update(Message::InsertLayoutPreset(LayoutPreset::ThreeColumnCards));
    assert!(app.doc.source_text.len() > before_len);
    assert!(app.doc.source_text.contains("01. Pillar One"));
}

#[test]
fn test_column_ratio_presets_match_column_count() {
    let p2 = ColumnRatioPreset::presets_for_count(2);
    assert!(!p2.is_empty());
    assert!(p2.iter().all(|p| p.column_count() == 2));

    let p3 = ColumnRatioPreset::presets_for_count(3);
    assert!(!p3.is_empty());
    assert!(p3.iter().all(|p| p.column_count() == 3));

    assert!(ColumnRatioPreset::presets_for_count(4).is_empty());
}

#[test]
fn test_manual_column_width_and_weight_adjustments() {
    let grid = "#grid(\n  columns: (1fr, 2fr),\n  gutter: 16pt,\n  [\n    #video(\"assets/demo.mp4\")\n  ],\n  [\n    #callout(title: \"Notes\")[\n      Details\n    ]\n  ],\n)";
    let specs = extract_grid_column_specs(grid);
    assert_eq!(specs, vec!["1fr".to_string(), "2fr".to_string()]);

    let bumped = adjust_grid_column_weight(grid, 0, 1);
    assert_eq!(
        extract_grid_column_specs(&bumped),
        vec!["2fr".to_string(), "2fr".to_string()]
    );

    let custom_pct = set_grid_column_width(&bumped, 0, "35%");
    assert_eq!(
        extract_grid_column_specs(&custom_pct),
        vec!["35%".to_string(), "2fr".to_string()]
    );

    let pct_bumped = adjust_grid_column_weight(&custom_pct, 0, 1);
    assert_eq!(
        extract_grid_column_specs(&pct_bumped),
        vec!["40%".to_string(), "2fr".to_string()]
    );

    let custom_pt = set_grid_column_width(&pct_bumped, 1, "180pt");
    let pt_dec = adjust_grid_column_weight(&custom_pt, 1, -2);
    assert_eq!(
        extract_grid_column_specs(&pt_dec),
        vec!["40%".to_string(), "160pt".to_string()]
    );
}

#[test]
fn test_app_grid_column_width_add_and_delete_messages() {
    let mut app = SlideEditorApp::new(None, false);
    let _ = app.update(Message::InsertLayoutPreset(LayoutPreset::TwoColumnEven));

    let slide_idx = app.active_slide;
    let grid_idx = app.engine.slides[slide_idx]
        .blocks
        .iter()
        .position(WysiwygBlock::is_multi_column)
        .expect("inserted 2-col grid");

    let _ = app.update(Message::AdjustGridColumnWeight {
        slide_idx,
        block_idx: grid_idx,
        col_idx: 0,
        delta: 1,
    });
    assert!(
        app.engine.slides[slide_idx].blocks[grid_idx]
            .raw()
            .contains("(2fr, 1fr)")
    );

    let _ = app.update(Message::SetGridColumnWidth {
        slide_idx,
        block_idx: grid_idx,
        col_idx: 1,
        width: "40%".to_string(),
    });
    assert!(
        app.engine.slides[slide_idx].blocks[grid_idx]
            .raw()
            .contains("(2fr, 40%)")
    );

    let _ = app.update(Message::AddGridColumn {
        slide_idx,
        block_idx: grid_idx,
    });
    assert_eq!(
        extract_grid_column_specs(app.engine.slides[slide_idx].blocks[grid_idx].raw()).len(),
        3
    );

    let _ = app.update(Message::DeleteGridColumn {
        slide_idx,
        block_idx: grid_idx,
        col_idx: 2,
    });
    assert_eq!(
        extract_grid_column_specs(app.engine.slides[slide_idx].blocks[grid_idx].raw()).len(),
        2
    );
}

#[test]
fn test_open_multifile_directory_and_switch_module() {
    let tmp = tempfile::TempDir::new().unwrap();
    let root = tmp.path();
    std::fs::create_dir_all(root.join("chapters")).unwrap();

    let deck_typ = root.join("deck.typ");
    let ch1_typ = root.join("chapters/ch1.typ");
    std::fs::write(&deck_typ, "#include \"chapters/ch1.typ\"\n").unwrap();
    std::fs::write(&ch1_typ, "= Chapter One\nOriginal text\n").unwrap();

    let mut doc = slide_editor::document::EditorDocument::open(root).expect("open dir");
    assert_eq!(
        doc.compile_entrypoint().unwrap().file_name().unwrap(),
        "deck.typ"
    );
    assert_eq!(doc.module_files.len(), 2);

    doc.switch_active_file(&ch1_typ).expect("switch to ch1");
    assert_eq!(doc.file_path.as_deref(), Some(ch1_typ.as_path()));
    assert_eq!(
        doc.compile_entrypoint().unwrap().file_name().unwrap(),
        "deck.typ"
    );
    assert!(doc.source_text.contains("Original text"));

    doc.source_text = "= Chapter One\nUpdated text\n".to_string();
    doc.is_dirty = true;
    let compile_src = doc.compile_source_text();
    assert!(compile_src.contains("chapters/ch1.typ"));
    let flushed = std::fs::read_to_string(&ch1_typ).unwrap();
    assert!(flushed.contains("Updated text"));
}

#[test]
fn test_modals_render_with_very_long_error_messages() {
    let long_err = "E".repeat(600);
    let theme = slide_editor::ui::theme::AppTheme::Dark;

    let _open_el = slide_editor::ui::modals::view_open_modal(
        theme,
        "C:\\nonexistent\\very\\long\\path\\to\\presentation.typ",
        Some(&long_err),
        &[],
    );

    let _export_el = slide_editor::ui::modals::view_export_modal(
        theme,
        slide_editor::app::ExportFormat::Pdf,
        "C:\\output\\deck.pdf",
        2.0,
        slide_editor::app::ExportPageSelection::All,
        "",
        true,
        0,
        5,
        Some(&long_err),
        false,
        slide_core::security::AuthMode::Passphrase,
        "",
        12,
        "",
        "",
    );
}
