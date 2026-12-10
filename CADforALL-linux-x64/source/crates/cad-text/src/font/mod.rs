//! Font sources: bundled families, system font files, a cache, and a scanner.

mod builtin;
mod resolve;
mod system;

pub use builtin::{builtin_families, BUILTIN_DEFAULT};
pub use resolve::{resolve_font, ResolvedFont};
pub use system::{list_system_fonts, system_font_dirs, SystemFont};
