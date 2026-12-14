//! Colours and visual style, the same as the other Showtime Suite tools:
//! dark, with the same meaning colours everywhere (green = good, blue =
//! active/selected, amber = attention, red = error).

use crate::ui_kit::{self, c};
use egui::{Color32, RichText};

// The suite's tokens under the names Blueprint uses (see `ui_kit`).
pub const BG: Color32 = c::BG0;
pub const PANEL: Color32 = c::BG1;
pub const CARD: Color32 = c::BG2;
pub const LINE: Color32 = c::LINE;
pub const TEXT: Color32 = c::TEXT;
pub const MUTED: Color32 = c::TEXT2;
pub const OK: Color32 = c::OK;
pub const ACCENT: Color32 = c::ACTIVE;
pub const ACCENT_BG: Color32 = c::SELECT;
pub const WARN: Color32 = c::WARN;
pub const ERROR: Color32 = c::ERROR;
/// Blueprint's own colour (launcher tile, icon).
pub const BRAND: Color32 = Color32::from_rgb(56, 152, 236);
/// Ink on the brand colour.
pub const ON_BRAND: Color32 = Color32::from_rgb(4, 16, 32);
/// Every other table row.
pub const STRIPE: Color32 = Color32::from_rgb(24, 27, 32);
/// Lines between table cells.
pub const GRID: Color32 = Color32::from_rgb(33, 37, 43);

/// A page title with its how-to behind a "?" (hover), instead of a line of small print.
pub fn title_with_help(ui: &mut egui::Ui, title: &str, help: &str) {
    ui.horizontal(|ui| {
        ui.heading(title);
        ui.add(egui::Label::new(RichText::new("?").color(c::TEXT2)).sense(egui::Sense::hover()))
            .on_hover_text(help);
    });
}

/// The how-to of a table, behind a "?" at the end of a line.
pub fn help_mark(ui: &mut egui::Ui, help: &str) {
    ui.add(
        egui::Label::new(
            RichText::new("How to edit ?")
                .size(ui_kit::ts::META)
                .color(c::TEXT2),
        )
        .sense(egui::Sense::hover()),
    )
    .on_hover_text(help);
}

/// Colour names of the project (`bp_core::model::COLORS`) -> swatch.
pub fn color(name: &str) -> Option<Color32> {
    Some(match name {
        "red" => Color32::from_rgb(239, 68, 68),
        "orange" => Color32::from_rgb(249, 115, 22),
        "yellow" => Color32::from_rgb(234, 179, 8),
        "green" => Color32::from_rgb(34, 197, 94),
        "blue" => Color32::from_rgb(59, 130, 246),
        "purple" => Color32::from_rgb(168, 85, 247),
        _ => return None,
    })
}

pub fn apply(ctx: &egui::Context) {
    ui_kit::apply(
        ctx,
        ui_kit::Brand {
            color: BRAND,
            on: ON_BRAND,
        },
    );
}
