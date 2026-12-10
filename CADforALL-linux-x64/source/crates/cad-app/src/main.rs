//! CADforALL desktop application (`cadforall`).
//!
//! All logic lives in the `cad_app` library crate (see `lib.rs`).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]


fn main() -> eframe::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("CADforALL")
            .with_app_id("cadforall")
            .with_inner_size([1400.0, 900.0])
            .with_min_inner_size([800.0, 500.0]),
        renderer: eframe::Renderer::Wgpu,
        multisampling: 0,
        depth_buffer: 0,
        // Don't restore a remembered window size: on Wayland that request is
        // refused/raced by the compositor (see docs/ISSUES.md #4).
        persist_window: false,
        ..Default::default()
    };
    let (settings, _) = cad_app::settings::Settings::load();
    cad_app::gpu_setup::apply(&mut options);
    cad_app::backend_select::apply(&mut options, settings.general.display_backend);
    eframe::run_native("CADforALL", options, Box::new(|cc| Ok(Box::new(cad_app::app::CadApp::new(cc)))))
}
