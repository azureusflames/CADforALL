//! FIFO of commands produced while building the UI.

use super::AppCommand;

#[derive(Default, Debug)]
pub struct CommandQueue {
    items: Vec<AppCommand>,
}

impl CommandQueue {
    pub fn push(&mut self, c: AppCommand) {
        self.items.push(c);
    }

    pub fn extend(&mut self, it: impl IntoIterator<Item = AppCommand>) {
        self.items.extend(it);
    }

    pub fn take(&mut self) -> Vec<AppCommand> {
        std::mem::take(&mut self.items)
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}
