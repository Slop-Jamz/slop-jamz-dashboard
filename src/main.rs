#![windows_subsystem = "windows"] // no console window
mod app;
mod catalog;
mod install;
mod update;

fn main() -> eframe::Result {
    install::move_old_installs();
    install::clean_up();
    update::clean_up();
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).expect("icon");
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Slop Jamz")
            .with_icon(icon)
            .with_inner_size([860.0, 680.0])
            .with_min_inner_size([620.0, 400.0]),
        ..Default::default()
    };
    eframe::run_native("Slop Jamz", options, Box::new(|cc| Ok(Box::new(app::App::new(cc)))))
}
