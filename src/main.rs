#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod app;
mod mpd;
mod smtc;
mod taskbar;
pub mod theme;

use app::MpdApp;
use eframe::egui;

pub fn load_app_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../app_icon.png");
    if let Ok(img) = image::load_from_memory(bytes) {
        let rgba = img.into_rgba8();
        let (width, height) = rgba.dimensions();
        return Some(egui::IconData {
            rgba: rgba.into_raw(),
            width,
            height,
        });
    }
    None
}

#[cfg(target_os = "windows")]
#[link(name = "shell32")]
extern "system" {
    fn SetCurrentProcessExplicitAppUserModelID(app_id: *const u16) -> i32;
}

#[cfg(target_os = "windows")]
fn enable_windows_dark_mode_menu() {
    unsafe {
        #[link(name = "kernel32")]
        extern "system" {
            fn LoadLibraryA(lp_lib_file_name: *const u8) -> *mut std::ffi::c_void;
            fn GetProcAddress(h_module: *mut std::ffi::c_void, lp_proc_name: *const u8) -> *mut std::ffi::c_void;
        }

        let uxtheme = LoadLibraryA(b"uxtheme.dll\0".as_ptr());
        if !uxtheme.is_null() {
            // Ordinal 135: SetPreferredAppMode (2 = ForceDark)
            let set_preferred_app_mode_fn = GetProcAddress(uxtheme, 135 as usize as *const u8);
            if !set_preferred_app_mode_fn.is_null() {
                let set_mode: extern "system" fn(i32) -> i32 = std::mem::transmute(set_preferred_app_mode_fn);
                set_mode(2);
            }
            // Ordinal 136: FlushMenuThemes
            let flush_menu_themes_fn = GetProcAddress(uxtheme, 136 as usize as *const u8);
            if !flush_menu_themes_fn.is_null() {
                let flush: extern "system" fn() = std::mem::transmute(flush_menu_themes_fn);
                flush();
            }
        }
    }
}

fn main() {
    #[cfg(target_os = "windows")]
    {
        let aumid: Vec<u16> = "MPDController.HiFiMusicClient\0".encode_utf16().collect();
        unsafe {
            let _ = SetCurrentProcessExplicitAppUserModelID(aumid.as_ptr());
        }
        enable_windows_dark_mode_menu();
    }

    std::panic::set_hook(Box::new(|info| {
        let bt = std::backtrace::Backtrace::capture();
        let msg = format!("PANIC: {}\n{:?}\n", info, bt);
        let log_path = app::state_file_path().with_file_name("panic.log");
        let _ = std::fs::write(log_path, msg);
    }));

    unsafe {
        std::env::set_var("NV_DISABLE_GAMING_OVERLAY", "1");
        std::env::set_var("SHADOWPLAY_DISABLE", "1");
        std::env::set_var("GFE_OVERLAY_DISABLE", "1");
        std::env::set_var("NVIDIA_OVERLAY_DISABLE", "1");
        std::env::set_var("NV_GEFORCE_SHARE_DISABLE", "1");
        std::env::set_var("GFE_IN_GAME_OVERLAY_DISABLE", "1");
        std::env::set_var("SHADOWPLAY_RECORDING_DISABLE", "1");
        std::env::set_var("NvCameraEnable", "0");
    }

    let win_state = app::load_window_state();

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("MPD Controller — Hi-Fi Music Client")
        .with_transparent(true)
        .with_visible(true)
        .with_active(true);

    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(icon);
    }

    let level = if win_state.always_on_top {
        egui::WindowLevel::AlwaysOnTop
    } else {
        egui::WindowLevel::Normal
    };

    if win_state.mini_mode {
        let (wa_left, wa_top, wa_right, wa_bottom) = app::get_display_work_area();
        let (_screen_w_raw, _screen_h_raw) = app::get_display_bounds();
        let screen_w = wa_right - wa_left;
        let (size, min_size, max_size, resizable, pos) = match win_state.mini_layout {
            app::MiniPlayerLayout::Widget => (
                [520.0, 136.0],
                [520.0, 136.0],
                [520.0, 136.0],
                false,
                win_state.widget_pos.unwrap_or([150.0, 100.0]),
            ),
            app::MiniPlayerLayout::LineBar => {
                let w = win_state.line_width.unwrap_or(screen_w).clamp(420.0, screen_w);
                let h = win_state.line_height.unwrap_or(42.0).clamp(36.0, 120.0);
                let pos_x = win_state.line_pos.map(|p| p[0]).unwrap_or((screen_w - w) * 0.5 + wa_left);
                let pos_y = win_state.line_pos.map(|p| p[1]).unwrap_or_else(|| {
                    match win_state.line_bar_dock {
                        app::LineBarDock::Top => wa_top,
                        _ => wa_bottom - h,
                    }
                });
                (
                    [w, h],
                    [420.0, 36.0],
                    [screen_w, 120.0],
                    true,
                    [pos_x, pos_y],
                )
            }
        };
        viewport = viewport
            .with_decorations(false)
            .with_inner_size(size)
            .with_min_inner_size(min_size)
            .with_max_inner_size(max_size)
            .with_resizable(resizable)
            .with_position(pos)
            .with_window_level(level);
    } else {
        let pos = win_state.full_pos.unwrap_or([150.0, 100.0]);
        let size = win_state.full_size.unwrap_or([1180.0, 740.0]);
        viewport = viewport
            .with_decorations(false)
            .with_inner_size(size)
            .with_min_inner_size([680.0, 480.0])
            .with_max_inner_size([10000.0, 10000.0])
            .with_resizable(true)
            .with_position(pos)
            .with_window_level(level);
    }

    let native_options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    let startup_theme = win_state.theme;
    let startup_custom = win_state.custom_accent;

    let _ = eframe::run_native(
        "MPD Controller",
        native_options,
        Box::new(move |cc| {

            // Load modern UI fonts with cross-platform CJK & Unicode fallbacks
            let mut fonts = egui::FontDefinitions::default();

            #[cfg(target_os = "windows")]
            {
                // 1. Primary Latin UI Font: Segoe UI
                if let Ok(font_data) = std::fs::read("C:\\Windows\\Fonts\\segoeui.ttf") {
                    fonts.font_data.insert("segoe_ui".to_owned(), egui::FontData::from_owned(font_data));
                    fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "segoe_ui".to_owned());
                }

                // 2. Korean & CJK Fallback: Malgun Gothic
                if let Ok(font_data) = std::fs::read("C:\\Windows\\Fonts\\malgun.ttf") {
                    fonts.font_data.insert("malgun".to_owned(), egui::FontData::from_owned(font_data));
                    fonts.families.entry(egui::FontFamily::Proportional).or_default().push("malgun".to_owned());
                    fonts.families.entry(egui::FontFamily::Monospace).or_default().push("malgun".to_owned());
                }

                // 3. Chinese & Japanese Fallback: Microsoft YaHei / Yu Gothic
                if let Ok(font_data) = std::fs::read("C:\\Windows\\Fonts\\msyh.ttc") {
                    fonts.font_data.insert("msyh".to_owned(), egui::FontData::from_owned(font_data));
                    fonts.families.entry(egui::FontFamily::Proportional).or_default().push("msyh".to_owned());
                    fonts.families.entry(egui::FontFamily::Monospace).or_default().push("msyh".to_owned());
                } else if let Ok(font_data) = std::fs::read("C:\\Windows\\Fonts\\YuGothM.ttc") {
                    fonts.font_data.insert("yugoth".to_owned(), egui::FontData::from_owned(font_data));
                    fonts.families.entry(egui::FontFamily::Proportional).or_default().push("yugoth".to_owned());
                    fonts.families.entry(egui::FontFamily::Monospace).or_default().push("yugoth".to_owned());
                } else if let Ok(font_data) = std::fs::read("C:\\Windows\\Fonts\\msgothic.ttc") {
                    fonts.font_data.insert("msgothic".to_owned(), egui::FontData::from_owned(font_data));
                    fonts.families.entry(egui::FontFamily::Proportional).or_default().push("msgothic".to_owned());
                    fonts.families.entry(egui::FontFamily::Monospace).or_default().push("msgothic".to_owned());
                }

                // 4. Emoji / Symbol Fallback: Segoe UI Emoji
                if let Ok(font_data) = std::fs::read("C:\\Windows\\Fonts\\seguiemj.ttf") {
                    fonts.font_data.insert("seguiemj".to_owned(), egui::FontData::from_owned(font_data));
                    fonts.families.entry(egui::FontFamily::Proportional).or_default().push("seguiemj".to_owned());
                    fonts.families.entry(egui::FontFamily::Monospace).or_default().push("seguiemj".to_owned());
                }
            }

            #[cfg(not(target_os = "windows"))]
            {
                // Linux system font fallbacks
                let font_candidates = [
                    "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
                    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
                    "/usr/share/fonts/truetype/ubuntu/Ubuntu-R.ttf",
                    "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
                ];
                for path in font_candidates {
                    if let Ok(font_data) = std::fs::read(path) {
                        fonts.font_data.insert("linux_sys_font".to_owned(), egui::FontData::from_owned(font_data));
                        fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "linux_sys_font".to_owned());
                        break;
                    }
                }
                let cjk_candidates = [
                    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
                    "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
                    "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
                ];
                for path in cjk_candidates {
                    if let Ok(font_data) = std::fs::read(path) {
                        fonts.font_data.insert("cjk_font".to_owned(), egui::FontData::from_owned(font_data));
                        fonts.families.entry(egui::FontFamily::Proportional).or_default().push("cjk_font".to_owned());
                        fonts.families.entry(egui::FontFamily::Monospace).or_default().push("cjk_font".to_owned());
                        break;
                    }
                }
            }

            cc.egui_ctx.set_fonts(fonts);

            let tc = if startup_theme == theme::AppTheme::Custom {
                let rgb = startup_custom.unwrap_or([139, 92, 246]);
                theme::AppTheme::custom_colors(egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]))
            } else {
                startup_theme.colors()
            };

            let mut visuals = egui::Visuals::dark();
            visuals.window_fill = tc.bg_card;
            visuals.panel_fill = tc.bg_app;
            visuals.extreme_bg_color = tc.bg_recessed;
            visuals.selection.bg_fill = tc.accent_subtle;
            visuals.selection.stroke = egui::Stroke::new(1.0_f32, tc.accent);

            visuals.window_rounding = egui::Rounding::same(10.0);
            visuals.menu_rounding = egui::Rounding::same(8.0);

            // Subtle crisp controls
            visuals.widgets.noninteractive.bg_fill = tc.bg_card;
            visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, tc.border);
            visuals.widgets.noninteractive.rounding = egui::Rounding::same(6.0);

            visuals.widgets.inactive.bg_fill = egui::Color32::from_rgba_unmultiplied(255, 255, 255, 10);
            visuals.widgets.inactive.bg_stroke = egui::Stroke::NONE;
            visuals.widgets.inactive.rounding = egui::Rounding::same(6.0);
            visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0_f32, tc.text_secondary);

            visuals.widgets.hovered.bg_fill = egui::Color32::from_rgba_unmultiplied(255, 255, 255, 20);
            visuals.widgets.hovered.bg_stroke = egui::Stroke::NONE;
            visuals.widgets.hovered.rounding = egui::Rounding::same(6.0);
            visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0_f32, egui::Color32::WHITE);

            visuals.widgets.active.bg_fill = egui::Color32::from_rgba_unmultiplied(255, 255, 255, 32);
            visuals.widgets.active.bg_stroke = egui::Stroke::NONE;
            visuals.widgets.active.rounding = egui::Rounding::same(6.0);
            visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0_f32, egui::Color32::WHITE);

            cc.egui_ctx.set_visuals(visuals);

            let mut style = (*cc.egui_ctx.style()).clone();
            style.spacing.item_spacing = egui::vec2(8.0, 6.0);
            style.spacing.button_padding = egui::vec2(10.0, 6.0);
            cc.egui_ctx.set_style(style);

            Ok(Box::new(MpdApp::new(cc)))
        }),
    );
}
