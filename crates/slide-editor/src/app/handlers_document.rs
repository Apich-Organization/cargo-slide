//! Document, Search/Replace, Export, and Modal event handlers.

use crate::app::ActiveModal;
use crate::app::CompilationStatus;
use crate::app::EditorMode;
use crate::app::ExportFormat;
use crate::app::ExportPageSelection;
use crate::app::Message;
use crate::app::SlideEditorApp;
use crate::app::launch_presentation_player;
use crate::app::load_recent_editor_files;
use crate::app::save_recent_editor_file;
use crate::compiler_bridge::CompilerBridge;
use crate::document::DocumentFormat;
use crate::document::EditorDocument;
use crate::model::TypstDocumentEngine;
use crate::types::Task;
use crate::ui::text as text_editor;
use crate::ui::wysiwyg::ComplexElementModal;
use crate::ui::wysiwyg::ComplexModalState;
use std::path::PathBuf;

impl SlideEditorApp {
    pub(super) fn handle_document_and_modal_message(
        &mut self,
        message: Message,
    ) -> Task<Message> {
        let mut task = Task::none();
        match message {
            | Message::OpenSearchModal => {
                self.search_state.is_visible = true;
                self.compute_search_matches();
                let matches = self.get_search_matches();
                let focus_task = Task::Focus("floating_search_input".to_string());
                if !matches.is_empty() {
                    let idx = self.search_state.current_match_idx.min(matches.len() - 1);
                    let (s, e) = matches[idx];
                    let jump_task = self.jump_to_and_select_match(s, e);
                    task = Task::batch(vec![focus_task, jump_task]);
                } else {
                    task = focus_task;
                }
            },
            | Message::CloseSearchBar => {
                self.search_state.is_visible = false;
            },
            | Message::SearchQueryChanged(q) => {
                self.search_state.search_query = q;
                self.compute_search_matches();
                let matches = self.get_search_matches();
                if !matches.is_empty() {
                    self.search_state.current_match_idx = 0;
                    self.search_state.status_message =
                        Some(format!("Match 1 of {}", matches.len()));
                    let (s, e) = matches[0];
                    task = self.jump_to_and_select_match(s, e);
                }
            },
            | Message::ReplaceQueryChanged(q) => {
                self.search_state.replace_query = q;
            },
            | Message::ToggleSearchRegex => {
                self.search_state.is_regex = !self.search_state.is_regex;
                self.compute_search_matches();
                let matches = self.get_search_matches();
                if !matches.is_empty() {
                    self.search_state.current_match_idx = 0;
                    self.search_state.status_message =
                        Some(format!("Match 1 of {}", matches.len()));
                    let (s, e) = matches[0];
                    task = self.jump_to_and_select_match(s, e);
                }
            },
            | Message::ToggleSearchCaseSensitive => {
                self.search_state.case_sensitive = !self.search_state.case_sensitive;
                self.compute_search_matches();
                let matches = self.get_search_matches();
                if !matches.is_empty() {
                    self.search_state.current_match_idx = 0;
                    self.search_state.status_message =
                        Some(format!("Match 1 of {}", matches.len()));
                    let (s, e) = matches[0];
                    task = self.jump_to_and_select_match(s, e);
                }
            },
            | Message::ToggleSearchWholeWord => {
                self.search_state.whole_word = !self.search_state.whole_word;
                self.compute_search_matches();
                let matches = self.get_search_matches();
                if !matches.is_empty() {
                    self.search_state.current_match_idx = 0;
                    self.search_state.status_message =
                        Some(format!("Match 1 of {}", matches.len()));
                    let (s, e) = matches[0];
                    task = self.jump_to_and_select_match(s, e);
                }
            },
            | Message::FindNextMatch => {
                let matches = self.get_search_matches();
                if !matches.is_empty() {
                    self.search_state.current_match_idx =
                        (self.search_state.current_match_idx + 1) % matches.len();
                    self.search_state.status_message = Some(format!(
                        "Match {} of {}",
                        self.search_state.current_match_idx + 1,
                        matches.len()
                    ));
                    let (s, e) = matches[self.search_state.current_match_idx];
                    task = self.jump_to_and_select_match(s, e);
                }
            },
            | Message::FindPrevMatch => {
                let matches = self.get_search_matches();
                if !matches.is_empty() {
                    self.search_state.current_match_idx =
                        if self.search_state.current_match_idx == 0 {
                            matches.len() - 1
                        } else {
                            self.search_state.current_match_idx - 1
                        };
                    self.search_state.status_message = Some(format!(
                        "Match {} of {}",
                        self.search_state.current_match_idx + 1,
                        matches.len()
                    ));
                    let (s, e) = matches[self.search_state.current_match_idx];
                    task = self.jump_to_and_select_match(s, e);
                }
            },
            | Message::ExecuteReplaceCurrent => {
                let matches = self.get_search_matches();
                if !matches.is_empty() && self.search_state.current_match_idx < matches.len() {
                    let (start_byte, end_byte) = matches[self.search_state.current_match_idx];
                    let replacement = self.search_state.replace_query.clone();
                    self.doc
                        .source_text
                        .replace_range(start_byte..end_byte, &replacement);
                    self.doc.is_dirty = true;
                    self.doc.sync_chunks_from_source();
                    self.engine.source_text = self.doc.source_text.clone();
                    self.engine.reparse();
                    self.sync_editors_from_doc();
                    self.compute_search_matches();
                    let recompile_task = self.trigger_recompile_task();
                    let new_matches = self.get_search_matches();
                    if !new_matches.is_empty() {
                        let idx = self
                            .search_state
                            .current_match_idx
                            .min(new_matches.len() - 1);
                        let (s, e) = new_matches[idx];
                        let jump_task = self.jump_to_and_select_match(s, e);
                        task = Task::batch(vec![recompile_task, jump_task]);
                    } else {
                        task = recompile_task;
                    }
                }
            },
            | Message::ExecuteReplaceAllMatches => {
                let query = self.search_state.search_query.clone();
                let replace = self.search_state.replace_query.clone();
                if !query.is_empty() {
                    let matches = self.get_search_matches();
                    let count = matches.len();
                    if count > 0 {
                        let new_text = if self.search_state.is_regex {
                            if let Ok(re) = regex::RegexBuilder::new(&query)
                                .case_insensitive(!self.search_state.case_sensitive)
                                .build()
                            {
                                re.replace_all(&self.doc.source_text, replace.as_str())
                                    .to_string()
                            } else {
                                self.doc.source_text.clone()
                            }
                        } else if self.search_state.whole_word {
                            let pat = format!(r"\b{}\b", regex::escape(&query));
                            if let Ok(re) = regex::RegexBuilder::new(&pat)
                                .case_insensitive(!self.search_state.case_sensitive)
                                .build()
                            {
                                re.replace_all(
                                    &self.doc.source_text,
                                    regex::NoExpand(replace.as_str()),
                                )
                                .to_string()
                            } else {
                                self.doc.source_text.clone()
                            }
                        } else if self.search_state.case_sensitive {
                            self.doc.source_text.replace(&query, &replace)
                        } else {
                            let pat = regex::escape(&query);
                            if let Ok(re) = regex::RegexBuilder::new(&pat)
                                .case_insensitive(true)
                                .build()
                            {
                                re.replace_all(
                                    &self.doc.source_text,
                                    regex::NoExpand(replace.as_str()),
                                )
                                .to_string()
                            } else {
                                self.doc.source_text.clone()
                            }
                        };
                        self.doc.source_text = new_text;
                        self.doc.is_dirty = true;
                        self.doc.sync_chunks_from_source();
                        self.engine.source_text = self.doc.source_text.clone();
                        self.engine.reparse();
                        self.sync_editors_from_doc();
                        self.compute_search_matches();
                        self.search_state.status_message =
                            Some(format!("Replaced {count} occurrences"));
                        task = self.trigger_recompile_task();
                    } else {
                        self.search_state.status_message =
                            Some("0 occurrences found to replace".to_string());
                    }
                }
            },
            | Message::OpenHeaderFooterModal => {
                let cfg = crate::model::ast_engine::extract_header_footer_from_source(
                    &self.doc.source_text,
                );
                self.active_modal = Some(ActiveModal::HeaderFooter {
                    header_enabled: cfg.header_enabled,
                    header_left: cfg.header_left,
                    header_right: cfg.header_right,
                    footer_enabled: cfg.footer_enabled,
                    footer_left: cfg.footer_left,
                    footer_right_mode: cfg.footer_right_mode,
                    footer_right_custom: cfg.footer_right_custom,
                });
            },
            | Message::ToggleHeaderEnabled(enabled) => {
                if let Some(ActiveModal::HeaderFooter {
                    ref mut header_enabled,
                    ..
                }) = self.active_modal
                {
                    *header_enabled = enabled;
                }
            },
            | Message::HeaderLeftChanged(val) => {
                if let Some(ActiveModal::HeaderFooter {
                    ref mut header_left, ..
                }) = self.active_modal
                {
                    *header_left = val;
                }
            },
            | Message::HeaderRightChanged(val) => {
                if let Some(ActiveModal::HeaderFooter {
                    ref mut header_right, ..
                }) = self.active_modal
                {
                    *header_right = val;
                }
            },
            | Message::ToggleFooterEnabled(enabled) => {
                if let Some(ActiveModal::HeaderFooter {
                    ref mut footer_enabled,
                    ..
                }) = self.active_modal
                {
                    *footer_enabled = enabled;
                }
            },
            | Message::FooterLeftChanged(val) => {
                if let Some(ActiveModal::HeaderFooter {
                    ref mut footer_left, ..
                }) = self.active_modal
                {
                    *footer_left = val;
                }
            },
            | Message::FooterRightModeChanged(mode) => {
                if let Some(ActiveModal::HeaderFooter {
                    ref mut footer_right_mode,
                    ..
                }) = self.active_modal
                {
                    *footer_right_mode = mode;
                }
            },
            | Message::FooterRightCustomChanged(val) => {
                if let Some(ActiveModal::HeaderFooter {
                    ref mut footer_right_custom,
                    ..
                }) = self.active_modal
                {
                    *footer_right_custom = val;
                }
            },
            | Message::ApplyHeaderFooterSettings => {
                if let Some(ActiveModal::HeaderFooter {
                    header_enabled,
                    ref header_left,
                    ref header_right,
                    footer_enabled,
                    ref footer_left,
                    footer_right_mode,
                    ref footer_right_custom,
                }) = self.active_modal
                {
                    let cfg = crate::model::ast_engine::HeaderFooterConfig {
                        header_enabled,
                        header_left: header_left.clone(),
                        header_right: header_right.clone(),
                        footer_enabled,
                        footer_left: footer_left.clone(),
                        footer_right_mode,
                        footer_right_custom: footer_right_custom.clone(),
                    };
                    let updated = crate::model::ast_engine::update_header_footer_in_source(
                        &self.doc.source_text,
                        &cfg,
                    );
                    self.doc.source_text = updated;
                    self.doc.is_dirty = true;
                    self.doc.sync_chunks_from_source();
                    self.engine.source_text = self.doc.source_text.clone();
                    self.engine.reparse();
                    self.sync_editors_from_doc();
                    self.active_modal = None;
                    task = self.trigger_recompile_task();
                }
            },
            | Message::DeleteSlide(idx) => {
                self.push_undo_snapshot();
                self.commit_active_block();
                self.doc.delete_slide(idx);
                self.engine.source_text = self.doc.source_text.clone();
                self.engine.reparse();
                if self.active_slide >= self.doc.total_slides() {
                    self.active_slide = self.doc.total_slides().saturating_sub(1);
                }
                self.active_modal = None;
                self.sync_editors_from_doc();
                self.trigger_recompile();
            },
            | Message::UpdateSlideTitle { slide_idx, new_title } => {
                if let Some(slide) = self.engine.slides.get(slide_idx) {
                    let slide_raw = self
                        .engine
                        .source_text
                        .get(slide.range.clone())
                        .unwrap_or("");
                    if slide_raw.contains("#title-slide") || slide_raw.contains("title-slide(") {
                        let updated = crate::ui::wysiwyg::block_view::update_title_slide_param(
                            slide_raw, "title", &new_title,
                        );
                        self.engine
                            .source_text
                            .replace_range(slide.range.clone(), &updated);
                        self.engine.reparse();
                        self.doc.source_text = self.engine.source_text.clone();
                        self.doc.is_dirty = true;
                        self.doc.sync_chunks_from_source();
                        self.sync_editors_from_doc();
                        task = self.trigger_recompile_task();
                    } else if let Some(pos) = slide_raw.find("title:") {
                        let after = &slide_raw[pos + 6..];
                        if let Some(first_quote) = after.find('"') {
                            let s_quote = pos + 6 + first_quote;
                            if let Some(second_quote) = after[first_quote + 1..].find('"') {
                                let e_quote = s_quote + 1 + second_quote;
                                let abs_range = (slide.range.start + s_quote + 1)
                                    ..(slide.range.start + e_quote);
                                self.engine.source_text.replace_range(abs_range, &new_title);
                                self.engine.reparse();
                                self.doc.source_text = self.engine.source_text.clone();
                                self.doc.is_dirty = true;
                                self.doc.sync_chunks_from_source();
                                self.sync_editors_from_doc();
                                task = self.trigger_recompile_task();
                            }
                        }
                    } else if let Some(heading_pos) = slide_raw.find("= ") {
                        let after = &slide_raw[heading_pos + 2..];
                        let line_end = after.find('\n').unwrap_or(after.len());
                        let abs_range = (slide.range.start + heading_pos + 2)
                            ..(slide.range.start + heading_pos + 2 + line_end);
                        self.engine.source_text.replace_range(abs_range, &new_title);
                        self.engine.reparse();
                        self.doc.source_text = self.engine.source_text.clone();
                        self.doc.is_dirty = true;
                        self.doc.sync_chunks_from_source();
                        self.sync_editors_from_doc();
                        task = self.trigger_recompile_task();
                    }
                }
            },
            | Message::CompilationCompleted(res) => {
                self.compilation_in_flight = false;
                if self.doc.format == DocumentFormat::SlidePackage
                    && !self.doc.has_editable_source()
                {
                    return Task::none();
                }
                match res {
                    | Ok(deck) => {
                        self.doc.deck = Some(deck);
                        self.sync_theme_from_deck_if_implicit();
                        self.ensure_engine_slides_match_deck();
                        self.doc.sync_chunks_from_source();
                        self.sync_editors_from_doc();
                        self.compilation_status = CompilationStatus::Ready;
                        self.update_slide_cache();
                    },
                    | Err(diag) => {
                        self.compilation_status = CompilationStatus::Error(diag);
                    },
                }
                if self.pending_recompile {
                    task = self.trigger_recompile_task();
                }
            },
            | Message::InsertDynamicSnippet(snippet) => {
                return self.insert_snippet_text(&snippet);
            },
            | Message::ImportImage => {},
            | Message::InsertSnippet(snippet) => {
                match self.mode {
                    | EditorMode::LivePreview => {
                        let offset = if let Some(ref range) = self.active_block_range {
                            range.end
                        } else {
                            self.engine
                                .get_slide_content_insert_offset(self.active_slide)
                        };
                        self.commit_active_block();
                        self.engine.insert_block_after(offset, snippet);
                        self.doc.source_text = self.engine.source_text.clone();
                        self.doc.is_dirty = true;
                        self.doc.sync_chunks_from_source();
                        self.sync_editors_from_doc();
                        task = self.trigger_recompile_task();
                    },
                    | EditorMode::FocusMode => {
                        let mut chunk = self.focus_slide_content.text();
                        chunk.push('\n');
                        chunk.push_str(snippet);
                        self.doc.update_slide_chunk(self.active_slide, &chunk);
                        self.engine.source_text = self.doc.source_text.clone();
                        self.engine.reparse();
                        self.focus_slide_content = text_editor::Content::with_text(&chunk);
                        task = self.trigger_recompile_task();
                    },
                    | EditorMode::SourceMode => {
                        let mut full = self.source_content.text();
                        full.push('\n');
                        full.push_str(snippet);
                        self.doc.source_text = full.clone();
                        self.doc.is_dirty = true;
                        self.doc.sync_chunks_from_source();
                        self.engine.source_text = full.clone();
                        self.engine.reparse();
                        self.source_content = text_editor::Content::with_text(&full);
                        task = self.trigger_recompile_task();
                    },
                }
            },
            | Message::ZoomIn => {
                if self.zoom_percent < 200 {
                    self.zoom_percent = self.zoom_percent.saturating_add(10);
                }
            },
            | Message::ZoomOut => {
                if self.zoom_percent > 50 {
                    self.zoom_percent = self.zoom_percent.saturating_sub(10);
                }
            },
            | Message::ResetZoom => {
                self.zoom_percent = 100;
            },
            | Message::CycleSpeakingPace => {
                self.speaking_wpm = match self.speaking_wpm {
                    | 100 => 130,
                    | 130 => 160,
                    | _ => 100,
                };
            },
            | Message::NewDocument => {
                self.commit_active_block();
                self.doc = EditorDocument::new_presentation("Untitled Presentation");
                self.engine = TypstDocumentEngine::from_source(self.doc.source_text.clone());
                self.active_slide = 0;
                self.in_place_editing_slide = None;
                self.sync_editors_from_doc();
                task = self.trigger_recompile_task();
            },
            | Message::OpenDocumentDialog => {
                self.open_path.clear();
                self.open_error = None;
                self.active_modal = Some(ActiveModal::Open);
            },
            | Message::BrowseOpenPath => {
                if let Some(file) = rfd::FileDialog::new()
                    .add_filter("All Presentation Files", &["slide", "typ"])
                    .add_filter("Typst Documents (*.typ)", &["typ"])
                    .add_filter("Cargo Slide Packages (*.slide)", &["slide"])
                    .pick_file()
                {
                    self.open_path = file.to_string_lossy().to_string();
                }
            },
            | Message::OpenPathChanged(path) => {
                self.open_path = path;
                self.open_error = None;
            },
            | Message::ExecuteOpen => {
                let raw_path = PathBuf::from(self.open_path.trim());
                let path = if raw_path.is_absolute() {
                    raw_path
                } else if let Ok(can) = raw_path.canonicalize() {
                    can
                } else if let Ok(cwd) = std::env::current_dir() {
                    cwd.join(&raw_path)
                } else {
                    raw_path
                };
                if path.exists() {
                    match EditorDocument::open(&path) {
                        | Ok(new_doc) => {
                            self.commit_active_block();
                            save_recent_editor_file(&path);
                            self.recent_files = load_recent_editor_files();
                            self.doc = new_doc;
                            self.sync_theme_from_deck_if_implicit();
                            self.engine =
                                TypstDocumentEngine::from_source(self.doc.source_text.clone());
                            self.ensure_engine_slides_match_deck();
                            self.active_slide = 0;
                            self.active_block_id = None;
                            self.active_block_range = None;
                            self.in_place_editing_slide = None;
                            self.active_modal = None;
                            self.slide_images.clear();
                            self.slide_titles.clear();
                            self.cached_svg_hashes.clear();
                            self.equation_images.clear();
                            self.code_images.clear();
                            self.undo_stack.clear();
                            self.redo_stack.clear();
                            self.sync_editors_from_doc();
                            if self.doc.format == DocumentFormat::SlidePackage
                                && !self.doc.has_editable_source()
                            {
                                self.compilation_status = CompilationStatus::Ready;
                                self.slide_view_vector = (0..self.doc.total_slides()).collect();
                                self.update_slide_cache();
                            } else {
                                self.slide_view_vector.clear();
                                task = self.trigger_recompile_task();
                            }
                        },
                        | Err(e) => {
                            self.open_error = Some(format!("Failed to open file: {e}"));
                        },
                    }
                } else {
                    self.open_error = Some("Specified file does not exist.".to_string());
                }
            },
            | Message::ExecuteOpenFile(path) => {
                self.open_path = path.to_string_lossy().to_string();
                return self.update(Message::ExecuteOpen);
            },
            | Message::SaveDocument => {
                self.commit_all_editor_states();
                if self.doc.file_path.is_none() {
                    let default_name = match self.doc.format {
                        | DocumentFormat::Typst => "slides.typ",
                        | DocumentFormat::SlidePackage => "slides.slide",
                    };
                    let mut dialog = rfd::FileDialog::new()
                        .set_title("Save Presentation Source")
                        .set_file_name(default_name);
                    dialog = match self.doc.format {
                        | DocumentFormat::Typst => {
                            dialog.add_filter("Typst Document (*.typ)", &["typ"])
                        },
                        | DocumentFormat::SlidePackage => {
                            dialog.add_filter("Cargo Slide Package (*.slide)", &["slide"])
                        },
                    };
                    if let Some(target) = dialog.save_file() {
                        match self.doc.save(Some(&target)) {
                            | Ok(p) => {
                                save_recent_editor_file(&p);
                                self.recent_files = load_recent_editor_files();
                                task = self.trigger_recompile_task();
                            },
                            | Err(e) => {
                                eprintln!("[ERROR] Failed to save document: {e}");
                            },
                        }
                    }
                } else {
                    match self.doc.save(None) {
                        | Ok(p) => {
                            save_recent_editor_file(&p);
                            self.recent_files = load_recent_editor_files();
                            task = self.trigger_recompile_task();
                        },
                        | Err(e) => {
                            eprintln!("[ERROR] Failed to save document: {e}");
                        },
                    }
                }
            },
            | Message::OpenExportDialog => {
                self.commit_active_block();
                self.open_export_with_format(ExportFormat::Pdf);
            },
            | Message::SelectExportFormat(fmt) => {
                self.export_format = fmt;
                self.update_export_path_extension();
            },
            | Message::SelectExportPageSelection(sel) => {
                self.export_page_selection = sel;
            },
            | Message::ExportCustomRangeChanged(range) => {
                self.export_custom_range = range;
            },
            | Message::ToggleExportIncludeSource => {
                self.export_include_source = !self.export_include_source;
            },
            | Message::ToggleExportEncrypt => {
                self.export_encrypt = !self.export_encrypt;
            },
            | Message::SelectExportAuthMode(mode) => {
                self.export_auth_mode = mode;
            },
            | Message::ExportPassphraseChanged(pass) => {
                self.export_passphrase = pass;
            },
            | Message::SelectExportMnemonicWords(words) => {
                self.export_mnemonic_words = words;
            },
            | Message::ExportCustomMnemonicChanged(words) => {
                self.export_custom_mnemonic = words;
            },
            | Message::ExportPivPinChanged(pin) => {
                self.export_piv_pin = pin;
            },
            | Message::ExportPathChanged(path) => {
                self.export_path = path;
                self.export_status = None;
            },
            | Message::SelectPngScale(scale) => {
                self.export_png_scale = scale;
            },
            | Message::BrowseExportPath => {
                let ext = self.export_format.default_extension();
                let dialog = rfd::FileDialog::new().add_filter("Target Format", &[ext]);
                let file = match self.export_format {
                    | ExportFormat::Svg | ExportFormat::Png if self.engine.slides.len() > 1 => {
                        dialog.pick_folder()
                    },
                    | _ => dialog.save_file(),
                };
                if let Some(p) = file {
                    self.export_path = p.to_string_lossy().to_string();
                }
            },
            | Message::ExecuteExport => {
                self.commit_active_block();
                self.export_status = Some("Exporting presentation...".to_string());
                let target = PathBuf::from(self.export_path.trim());
                let format = self.export_format;
                let page_sel = self.export_page_selection;
                let custom_range = self.export_custom_range.clone();
                let png_scale = self.export_png_scale;
                let encrypt = self.export_encrypt;
                let auth_mode = self.export_auth_mode;
                let passphrase = self.export_passphrase.clone();
                let custom_mnemonic = self.export_custom_mnemonic.clone();
                let mnemonic_words = self.export_mnemonic_words;
                let piv_pin = if self.export_piv_pin.trim().is_empty() {
                    None
                } else {
                    Some(self.export_piv_pin.trim().to_string())
                };
                let include_source = self.export_include_source;
                let active_slide = self.active_slide;
                let doc = self.doc.clone();

                task = Task::perform(
                    async move {
                        std::thread::spawn(move || {
                            let compiler = CompilerBridge::new();
                            match format {
                                | ExportFormat::Pdf => {
                                    compiler.export_pdf(&doc, &target).map(|_| None)
                                },
                                | ExportFormat::Svg => {
                                    if let Some(ref deck) = doc.deck {
                                        let total = deck.total_slides();
                                        let pages = match page_sel {
                                            | ExportPageSelection::All => None,
                                            | ExportPageSelection::Current => {
                                                Some(vec![active_slide + 1])
                                            },
                                            | ExportPageSelection::Custom => {
                                                Some(CompilerBridge::parse_page_range(
                                                    &custom_range,
                                                    total,
                                                ))
                                            },
                                        };
                                        CompilerBridge::export_svgs(deck, &target, pages.as_deref())
                                            .map(|_| None)
                                    } else {
                                        Err(slide_core::error::SlideError::Compilation(
                                            "No compiled deck available".to_string(),
                                        ))
                                    }
                                },
                                | ExportFormat::Png => {
                                    if let Some(ref deck) = doc.deck {
                                        let total = deck.total_slides();
                                        let pages = match page_sel {
                                            | ExportPageSelection::All => None,
                                            | ExportPageSelection::Current => {
                                                Some(vec![active_slide + 1])
                                            },
                                            | ExportPageSelection::Custom => {
                                                Some(CompilerBridge::parse_page_range(
                                                    &custom_range,
                                                    total,
                                                ))
                                            },
                                        };
                                        CompilerBridge::export_all_pngs(
                                            deck,
                                            &target,
                                            png_scale,
                                            pages.as_deref(),
                                        )
                                        .map(|_| None)
                                    } else {
                                        Err(slide_core::error::SlideError::Compilation(
                                            "No compiled deck available".to_string(),
                                        ))
                                    }
                                },
                                | ExportFormat::Html => {
                                    if let Some(ref deck) = doc.deck {
                                        let total = deck.total_slides();
                                        let pages = match page_sel {
                                            | ExportPageSelection::All => None,
                                            | ExportPageSelection::Current => {
                                                Some(vec![active_slide + 1])
                                            },
                                            | ExportPageSelection::Custom => {
                                                Some(CompilerBridge::parse_page_range(
                                                    &custom_range,
                                                    total,
                                                ))
                                            },
                                        };
                                        CompilerBridge::export_standalone_html(
                                            deck,
                                            &target,
                                            pages.as_deref(),
                                        )
                                        .map(|_| None)
                                    } else {
                                        Err(slide_core::error::SlideError::Compilation(
                                            "No compiled deck available".to_string(),
                                        ))
                                    }
                                },
                                | ExportFormat::SlidePackage => {
                                    if encrypt {
                                        use slide_core::security::AuthMode;
                                        let secret = match auth_mode {
                                            | AuthMode::Passphrase => Some(passphrase.as_str()),
                                            | AuthMode::Mnemonic => Some(custom_mnemonic.as_str()),
                                            | AuthMode::Piv => None,
                                        };
                                        compiler.export_encrypted_slide_package(
                                            &doc,
                                            include_source,
                                            &target,
                                            auth_mode,
                                            secret,
                                            Some(mnemonic_words),
                                            piv_pin.as_deref(),
                                        )
                                    } else {
                                        compiler
                                            .export_slide_package(&doc, include_source, &target)
                                            .map(|_| None)
                                    }
                                },
                            }
                        })
                        .join()
                        .unwrap_or_else(|_| {
                            Err(slide_core::error::SlideError::Crypto(
                                "Export worker thread panicked".to_string(),
                            ))
                        })
                        .map_err(|e| e.to_string())
                    },
                    Message::ExportCompleted,
                );
            },
            | Message::ExportCompleted(result) => {
                match result {
                    | Ok(maybe_gen) => {
                        let target = PathBuf::from(self.export_path.trim());
                        self.export_status =
                            Some(format!("Successfully exported to {}", target.display()));
                        if let Some(gen_mnemonic) = maybe_gen {
                            self.active_modal = Some(ActiveModal::GeneratedMnemonic(gen_mnemonic));
                        }
                    },
                    | Err(e) => {
                        self.export_status = Some(format!("Export failed: {e}"));
                    },
                }
            },
            | Message::SwitchModuleFile(target_path) => {
                self.commit_all_editor_states();
                match self.doc.switch_active_file(&target_path) {
                    | Ok(()) => {
                        self.engine =
                            TypstDocumentEngine::from_source(self.doc.source_text.clone());
                        self.active_slide = 0;
                        self.active_block_id = None;
                        self.active_block_range = None;
                        self.in_place_editing_slide = None;
                        self.undo_stack.clear();
                        self.redo_stack.clear();
                        self.sync_editors_from_doc();
                        task = self.trigger_recompile_task();
                    },
                    | Err(e) => {
                        self.compilation_status =
                            CompilationStatus::Error(crate::compiler_bridge::CompilerDiagnostic {
                                message: format!("Failed to switch module: {e}"),
                                line: None,
                                column: None,
                                full_stderr: e.to_string(),
                                quick_fix: None,
                            });
                    },
                }
            },
            | Message::PlayPresentation => {
                self.commit_all_editor_states();

                let is_light = self.theme.is_light();
                let file_path = self
                    .doc
                    .compile_entrypoint()
                    .map(std::path::Path::to_path_buf);
                if let Some(ref p) = file_path {
                    if self.doc.is_dirty {
                        let _ = self.doc.save(None);
                    }
                    if let Some(parent) = p.parent() {
                        let macro_path = parent.join("slide.typ");
                        if !macro_path.exists() {
                            let _ = std::fs::write(&macro_path, slide_theme::SLIDE_MACROS);
                        }
                        let theme_path = parent.join("theme.typ");
                        if !theme_path.exists() {
                            let _ = std::fs::write(&theme_path, slide_theme::DEFAULT_THEME);
                        }
                    }
                    launch_presentation_player(p, is_light);
                } else {
                    // Write untitled/unsaved presentation buffer to persistent presentation cache
                    let cache_dir = std::env::temp_dir().join("cargo_slide_presentation_cache");
                    let _ = std::fs::create_dir_all(&cache_dir);
                    let macro_path = cache_dir.join("slide.typ");
                    let _ = std::fs::write(&macro_path, slide_theme::SLIDE_MACROS);
                    let theme_path = cache_dir.join("theme.typ");
                    if !theme_path.exists() {
                        let _ = std::fs::write(&theme_path, slide_theme::DEFAULT_THEME);
                    }

                    let temp_file = cache_dir.join("untitled_presentation.typ");
                    if std::fs::write(&temp_file, &self.doc.source_text).is_ok() {
                        launch_presentation_player(&temp_file, is_light);
                    }
                }
            },
            | Message::OpenErrorDetailsDialog => {
                if let CompilationStatus::Error(ref diag) = self.compilation_status {
                    self.active_modal = Some(ActiveModal::ErrorDetails(diag.clone()));
                }
            },
            | Message::CloseModal => {
                if self.active_modal.is_some() {
                    self.active_modal = None;
                } else if self.search_state.is_visible {
                    self.search_state.is_visible = false;
                }
            },
            | Message::OpenComplexModal {
                slide_idx,
                block_id,
                range,
                raw,
                callee,
            } => {
                self.active_slide = slide_idx;
                let modal =
                    ComplexElementModal::from_raw(slide_idx, block_id, range, &callee, &raw);
                match &modal.state {
                    | ComplexModalState::Grid { columns, .. } => {
                        self.modal_col_editors = columns
                            .iter()
                            .map(|c| text_editor::Content::with_text(c))
                            .collect();
                    },
                    | ComplexModalState::BoxBlock { content, .. } => {
                        self.modal_box_editor = text_editor::Content::with_text(content);
                    },
                    | ComplexModalState::Callout { body, .. } => {
                        self.modal_callout_editor = text_editor::Content::with_text(body);
                    },
                    | ComplexModalState::TitleSlide { body, .. } => {
                        self.modal_title_slide_editor = text_editor::Content::with_text(body);
                    },
                    | _ => {},
                }
                self.active_modal = Some(ActiveModal::ComplexElement(modal));
            },
            | Message::CloseComplexModal => {
                self.active_modal = None;
            },
            | Message::ApplyComplexModal => {
                if let Some(ActiveModal::ComplexElement(modal)) = self.active_modal.take() {
                    let slide_idx = modal.slide_idx;
                    self.active_slide = slide_idx;
                    let new_text = modal.to_typst();
                    let update_task = self.update(Message::UpdateBlockRange {
                        slide_idx: Some(slide_idx),
                        range: modal.range,
                        new_text,
                    });
                    let scroll_task = self.update(Message::SelectSlide(slide_idx));
                    return Task::batch(vec![update_task, scroll_task]);
                }
            },
            | Message::ModalTableUpdateCell { row, col, val } => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Table { ref mut rows, .. } = modal.state
                    && let Some(r) = rows.get_mut(row)
                    && let Some(c) = r.get_mut(col)
                {
                    *c = val;
                }
            },

            | Message::ModalTableAddRow => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Table {
                        cols, ref mut rows, ..
                    } = modal.state
                {
                    let new_row = vec![String::new(); cols];
                    rows.push(new_row);
                }
            },
            | Message::ModalTableDeleteRow(idx) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Table { ref mut rows, .. } = modal.state
                    && rows.len() > 1
                    && idx < rows.len()
                {
                    rows.remove(idx);
                }
            },
            | Message::ModalTableAddCol => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Table {
                        ref mut cols,
                        ref mut col_spec,
                        ref mut header_cells,
                        ref mut rows,
                        ..
                    } = modal.state
                {
                    *cols += 1;
                    if col_spec.trim().parse::<usize>().is_ok() {
                        *col_spec = cols.to_string();
                    }
                    header_cells.push(format!("Header {}", *cols));
                    for r in rows.iter_mut() {
                        r.push(String::new());
                    }
                }
            },
            | Message::ModalTableDeleteCol(idx) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Table {
                        ref mut cols,
                        ref mut col_spec,
                        ref mut header_cells,
                        ref mut rows,
                        ..
                    } = modal.state
                    && *cols > 1
                {
                    *cols -= 1;
                    if col_spec.trim().parse::<usize>().is_ok() {
                        *col_spec = cols.to_string();
                    }
                    if idx < header_cells.len() {
                        header_cells.remove(idx);
                    }
                    for r in rows.iter_mut() {
                        if idx < r.len() {
                            r.remove(idx);
                        }
                    }
                }
            },
            | Message::ModalTableUpdateColSpec(spec) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Table { ref mut col_spec, .. } = modal.state
                {
                    *col_spec = spec;
                }
            },
            | Message::ModalTableToggleHeader => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Table {
                        ref mut has_header, ..
                    } = modal.state
                {
                    *has_header = !*has_header;
                }
            },
            | Message::ModalTableUpdateHeaderCell { col, val } => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Table {
                        ref mut header_cells, ..
                    } = modal.state
                    && let Some(cell) = header_cells.get_mut(col)
                {
                    *cell = val;
                }
            },
            | Message::ModalChartUpdateTitle(title) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Chart { title: ref mut t, .. } = modal.state
                {
                    *t = title;
                }
            },
            | Message::ModalChartSetType(chart_type) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Chart {
                        chart_type: ref mut ct,
                        ..
                    } = modal.state
                {
                    *ct = chart_type;
                }
            },
            | Message::ModalChartUpdateSource(source) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Chart {
                        source: ref mut s, ..
                    } = modal.state
                {
                    *s = source;
                }
            },
            | Message::ModalChartUpdateSql(sql) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Chart { sql: ref mut q, .. } = modal.state
                {
                    *q = sql;
                }
            },
            | Message::ModalChartUpdateDsl(dsl) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Chart { dsl: ref mut d, .. } = modal.state
                {
                    *d = dsl;
                }
            },
            | Message::ModalChartUpdateFormat(format) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Chart {
                        format: ref mut f, ..
                    } = modal.state
                {
                    *f = format;
                }
            },
            | Message::ModalChartUpdateUnit(unit) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Chart { unit: ref mut u, .. } = modal.state
                {
                    *u = unit;
                }
            },
            | Message::ModalChartUpdatePrefix(prefix) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Chart {
                        prefix: ref mut p, ..
                    } = modal.state
                {
                    *p = prefix;
                }
            },
            | Message::ModalChartUpdateItemLabel { idx, label } => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Chart { ref mut items, .. } = modal.state
                    && let Some(item) = items.get_mut(idx)
                {
                    item.0 = label;
                }
            },
            | Message::ModalChartUpdateItemValue { idx, val } => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Chart { ref mut items, .. } = modal.state
                    && let Some(item) = items.get_mut(idx)
                {
                    item.1 = val;
                }
            },
            | Message::ModalChartAddItem => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Chart { ref mut items, .. } = modal.state
                {
                    let next_idx = items.len() + 1;
                    items.push((format!("Item {next_idx}"), 50.0));
                }
            },
            | Message::ModalChartDeleteItem(idx) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Chart { ref mut items, .. } = modal.state
                    && items.len() > 1
                    && idx < items.len()
                {
                    items.remove(idx);
                }
            },
            | Message::ModalGridUpdateCol { idx, val } => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Grid { ref mut columns, .. } = modal.state
                    && let Some(col) = columns.get_mut(idx)
                {
                    *col = val.clone();
                    if let Some(ed) = self.modal_col_editors.get_mut(idx) {
                        *ed = text_editor::Content::with_text(&val);
                    }
                }
            },
            | Message::ModalGridEditorAction { idx, action } => {
                if let Some(editor) = self.modal_col_editors.get_mut(idx) {
                    editor.perform(action);
                    let new_text = editor.text();
                    if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                        && let ComplexModalState::Grid { ref mut columns, .. } = modal.state
                        && let Some(col) = columns.get_mut(idx)
                    {
                        *col = new_text;
                    }
                }
            },
            | Message::ModalGridAddCol => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Grid {
                        ref mut cols,
                        ref mut columns,
                    } = modal.state
                {
                    *cols += 1;
                    let idx = *cols;
                    let col_str = format!("*Column {idx}*\nContent");
                    columns.push(col_str.clone());
                    self.modal_col_editors
                        .push(text_editor::Content::with_text(&col_str));
                }
            },
            | Message::ModalGridDeleteCol(idx) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Grid {
                        ref mut cols,
                        ref mut columns,
                    } = modal.state
                    && *cols > 1
                    && idx < columns.len()
                {
                    *cols -= 1;
                    columns.remove(idx);
                    if idx < self.modal_col_editors.len() {
                        self.modal_col_editors.remove(idx);
                    }
                }
            },
            | Message::ModalCalloutSetKind(k) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Callout {
                        ref mut stroke_color, ..
                    } = modal.state
                {
                    *stroke_color = match k.as_str() {
                        | "tip" | "cyan" => "slide-colors.accent-cyan".to_string(),
                        | "warning" | "alert" | "orange" => {
                            "slide-colors.accent-orange".to_string()
                        },
                        | "quote" | "purple" => "slide-colors.accent-purple".to_string(),
                        | "red" => "slide-colors.accent-red".to_string(),
                        | _ => "slide-colors.accent".to_string(),
                    };
                }
            },
            | Message::ModalCalloutSetStrokeColor(sc) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Callout {
                        ref mut stroke_color, ..
                    } = modal.state
                {
                    *stroke_color = sc;
                }
            },
            | Message::ModalCalloutUpdateStrokeColor(sc) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Callout {
                        ref mut stroke_color, ..
                    } = modal.state
                {
                    *stroke_color = sc;
                }
            },
            | Message::ModalCalloutUpdateTitle(title) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Callout { title: ref mut t, .. } = modal.state
                {
                    *t = title;
                }
            },
            | Message::ModalCalloutUpdateBody(body) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Callout { body: ref mut b, .. } = modal.state
                {
                    *b = body.clone();
                    self.modal_callout_editor = text_editor::Content::with_text(&body);
                }
            },
            | Message::ModalCalloutEditorAction(action) => {
                self.modal_callout_editor.perform(action);
                let new_text = self.modal_callout_editor.text();
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Callout { body: ref mut b, .. } = modal.state
                {
                    *b = new_text;
                }
            },
            | Message::ModalBoxUpdateContent(content) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::BoxBlock {
                        content: ref mut c, ..
                    } = modal.state
                {
                    *c = content.clone();
                    self.modal_box_editor = text_editor::Content::with_text(&content);
                }
            },
            | Message::ModalBoxEditorAction(action) => {
                self.modal_box_editor.perform(action);
                let new_text = self.modal_box_editor.text();
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::BoxBlock {
                        content: ref mut c, ..
                    } = modal.state
                {
                    *c = new_text;
                }
            },
            | Message::ModalBoxApplyPreset(preset) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::BoxBlock {
                        ref mut fill,
                        ref mut stroke,
                        ref mut radius,
                        ref mut inset,
                        ..
                    } = modal.state
                {
                    match preset {
                        | "subtle" => {
                            *fill = "rgb(\"f8fafc\")".to_string();
                            *stroke = "1pt + rgb(\"e2e8f0\")".to_string();
                            *radius = "6pt".to_string();
                            *inset = "8pt".to_string();
                        },
                        | "blue" => {
                            *fill = "rgb(\"eff6ff\")".to_string();
                            *stroke = "1pt + rgb(\"3b82f6\")".to_string();
                            *radius = "6pt".to_string();
                            *inset = "8pt".to_string();
                        },
                        | "green" => {
                            *fill = "rgb(\"f0fdf4\")".to_string();
                            *stroke = "1pt + rgb(\"10b981\")".to_string();
                            *radius = "6pt".to_string();
                            *inset = "8pt".to_string();
                        },
                        | "amber" => {
                            *fill = "rgb(\"fffbeb\")".to_string();
                            *stroke = "1pt + rgb(\"f59e0b\")".to_string();
                            *radius = "6pt".to_string();
                            *inset = "8pt".to_string();
                        },
                        | "red" => {
                            *fill = "rgb(\"fef2f2\")".to_string();
                            *stroke = "1pt + rgb(\"ef4444\")".to_string();
                            *radius = "6pt".to_string();
                            *inset = "8pt".to_string();
                        },
                        | "outline" => {
                            *fill = "none".to_string();
                            *stroke = "1.5pt + rgb(\"64748b\")".to_string();
                            *radius = "6pt".to_string();
                            *inset = "8pt".to_string();
                        },
                        | _ => {
                            *fill = "none".to_string();
                            *stroke = "none".to_string();
                            *radius = "0pt".to_string();
                            *inset = "6pt".to_string();
                        },
                    }
                }
            },
            | Message::ModalBoxSetFill(f) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::BoxBlock {
                        fill: ref mut f_val, ..
                    } = modal.state
                {
                    *f_val = f;
                }
            },
            | Message::ModalBoxSetStroke(s) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::BoxBlock {
                        stroke: ref mut s_val,
                        ..
                    } = modal.state
                {
                    *s_val = s;
                }
            },
            | Message::ModalBoxSetRadius(r) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::BoxBlock {
                        radius: ref mut r_val,
                        ..
                    } = modal.state
                {
                    *r_val = r;
                }
            },
            | Message::ModalBoxSetInset(i) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::BoxBlock {
                        inset: ref mut i_val, ..
                    } = modal.state
                {
                    *i_val = i;
                }
            },
            | Message::ModalBoxSetWidth(w) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::BoxBlock {
                        width: ref mut w_val, ..
                    } = modal.state
                {
                    *w_val = w;
                }
            },
            | Message::ModalLinkUpdateUrl(u) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Link {
                        url: ref mut u_val, ..
                    } = modal.state
                {
                    *u_val = u;
                }
            },
            | Message::ModalLinkUpdateLabel(l) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Link {
                        label: ref mut l_val, ..
                    } = modal.state
                {
                    *l_val = l;
                }
            },
            | Message::ModalBadgeUpdateLabel(lbl) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Badge {
                        label: ref mut l_val, ..
                    } = modal.state
                {
                    *l_val = lbl;
                }
            },
            | Message::ModalBadgeSetFill(f) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Badge {
                        fill: ref mut f_val, ..
                    } = modal.state
                {
                    *f_val = f;
                }
            },
            | Message::ModalBadgeSetTextColor(tc) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Badge {
                        text_color: ref mut tc_val,
                        ..
                    } = modal.state
                {
                    *tc_val = tc;
                }
            },
            | Message::ModalVideoUpdateSource(s) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Video {
                        source: ref mut s_val,
                        ..
                    } = modal.state
                {
                    *s_val = s;
                }
            },
            | Message::ModalVideoUpdateCaption(c) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Video {
                        caption: ref mut c_val,
                        ..
                    } = modal.state
                {
                    *c_val = c;
                }
            },
            | Message::ModalVideoUpdateDuration(d) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Video {
                        duration: ref mut d_val,
                        ..
                    } = modal.state
                {
                    *d_val = d;
                }
            },
            | Message::ModalVideoSetQuality(q) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Video {
                        quality: ref mut q_val,
                        ..
                    } = modal.state
                {
                    *q_val = q;
                }
            },
            | Message::ModalVideoSetStyle(st) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Video {
                        style: ref mut s_val, ..
                    } = modal.state
                {
                    *s_val = st;
                }
            },
            | Message::ModalVideoSetWidth(w) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Video {
                        width: ref mut w_val, ..
                    } = modal.state
                {
                    *w_val = w;
                }
            },
            | Message::ModalAudioUpdateSource(s) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Audio {
                        source: ref mut s_val,
                        ..
                    } = modal.state
                {
                    *s_val = s;
                }
            },
            | Message::ModalAudioSetIsPlayer(p) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Audio {
                        is_player: ref mut p_val,
                        ..
                    } = modal.state
                {
                    *p_val = p;
                }
            },
            | Message::ModalAudioUpdateTitle(t) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Audio {
                        title: ref mut t_val, ..
                    } = modal.state
                {
                    *t_val = t;
                }
            },
            | Message::ModalAudioUpdateArtist(a) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Audio {
                        artist: ref mut a_val,
                        ..
                    } = modal.state
                {
                    *a_val = a;
                }
            },
            | Message::ModalAudioSetWidth(w) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Audio {
                        width: ref mut w_val, ..
                    } = modal.state
                {
                    *w_val = w;
                }
            },
            | Message::ModalAudioToggleAutoplay => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Audio {
                        autoplay: ref mut a_val,
                        ..
                    } = modal.state
                {
                    *a_val = !*a_val;
                }
            },
            | Message::ModalAudioToggleLoop => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Audio {
                        loop_playback: ref mut l_val,
                        ..
                    } = modal.state
                {
                    *l_val = !*l_val;
                }
            },
            | Message::ModalAudioSetVolume(v) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::Audio {
                        volume: ref mut v_val,
                        ..
                    } = modal.state
                {
                    *v_val = v.clamp(0.0, 1.0);
                }
            },
            | Message::ModalTitleSlideUpdateTitle(t) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::TitleSlide {
                        title: ref mut t_val, ..
                    } = modal.state
                {
                    *t_val = t;
                }
            },
            | Message::ModalTitleSlideUpdateSubtitle(s) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::TitleSlide {
                        subtitle: ref mut s_val,
                        ..
                    } = modal.state
                {
                    *s_val = s;
                }
            },
            | Message::ModalTitleSlideUpdateAuthor(a) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::TitleSlide {
                        author: ref mut a_val,
                        ..
                    } = modal.state
                {
                    *a_val = a;
                }
            },
            | Message::ModalTitleSlideUpdateDate(d) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::TitleSlide {
                        date: ref mut d_val, ..
                    } = modal.state
                {
                    *d_val = d;
                }
            },
            | Message::ModalTitleSlideUpdateVersion(v) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::TitleSlide {
                        version: ref mut v_val,
                        ..
                    } = modal.state
                {
                    *v_val = v;
                }
            },
            | Message::ModalTitleSlideUpdateInstitution(i) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::TitleSlide {
                        institution: ref mut i_val,
                        ..
                    } = modal.state
                {
                    *i_val = i;
                }
            },
            | Message::ModalTitleSlideAddExtraArg => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::TitleSlide {
                        extra_args: ref mut args,
                        ..
                    } = modal.state
                {
                    args.push(("param".to_string(), "val".to_string()));
                }
            },
            | Message::ModalTitleSlideUpdateExtraKey(idx, k) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::TitleSlide {
                        extra_args: ref mut args,
                        ..
                    } = modal.state
                    && let Some((key, _)) = args.get_mut(idx)
                {
                    *key = k;
                }
            },
            | Message::ModalTitleSlideUpdateExtraVal(idx, v) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::TitleSlide {
                        extra_args: ref mut args,
                        ..
                    } = modal.state
                    && let Some((_, val)) = args.get_mut(idx)
                {
                    *val = v;
                }
            },
            | Message::ModalTitleSlideRemoveExtraArg(idx) => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::TitleSlide {
                        extra_args: ref mut args,
                        ..
                    } = modal.state
                    && idx < args.len()
                {
                    args.remove(idx);
                }
            },
            | Message::ModalTitleSlideEditorAction(action) => {
                self.modal_title_slide_editor.perform(action);
                let new_body = self.modal_title_slide_editor.text();
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::TitleSlide {
                        body: ref mut b_val, ..
                    } = modal.state
                {
                    *b_val = new_body;
                }
            },
            | Message::ModalTitleSlideApplyPreset {
                title,
                subtitle,
                author,
                date,
                version,
                institution,
            } => {
                if let Some(ActiveModal::ComplexElement(ref mut modal)) = self.active_modal
                    && let ComplexModalState::TitleSlide {
                        title: ref mut t_val,
                        subtitle: ref mut s_val,
                        author: ref mut a_val,
                        date: ref mut d_val,
                        version: ref mut v_val,
                        institution: ref mut i_val,
                        ..
                    } = modal.state
                {
                    if let Some(t) = title {
                        *t_val = t;
                    }
                    if let Some(s) = subtitle {
                        *s_val = s;
                    }
                    if let Some(a) = author {
                        *a_val = a;
                    }
                    if let Some(d) = date {
                        *d_val = d;
                    }
                    if let Some(v) = version {
                        *v_val = v;
                    }
                    if let Some(i) = institution {
                        *i_val = i;
                    }
                }
            },
            | Message::OpenTransitionModal(slide_idx) => {
                let current_transition = self
                    .engine
                    .slides
                    .get(slide_idx)
                    .and_then(|s| s.transition.clone());
                self.active_modal = Some(ActiveModal::SlideTransition {
                    slide_idx,
                    current_transition,
                    apply_to_all: false,
                });
            },
            | Message::SelectTransition(trans) => {
                if let Some(ActiveModal::SlideTransition {
                    ref mut current_transition,
                    ..
                }) = self.active_modal
                {
                    *current_transition = trans;
                }
            },
            | Message::ApplySlideTransition {
                slide_idx,
                transition,
                all_slides,
            } => {
                self.active_modal = None;
                let trans_ref = transition.as_deref();
                if all_slides {
                    let updated = crate::model::ast_engine::update_all_slides_transition(
                        &self.engine.source_text,
                        &self.engine,
                        trans_ref,
                    );
                    self.engine.source_text = updated;
                } else if let Some(slide) = self.engine.slides.get(slide_idx) {
                    let updated = crate::model::ast_engine::update_slide_transition(
                        &self.engine.source_text,
                        slide.range.clone(),
                        trans_ref,
                    );
                    self.engine.source_text = updated;
                }
                self.engine.reparse();
                self.doc.source_text = self.engine.source_text.clone();
                self.doc.is_dirty = true;
                self.doc.sync_chunks_from_source();
                self.sync_editors_from_doc();
                task = self.trigger_recompile_task();
            },
            | Message::OpenElementTransitionModal { slide_idx, block_idx } => {
                let (order, effect, is_existing) = if let Some(slide) =
                    self.engine.slides.get(slide_idx)
                    && let Some(block) = slide.blocks.get(block_idx)
                    && let Some(tr) = slide.element_transitions.get(block.id())
                {
                    (tr.order, tr.effect.clone(), true)
                } else {
                    (1, "fade-in".to_string(), false)
                };
                self.active_modal = Some(ActiveModal::ElementTransition {
                    slide_idx,
                    block_idx,
                    order,
                    effect,
                    is_existing,
                });
            },
            | Message::SelectElementTransitionEffect(eff) => {
                if let Some(ActiveModal::ElementTransition { ref mut effect, .. }) =
                    self.active_modal
                {
                    *effect = eff;
                }
            },
            | Message::SetElementTransitionOrder(ord) => {
                if let Some(ActiveModal::ElementTransition { ref mut order, .. }) =
                    self.active_modal
                {
                    *order = ord.max(1);
                }
            },
            | Message::ApplyElementTransition => {
                if let Some(ActiveModal::ElementTransition {
                    slide_idx,
                    block_idx,
                    order,
                    ref effect,
                    is_existing,
                }) = self.active_modal.take()
                {
                    let effect_clone = effect.clone();
                    if let Some(slide) = self.engine.slides.get(slide_idx)
                        && let Some(block) = slide.blocks.get(block_idx)
                    {
                        let new_source = if is_existing {
                            if let Some(tr) = slide.element_transitions.get(block.id()) {
                                crate::model::ast_engine::update_existing_step_transition(
                                    &self.engine.source_text,
                                    tr.wrapper_range.clone(),
                                    order,
                                    &effect_clone,
                                )
                            } else {
                                crate::model::ast_engine::apply_block_transition(
                                    &self.engine.source_text,
                                    block.range(),
                                    order,
                                    &effect_clone,
                                )
                            }
                        } else {
                            crate::model::ast_engine::apply_block_transition(
                                &self.engine.source_text,
                                block.range(),
                                order,
                                &effect_clone,
                            )
                        };
                        self.engine.source_text = new_source;
                        self.engine.reparse();
                        self.doc.source_text = self.engine.source_text.clone();
                        self.doc.is_dirty = true;
                        self.doc.sync_chunks_from_source();
                        self.sync_editors_from_doc();
                        task = self.trigger_recompile_task();
                    }
                }
            },
            | Message::RemoveElementTransition => {
                if let Some(ActiveModal::ElementTransition {
                    slide_idx, block_idx, ..
                }) = self.active_modal.take()
                    && let Some(slide) = self.engine.slides.get(slide_idx)
                    && let Some(block) = slide.blocks.get(block_idx)
                    && let Some(tr) = slide.element_transitions.get(block.id())
                {
                    let new_source = crate::model::ast_engine::remove_step_transition(
                        &self.engine.source_text,
                        tr.wrapper_range.clone(),
                    );
                    self.engine.source_text = new_source;
                    self.engine.reparse();
                    self.doc.source_text = self.engine.source_text.clone();
                    self.doc.is_dirty = true;
                    self.doc.sync_chunks_from_source();
                    self.sync_editors_from_doc();
                    task = self.trigger_recompile_task();
                }
            },
            | Message::OpenUrl(url) => {
                // SECURITY FIX: Using `open::that_detached` prevents command injection vulnerabilities
                // that exist when using `std::process::Command::new` with system shells.
                let _ = open::that_detached(&url);
            },
            | Message::DeleteActiveSlide => {
                let current_idx = self.active_slide;
                if self.doc.total_slides() > 1 {
                    self.push_undo_snapshot();
                    self.commit_active_block();
                    self.doc.delete_slide(current_idx);
                    self.engine.source_text = self.doc.source_text.clone();
                    self.engine.reparse();
                    self.active_slide = current_idx.min(self.doc.total_slides().saturating_sub(1));
                    self.sync_editors_from_doc();
                    task = self.trigger_recompile_task();
                }
            },
            | Message::OpenCheatsheetModal => {
                self.active_modal = Some(ActiveModal::Cheatsheet);
            },
            | Message::OpenCommandPalette => {
                self.active_modal = Some(ActiveModal::CommandPalette {
                    query: String::new(),
                    selected_idx: 0,
                });
            },
            | Message::CommandPaletteQueryChanged(q) => {
                if let Some(ActiveModal::CommandPalette {
                    ref mut query,
                    ref mut selected_idx,
                }) = self.active_modal
                {
                    *query = q;
                    *selected_idx = 0;
                }
            },
            | Message::CommandPaletteSelectIndex(idx) => {
                if let Some(ActiveModal::CommandPalette {
                    ref mut selected_idx, ..
                }) = self.active_modal
                {
                    *selected_idx = idx;
                }
            },
            | Message::CommandPaletteExecute => {
                if let Some(ActiveModal::CommandPalette {
                    ref query,
                    selected_idx,
                }) = self.active_modal
                {
                    let actions = crate::ui::modals::get_palette_actions();
                    let q_lower = query.trim().to_lowercase();
                    let filtered: Vec<_> = actions
                        .into_iter()
                        .filter(|a| {
                            if q_lower.is_empty() {
                                true
                            } else {
                                a.title.to_lowercase().contains(&q_lower)
                                    || a.category.to_lowercase().contains(&q_lower)
                                    || a.shortcut.to_lowercase().contains(&q_lower)
                            }
                        })
                        .collect();

                    if let Some(act) = filtered.get(selected_idx) {
                        let target_msg = act.message.clone();
                        self.active_modal = None;
                        return self.update(target_msg);
                    }
                }
                self.active_modal = None;
            },
            | Message::GenerateAgendaSlide => {
                let mut titles = Vec::new();
                for slide in &self.engine.slides {
                    let trim = slide.title.trim();
                    if !trim.is_empty()
                        && !trim.eq_ignore_ascii_case("agenda")
                        && !trim.eq_ignore_ascii_case("table of contents")
                        && !trim.eq_ignore_ascii_case("outline")
                    {
                        titles.push(trim.to_string());
                    }
                }
                if titles.is_empty() {
                    titles = vec![
                        "Executive Summary & Objectives".to_string(),
                        "System Architecture & Core Engine".to_string(),
                        "Benchmark Results & Metrics".to_string(),
                        "Future Roadmap & Q&A".to_string(),
                    ];
                }

                let items_str = titles
                    .iter()
                    .map(|t| format!("    \"{}\",", t.replace('"', "\\\"")))
                    .collect::<Vec<_>>()
                    .join("\n");

                let agenda_chunk = format!(
                    "#slide(title: [Agenda & Overview])[\n  == Presentation Outline\n\n  #agenda(\n{}\n  )\n]",
                    items_str
                );

                self.push_undo_snapshot();
                self.commit_active_block();
                let insert_pos = if self.doc.total_slides() > 1 {
                    1
                } else {
                    self.doc.total_slides()
                };
                self.doc
                    .insert_custom_slide_chunk_at(insert_pos, &agenda_chunk);
                self.engine.source_text = self.doc.source_text.clone();
                self.engine.reparse();
                self.active_slide = insert_pos;
                self.active_modal = None;
                self.sync_editors_from_doc();
                task = self.trigger_recompile_task();
            },
            | Message::RestoreRecoveryDraft(content) => {
                self.push_undo_snapshot();
                self.doc.source_text = content;
                self.doc.is_dirty = true;
                self.doc.sync_chunks_from_source();
                self.engine.source_text = self.doc.source_text.clone();
                self.engine.reparse();
                self.sync_editors_from_doc();
                self.active_modal = None;
                task = self.trigger_recompile_task();
            },
            | Message::DiscardRecoveryDraft => {
                let _ = self.doc.clear_recovery_draft();
                self.active_modal = None;
            },
            | Message::NewWindow(_) => {
                // Handled at MultiWindow coordinator level; no-op in standalone window
            },
            | Message::RequestCloseWindow => {
                self.commit_all_editor_states();
                if self.doc.is_dirty {
                    self.active_modal = Some(ActiveModal::UnsavedChangesConfirm {
                        target_window_id: self.window_id,
                    });
                } else if let Some(wid) = self.window_id {
                    task = Task::CloseWindow(wid);
                }
            },
            | Message::ForceCloseWindow(target_id) => {
                self.active_modal = None;
                if let Some(wid) = target_id.or(self.window_id) {
                    task = Task::CloseWindow(wid);
                }
            },
            | Message::SaveAndCloseWindow(target_id) => {
                self.active_modal = None;
                self.commit_all_editor_states();
                let save_task = self.update(Message::SaveDocument);
                if !self.doc.is_dirty {
                    if let Some(wid) = target_id.or(self.window_id) {
                        task = Task::batch(vec![save_task, Task::CloseWindow(wid)]);
                    } else {
                        task = save_task;
                    }
                } else {
                    task = save_task;
                }
            },
            | Message::CancelCloseWindow => {
                self.active_modal = None;
            },
            | _ => {},
        }
        task
    }
}
