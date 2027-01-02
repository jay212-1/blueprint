//! Desk file: channel names, colours and the patch for a digital desk, with
//! a preview of everything that is written.

use crate::app::App;
use crate::theme;
use crate::ui_buttons::{button, Icon};
use crate::ui_kit::{self, c, sp, Status};
use bp_core::desk::{self, DeskFile, DeskType, Row, Setup};
use bp_core::model::{Id, Project};
use egui::RichText;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Default)]
pub struct DeskState {
    /// None until the page is opened with a desk in the plan.
    pub setup: Option<Setup>,
    cache: Option<(u64, Setup, Arc<DeskFile>)>,
}

fn now() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

impl App {
    /// The setup for the desk shown; starts again when that desk is gone.
    fn desk_setup(&mut self) -> Option<Setup> {
        let p = &self.doc.as_ref()?.project;
        let all = desk::desks(p);
        let known = self
            .desk
            .setup
            .take()
            .filter(|s| all.iter().any(|(id, _)| *id == s.desk));
        let mut setup = match known {
            Some(s) => s,
            None => Setup::new(p, all.first()?.0),
        };
        // Lines that came into the plan since.
        let fresh = Setup::new(p, setup.desk);
        for (l, plug) in fresh.plugs {
            setup.plugs.entry(l).or_insert(plug);
        }
        if let Some(s) = setup.parts.dcas {
            if !p.scenes.iter().any(|x| x.id == s) {
                setup.parts.dcas = None;
            }
        }
        self.desk.setup = Some(setup.clone());
        Some(setup)
    }

    /// The file and its preview, worked out once per change.
    fn desk_file(&mut self, setup: &Setup) -> Arc<DeskFile> {
        let Some(doc) = self.doc.as_ref() else {
            return Arc::default();
        };
        match &self.desk.cache {
            Some((g, s, f)) if *g == doc.generation && s == setup => f.clone(),
            _ => {
                let f = Arc::new(desk::build(&doc.project, setup, &now()));
                self.desk.cache = Some((doc.generation, setup.clone(), f.clone()));
                f
            }
        }
    }

    pub(crate) fn desk_page(&mut self, ui: &mut egui::Ui) {
        let Some(mut setup) = self.desk_setup() else {
            theme::page_head(ui, Icon::Save, "Desk file", "", "", |_| {});
            ui.add_space(sp::S);
            ui_kit::empty(
                ui,
                "There is no desk in the plan. Add a device of the kind \"Console\" on the Devices page.",
            );
            return;
        };
        let mut save = false;
        let before = self.desk_file(&setup);
        egui::Panel::left("desk_options")
            .resizable(false)
            .exact_size(290.0)
            .frame(egui::Frame::NONE.inner_margin(egui::Margin {
                left: 0,
                right: 14,
                top: 0,
                bottom: 0,
            }))
            .show(ui, |ui| {
                theme::page_head(ui, Icon::Save, "Desk file", "", "", |_| {});
                ui.add_space(sp::XS);
                egui::Panel::bottom("desk_save")
                    .resizable(false)
                    .show_separator_line(false)
                    .frame(egui::Frame::NONE)
                    .show(ui, |ui| {
                        ui.add_space(sp::S);
                        let w = ui.available_width();
                        save = ui
                            .add_enabled(
                                before.content.is_some(),
                                button(Icon::Export, "Export desk file…")
                                    .primary()
                                    .height(34.0)
                                    .min_width(w),
                            )
                            .clicked();
                    });
                let Some(doc) = self.doc.as_ref() else { return };
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| options(ui, &doc.project, &mut setup));
            });
        self.desk.setup = Some(setup.clone());
        let file = self.desk_file(&setup);
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.inner_margin(egui::Margin {
                left: 14,
                ..egui::Margin::ZERO
            }))
            .show(ui, |ui| preview(ui, &setup, &file));
        if save {
            if let Some(path) = self.pick_desk_file(&setup) {
                self.export_desk_file(&path);
            }
        }
    }

    fn pick_desk_file(&self, setup: &Setup) -> Option<PathBuf> {
        if !self.dialogs {
            return None;
        }
        let doc = self.doc.as_ref()?;
        let ext = setup.ty.extension();
        let desk = doc
            .project
            .patch
            .device(setup.desk)
            .map(|d| d.name.replace(['/', '\\', ':'], " "))
            .unwrap_or_default();
        let mut d = rfd::FileDialog::new()
            .set_title("Export desk file")
            .add_filter(format!("{} snippet", setup.ty.label()), &[ext])
            .set_file_name(format!("{} - {desk}.{ext}", doc.title()));
        if let Some(dir) = &self.settings.last_dir {
            d = d.set_directory(dir);
        }
        d.save_file().map(|p| {
            if p.extension().is_none() {
                p.with_extension(ext)
            } else {
                p
            }
        })
    }

    /// Write the file as it is set up on the page. True when written.
    pub fn export_desk_file(&mut self, path: &Path) -> bool {
        let Some(setup) = self.desk_setup() else {
            return false;
        };
        let Some(doc) = self.doc.as_ref() else {
            return false;
        };
        let Some(text) = desk::build(&doc.project, &setup, &now()).content else {
            self.notify("There is nothing to write for this desk.".into(), true);
            return false;
        };
        match bp_core::project::atomic_write(path, text.as_bytes()) {
            Ok(()) => {
                self.notify(format!("Exported {}", path.display()), false);
                true
            }
            Err(e) => {
                self.notify(format!("Could not export the desk file: {e}"), true);
                false
            }
        }
    }
}

fn options(ui: &mut egui::Ui, p: &Project, setup: &mut Setup) {
    theme::group(ui, "Desk");
    ui.horizontal_wrapped(|ui| {
        for (id, name) in desk::desks(p) {
            let name = if name.trim().is_empty() {
                "Untitled".to_string()
            } else {
                name
            };
            let on = setup.desk == id;
            if ui
                .add(button(Icon::Settings, name).small().selected(on))
                .clicked()
                && !on
            {
                *setup = Setup::new(p, id);
            }
        }
    });
    ui.horizontal(|ui| {
        for ty in DeskType::ALL {
            ui.radio_value(&mut setup.ty, ty, ty.label());
        }
    });

    theme::group(ui, "Names and colours");
    let parts = &mut setup.parts;
    ui.checkbox(&mut parts.names, "Channel names");
    ui.checkbox(&mut parts.colors, "Colours");
    ui.checkbox(&mut parts.outputs, "Also for buses and matrices");

    theme::group(ui, "Changes what one hears");
    ui.checkbox(&mut parts.sources, "Input patch (sources)")
        .on_hover_text("Which input each channel takes");
    ui.checkbox(&mut parts.phantom, "48V on where the plan says so")
        .on_hover_text("Never switches 48V off. Mute the desk first.");
    dca_choice(ui, p, setup);

    let lines = desk::lines(p, setup.desk);
    if (setup.parts.sources || setup.parts.phantom) && !lines.is_empty() {
        theme::group(ui, "Where the lines are plugged in");
        for l in lines {
            plug_row(ui, p, setup, l);
        }
    }
    ui.add_space(sp::S);
}

fn dca_choice(ui: &mut egui::Ui, p: &Project, setup: &mut Setup) {
    let scenes: Vec<(Id, String)> = p
        .scenes
        .iter()
        .filter(|s| p.mic.dca.iter().any(|d| d.scene == s.id))
        .map(|s| (s.id, format!("{} {}", s.number, s.title).trim().to_string()))
        .collect();
    let Some(first) = scenes.first().map(|s| s.0) else {
        return;
    };
    let mut on = setup.parts.dcas.is_some();
    let text = match setup.ty {
        DeskType::X32 => "DCAs of a scene (names, channels)",
        DeskType::Wing => "DCA names of a scene",
    };
    if ui.checkbox(&mut on, text).changed() {
        setup.parts.dcas = on.then_some(first);
    }
    if let Some(now) = setup.parts.dcas.as_mut() {
        let shown = scenes
            .iter()
            .find(|s| s.0 == *now)
            .map(|s| s.1.clone())
            .unwrap_or_default();
        egui::ComboBox::from_id_salt("desk_dca")
            .width(ui.available_width() - 8.0)
            .truncate()
            .selected_text(shown)
            .show_ui(ui, |ui| {
                for (id, name) in &scenes {
                    ui.selectable_value(now, *id, name.as_str());
                }
            });
    }
}

fn plug_row(ui: &mut egui::Ui, p: &Project, setup: &mut Setup, line: Id) {
    let Some(l) = p.patch.link(line) else { return };
    let ty = setup.ty;
    let mut plug = setup.plug(line);
    ui.add_space(2.0);
    ui.add(egui::Label::new(format!("{} ({})", l.name, l.kind.label())).truncate());
    ui.horizontal(|ui| {
        egui::ComboBox::from_id_salt(("desk_plug", line))
            .width(124.0)
            .selected_text(plug.socket.map_or("Choose…", |s| s.label(ty)))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut plug.socket, None, "Leave out");
                for s in ty.sockets() {
                    ui.selectable_value(&mut plug.socket, Some(*s), s.label(ty));
                }
            });
        if let Some(s) = plug.socket {
            ui.label(theme::note("from input"));
            ui.add(egui::DragValue::new(&mut plug.first).range(1..=s.size(ty)))
                .on_hover_text("The desk input that channel 1 of this line arrives at");
        }
    });
    setup.plugs.insert(line, plug);
}

/// A status mark and a text that wraps.
fn line(ui: &mut egui::Ui, s: Status, text: &str) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(egui::vec2(11.0, 14.0), egui::Sense::hover());
        ui_kit::status_mark(ui.painter(), r, s);
        let color = if s == Status::Warn {
            theme::WARN
        } else {
            c::TEXT
        };
        ui.add(egui::Label::new(RichText::new(text).color(color)).wrap());
    });
}

fn preview(ui: &mut egui::Ui, setup: &Setup, file: &DeskFile) {
    ui_kit::banner(theme::WARN).show(ui, |ui| {
        ui.set_width(ui.available_width());
        line(
            ui,
            Status::Warn,
            "Not tried on a real desk yet. Save the desk's current state first.",
        );
        let how = match setup.ty {
            DeskType::X32 => "On the desk: save the scene, also to a USB stick. Then import the snippet from the stick into an empty place and load it, before the show and with the outputs muted.",
            DeskType::Wing => "On the desk: save a snapshot. Then open the snippet from a USB stick in the library (firmware 2.0 or newer), before the show and with the outputs muted.",
        };
        ui.add(egui::Label::new(theme::note(how)).wrap());
        ui.add(
            egui::Label::new(theme::note(
                "The file is a snippet: it holds only what is listed here. Faders, mutes, EQ, gains and sends are not in it.",
            ))
            .wrap(),
        );
    });
    ui.add_space(sp::S);
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if !file.effects.is_empty() {
                ui.label(ui_kit::strong("This changes on the desk"));
                for e in &file.effects {
                    line(ui, Status::Active, e);
                }
                ui.add_space(sp::S);
            }
            if !file.warnings.is_empty() {
                ui.label(ui_kit::strong("Please check"));
                for w in &file.warnings {
                    line(ui, Status::Warn, w);
                }
                ui.add_space(sp::S);
            }
            if file.rows.is_empty() {
                ui_kit::empty(
                    ui,
                    "Nothing to write. Choose more on the left, or patch inputs to this desk.",
                );
                return;
            }
            egui::ScrollArea::horizontal()
                .id_salt("desk_table")
                .show(ui, |ui| table(ui, &file.rows));
        });
}

fn table(ui: &mut egui::Ui, rows: &[Row]) {
    egui::Grid::new("desk_rows")
        .striped(true)
        .num_columns(6)
        .spacing([18.0, 5.0])
        .show(ui, |ui| {
            for t in [
                "Desk",
                "In the plan",
                "On the desk",
                "Colour",
                "Source",
                "48V",
            ] {
                ui.label(theme::note(t));
            }
            ui.end_row();
            for r in rows {
                ui.label(r.place.as_str());
                ui.label(RichText::new(r.plan.as_str()).color(c::TEXT2));
                match &r.name {
                    Some(n) if r.changed => ui.label(ui_kit::mono(n).color(theme::WARN)),
                    Some(n) => ui.label(ui_kit::mono(n).color(c::TEXT_STRONG)),
                    None => ui.label(theme::note("-")),
                };
                match &r.color {
                    Some((plan, label)) => {
                        ui.horizontal(|ui| {
                            let (at, _) = ui
                                .allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                            if let Some(color) = theme::color(plan) {
                                ui.painter().rect_filled(at, 2.0, color);
                            }
                            ui.label(*label);
                        });
                    }
                    None => {
                        ui.label(theme::note("-"));
                    }
                }
                ui.label(if r.source.is_empty() {
                    theme::note("-")
                } else {
                    RichText::new(r.source.as_str())
                });
                if r.phantom {
                    ui.label(RichText::new("ON").color(theme::WARN));
                } else {
                    ui.label("");
                }
                ui.end_row();
            }
        });
}
