//! User notifications (toasts + log entries).

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Info,
    Success,
    Warning,
    Error,
}

impl Level {
    pub fn icon(self) -> crate::icons::Icon {
        use crate::icons::Icon;
        match self {
            Self::Info => Icon::Info,
            Self::Success => Icon::Check,
            Self::Warning => Icon::Warning,
            Self::Error => Icon::Error,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Success => "ok",
            Self::Warning => "warning",
            Self::Error => "error",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Notification {
    pub level: Level,
    pub text: String,
    /// Show as a toast (always logged).
    pub toast: bool,
}

impl Notification {
    pub fn new(level: Level, text: impl Into<String>) -> Self {
        Self { level, text: text.into(), toast: true }
    }
    pub fn info(t: impl Into<String>) -> Self {
        Self::new(Level::Info, t)
    }
    pub fn warn(t: impl Into<String>) -> Self {
        Self::new(Level::Warning, t)
    }
    pub fn error(t: impl Into<String>) -> Self {
        Self::new(Level::Error, t)
    }
    pub fn success(t: impl Into<String>) -> Self {
        Self::new(Level::Success, t)
    }
}
