//! Core UI-independent value types and the lightweight task descriptor used by
//! the editor state machine.

use std::future::Future;
use std::ops::BitOr;
use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering;

/// A 2D point in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    #[must_use]
    pub const fn new(
        x: f32,
        y: f32,
    ) -> Self {
        Self { x, y }
    }
}

/// A 2D size in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Size {
    pub width: f32,
    pub height: f32,
}

impl Size {
    #[must_use]
    pub const fn new(
        width: f32,
        height: f32,
    ) -> Self {
        Self { width, height }
    }
}

/// Stable identifier for an editor window managed by [`crate::multi_window::MultiWindowApp`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WindowId(pub u64);

impl WindowId {
    /// Allocate a fresh unique window identifier.
    #[must_use]
    pub fn unique() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

impl std::fmt::Display for WindowId {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        write!(f, "window-{}", self.0)
    }
}

/// Keyboard modifier state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Modifiers {
    pub control: bool,
    pub shift: bool,
    pub alt: bool,
    pub command: bool,
}

impl Modifiers {
    pub const ALT: Self = Self {
        control: false,
        shift: false,
        alt: true,
        command: false,
    };
    pub const CTRL: Self = Self {
        control: true,
        shift: false,
        alt: false,
        command: false,
    };
    pub const NONE: Self = Self {
        control: false,
        shift: false,
        alt: false,
        command: false,
    };
    pub const SHIFT: Self = Self {
        control: false,
        shift: true,
        alt: false,
        command: false,
    };

    #[must_use]
    pub const fn control(self) -> bool {
        self.control || self.command
    }

    #[must_use]
    pub const fn shift(self) -> bool {
        self.shift
    }

    #[must_use]
    pub const fn alt(self) -> bool {
        self.alt
    }
}

impl BitOr for Modifiers {
    type Output = Self;

    fn bitor(
        self,
        rhs: Self,
    ) -> Self::Output {
        Self {
            control: self.control || rhs.control,
            shift: self.shift || rhs.shift,
            alt: self.alt || rhs.alt,
            command: self.command || rhs.command,
        }
    }
}

/// Logical key used by global shortcut handling.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Key {
    Character(String),
    Named(NamedKey),
}

/// Named (non-character) keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NamedKey {
    Escape,
    Enter,
    Tab,
    Backspace,
    Delete,
    Space,
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    Home,
    End,
    F1,
    F5,
    F11,
}

/// Normalized application-level input event used by the global shortcut handler.
#[derive(Debug, Clone, PartialEq)]
pub enum GlobalEvent {
    KeyPressed { key: Key, modifiers: Modifiers },
    CursorMoved(Point),
    ButtonReleased,
    WindowResized(Size),
    WindowOpened { size: Size },
    FileDropped(PathBuf),
}

/// Placeholder subscription marker retained for API compatibility.
#[derive(Debug, Clone, Copy, Default)]
pub struct Subscription;

/// Lightweight UI task descriptor produced by [`crate::app::SlideEditorApp::update`].
///
/// The headless test-suite treats the return value as opaque. The GPUI runtime
/// interprets each variant (window closing, background compilation, scrolling).
pub enum Task<T> {
    None,
    Batch(Vec<Task<T>>),
    Message(T),
    Background(Box<dyn FnOnce() -> T + Send + 'static>),
    CloseWindow(WindowId),
    Exit,
    Focus(String),
    ScrollTo { id: String, y: f32 },
}

impl<T: 'static> Task<T> {
    #[must_use]
    pub fn none() -> Self {
        Self::None
    }

    #[must_use]
    pub fn batch(tasks: Vec<Self>) -> Self {
        Self::Batch(tasks)
    }

    #[must_use]
    pub fn message(message: T) -> Self {
        Self::Message(message)
    }

    /// Run a blocking closure on a worker thread and deliver the produced message.
    pub fn background<F>(f: F) -> Self
    where
        F: FnOnce() -> T + Send + 'static,
    {
        Self::Background(Box::new(f))
    }

    /// Run an async future on a worker thread (the two compile/export futures are
    /// plain blocking computations wrapped in `async move`).
    pub fn perform<F>(
        future: F,
        map: fn(F::Output) -> T,
    ) -> Self
    where
        F: Future + Send + 'static,
        F::Output: Send + 'static,
    {
        Self::Background(Box::new(move || map(pollster::block_on(future))))
    }

    #[must_use]
    pub fn map<U>(
        self,
        f: impl Fn(T) -> U + Send + Sync + 'static,
    ) -> Task<U>
    where
        T: Send + 'static,
        U: Send + 'static,
    {
        let f: std::sync::Arc<dyn Fn(T) -> U + Send + Sync> = std::sync::Arc::new(f);
        self.map_arc(f)
    }

    fn map_arc<U>(
        self,
        f: std::sync::Arc<dyn Fn(T) -> U + Send + Sync>,
    ) -> Task<U>
    where
        T: Send + 'static,
        U: Send + 'static,
    {
        match self {
            | Self::None => Task::None,
            | Self::Batch(tasks) => {
                Task::Batch(
                    tasks
                        .into_iter()
                        .map(|t| {
                            let f = f.clone();
                            t.map_arc(f)
                        })
                        .collect(),
                )
            },
            | Self::Message(m) => Task::Message(f(m)),
            | Self::Background(job) => {
                let f = f.clone();
                Task::Background(Box::new(move || f(job())))
            },
            | Self::CloseWindow(id) => Task::CloseWindow(id),
            | Self::Exit => Task::Exit,
            | Self::Focus(id) => Task::Focus(id),
            | Self::ScrollTo { id, y } => Task::ScrollTo { id, y },
        }
    }

    #[must_use]
    pub fn discard(self) -> Task<()>
    where
        T: Send + 'static,
    {
        self.map(|_| ())
    }
}

impl<T> From<T> for Task<T> {
    fn from(value: T) -> Self {
        Self::Message(value)
    }
}

// Minimal blocking executor for the blocking background computations.
mod pollster {
    use std::future::Future;
    use std::pin::pin;
    use std::task::Context;
    use std::task::Poll;
    use std::task::Waker;

    pub fn block_on<F: Future>(future: F) -> F::Output {
        let waker = Waker::noop();
        let mut cx = Context::from_waker(waker);
        let mut future = pin!(future);
        loop {
            match future.as_mut().poll(&mut cx) {
                | Poll::Ready(out) => return out,
                | Poll::Pending => std::thread::yield_now(),
            }
        }
    }
}
