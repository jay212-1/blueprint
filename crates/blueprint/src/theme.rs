//! Colours and visual style, the same as the other Showtime Suite tools:
//! dark, with the same meaning colours everywhere (green = good, amber =
//! attention, red = error). Blueprint's own blue is also the colour of what
//! is active or selected: there is only one blue.

use crate::ui_buttons::{self, icon_only, Icon, IconButton};
use crate::ui_kit::{self, c, mix, r, sp, ts, Brand};
use egui::{pos2, vec2, Align, Color32, CornerRadius, Layout, Rect, RichText, Sense, Stroke, Ui};

// The suite's tokens under the names Blueprint uses (see `ui_kit`).
pub const BG: Color32 = c::BG0;
pub const PANEL: Color32 = c::BG1;
pub const CARD: Color32 = c::BG2;
pub const LINE: Color32 = c::LINE;
pub const TEXT: Color32 = c::TEXT;
pub const MUTED: Color32 = c::TEXT2;
pub const OK: Color32 = c::OK;
/// Active, selected, focused: the brand blue.
pub const ACCENT: Color32 = BRAND;
/// Behind selected rows and texts.
pub const ACCENT_BG: Color32 = Color32::from_rgb(29, 59, 88);
/// The blue for texts and thin outlines on dark surfaces.
pub const ACCENT_TEXT: Color32 = Color32::from_rgb(140, 198, 250);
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

/// Under the heads of tables.
pub const HEAD_LINE: Color32 = Color32::from_rgb(43, 84, 122);

/// The head of a page: its symbol, its title (cut when too long), what kind
/// it is, the how-to behind an info symbol, and the page's buttons on the
/// right (added from the right).
pub fn page_head(
    ui: &mut Ui,
    icon: Icon,
    title: &str,
    kind: &str,
    help: &str,
    buttons: impl FnOnce(&mut Ui),
) {
    let size = vec2(ui.available_width(), ui_buttons::H);
    ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
        buttons(ui);
        let size = ui.available_size_before_wrap();
        ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
            let p = ui.painter();
            p.rect_filled(rect, CornerRadius::same(r::M), ACCENT_BG);
            ui_buttons::paint(p, rect.shrink(6.5), icon, ACCENT_TEXT);
            let after = if kind.is_empty() { 0.0 } else { 110.0 }
                + if help.is_empty() { 0.0 } else { 34.0 };
            ui.scope(|ui| {
                ui.set_max_width((ui.available_width() - after).max(60.0));
                ui.add(
                    egui::Label::new(RichText::new(title).size(ts::HEADING).color(c::TEXT_STRONG))
                        .truncate(),
                );
            });
            if !kind.is_empty() {
                ui.label(note(kind));
            }
            if !help.is_empty() {
                help_mark(ui, help);
            }
        });
    });
}

/// The how-to of a page, behind an info symbol.
pub fn help_mark(ui: &mut Ui, help: &str) {
    let (rect, resp) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
    let lit = if resp.hovered() {
        ACCENT_TEXT
    } else {
        c::TEXT3
    };
    ui_buttons::paint(ui.painter(), rect.shrink(3.0), Icon::Info, lit);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "How to edit"));
    resp.on_hover_text(help);
}

/// Small print: 12 px, secondary.
pub fn note(text: impl Into<String>) -> RichText {
    RichText::new(text).size(ts::META).color(c::TEXT2)
}

/// The name of a field.
pub fn field(ui: &mut Ui, text: &str) -> egui::Response {
    ui.label(RichText::new(text).color(c::TEXT2))
}

/// The title of a group in a side panel, drawn like a dimension line on a
/// plan: the word, a thin line, a tick at its end.
pub fn group(ui: &mut Ui, text: &str) {
    ui.add_space(sp::S);
    ui.horizontal(|ui| {
        ui.spacing_mut().interact_size.y = 18.0;
        ui.label(RichText::new(text).size(ts::META).color(ACCENT_TEXT));
        let (rect, _) =
            ui.allocate_exact_size(vec2(ui.available_width().max(8.0), 14.0), Sense::hover());
        let line = Stroke::new(1.0, HEAD_LINE);
        let (y, x) = (rect.center().y + 1.0, rect.right() - 0.5);
        let p = ui.painter();
        p.hline(rect.left()..=x, y, line);
        p.vline(x, y - 3.5..=y + 3.5, line);
    });
    ui.add_space(1.0);
}

/// A line in a side panel: symbol, name (cut when too long), a number at the
/// right. The one shown has a tint and the blue edge.
pub fn nav_row(
    ui: &mut Ui,
    icon: Option<Icon>,
    label: &str,
    count: Option<usize>,
    on: bool,
    color: Option<Color32>,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), on, label));
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let radius = CornerRadius::same(r::S);
        if on {
            p.rect_filled(rect, radius, ACCENT_BG);
            ui_kit::row_edge(p, rect, ACCENT);
        } else if resp.hovered() || resp.has_focus() {
            p.rect_filled(rect, radius, c::BG3);
        }
        let mut x = rect.left() + 10.0;
        if let Some(i) = icon {
            let at = Rect::from_center_size(pos2(x + 7.0, rect.center().y), vec2(13.0, 13.0));
            let tint = color.unwrap_or(if on { ACCENT_TEXT } else { ACCENT });
            ui_buttons::paint(p, at, i, tint);
            x += 23.0;
        }
        let mut right = rect.right() - 8.0;
        if let Some(n) = count {
            let g = p.layout_no_wrap(
                n.to_string(),
                egui::FontId::monospace(ts::META),
                if on { c::TEXT } else { c::TEXT3 },
            );
            right -= g.size().x;
            p.galley(pos2(right, rect.center().y - g.size().y / 2.0), g, c::TEXT3);
            right -= 6.0;
        }
        let ink = color.unwrap_or(if on { c::TEXT_STRONG } else { c::TEXT });
        let mut job = egui::text::LayoutJob::simple_singleline(
            label.to_owned(),
            egui::FontId::proportional(ts::BODY),
            ink,
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width((right - x).max(10.0));
        let g = p.layout_job(job);
        let cut = g.elided;
        p.galley(pos2(x, rect.center().y - g.size().y / 2.0), g, ink);
        if cut {
            return resp.on_hover_text(label);
        }
    }
    resp
}

/// Deletes rows and small things: quiet, with a red symbol.
pub fn remove(text: &str) -> IconButton {
    ui_buttons::button(Icon::Trash, text)
        .quiet()
        .small()
        .color(ERROR)
}

/// The same as a symbol alone.
pub fn remove_icon(name: &str) -> IconButton {
    icon_only(Icon::Trash, name).quiet().small().color(ERROR)
}

/// A card for a group of fields, with its title and what it is for.
pub fn card(ui: &mut Ui, icon: Icon, title: &str, about: &str, add: impl FnOnce(&mut Ui)) {
    ui_kit::card().show(ui, |ui| {
        // Cards under each other are equally wide.
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
            ui_buttons::paint(ui.painter(), rect.shrink(1.5), icon, ACCENT);
            ui.label(RichText::new(title).size(ts::TITLE).color(c::TEXT_STRONG));
        });
        if !about.is_empty() {
            ui.label(note(about));
        }
        ui.add_space(sp::S);
        add(ui);
    });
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
    let brand = Brand {
        color: BRAND,
        on: ON_BRAND,
    };
    ui_kit::apply(ctx, brand);
    ui_buttons::install(ctx, brand);
    // The kit's selection blue gives way to Blueprint's.
    ctx.all_styles_mut(|s| {
        let v = &mut s.visuals;
        v.selection.bg_fill = ACCENT_BG;
        v.selection.stroke = Stroke::new(1.0, ACCENT_TEXT);
        v.hyperlink_color = ACCENT_TEXT;
        v.text_cursor.stroke.color = ACCENT_TEXT;
        // Fields and menus: a line one can see, blue under the pointer.
        v.widgets.inactive.bg_stroke = Stroke::new(1.0, c::LINE);
        let lit = Stroke::new(1.0, mix(c::BG3, BRAND, 0.6));
        for w in [
            &mut v.widgets.hovered,
            &mut v.widgets.active,
            &mut v.widgets.open,
        ] {
            w.bg_stroke = lit;
        }
    });
}
