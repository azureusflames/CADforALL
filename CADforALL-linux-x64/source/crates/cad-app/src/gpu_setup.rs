//! wgpu device setup at startup.
//!
//! Without `TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES` wgpu only allows the
//! WebGPU-guaranteed MSAA sample counts (1 and 4); using 8x then fails pipeline
//! validation, which wgpu treats as fatal (docs/ISSUES.md #6). We request the
//! feature whenever the adapter has it, so 2x/8x work where the GPU supports them.

use eframe::egui_wgpu::WgpuSetup;
use eframe::wgpu;
use std::sync::Arc;

/// Install the device-descriptor hook on the native options.
pub fn apply(options: &mut eframe::NativeOptions) {
    let mut setup = match &options.wgpu_options.wgpu_setup {
        WgpuSetup::CreateNew(s) => s.clone(),
        WgpuSetup::Existing(_) => return,
    };
    let base = Arc::clone(&setup.device_descriptor);
    setup.device_descriptor = Arc::new(move |adapter: &wgpu::Adapter| {
        let mut desc = base(adapter);
        let extra = wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES;
        if adapter.features().contains(extra) {
            desc.required_features |= extra;
        }
        desc
    });
    options.wgpu_options.wgpu_setup = WgpuSetup::CreateNew(setup);
}
