//! Collection of built-in + user themes, with duplicate/rename/delete/import/export.

use super::{builtin, Theme};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeLibrary {
    /// User themes (built-ins are never stored).
    pub custom: Vec<Theme>,
    /// Name of the active theme.
    pub active: String,
}

impl Default for ThemeLibrary {
    fn default() -> Self {
        Self { custom: Vec::new(), active: builtin::DARK_NAME.into() }
    }
}

impl ThemeLibrary {
    /// Built-ins followed by custom themes.
    pub fn names(&self) -> Vec<String> {
        builtin::builtins().into_iter().map(|t| t.name).chain(self.custom.iter().map(|t| t.name.clone())).collect()
    }

    pub fn get(&self, name: &str) -> Option<Theme> {
        builtin::builtins().into_iter().find(|t| t.name == name).or_else(|| self.custom.iter().find(|t| t.name == name).cloned())
    }

    pub fn active_theme(&self) -> Theme {
        self.get(&self.active).unwrap_or_else(builtin::dark)
    }

    pub fn is_editable(&self, name: &str) -> bool {
        !builtin::is_builtin(name) && self.custom.iter().any(|t| t.name == name)
    }

    pub fn custom_mut(&mut self, name: &str) -> Option<&mut Theme> {
        self.custom.iter_mut().find(|t| t.name == name)
    }

    /// A name not yet used, derived from `base`.
    pub fn unique_name(&self, base: &str) -> String {
        let names = self.names();
        if !names.iter().any(|n| n == base) {
            return base.to_owned();
        }
        (2..).map(|i| format!("{base} {i}")).find(|n| !names.contains(n)).unwrap()
    }

    /// Duplicate `name` into a new custom theme, make it active, return its name.
    pub fn duplicate(&mut self, name: &str) -> Option<String> {
        let mut t = self.get(name)?;
        t.name = self.unique_name(&format!("{} copy", t.name));
        let n = t.name.clone();
        self.custom.push(t);
        self.active = n.clone();
        Some(n)
    }

    pub fn rename(&mut self, old: &str, new: &str) -> Result<(), String> {
        let new = new.trim();
        if new.is_empty() {
            return Err("Name must not be empty".into());
        }
        if old != new && self.names().iter().any(|n| n == new) {
            return Err(format!("A theme named '{new}' already exists"));
        }
        let t = self.custom_mut(old).ok_or("Built-in themes cannot be renamed")?;
        t.name = new.to_owned();
        if self.active == old {
            self.active = new.to_owned();
        }
        Ok(())
    }

    pub fn delete(&mut self, name: &str) -> bool {
        let before = self.custom.len();
        self.custom.retain(|t| t.name != name);
        if self.active == name {
            self.active = builtin::DARK_NAME.into();
        }
        before != self.custom.len()
    }

    /// Add an imported theme (renamed if it clashes); returns its final name.
    pub fn add(&mut self, mut t: Theme) -> String {
        t.name = self.unique_name(if t.name.trim().is_empty() { "Imported" } else { t.name.trim() });
        let n = t.name.clone();
        self.custom.push(t);
        n
    }

    pub fn import_file(&mut self, path: &Path) -> Result<String, String> {
        let s = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        Ok(self.add(Theme::from_json(&s)?))
    }

    pub fn export_file(&self, name: &str, path: &Path) -> Result<(), String> {
        let t = self.get(name).ok_or("Unknown theme")?;
        std::fs::write(path, t.to_json()).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_rename_delete() {
        let mut lib = ThemeLibrary::default();
        let n = lib.duplicate("Dark").unwrap();
        assert_eq!(n, "Dark copy");
        assert_eq!(lib.active, n);
        assert!(lib.rename(&n, "Light").is_err());
        lib.rename(&n, "Mine").unwrap();
        assert_eq!(lib.active, "Mine");
        assert!(lib.rename("Dark", "X").is_err());
        assert!(lib.delete("Mine"));
        assert_eq!(lib.active, "Dark");
    }

    #[test]
    fn import_clash_is_renamed() {
        let mut lib = ThemeLibrary::default();
        let n = lib.add(builtin::light());
        assert_eq!(n, "Light 2");
    }
}
