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
mod keys;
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


/// 界面字体回退：内置的 Noto Sans SC 负责中文字形，英文仍用 egui 自带字体。
/// 另外也会加载 exe 同目录或设置目录下 fonts 文件夹里的 .ttf/.otf，便于替换字体。
fn install_cjk_font(ctx: &egui::Context) {
    // 不内嵌字体：字体文件放在 exe 同级 fonts\ 或 %APPDATA%\QuickEdit3D\fonts\ 即可
    let mut fonts = egui::FontDefinitions::default();
    let mut add = |fonts: &mut egui::FontDefinitions, key: String, bytes: Vec<u8>| {
        fonts
            .font_data
            .insert(key.clone(), std::sync::Arc::new(egui::FontData::from_owned(bytes)));
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .push(key.clone());
        fonts.families.entry(egui::FontFamily::Monospace).or_default().push(key);
    };
    let mut dirs: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(d) = exe.parent() {
            dirs.push(d.join("fonts"));
        }
    }
    if let Some(d) = eframe::storage_dir("QuickEdit3D") {
        dirs.push(d.join("fonts"));
    }
    for dir in dirs {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            let ok = p
                .extension()
                .and_then(|x| x.to_str())
                .is_some_and(|x| x.eq_ignore_ascii_case("ttf") || x.eq_ignore_ascii_case("otf"));
            if !ok {
                continue;
            }
            if let Ok(bytes) = std::fs::read(&p) {
                let key = format!("cjk-{}", p.file_name().unwrap().to_string_lossy());
                add(&mut fonts, key, bytes);
                log::info!("ui font: {}", p.display());
            }
        }
    }
    ctx.set_fonts(fonts);
}

/// 诊断用：把日志写到 exe 同目录的 quickedit3d-start.log —— GUI 程序没有控制台，
/// 出问题时这是唯一能看到原因的地方。
fn init_logging() -> Option<std::path::PathBuf> {
    let env = env_logger::Env::default().default_filter_or("info");
    // diagnostic switch: QUICKEDIT3D_LOG_STDERR=1 logs to the console (a .bat can capture it)
    if std::env::var("QUICKEDIT3D_LOG_STDERR").is_ok() {
        env_logger::Builder::from_env(env).format_timestamp_millis().init();
        eprintln!("[logging] stderr mode");
        return None;
    }
    let mut candidates: Vec<std::path::PathBuf> = Vec::new();
    if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())) {
        candidates.push(dir.join("quickedit3d-start.log"));
    }
    candidates.push(std::env::temp_dir().join("quickedit3d-start.log"));
    for path in candidates {
        if let Ok(file) = std::fs::OpenOptions::new().create(true).write(true).truncate(true).open(&path) {
            env_logger::Builder::from_env(env)
                .target(env_logger::Target::Pipe(Box::new(file)))
                .format_timestamp_millis()
                .init();
            eprintln!("[logging] file: {}", path.display());
            return Some(path);
        }
    }
    env_logger::Builder::from_env(env).format_timestamp_millis().init();
    eprintln!("[logging] fallback: stderr");
    None
}

fn main() -> eframe::Result {
    std::panic::set_hook(Box::new(|info| {
        eprintln!("PANIC: {info}");
        log::error!("PANIC: {info}");
        let bt = std::backtrace::Backtrace::force_capture();
        log::error!("backtrace: {bt}");
    }));
    let log_path = init_logging();
    match &log_path {
        Some(p) => log::info!("=== QuickEdit3D start, log: {} ===", p.display()),
        None => log::info!("=== QuickEdit3D start (no log file) ==="),
    }

    log::info!("exe: {:?}", std::env::current_exe());
    log::info!("cwd: {:?}", std::env::current_dir());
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
    log::info!("calling eframe::run_native (wgpu)");
    let r = eframe::run_native(
        "QuickEdit3D",
        options,
        Box::new(|cc| {
            log::info!("app closure: installing CJK font");
            install_cjk_font(&cc.egui_ctx);
            log::info!("app closure: font done, building App");
            let app = app::App::new(cc);
            log::info!("app closure: App ready");
            Ok(Box::new(app))
        }),
    );
    log::info!("eframe::run_native returned: {:?}", r.is_ok());
    if let Err(e) = &r {
        log::error!("eframe error: {e:?}");
    }
    r
}
