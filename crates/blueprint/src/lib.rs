//! Blueprint: the planning tool of the Showtime Suite (mic plots, setlists,
//! patch plans and more). This crate is the window; the data model lives in
//! `bp-core`.

pub mod app;
mod app_data;
pub mod app_desk;
pub mod app_import;
mod app_mic;
mod app_patch;
mod app_plans;
mod app_print;
mod app_setlist;
pub mod app_stage;
mod app_start;
pub mod arrange;
mod open_files;
pub mod settings;
pub mod table;
pub mod theme;
pub mod ui_buttons;
pub mod ui_kit;

pub use app::{App, Page};

use std::path::PathBuf;

fn icon() -> Option<egui::IconData> {
    let img = image::load_from_memory(include_bytes!("../../../assets/icon.png"))
        .ok()?
        .to_rgba8();
    Some(egui::IconData {
        width: img.width(),
        height: img.height(),
        rgba: img.into_raw(),
    })
}

/// The smallest the main window gets.
pub const MIN_SIZE: [f32; 2] = [900.0, 600.0];

struct Window(App, ui_kit::window::Keeper);

impl eframe::App for Window {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.0.logic(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.0.ui_root(ui);
        self.1.track(ui.ctx());
        ui_kit::focus_ring(ui.ctx());
    }

    fn on_exit(&mut self) {
        self.0.on_exit();
        self.1.write(true);
    }
}

/// Open the window and run until it is closed. Main thread only.
pub fn run(open: Option<PathBuf>) -> eframe::Result {
    // Early, so a document that launched the app is caught (macOS).
    open_files::install();
    let viewport = egui::ViewportBuilder::default()
        .with_title("Blueprint")
        .with_app_id("blueprint")
        .with_inner_size([1400.0, 860.0])
        .with_min_inner_size(MIN_SIZE)
        .with_drag_and_drop(true);
    // Where the window was last time.
    let window = ui_kit::window::Keeper::load(
        settings::config_dir().map(|d| d.join("window.txt")),
        MIN_SIZE,
    );
    let mut viewport = window.restore(viewport);
    if let Some(icon) = icon() {
        viewport = viewport.with_icon(icon);
    }
    eframe::run_native(
        "Blueprint",
        eframe::NativeOptions {
            viewport,
            ..Default::default()
        },
        Box::new(|cc| {
            open_files::install();
            open_files::set_repaint_context(&cc.egui_ctx);
            Ok(Box::new(Window(App::new(&cc.egui_ctx, open), window)))
        }),
    )
}
