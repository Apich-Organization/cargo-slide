//! Multi-window application coordinator and event router for Slide Editor.
//!
//! Provides headless lifecycle management, routing messages to individual
//! window instances, opening new windows, intercepting close events, and
//! prompting the user with an unsaved-changes confirmation modal whenever a
//! dirty document window is closed.

use crate::app::ActiveModal;
use crate::app::Message;
use crate::app::SlideEditorApp;
use crate::types::Task;
use crate::types::WindowId;
use crate::ui::theme::AppTheme;
use gpui::ParentElement as _;
use gpui::Styled as _;
use std::collections::HashMap;
use std::path::PathBuf;

/// Messages routed across multiple editor windows.
#[derive(Debug, Clone)]
pub enum MultiWindowMessage {
    /// Message targeted to or received from a specific window.
    WindowMessage(WindowId, Message),
    /// OS close button pressed or close requested for a window.
    CloseRequested(WindowId),
    /// Notification that a window was closed by the platform runtime.
    WindowClosed(WindowId),
    /// Request to create and open a new editor window.
    OpenNewWindow(Option<PathBuf>),
}

/// Coordinator managing multiple independent Slide Editor windows.
pub struct MultiWindowApp {
    /// Map of active window IDs to their editor instances.
    pub windows: HashMap<WindowId, SlideEditorApp>,
    /// Default dark mode setting for newly opened windows.
    pub dark_mode: bool,
}

impl MultiWindowApp {
    /// Initialize daemon state and open the primary initial window.
    pub fn boot(
        initial_file: Option<PathBuf>,
        dark_mode: bool,
    ) -> (Self, Task<MultiWindowMessage>) {
        let first_id = WindowId::unique();
        let mut app = SlideEditorApp::new(initial_file, dark_mode);
        app.window_id = Some(first_id);

        let mut windows = HashMap::new();
        windows.insert(first_id, app);

        let state = Self { windows, dark_mode };
        (state, Task::none())
    }

    /// Open a new editor window, optionally with a pre-loaded presentation file.
    pub fn open_window(
        &mut self,
        file: Option<PathBuf>,
    ) -> Task<MultiWindowMessage> {
        let new_id = WindowId::unique();
        let mut app = SlideEditorApp::new(file, self.dark_mode);
        app.window_id = Some(new_id);
        self.windows.insert(new_id, app);
        Task::none()
    }

    /// Handle a window close request with unsaved changes verification.
    pub fn handle_close_request(
        &mut self,
        window_id: WindowId,
    ) -> Task<MultiWindowMessage> {
        if let Some(app) = self.windows.get_mut(&window_id) {
            app.commit_all_editor_states();
            if app.doc.is_dirty {
                app.active_modal = Some(ActiveModal::UnsavedChangesConfirm {
                    target_window_id: Some(window_id),
                });
                Task::none()
            } else {
                self.windows.remove(&window_id);
                if self.windows.is_empty() {
                    Task::batch(vec![Task::CloseWindow(window_id), Task::Exit])
                } else {
                    Task::CloseWindow(window_id)
                }
            }
        } else {
            Task::none()
        }
    }

    /// Update daemon and window states in response to routed messages.
    pub fn update(
        &mut self,
        message: MultiWindowMessage,
    ) -> Task<MultiWindowMessage> {
        match message {
            | MultiWindowMessage::CloseRequested(id) => self.handle_close_request(id),
            | MultiWindowMessage::WindowClosed(id) => {
                self.windows.remove(&id);
                if self.windows.is_empty() {
                    Task::Exit
                } else {
                    Task::none()
                }
            },
            | MultiWindowMessage::OpenNewWindow(path) => self.open_window(path),
            | MultiWindowMessage::WindowMessage(_id, Message::NewWindow(path)) => {
                self.open_window(path)
            },
            | MultiWindowMessage::WindowMessage(id, Message::RequestCloseWindow) => {
                self.handle_close_request(id)
            },
            | MultiWindowMessage::WindowMessage(id, Message::ForceCloseWindow(target_opt)) => {
                let target = target_opt.unwrap_or(id);
                self.windows.remove(&target);
                if self.windows.is_empty() {
                    Task::batch(vec![Task::CloseWindow(target), Task::Exit])
                } else {
                    Task::CloseWindow(target)
                }
            },
            | MultiWindowMessage::WindowMessage(id, Message::SaveAndCloseWindow(target_opt)) => {
                let target = target_opt.unwrap_or(id);
                let mut tasks = Vec::new();
                let mut should_close = false;
                if let Some(app) = self.windows.get_mut(&target) {
                    app.commit_all_editor_states();
                    let save_task = app.update(Message::SaveDocument);
                    tasks
                        .push(save_task.map(move |m| MultiWindowMessage::WindowMessage(target, m)));
                    if !app.doc.is_dirty {
                        self.windows.remove(&target);
                        should_close = true;
                    }
                }
                if should_close {
                    tasks.push(Task::CloseWindow(target));
                    if self.windows.is_empty() {
                        tasks.push(Task::Exit);
                    }
                }
                Task::batch(tasks)
            },
            | MultiWindowMessage::WindowMessage(id, Message::CancelCloseWindow) => {
                if let Some(app) = self.windows.get_mut(&id) {
                    app.active_modal = None;
                }
                Task::none()
            },
            | MultiWindowMessage::WindowMessage(id, msg) => {
                if let Some(app) = self.windows.get_mut(&id) {
                    let task = app.update(msg);
                    task.map(move |m| MultiWindowMessage::WindowMessage(id, m))
                } else {
                    Task::none()
                }
            },
        }
    }

    /// Determine window title reflecting filename and dirty indicator.
    #[must_use]
    pub fn title(
        &self,
        window: WindowId,
    ) -> String {
        if let Some(sub_app) = self.windows.get(&window) {
            let dirty = if sub_app.doc.is_dirty {
                "* "
            } else {
                ""
            };
            format!(
                "{}{} - Slide Editor ({})",
                dirty,
                sub_app.doc.title,
                sub_app.doc.format.label()
            )
        } else {
            "Slide Editor".to_string()
        }
    }

    /// Determine theme for the requested window.
    #[must_use]
    pub fn theme(
        &self,
        window: WindowId,
    ) -> AppTheme {
        if let Some(sub_app) = self.windows.get(&window) {
            sub_app.theme
        } else if self.dark_mode {
            AppTheme::Dark
        } else {
            AppTheme::Light
        }
    }

    /// Total count of active open windows.
    #[must_use]
    pub fn window_count(&self) -> usize {
        self.windows.len()
    }

    /// Get list of active window IDs.
    #[must_use]
    pub fn window_ids(&self) -> Vec<WindowId> {
        self.windows.keys().copied().collect()
    }

    /// Lightweight view placeholder retained for headless layout smoke tests.
    #[must_use]
    pub fn view(
        &self,
        window: WindowId,
    ) -> gpui::Div {
        let title = self
            .get_window(&window)
            .map_or_else(|| "Slide Editor".to_string(), |app| app.doc.title.clone());
        gpui::div().size_full().child(title)
    }

    /// Access reference to editor instance for a given window ID.
    #[must_use]
    pub fn get_window(
        &self,
        id: &WindowId,
    ) -> Option<&SlideEditorApp> {
        self.windows.get(id)
    }

    /// Access mutable reference to editor instance for a given window ID.
    pub fn get_window_mut(
        &mut self,
        id: &WindowId,
    ) -> Option<&mut SlideEditorApp> {
        self.windows.get_mut(id)
    }
}
