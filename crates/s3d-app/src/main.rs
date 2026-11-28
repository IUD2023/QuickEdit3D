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

/// The program was called Simply3D up to 0.5.0: on the first start under the new name,
/// copy its settings and language files (the old folder stays, Simply3D may still be
/// installed). Recovery files and the clipboard aren't carried over.
fn carry_over_old_settings() {
    let (Some(old), Some(new)) = (eframe::storage_dir("Simply3D"), eframe::storage_dir("QuickEdit3D")) else { return };
    if new.exists() || !old.is_dir() {
        return;
    }
    fn copy(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
        std::fs::create_dir_all(to)?;
        for e in std::fs::read_dir(from)?.flatten() {
            let name = e.file_name();
            let n = name.to_string_lossy();
            if n == "recovery" || n.starts_with("clipboard") {
                continue;
            }
            let (src, dst) = (e.path(), to.join(&name));
            if src.is_dir() {
                copy(&src, &dst)?;
            } else {
                std::fs::copy(&src, &dst)?;
            }
        }
        Ok(())
    }
    match copy(&old, &new) {
        Ok(()) => log::info!("settings carried over from {}", old.display()),
        Err(e) => log::warn!("couldn't carry over the settings from {}: {e}", old.display()),
    }
}

fn main() -> eframe::Result {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn,s3d_app=info")).init();
    carry_over_old_settings();
    // app id: Linux desktops match the window to its menu entry (quickedit3d.desktop) by it
    let mut vp = egui::ViewportBuilder::default().with_title("QuickEdit3D").with_app_id("quickedit3d");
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
    eframe::run_native("QuickEdit3D", options, Box::new(|cc| Ok(Box::new(app::App::new(cc)))))
}
