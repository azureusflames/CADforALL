//! Optional window-geometry logging (set `CADFORALL_DEBUG_WINDOW=1`), used to
//! diagnose size/scale mismatches with the compositor (see docs/ISSUES.md #4).

use std::sync::Mutex;

static LAST: Mutex<String> = Mutex::new(String::new());

pub fn log_changes(ctx: &egui::Context) {
    if std::env::var_os("CADFORALL_DEBUG_WINDOW").is_none() {
        return;
    }
    let line = ctx.input(|i| {
        let v = i.viewport();
        format!(
            "screen={:?} inner={:?} outer={:?} native_ppp={:?} ppp={} zoom={} focused={:?} maximized={:?}",
            i.content_rect(),
            v.inner_rect,
            v.outer_rect,
            v.native_pixels_per_point,
            i.pixels_per_point,
            ctx.zoom_factor(),
            v.focused,
            v.maximized
        )
    });
    let mut last = LAST.lock().unwrap();
    if *last != line {
        eprintln!("[window] {line}");
        *last = line;
    }
}
