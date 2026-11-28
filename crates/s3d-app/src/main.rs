#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[macro_use]
mod i18n;
mod app;
mod arrange_tool;
mod autosave;
mod camera;
mod clipboard;
mod commands;
mod context;
mod core_texts;
mod debug;
mod expr;
mod faces_tool;
mod holes;
mod icons;
mod image_tool;
mod import_units;
mod measure_tool;
mod organize;
mod paint_tool;
mod place_tool;
mod preview;
mod print_dialog;
mod render;
mod ribbon;
mod sculpt_tool;
mod sketch_tool;
mod slicers;
mod snap;
mod text_tool;
mod toasts;
mod texture_tool;
mod typed_move;
mod ui;
mod updates;
mod viewport;

fn main() -> eframe::Result {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn,s3d_app=info")).init();
    // app id: Linux desktops match the window to its menu entry (simply3d.desktop) by it
    let mut vp = egui::ViewportBuilder::default().with_title("Simply3D").with_app_id("simply3d");
    if let Some(icon) = icons::window_icon() {
        vp = vp.with_icon(icon);
    }
    // big (painted) meshes need big buffers: ask for what the GPU can do, not wgpu's
    // portable 256 MiB default
    let mut setup = egui_wgpu::WgpuSetupCreateNew::without_display_handle();
    let base = setup.device_descriptor.clone();
    setup.device_descriptor = std::sync::Arc::new(move |adapter| {
        let mut d = base(adapter);
        d.required_limits.max_buffer_size = adapter.limits().max_buffer_size;
        d
    });
    let options = eframe::NativeOptions {
        viewport: vp.with_inner_size([1400.0, 900.0]).with_min_inner_size([800.0, 500.0]).with_drag_and_drop(true),
        renderer: eframe::Renderer::Wgpu,
        wgpu_options: egui_wgpu::WgpuConfiguration { wgpu_setup: egui_wgpu::WgpuSetup::CreateNew(setup), ..Default::default() },
        depth_buffer: 24,
        multisampling: render::MSAA as u16,
        ..Default::default()
    };
    eframe::run_native("Simply3D", options, Box::new(|cc| Ok(Box::new(app::App::new(cc)))))
}
