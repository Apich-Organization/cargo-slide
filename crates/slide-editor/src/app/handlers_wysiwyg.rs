//! Handlers for 2D layout composition, Interactive Vector Stage selection/hover,
//! and right-hand Inspector actions.

use crate::app::Message;
use crate::app::SlideEditorApp;
use crate::model::ast_engine::WysiwygBlock;
use crate::model::block_mutations::add_col_to_grid;
use crate::model::block_mutations::grid_delete_col;
use crate::model::layout_ops::adjust_grid_column_weight;
use crate::model::layout_ops::set_block_alignment;
use crate::model::layout_ops::set_grid_column_ratio;
use crate::model::layout_ops::set_grid_column_width;
use crate::model::layout_ops::set_grid_gutter;
use crate::model::layout_ops::split_block_into_columns;
use crate::model::layout_ops::swap_grid_columns;
use crate::model::layout_ops::unwrap_grid_to_vertical;
use crate::model::layout_ops::wrap_blocks_into_columns;
use crate::types::Task;

impl SlideEditorApp {
    /// Apply a source-level transformation on a single block and trigger recompile.
    fn apply_block_transform<F>(
        &mut self,
        slide_idx: usize,
        block_idx: usize,
        transform: F,
    ) -> Task<Message>
    where
        F: FnOnce(&WysiwygBlock) -> Option<String>,
    {
        let Some(block) = self
            .engine
            .slides
            .get(slide_idx)
            .and_then(|s| s.blocks.get(block_idx))
            .cloned()
        else {
            return Task::none();
        };

        let Some(new_text) = transform(&block) else {
            return Task::none();
        };

        self.push_undo_snapshot();
        self.commit_active_block();
        if self
            .engine
            .update_block_at_range(block.range(), &new_text)
            .is_some()
        {
            self.doc.source_text = self.engine.source_text.clone();
            self.doc.is_dirty = true;
            self.doc.sync_chunks_from_source();
            self.sync_editors_from_doc();
            return self.trigger_recompile_task();
        }
        Task::none()
    }

    /// Handle stage, inspector, and 2D layout messages. Returns `Some(Task)` if handled.
    pub(super) fn handle_wysiwyg_layout_message(
        &mut self,
        message: &Message,
    ) -> Option<Task<Message>> {
        match message {
            | Message::SetStageViewMode(mode) => {
                self.stage_view_mode = *mode;
                Some(Task::none())
            },
            | Message::ToggleInspector => {
                self.inspector_visible = !self.inspector_visible;
                Some(Task::none())
            },
            | Message::HoverFormula(formula) => {
                if let Some(f) = formula
                    && !self.equation_images.contains_key(f)
                    && let Some(handle) = self
                        .compiler
                        .render_equation_to_image(f, self.theme.is_dark())
                {
                    self.equation_images.insert(f.clone(), handle);
                }
                self.active_hover_formula = formula.clone();
                Some(Task::none())
            },
            | Message::HoverBlock(target) => {
                self.hovered_block = *target;
                Some(Task::none())
            },
            | Message::SelectBlock { slide_idx, block_idx } => {
                self.commit_active_block();
                self.active_slide = *slide_idx;
                self.selected_block = Some((*slide_idx, *block_idx));
                Some(Task::none())
            },
            | Message::SelectBlockFromStage { slide_idx, block_idx } => {
                let already_selected = self.selected_block == Some((*slide_idx, *block_idx));
                self.active_slide = *slide_idx;
                self.selected_block = Some((*slide_idx, *block_idx));
                if already_selected
                    && let Some(block) = self
                        .engine
                        .slides
                        .get(*slide_idx)
                        .and_then(|s| s.blocks.get(*block_idx))
                        .cloned()
                {
                    if block.is_multi_column()
                        || matches!(
                            block,
                            WysiwygBlock::FuncCall { ref callee, .. }
                                if matches!(
                                    callee.as_str(),
                                    "table" | "chart" | "chart-bar" | "chart-pie" | "chart-line"
                                        | "plot" | "callout" | "note" | "tip" | "warning"
                                        | "info" | "alert" | "quote" | "box" | "block" | "rect"
                                        | "title-slide" | "video" | "audio" | "audio-player"
                                )
                        )
                    {
                        let callee = match &block {
                            | WysiwygBlock::FuncCall { callee, .. } => callee.clone(),
                            | _ => String::new(),
                        };
                        return Some(self.update(Message::OpenComplexModal {
                            slide_idx: *slide_idx,
                            block_id: block.id().to_string(),
                            range: block.range(),
                            raw: block.raw().to_string(),
                            callee,
                        }));
                    }
                    return Some(self.update(Message::ActivateBlock {
                        slide_idx: *slide_idx,
                        id: block.id().to_string(),
                        range: block.range(),
                        raw: block.raw().to_string(),
                    }));
                }
                Some(Task::none())
            },
            | Message::SplitBlockIntoColumns {
                slide_idx,
                block_idx,
                ratio,
            } => {
                let r = *ratio;
                Some(self.apply_block_transform(*slide_idx, *block_idx, |block| {
                    Some(split_block_into_columns(block.raw(), r))
                }))
            },
            | Message::CombineBlocksIntoColumns {
                slide_idx,
                block_idx,
                ratio,
            } => {
                let Some(slide) = self.engine.slides.get(*slide_idx) else {
                    return Some(Task::none());
                };
                let Some(first) = slide.blocks.get(*block_idx) else {
                    return Some(Task::none());
                };
                let Some(second) = slide
                    .blocks
                    .iter()
                    .skip(*block_idx + 1)
                    .find(|b| b.is_content_element())
                else {
                    return Some(Task::none());
                };
                let Some(new_source) = wrap_blocks_into_columns(
                    &self.engine.source_text,
                    first.range(),
                    second.range(),
                    *ratio,
                ) else {
                    return Some(Task::none());
                };
                self.push_undo_snapshot();
                self.commit_active_block();
                self.engine.source_text = new_source;
                self.engine.reparse();
                self.doc.source_text = self.engine.source_text.clone();
                self.doc.is_dirty = true;
                self.doc.sync_chunks_from_source();
                self.sync_editors_from_doc();
                Some(self.trigger_recompile_task())
            },
            | Message::UnwrapGridBlock { slide_idx, block_idx } => {
                Some(self.apply_block_transform(*slide_idx, *block_idx, |block| {
                    unwrap_grid_to_vertical(block.raw())
                }))
            },
            | Message::SetGridColumnRatio {
                slide_idx,
                block_idx,
                ratio,
            } => {
                let r = *ratio;
                Some(self.apply_block_transform(*slide_idx, *block_idx, |block| {
                    Some(set_grid_column_ratio(block.raw(), r))
                }))
            },
            | Message::SetGridGutter {
                slide_idx,
                block_idx,
                gutter_pt,
            } => {
                let g = *gutter_pt;
                Some(self.apply_block_transform(*slide_idx, *block_idx, |block| {
                    Some(set_grid_gutter(block.raw(), g))
                }))
            },
            | Message::AdjustGridColumnWeight {
                slide_idx,
                block_idx,
                col_idx,
                delta,
            } => {
                let (c, d) = (*col_idx, *delta);
                Some(self.apply_block_transform(*slide_idx, *block_idx, |block| {
                    Some(adjust_grid_column_weight(block.raw(), c, d))
                }))
            },
            | Message::SetGridColumnWidth {
                slide_idx,
                block_idx,
                col_idx,
                width,
            } => {
                let c = *col_idx;
                let w = width.clone();
                Some(self.apply_block_transform(*slide_idx, *block_idx, |block| {
                    Some(set_grid_column_width(block.raw(), c, &w))
                }))
            },
            | Message::AddGridColumn { slide_idx, block_idx } => {
                Some(self.apply_block_transform(*slide_idx, *block_idx, |block| {
                    Some(add_col_to_grid(block.raw()))
                }))
            },
            | Message::DeleteGridColumn {
                slide_idx,
                block_idx,
                col_idx,
            } => {
                let c = *col_idx;
                Some(self.apply_block_transform(*slide_idx, *block_idx, |block| {
                    Some(grid_delete_col(block.raw(), c))
                }))
            },
            | Message::SwapGridColumns { slide_idx, block_idx } => {
                Some(self.apply_block_transform(*slide_idx, *block_idx, |block| {
                    swap_grid_columns(block.raw(), 0, 1)
                }))
            },
            | Message::SetBlockAlignment {
                slide_idx,
                block_idx,
                align,
            } => {
                let a = *align;
                Some(self.apply_block_transform(*slide_idx, *block_idx, |block| {
                    Some(set_block_alignment(block.raw(), a))
                }))
            },
            | Message::SetHeadingLevel {
                slide_idx,
                block_idx,
                level,
            } => {
                let lvl = (*level).clamp(1, 6);
                Some(self.apply_block_transform(*slide_idx, *block_idx, |block| {
                    if let WysiwygBlock::Heading { title, .. } = block {
                        let eqs = "=".repeat(lvl);
                        Some(format!("{eqs} {title}"))
                    } else {
                        None
                    }
                }))
            },
            | Message::InsertLayoutPreset(preset) => {
                self.push_undo_snapshot();
                self.commit_active_block();
                let offset = self
                    .engine
                    .get_slide_content_insert_offset(self.active_slide);
                self.engine
                    .insert_block_after(offset, preset.typst_snippet());
                self.doc.source_text = self.engine.source_text.clone();
                self.doc.is_dirty = true;
                self.doc.sync_chunks_from_source();
                self.sync_editors_from_doc();
                Some(self.trigger_recompile_task())
            },
            | _ => None,
        }
    }
}
