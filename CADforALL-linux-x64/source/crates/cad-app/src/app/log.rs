//! In-memory event/error log shown in the Log pane.

use crate::commands::Level;

#[derive(Clone, Debug)]
pub struct LogEntry {
    /// Seconds since app start.
    pub time: f64,
    pub level: Level,
    pub text: String,
}

#[derive(Default, Debug)]
pub struct EventLog {
    pub entries: Vec<LogEntry>,
    pub unread_errors: usize,
}

const MAX_ENTRIES: usize = 2000;

impl EventLog {
    pub fn push(&mut self, time: f64, level: Level, text: impl Into<String>) {
        let text = text.into();
        match level {
            Level::Error => log::error!("{text}"),
            Level::Warning => log::warn!("{text}"),
            _ => log::info!("{text}"),
        }
        if level == Level::Error {
            self.unread_errors += 1;
        }
        self.entries.push(LogEntry { time, level, text });
        if self.entries.len() > MAX_ENTRIES {
            self.entries.drain(..self.entries.len() - MAX_ENTRIES);
        }
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.unread_errors = 0;
    }
}
