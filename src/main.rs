#![windows_subsystem = "windows"]

mod app;
mod mpd;

use app::MpdApp;
use eframe::egui;

fn main() {
    std::panic::set_hook(Box::new(|info| {
        let bt = std::backtrace::Backtrace::capture();
        let msg = format!("PANIC: {}\n{:?}\n", info, bt);
        let _ = std::fs::write("D:\\Programming\\mpd-controller\\panic.log", msg);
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
        .with_visible(true)
        .with_active(true);

    if win_state.mini_mode {
        let pos = win_state.mini_pos.unwrap_or([150.0, 100.0]);
        viewport = viewport
            .with_decorations(false)
            .with_inner_size([680.0, 44.0])
            .with_min_inner_size([320.0, 42.0])
            .with_position(pos)
            .with_window_level(egui::WindowLevel::AlwaysOnTop);
    } else {
        let pos = win_state.full_pos.unwrap_or([150.0, 100.0]);
        let size = win_state.full_size.unwrap_or([1180.0, 740.0]);
        viewport = viewport
            .with_decorations(true)
            .with_inner_size(size)
            .with_min_inner_size([880.0, 580.0])
            .with_position(pos);
    }

    let native_options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    let _ = std::fs::write("D:\\Programming\\mpd-controller\\debug_launch.txt", "Calling run_native...\n");

    let res = eframe::run_native(
        "MPD Controller",
        native_options,
        Box::new(|cc| {
            let _ = std::fs::write("D:\\Programming\\mpd-controller\\debug_launch.txt", "Inside app closure!\n");

            // Load modern Segoe UI system font
            let mut fonts = egui::FontDefinitions::default();
            if let Ok(font_data) = std::fs::read("C:\\Windows\\Fonts\\segoeui.ttf") {
                fonts.font_data.insert(
                    "segoe_ui".to_owned(),
                    egui::FontData::from_owned(font_data),
                );
                fonts
                    .families
                    .entry(egui::FontFamily::Proportional)
                    .or_default()
                    .insert(0, "segoe_ui".to_owned());
            }
            cc.egui_ctx.set_fonts(fonts);

            let mut visuals = egui::Visuals::dark();
            visuals.window_fill = egui::Color32::from_rgb(9, 9, 11); // #09090B ultra-dark
            visuals.panel_fill = egui::Color32::from_rgb(18, 18, 24); // #121218 velvet charcoal
            visuals.extreme_bg_color = egui::Color32::from_rgb(9, 9, 11);
            visuals.selection.bg_fill = egui::Color32::from_rgb(16, 185, 129);
            visuals.selection.stroke = egui::Stroke::NONE;

            visuals.window_rounding = egui::Rounding::same(12.0);
            visuals.menu_rounding = egui::Rounding::same(8.0);

            // Subtle translucent, borderless modern controls
            visuals.widgets.noninteractive.bg_fill = egui::Color32::from_rgba_unmultiplied(255, 255, 255, 7);
            visuals.widgets.noninteractive.bg_stroke = egui::Stroke::NONE;
            visuals.widgets.noninteractive.rounding = egui::Rounding::same(7.0);

            visuals.widgets.inactive.bg_fill = egui::Color32::from_rgba_unmultiplied(255, 255, 255, 12);
            visuals.widgets.inactive.bg_stroke = egui::Stroke::NONE;
            visuals.widgets.inactive.rounding = egui::Rounding::same(7.0);
            visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(226, 232, 240));

            visuals.widgets.hovered.bg_fill = egui::Color32::from_rgba_unmultiplied(255, 255, 255, 24);
            visuals.widgets.hovered.bg_stroke = egui::Stroke::NONE;
            visuals.widgets.hovered.rounding = egui::Rounding::same(7.0);
            visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0_f32, egui::Color32::WHITE);

            visuals.widgets.active.bg_fill = egui::Color32::from_rgba_unmultiplied(255, 255, 255, 36);
            visuals.widgets.active.bg_stroke = egui::Stroke::NONE;
            visuals.widgets.active.rounding = egui::Rounding::same(7.0);
            visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0_f32, egui::Color32::WHITE);

            cc.egui_ctx.set_visuals(visuals);

            let mut style = (*cc.egui_ctx.style()).clone();
            style.spacing.item_spacing = egui::vec2(8.0, 6.0);
            style.spacing.button_padding = egui::vec2(10.0, 6.0);
            cc.egui_ctx.set_style(style);

            Ok(Box::new(MpdApp::new(cc)))
        }),
    );

    let msg = match res {
        Ok(()) => "run_native returned Ok(())\n".to_string(),
        Err(e) => format!("run_native returned Err: {:?}\n", e),
    };
    let _ = std::fs::write("D:\\Programming\\mpd-controller\\debug_launch.txt", msg);
}
