//! Handlers for editor UI theme and presentation deck theme settings.

use crate::app::Message;
use crate::app::SlideEditorApp;
use crate::model::deck_theme::extract_deck_theme;
use crate::model::deck_theme::update_deck_theme;
use crate::types::Task;
use crate::ui::theme::AppTheme;

impl SlideEditorApp {
    /// Handle UI theme / deck theme messages. Returns `Some(Task)` if handled.
    pub(super) fn handle_theme_message(
        &mut self,
        message: &Message,
    ) -> Option<Task<Message>> {
        match message {
            | Message::SetUiTheme(name) => {
                self.theme_explicit = true;
                self.theme = if name.eq_ignore_ascii_case("dark") {
                    AppTheme::Dark
                } else {
                    AppTheme::Light
                };
                self.equation_images.clear();
                self.code_images.clear();
                self.update_slide_cache();
                Some(Task::none())
            },
            | Message::SetDeckTheme(name) => {
                let old = self.doc.source_text.clone();
                let new_source = update_deck_theme(&old, name, None);
                if new_source == old {
                    return Some(Task::none());
                }
                let task = self.commit_source_updates(vec![(0..old.len(), new_source)]);
                Some(task)
            },
            | Message::SetDeckAspectRatio(ratio) => {
                let old = self.doc.source_text.clone();
                let cfg = extract_deck_theme(&old);
                if !cfg.uses_slide_theme {
                    return Some(Task::none());
                }
                let new_source = update_deck_theme(&old, &cfg.theme, Some(ratio));
                if new_source == old {
                    return Some(Task::none());
                }
                let task = self.commit_source_updates(vec![(0..old.len(), new_source)]);
                Some(task)
            },
            | _ => None,
        }
    }
}
