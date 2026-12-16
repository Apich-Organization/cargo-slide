//! Handlers for the reusable visual color picker dialog.

use crate::app::ActiveModal;
use crate::app::ColorPickerEdit;
use crate::app::ColorPickerState;
use crate::app::ColorTarget;
use crate::app::Message;
use crate::app::SlideEditorApp;
use crate::model::background::BackgroundColor;
use crate::model::background::BackgroundKind;
use crate::model::background::BackgroundSpec;
use crate::model::background::apply_text_color;
use crate::model::background::parse_stroke_typst;
use crate::model::background::stroke_typst;
use crate::types::Task;
use crate::ui::wysiwyg::complex_modal::ComplexModalState;

impl SlideEditorApp {
    /// Handle color picker messages. Returns `Some(Task)` if handled.
    pub(super) fn handle_color_picker_message(
        &mut self,
        message: &Message,
    ) -> Option<Task<Message>> {
        match message {
            | Message::OpenColorPicker {
                target,
                title,
                color,
                has_existing,
            } => {
                self.color_picker = Some(ColorPickerState::new(
                    target.clone(),
                    title.clone(),
                    color.clone(),
                    *has_existing,
                ));
                Some(Task::none())
            },
            | Message::ColorPicker(edit) => {
                match edit {
                    | ColorPickerEdit::Cancel => {
                        self.color_picker = None;
                    },
                    | ColorPickerEdit::SetColor(color) => {
                        if let Some(p) = self.color_picker.as_mut() {
                            p.color = color.clone();
                            p.hue = color.hue_deg();
                        }
                    },
                    | ColorPickerEdit::SetHex(hex) => {
                        if let Some(p) = self.color_picker.as_mut() {
                            p.color.hex = hex.clone();
                            p.hue = p.color.hue_deg();
                        }
                    },
                    | ColorPickerEdit::SetAlpha(alpha) => {
                        if let Some(p) = self.color_picker.as_mut() {
                            p.color.alpha = (*alpha).min(100);
                        }
                    },
                    | ColorPickerEdit::SetHue(hue) => {
                        if let Some(p) = self.color_picker.as_mut() {
                            p.hue = hue.rem_euclid(360.0);
                        }
                    },
                    | ColorPickerEdit::Apply => {
                        if let Some(state) = self.color_picker.take() {
                            let task = self.apply_picked_color(&state);
                            return Some(task);
                        }
                    },
                    | ColorPickerEdit::Clear => {
                        if let Some(state) = self.color_picker.take() {
                            let task = self.clear_picked_color(&state.target);
                            return Some(task);
                        }
                    },
                }
                Some(Task::none())
            },
            | Message::ClearSlideTextColor => {
                let task = self.set_slide_text_color(self.active_slide, None);
                Some(task)
            },
            | _ => None,
        }
    }

    fn apply_picked_color(
        &mut self,
        state: &ColorPickerState,
    ) -> Task<Message> {
        match &state.target {
            | ColorTarget::BackgroundField(field) => {
                if let Some(ActiveModal::Background(bg)) = self.active_modal.as_mut() {
                    *bg.spec.color_mut(*field) = state.color.clone();
                }
                Task::none()
            },
            | ColorTarget::SlideTextColor => {
                let idx = self.active_slide;
                self.set_slide_text_color(idx, Some(state.color.clone()))
            },
            | ColorTarget::ElementTextColor { slide_idx, block_idx } => {
                self.set_element_text_color(*slide_idx, *block_idx, Some(&state.color))
            },
            | ColorTarget::BoxFill => {
                if let Some(ActiveModal::ComplexElement(modal)) = self.active_modal.as_mut()
                    && let ComplexModalState::BoxBlock { fill, .. } = &mut modal.state
                {
                    *fill = state.color.to_typst();
                }
                Task::none()
            },
            | ColorTarget::BoxStroke => {
                if let Some(ActiveModal::ComplexElement(modal)) = self.active_modal.as_mut()
                    && let ComplexModalState::BoxBlock { stroke, .. } = &mut modal.state
                {
                    let (width, _) = parse_stroke_typst(stroke);
                    let width = if width > 0.0 { width } else { 1.0 };
                    *stroke = stroke_typst(width, &state.color);
                }
                Task::none()
            },
            | ColorTarget::CalloutStroke => {
                if let Some(ActiveModal::ComplexElement(modal)) = self.active_modal.as_mut()
                    && let ComplexModalState::Callout { stroke_color, .. } = &mut modal.state
                {
                    *stroke_color = state.color.to_typst();
                }
                Task::none()
            },
            | ColorTarget::BadgeFill => {
                if let Some(ActiveModal::ComplexElement(modal)) = self.active_modal.as_mut()
                    && let ComplexModalState::Badge { fill, .. } = &mut modal.state
                {
                    *fill = state.color.to_typst();
                }
                Task::none()
            },
            | ColorTarget::BadgeTextColor => {
                if let Some(ActiveModal::ComplexElement(modal)) = self.active_modal.as_mut()
                    && let ComplexModalState::Badge { text_color, .. } = &mut modal.state
                {
                    *text_color = state.color.to_typst();
                }
                Task::none()
            },
        }
    }

    fn clear_picked_color(
        &mut self,
        target: &ColorTarget,
    ) -> Task<Message> {
        match target {
            | ColorTarget::SlideTextColor => {
                let idx = self.active_slide;
                self.set_slide_text_color(idx, None)
            },
            | ColorTarget::ElementTextColor { slide_idx, block_idx } => {
                self.set_element_text_color(*slide_idx, *block_idx, None)
            },
            | _ => Task::none(),
        }
    }

    /// Set or clear a slide-level text color while preserving background styling.
    pub(super) fn set_slide_text_color(
        &mut self,
        slide_idx: usize,
        color: Option<BackgroundColor>,
    ) -> Task<Message> {
        let (parsed, _) = self.slide_background(slide_idx);
        let mut spec = parsed.unwrap_or_else(|| {
            let mut s = BackgroundSpec::default();
            s.kind = BackgroundKind::None;
            s
        });
        if spec.kind == BackgroundKind::None {
            spec.kind = BackgroundKind::None;
        }
        spec.text_color = color;
        self.apply_slide_background_to_indices(&[slide_idx], Some(&spec))
    }

    /// Set or clear a block-level text color wrapper.
    pub(super) fn set_element_text_color(
        &mut self,
        slide_idx: usize,
        block_idx: usize,
        color: Option<&BackgroundColor>,
    ) -> Task<Message> {
        self.commit_active_block();
        let Some(block) = self
            .engine
            .slides
            .get(slide_idx)
            .and_then(|s| s.blocks.get(block_idx))
            .cloned()
        else {
            return Task::none();
        };
        let raw = block.raw().to_string();
        let new_text = apply_text_color(&raw, color);
        if new_text.trim() == raw.trim() {
            return Task::none();
        }
        self.push_undo_snapshot();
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
}
