//! Handlers for the Background Studio modal: slide backgrounds (solid,
//! gradients, images, inset frames) and element background wrappers.

use crate::app::ActiveModal;
use crate::app::Message;
use crate::app::SlideEditorApp;
use crate::model::ast_engine::WysiwygBlock;
use crate::model::background::BackgroundColor;
use crate::model::background::BackgroundEdit;
use crate::model::background::BackgroundKind;
use crate::model::background::BackgroundModalState;
use crate::model::background::BackgroundScope;
use crate::model::background::BackgroundSpec;
use crate::model::background::apply_slide_background;
use crate::model::background::strip_block_background_wrapper;
use crate::model::background::strip_slide_background_wrapper;
use crate::model::background::wrap_block_background;
use crate::types::Task;
use std::ops::Range;

impl SlideEditorApp {
    /// Parse the background wrapper of a slide, if any.
    #[must_use]
    pub fn slide_background(
        &self,
        slide_idx: usize,
    ) -> (Option<BackgroundSpec>, String) {
        let Some(slide) = self.engine.slides.get(slide_idx) else {
            return (None, String::new());
        };
        let chunk = self.doc.source_text.get(slide.range.clone()).unwrap_or("");
        strip_slide_background_wrapper(chunk)
    }

    /// Information about the currently selected block for element background
    /// editing: `(slide_idx, block_idx, label, callee, existing_wrapper)`.
    fn selected_block_bg_info(
        &self
    ) -> Option<(
        usize,
        usize,
        String,
        String,
        Option<(BackgroundSpec, String, String)>,
    )> {
        let (s_idx, b_idx) = self.selected_block?;
        let block = self.engine.slides.get(s_idx)?.blocks.get(b_idx)?;
        if !block.is_content_element() {
            return None;
        }
        let raw = block.raw();
        let label = crate::ui::wysiwyg::block_kind_label(block).to_string();
        let callee = match block {
            | WysiwygBlock::FuncCall { callee, .. } => callee.clone(),
            | _ => String::new(),
        };
        let existing = strip_block_background_wrapper(raw);
        Some((s_idx, b_idx, label, callee, existing))
    }

    fn default_bg_spec(
        &self,
        scope: BackgroundScope,
    ) -> BackgroundSpec {
        let mut spec = BackgroundSpec::default();
        if scope == BackgroundScope::Element {
            spec.kind = BackgroundKind::Solid;
            spec.solid = BackgroundColor::new(if self.theme.is_dark() {
                "#1e293b"
            } else {
                "#eef2ff"
            });
            spec.inset_pt = 8.0;
            spec.radius_pt = 8.0;
            spec.stroke_width_pt = 1.0;
            spec.stroke = BackgroundColor::with_alpha(
                if self.theme.is_dark() {
                    "#ffffff"
                } else {
                    "#4f46e5"
                },
                25,
            );
        } else {
            spec.kind = BackgroundKind::Solid;
            spec.solid = BackgroundColor::new(if self.theme.is_dark() {
                "#111827"
            } else {
                "#f8fafc"
            });
        }
        spec
    }

    fn build_background_state(
        &self,
        scope: BackgroundScope,
    ) -> BackgroundModalState {
        let mut state = BackgroundModalState {
            scope,
            spec: self.default_bg_spec(scope),
            has_existing: false,
            element_slide: 0,
            element_block: 0,
            element_callee: "block".to_string(),
            element_label: String::new(),
        };
        match scope {
            | BackgroundScope::Slide | BackgroundScope::AllSlides => {
                let (spec, _) = self.slide_background(self.active_slide);
                if let Some(s) = spec {
                    state.spec = s;
                    state.has_existing = true;
                }
            },
            | BackgroundScope::Element => {
                if let Some((s_idx, b_idx, label, callee, existing)) = self.selected_block_bg_info()
                {
                    state.element_slide = s_idx;
                    state.element_block = b_idx;
                    state.element_label = label;
                    state.element_callee = callee;
                    if let Some((spec, _inner, _callee)) = existing {
                        state.spec = spec;
                        state.has_existing = true;
                    }
                } else {
                    return self.build_background_state(BackgroundScope::Slide);
                }
            },
        }
        state
    }

    /// Handle background-related messages. Returns `Some(Task)` if handled.
    pub(super) fn handle_background_message(
        &mut self,
        message: &Message,
    ) -> Option<Task<Message>> {
        match message {
            | Message::OpenBackgroundModal => {
                let state = self.build_background_state(BackgroundScope::Slide);
                self.active_modal = Some(ActiveModal::Background(state));
                Some(Task::none())
            },
            | Message::OpenElementBackgroundModal => {
                let state = self.build_background_state(BackgroundScope::Element);
                self.active_modal = Some(ActiveModal::Background(state));
                Some(Task::none())
            },
            | Message::ClearSlideBackground => {
                let task = self.remove_slide_background_preserving_text(&[self.active_slide]);
                Some(task)
            },
            | Message::Background(edit) => {
                if let BackgroundEdit::SetScope(scope) = edit {
                    if matches!(self.active_modal, Some(ActiveModal::Background(_))) {
                        let state = self.build_background_state(*scope);
                        self.active_modal = Some(ActiveModal::Background(state));
                    }
                    return Some(Task::none());
                }
                if let Some(ActiveModal::Background(state)) = self.active_modal.as_mut() {
                    apply_background_edit(&mut state.spec, edit);
                }
                Some(Task::none())
            },
            | Message::BackgroundApply => {
                let Some(ActiveModal::Background(state)) = self.active_modal.clone() else {
                    return Some(Task::none());
                };
                let spec = if state.spec.is_custom() {
                    Some(state.spec.clone())
                } else {
                    None
                };
                let task = self.apply_background_state(&state, spec.as_ref());
                self.active_modal = None;
                Some(task)
            },
            | Message::BackgroundRemove => {
                let Some(ActiveModal::Background(state)) = self.active_modal.clone() else {
                    return Some(Task::none());
                };
                let task = match state.scope {
                    | BackgroundScope::Slide => {
                        let idx = self.active_slide;
                        self.remove_slide_background_preserving_text(&[idx])
                    },
                    | BackgroundScope::AllSlides => {
                        let indices: Vec<usize> = (0..self.engine.slides.len()).collect();
                        self.remove_slide_background_preserving_text(&indices)
                    },
                    | BackgroundScope::Element => self.apply_element_background(&state, None),
                };
                self.active_modal = None;
                Some(task)
            },
            | _ => None,
        }
    }

    fn ensure_assets_root(&mut self) {
        if self.doc.assets_dir.is_none() {
            let base = self
                .doc
                .file_path
                .as_ref()
                .and_then(|p| p.parent())
                .filter(|p| !p.as_os_str().is_empty())
                .map(std::path::Path::to_path_buf)
                .or_else(|| std::env::current_dir().ok());
            self.doc.assets_dir = base;
        }
    }

    fn apply_background_state(
        &mut self,
        state: &BackgroundModalState,
        spec: Option<&BackgroundSpec>,
    ) -> Task<Message> {
        if let Some(spec) = spec
            && spec.kind == BackgroundKind::Image
            && !spec.image_path.trim().is_empty()
        {
            self.ensure_assets_root();
        }
        match state.scope {
            | BackgroundScope::Slide => {
                let idx = self.active_slide;
                self.apply_slide_background_preserving_text(&[idx], spec)
            },
            | BackgroundScope::AllSlides => {
                let indices: Vec<usize> = (0..self.engine.slides.len()).collect();
                self.apply_slide_background_preserving_text(&indices, spec)
            },
            | BackgroundScope::Element => self.apply_element_background(state, spec),
        }
    }

    /// Apply a background spec to slides while keeping each slide's existing
    /// text color (stored in the same style wrapper) untouched.
    pub(super) fn apply_slide_background_preserving_text(
        &mut self,
        indices: &[usize],
        spec: Option<&BackgroundSpec>,
    ) -> Task<Message> {
        let source = self.doc.source_text.clone();
        let mut updates: Vec<(Range<usize>, String)> = Vec::new();
        for &idx in indices {
            let Some(slide) = self.engine.slides.get(idx) else {
                continue;
            };
            let Some(chunk) = source.get(slide.range.clone()) else {
                continue;
            };
            let existing_text = strip_slide_background_wrapper(chunk)
                .0
                .and_then(|s| s.text_color);
            let updated = match (spec, existing_text) {
                | (Some(base), text) => {
                    let mut local = base.clone();
                    local.text_color = text;
                    if local.is_custom() {
                        apply_slide_background(chunk, Some(&local))
                    } else {
                        apply_slide_background(chunk, None)
                    }
                },
                | (None, Some(text)) => {
                    let mut local = BackgroundSpec::default();
                    local.kind = BackgroundKind::None;
                    local.text_color = Some(text);
                    apply_slide_background(chunk, Some(&local))
                },
                | (None, None) => apply_slide_background(chunk, None),
            };
            if updated != chunk {
                updates.push((slide.range.clone(), updated));
            }
        }
        self.commit_source_updates(updates)
    }

    pub(super) fn apply_slide_background_to_indices(
        &mut self,
        indices: &[usize],
        spec: Option<&BackgroundSpec>,
    ) -> Task<Message> {
        let source = self.doc.source_text.clone();
        let mut updates: Vec<(Range<usize>, String)> = Vec::new();
        for &idx in indices {
            let Some(slide) = self.engine.slides.get(idx) else {
                continue;
            };
            let Some(chunk) = source.get(slide.range.clone()) else {
                continue;
            };
            let updated = apply_slide_background(chunk, spec);
            if updated != chunk {
                updates.push((slide.range.clone(), updated));
            }
        }
        self.commit_source_updates(updates)
    }

    /// Remove slide background paints while preserving any slide text color
    /// stored in the same scoped style wrapper.
    pub(super) fn remove_slide_background_preserving_text(
        &mut self,
        indices: &[usize],
    ) -> Task<Message> {
        let source = self.doc.source_text.clone();
        let mut updates: Vec<(Range<usize>, String)> = Vec::new();
        for &idx in indices {
            let Some(slide) = self.engine.slides.get(idx) else {
                continue;
            };
            let Some(chunk) = source.get(slide.range.clone()) else {
                continue;
            };
            let (mut spec, _) = strip_slide_background_wrapper(chunk);
            if let Some(ref mut s) = spec {
                s.kind = BackgroundKind::None;
            }
            let updated = if let Some(s) = spec.filter(|s| s.is_custom()) {
                apply_slide_background(chunk, Some(&s))
            } else {
                apply_slide_background(chunk, None)
            };
            if updated != chunk {
                updates.push((slide.range.clone(), updated));
            }
        }
        self.commit_source_updates(updates)
    }

    pub(super) fn commit_source_updates(
        &mut self,
        updates: Vec<(Range<usize>, String)>,
    ) -> Task<Message> {
        if updates.is_empty() {
            return Task::none();
        }
        self.push_undo_snapshot();
        self.commit_active_block();
        let mut new_source = self.doc.source_text.clone();
        for (range, text) in updates.into_iter().rev() {
            if range.start <= new_source.len() && range.end <= new_source.len() {
                new_source.replace_range(range, &text);
            }
        }
        self.doc.source_text = new_source.clone();
        self.doc.is_dirty = true;
        self.engine.source_text = new_source;
        self.engine.reparse();
        self.doc.sync_chunks_from_source();
        self.sync_editors_from_doc();
        self.trigger_recompile_task()
    }

    fn apply_element_background(
        &mut self,
        state: &BackgroundModalState,
        spec: Option<&BackgroundSpec>,
    ) -> Task<Message> {
        self.commit_active_block();
        let Some(block) = self
            .engine
            .slides
            .get(state.element_slide)
            .and_then(|s| s.blocks.get(state.element_block))
            .cloned()
        else {
            return Task::none();
        };
        let raw = block.raw().to_string();
        let existing = strip_block_background_wrapper(&raw);
        let new_text = if let Some(spec) = spec.filter(|s| s.kind != BackgroundKind::None) {
            if spec.block_args_typst().is_none() {
                return Task::none();
            }
            let inner = existing
                .as_ref()
                .map_or_else(|| raw.clone(), |(_, inner, _)| inner.clone());
            let callee = existing
                .as_ref()
                .map_or_else(|| state.element_callee.clone(), |(_, _, c)| c.clone());
            wrap_block_background(&inner, spec, &callee)
        } else if let Some((_, inner, _)) = existing {
            inner
        } else {
            return Task::none();
        };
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

fn apply_background_edit(
    spec: &mut BackgroundSpec,
    edit: &BackgroundEdit,
) {
    match edit {
        | BackgroundEdit::SetScope(_) => {},
        | BackgroundEdit::SetKind(kind) => {
            spec.kind = *kind;
        },
        | BackgroundEdit::SetHex(field, hex) => {
            spec.color_mut(*field).hex = hex.clone();
        },
        | BackgroundEdit::SetAlpha(field, alpha) => {
            spec.color_mut(*field).alpha = (*alpha).min(100);
        },
        | BackgroundEdit::ToggleMidStop(on) => {
            if *on {
                if spec.grad_mid.is_none() {
                    spec.grad_mid = Some(spec.grad_start.clone());
                }
            } else {
                spec.grad_mid = None;
            }
        },
        | BackgroundEdit::SetMidPos(pos) => {
            spec.grad_mid_pos = (*pos).min(100);
        },
        | BackgroundEdit::SetAngle(angle) => {
            spec.angle_deg = angle.clamp(-360.0, 360.0);
        },
        | BackgroundEdit::SetRadialX(x) => {
            spec.radial_x = (*x).min(100);
        },
        | BackgroundEdit::SetRadialY(y) => {
            spec.radial_y = (*y).min(100);
        },
        | BackgroundEdit::SetInset(v) => {
            spec.inset_pt = v.clamp(0.0, 300.0);
        },
        | BackgroundEdit::SetRadius(v) => {
            spec.radius_pt = v.clamp(0.0, 300.0);
        },
        | BackgroundEdit::SetStrokeWidth(v) => {
            spec.stroke_width_pt = v.clamp(0.0, 60.0);
        },
        | BackgroundEdit::SetImagePath(path) => {
            spec.image_path = path.clone();
            if spec.kind == BackgroundKind::None {
                spec.kind = BackgroundKind::Image;
            }
        },
        | BackgroundEdit::SetImageFit(fit) => {
            spec.image_fit = fit.clone();
        },
        | BackgroundEdit::ApplySolidPreset(hex) => {
            spec.kind = BackgroundKind::Solid;
            spec.solid = BackgroundColor::new(hex);
        },
        | BackgroundEdit::ApplyGradientPreset { start, end, angle } => {
            spec.kind = BackgroundKind::LinearGradient;
            spec.grad_start = BackgroundColor::new(start);
            spec.grad_end = BackgroundColor::new(end);
            spec.angle_deg = *angle;
            spec.grad_mid = None;
        },
    }
}
