//! Startup choice of the Linux windowing backend (Settings → General →
//! Display backend). Applied through eframe's event-loop builder hook, so it
//! needs a restart to change. No-op on other platforms.

use crate::settings::general::DisplayBackend;

/// Install the backend choice on the native options.
#[allow(unused_variables, unused_mut)]
pub fn apply(options: &mut eframe::NativeOptions, backend: DisplayBackend) {
    #[cfg(target_os = "linux")]
    {
        match backend {
            DisplayBackend::Auto => {}
            DisplayBackend::Wayland => {
                options.event_loop_builder = Some(Box::new(|b| {
                    use winit::platform::wayland::EventLoopBuilderExtWayland;
                    b.with_wayland();
                }));
            }
            DisplayBackend::X11 => {
                options.event_loop_builder = Some(Box::new(|b| {
                    use winit::platform::x11::EventLoopBuilderExtX11;
                    b.with_x11();
                }));
            }
        }
    }
}
