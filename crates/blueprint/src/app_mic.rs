//! The mic plan pages: matrix, transmitters per role, performers, swaps,
//! casts of the day, DCAs, batteries, frequencies, and the list of checks.

use crate::app::{App, Page};
use crate::app_data::csv_button;
use crate::theme;
use crate::ui_buttons::{button, Icon};
use crate::ui_kit::{self, sp, Status};
use bp_core::grid::Grid;
use bp_core::mic::{replace_tx, tx_label, MicView, Problem};
use bp_core::mic_grid::{MicGrid, MicSheet};
use bp_core::model::TxStatus;
use bp_core::patch_grid::PatchSheet;
use std::sync::Arc;

impl App {
    /// The plan worked out for the project as it is now (cached until it changes).
    pub fn mic_view(&mut self) -> Arc<MicView> {
        let Some(doc) = self.doc.as_ref() else {
            return Arc::new(MicView::default());
        };
        match &self.mic_cache {
            Some((g, v)) if *g == doc.generation => v.clone(),
            _ => {
                let v = Arc::new(MicView::build(&doc.project));
                self.mic_cache = Some((doc.generation, v.clone()));
                v
            }
        }
    }

    pub(crate) fn mic_page(&mut self, ui: &mut egui::Ui, sheet: MicSheet) {
        let view = self.mic_view();
        let grid = MicGrid { sheet, view: &view };
        let filled = self.doc.as_ref().is_some_and(|d| grid.len(&d.project) > 0);
        let mut csv = false;
        theme::page_head(
            ui,
            crate::app::mic_icon(sheet),
            sheet.title(),
            "",
            sheet.help(),
            |ui| csv = csv_button(ui, filled),
        );
        if csv {
            self.save_csv(&grid);
        }
        ui.horizontal_wrapped(|ui| {
            if matches!(
                sheet,
                MicSheet::Plot
                    | MicSheet::Tracks
                    | MicSheet::Performers
                    | MicSheet::Swaps
                    | MicSheet::Variants
            ) {
                self.cast_picker(ui);
            }
            match sheet {
                MicSheet::Swaps => self.swap_settings(ui),
                MicSheet::Dca => self.dca_settings(ui),
                MicSheet::Frequencies => self.frequency_settings(ui),
                MicSheet::Tracks => self.spare_panel(ui),
                _ => {}
            }
        });
        if sheet == MicSheet::Variants {
            self.variant_list(ui);
        }
        if sheet == MicSheet::Plot {
            self.problem_line(
                ui,
                view.problems.len(),
                "in the plan",
                "Red frames mark them; rest the pointer on a cell for details.",
            );
        }
        ui.add_space(4.0);
        let hint = match sheet {
            MicSheet::Plot | MicSheet::Dca => "Add scenes first (Master data › Scenes).",
            MicSheet::Tracks | MicSheet::Variants => "Add roles first (Master data › Roles).",
            MicSheet::Performers => "Add the cast first (Master data › Cast).",
            MicSheet::Swaps => "No swaps: every transmitter stays with one person.",
            MicSheet::Battery | MicSheet::Frequencies => {
                "Add transmitters first (Master data › Transmitters)."
            }
        };
        self.table(ui, &grid, None, hint);
    }

    /// "3 problems in the plan", with the way to the checks.
    pub(crate) fn problem_line(&mut self, ui: &mut egui::Ui, n: usize, place: &str, hint: &str) {
        if n == 0 {
            return;
        }
        ui.horizontal(|ui| {
            let s = if n == 1 { "" } else { "s" };
            ui_kit::status(
                ui,
                Status::Warn,
                &format!("{n} problem{s} {place}"),
                ui_kit::ts::BODY,
            );
            if ui
                .add(button(Icon::Right, "Show checks").quiet().small())
                .clicked()
            {
                self.page = Page::Checks;
            }
            ui.add(egui::Label::new(theme::note(hint)).truncate());
        });
    }

    /// "Shown for: First cast / Cast B …".
    fn cast_picker(&mut self, ui: &mut egui::Ui) {
        let Some(doc) = self.doc.as_mut() else { return };
        let plan = &doc.project.mic;
        if plan.variants.is_empty() && !matches!(self.page, Page::Mic(MicSheet::Variants)) {
            return;
        }
        let current = plan
            .variant()
            .map(|v| v.name.clone())
            .unwrap_or_else(|| "First cast".into());
        let mut pick = plan.variant;
        theme::field(ui, "Cast");
        egui::ComboBox::from_id_salt("cast_of_the_day")
            .selected_text(current)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut pick, None, "First cast");
                for v in &plan.variants {
                    ui.selectable_value(&mut pick, Some(v.id), &v.name);
                }
            });
        if pick != plan.variant {
            doc.seal();
            doc.edit("mic:variant", |p| p.mic.variant = pick);
            doc.seal();
        }
        ui.add_space(12.0);
    }

    fn swap_settings(&mut self, ui: &mut egui::Ui) {
        let Some(doc) = self.doc.as_mut() else { return };
        let mut v = doc.project.mic.min_swap;
        theme::field(ui, "A swap needs at least");
        if ui
            .add(
                egui::DragValue::new(&mut v)
                    .range(0.0..=900.0)
                    .speed(1.0)
                    .suffix(" s"),
            )
            .changed()
        {
            doc.edit("mic:min_swap", |p| p.mic.min_swap = v);
        }
    }

    fn dca_settings(&mut self, ui: &mut egui::Ui) {
        let Some(doc) = self.doc.as_mut() else { return };
        let mut v = doc.project.mic.dca_count;
        theme::field(ui, "DCAs on the desk");
        if ui
            .add(egui::DragValue::new(&mut v).range(1..=bp_core::mic::MAX_DCAS))
            .changed()
        {
            doc.edit("mic:dca_count", |p| p.mic.dca_count = v);
        }
    }

    fn frequency_settings(&mut self, ui: &mut egui::Ui) {
        let Some(doc) = self.doc.as_mut() else { return };
        let mut on = doc.project.mic.im3;
        if ui
            .checkbox(&mut on, "Check intermodulation (3rd order)")
            .on_hover_text("Warns when 2 × f1 − f2 of two transmitters lands near a third one.")
            .changed()
        {
            doc.seal();
            doc.edit("mic:im3", |p| p.mic.im3 = on);
            doc.seal();
        }
        if on {
            let mut g = doc.project.mic.im3_guard_khz;
            theme::field(ui, "closer than");
            if ui
                .add(
                    egui::DragValue::new(&mut g)
                        .range(1.0..=2000.0)
                        .speed(5.0)
                        .suffix(" kHz"),
                )
                .changed()
            {
                doc.edit("mic:im3_guard", |p| p.mic.im3_guard_khz = g);
            }
        }
    }

    /// "Transmitter 12 is broken → spare S2 takes over".
    fn spare_panel(&mut self, ui: &mut egui::Ui) {
        let Some(doc) = self.doc.as_ref() else { return };
        let p = &doc.project;
        let spares: Vec<_> = p
            .transmitters
            .iter()
            .filter(|t| t.status == TxStatus::Spare)
            .map(|t| t.id)
            .collect();
        if spares.is_empty() || p.transmitters.is_empty() {
            return;
        }
        let (mut broken, mut spare) = self.spare_pick;
        if !p
            .transmitters
            .iter()
            .any(|t| Some(t.id) == broken && t.status == TxStatus::Active)
        {
            broken = p
                .transmitters
                .iter()
                .find(|t| t.status == TxStatus::Active)
                .map(|t| t.id);
        }
        if spare.is_none_or(|s| !spares.contains(&s)) {
            spare = spares.first().copied();
        }
        let label = |id: Option<bp_core::model::Id>| {
            id.map(|i| format!("TX {}", tx_label(p, i)))
                .unwrap_or_default()
        };
        theme::field(ui, "Transmitter out:");
        egui::ComboBox::from_id_salt("broken_tx")
            .selected_text(label(broken))
            .show_ui(ui, |ui| {
                for t in p
                    .transmitters
                    .iter()
                    .filter(|t| t.status == TxStatus::Active)
                {
                    ui.selectable_value(&mut broken, Some(t.id), label(Some(t.id)));
                }
            });
        theme::field(ui, "spare taking over:");
        egui::ComboBox::from_id_salt("spare_tx")
            .selected_text(label(spare))
            .show_ui(ui, |ui| {
                for s in &spares {
                    ui.selectable_value(&mut spare, Some(*s), label(Some(*s)));
                }
            });
        let go = ui
            .add_enabled(
                broken.is_some() && spare.is_some(),
                button(Icon::Refresh, "Swap in the spare").small(),
            )
            .on_hover_text(
                "The spare takes over everywhere in the plan; the transmitter is marked defect.",
            );
        self.spare_pick = (broken, spare);
        if go.clicked() {
            if let (Some(b), Some(s), Some(doc)) = (broken, spare, self.doc.as_mut()) {
                let names = (tx_label(&doc.project, b), tx_label(&doc.project, s));
                doc.seal();
                let r = doc.edit("mic:spare", |p| replace_tx(p, b, s));
                doc.seal();
                match r {
                    Ok(()) => self.notify(
                        format!(
                            "Spare {} takes over from transmitter {} (marked defect).",
                            names.1, names.0
                        ),
                        false,
                    ),
                    Err(e) => self.notify(e, true),
                }
            }
        }
    }

    /// Names of the casts of the day, with add and delete.
    fn variant_list(&mut self, ui: &mut egui::Ui) {
        let Some(doc) = self.doc.as_mut() else { return };
        ui.add_space(4.0);
        let mut remove = None;
        let n = doc.project.mic.variants.len();
        for i in 0..n {
            ui.horizontal(|ui| {
                let mut name = doc.project.mic.variants[i].name.clone();
                let id = doc.project.mic.variants[i].id;
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut name)
                            .desired_width(200.0)
                            .hint_text("Name of the cast"),
                    )
                    .changed()
                {
                    doc.edit(&format!("mic:variant_name:{id}"), |p| {
                        p.mic.variants[i].name = name
                    });
                }
                let mut notes = doc.project.mic.variants[i].notes.clone();
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut notes)
                            .desired_width(320.0)
                            .hint_text("Notes (when it plays)"),
                    )
                    .changed()
                {
                    doc.edit(&format!("mic:variant_notes:{id}"), |p| {
                        p.mic.variants[i].notes = notes
                    });
                }
                if ui.add(theme::remove("Delete")).clicked() {
                    remove = Some(i);
                }
            });
        }
        if ui.add(button(Icon::Plus, "Add a cast").small()).clicked() {
            doc.seal();
            doc.edit("mic:variant_add", |p| {
                let id = p.alloc_id();
                // Cast B, C … Z, then numbers; not a name that is taken.
                let taken = |n: &str| p.mic.variants.iter().any(|v| v.name.trim() == n);
                let name = (b'B'..=b'Z')
                    .map(|l| format!("Cast {}", l as char))
                    .chain((27u32..).map(|n| format!("Cast {n}")))
                    .find(|n| !taken(n))
                    .unwrap_or_default();
                p.mic.variants.push(bp_core::mic::CastVariant {
                    id,
                    name,
                    ..Default::default()
                });
            });
            doc.seal();
        }
        if let Some(i) = remove {
            doc.seal();
            doc.edit("mic:variant_remove", |p| {
                let v = p.mic.variants.remove(i);
                if p.mic.variant == Some(v.id) {
                    p.mic.variant = None;
                }
            });
            doc.seal();
        }
    }

    pub(crate) fn checks_page(&mut self, ui: &mut egui::Ui) {
        let view = self.mic_view();
        let patch = self.patch_problems();
        let Some(doc) = self.doc.as_ref() else { return };
        let p = &doc.project;
        theme::page_head(ui, Icon::Check, "Checks", "", "", |_| {});
        ui.label(theme::note(
            "Problems in the mic plan and the patch, worked out from the plans as they are now.",
        ));
        ui.add_space(sp::S);
        let total = view.problems.len() + patch.len();
        if total == 0 {
            ui_kit::status(ui, Status::Ok, "No problems found.", ui_kit::ts::BODY);
            return;
        }
        // What it is, how bad, the text, and where to go.
        type Target = (Page, Option<usize>, Option<usize>);
        let line = |i: usize| -> (Status, &'static str, String, Option<Target>) {
            if let Some(x) = view.problems.get(i) {
                let (status, kind) = match x {
                    Problem::DoubleBooked { .. }
                    | Problem::NoMic { .. }
                    | Problem::PersonTwice { .. } => (Status::Error, "Mic plan"),
                    Problem::SwapTooShort { .. } => (Status::Warn, "Swap"),
                    Problem::NotActive { .. } => (Status::Warn, "Transmitter"),
                    Problem::DuplicateFrequency { .. } | Problem::Intermod { .. } => {
                        (Status::Warn, "Frequency")
                    }
                    Problem::NoPerformer { .. } => (Status::Warn, "Cast"),
                };
                let (scene, tx) = x.place();
                let page = match x {
                    Problem::DuplicateFrequency { .. } | Problem::Intermod { .. } => {
                        Some(Page::Mic(MicSheet::Frequencies))
                    }
                    Problem::NoPerformer { .. } => Some(Page::Mic(MicSheet::Variants)),
                    Problem::NotActive { .. } => Some(Page::Mic(MicSheet::Tracks)),
                    _ => scene.map(|_| Page::Mic(MicSheet::Plot)),
                };
                let col = tx.and_then(|t| view.column_of(t)).map(|c| c + 2);
                return (status, kind, x.message(p), page.map(|t| (t, scene, col)));
            }
            use bp_core::patch::PatchProblem as P;
            let Some(x) = patch.get(i - view.problems.len()) else {
                return (Status::Off, "", String::new(), None);
            };
            let status = match x {
                P::NoPhantom { .. } | P::NoTarget { .. } => Status::Warn,
                _ => Status::Error,
            };
            let (output, row) = x.place();
            let sheet = match (x, output) {
                (P::LineFull { .. }, _) => PatchSheet::Lines,
                (_, true) => PatchSheet::Outputs,
                _ => PatchSheet::Inputs,
            };
            (
                status,
                "Patch",
                x.message(p),
                Some((Page::Patch(sheet), row, None)),
            )
        };
        let mut go: Option<Target> = None;
        // Only the lines in sight are drawn: a big patch can have thousands.
        ui.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show_rows(ui, 34.0, total, |ui, range| {
                for i in range {
                    let (status, kind, text, target) = line(i);
                    let (rect, _) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 34.0),
                        egui::Sense::hover(),
                    );
                    let pt = ui.painter();
                    pt.rect_filled(
                        rect,
                        0.0,
                        if i % 2 == 0 {
                            theme::PANEL
                        } else {
                            theme::STRIPE
                        },
                    );
                    ui_kit::row_edge(pt, rect, status.color());
                    let mut row = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(rect.shrink2(egui::vec2(12.0, 0.0)))
                            .layout(egui::Layout::left_to_right(egui::Align::Center)),
                    );
                    let word = if status == Status::Error {
                        "Error"
                    } else {
                        "Warning"
                    };
                    let cell = |ui: &mut egui::Ui, w: f32, add: &mut dyn FnMut(&mut egui::Ui)| {
                        ui.allocate_ui_with_layout(
                            egui::vec2(w, 26.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.set_min_width(w);
                                add(ui);
                            },
                        );
                    };
                    cell(&mut row, 76.0, &mut |ui| {
                        ui_kit::status(ui, status, word, ui_kit::ts::META);
                    });
                    cell(&mut row, 84.0, &mut |ui| {
                        ui.label(theme::note(kind));
                    });
                    row.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if let Some(t) = target {
                            if ui
                                .add(button(Icon::Right, "Show").quiet().small())
                                .on_hover_text("Go to the place in the plan")
                                .clicked()
                            {
                                go = Some(t);
                            }
                        }
                        two_lines(ui, &text);
                    });
                }
            });
        if let Some((page, row, col)) = go {
            self.page = page;
            if let (Page::Patch(s), Some(row)) = (page, row) {
                let st = self.tables.entry(format!("patch:{s:?}")).or_default();
                st.select(&[row]);
                st.cursor = (row, 1);
                st.take_focus();
            }
            if let (Page::Mic(MicSheet::Plot), Some(row)) = (page, row) {
                let st = self
                    .tables
                    .entry(format!("mic:{:?}", MicSheet::Plot))
                    .or_default();
                st.select(&[row]);
                st.cursor = (row, col.unwrap_or(1));
            }
        }
    }
}

/// A text in the rest of a list row: on two lines at most, the whole of it
/// under the pointer when that is not enough.
fn two_lines(ui: &mut egui::Ui, text: &str) {
    let size = egui::vec2((ui.available_width() - sp::S).max(40.0), 34.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
    let ink = ui_kit::c::TEXT_STRONG;
    let mut job = egui::text::LayoutJob::simple(
        text.to_owned(),
        egui::FontId::proportional(ui_kit::ts::BODY),
        ink,
        rect.width(),
    );
    job.wrap.max_rows = 2;
    let g = ui.painter().layout_job(job);
    let cut = g.elided;
    let at = egui::pos2(rect.left(), rect.center().y - g.size().y / 2.0);
    ui.painter().galley(at, g, ink);
    if cut {
        resp.on_hover_text(text);
    }
}
