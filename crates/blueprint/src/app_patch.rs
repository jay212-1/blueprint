//! The patch pages: inputs, outputs, devices, lines, cables and stands.

use crate::app::{App, Page};
use crate::app_data::csv_button;
use crate::theme;
use crate::ui_buttons::{button, Icon};
use crate::ui_kit::{self, Status};
use bp_core::grid::Grid;
use bp_core::patch::{check, PatchProblem};
use bp_core::patch_grid::{PatchGrid, PatchSheet};
use std::sync::Arc;

impl App {
    /// The checks of the patch, worked out once per change.
    pub fn patch_problems(&mut self) -> Arc<Vec<PatchProblem>> {
        let Some(doc) = self.doc.as_ref() else {
            return Arc::new(Vec::new());
        };
        match &self.patch_cache {
            Some((g, v)) if *g == doc.generation => v.clone(),
            _ => {
                let v = Arc::new(check(&doc.project));
                self.patch_cache = Some((doc.generation, v.clone()));
                v
            }
        }
    }

    pub(crate) fn patch_page(&mut self, ui: &mut egui::Ui, sheet: PatchSheet) {
        let problems = self.patch_problems();
        let grid = PatchGrid {
            sheet,
            problems: &problems,
        };
        // The counted list has no rows to add: its export is in the head.
        let counted = sheet.noun().is_none();
        let filled = self.doc.as_ref().is_some_and(|d| grid.len(&d.project) > 0);
        let (mut csv, mut to_desk) = (false, false);
        theme::page_head(
            ui,
            crate::app::patch_icon(sheet),
            sheet.title(),
            "",
            sheet.help(),
            |ui| {
                csv = counted && csv_button(ui, filled);
                if matches!(sheet, PatchSheet::Inputs | PatchSheet::Outputs) {
                    to_desk = ui
                        .add_enabled(
                            filled,
                            button(Icon::Save, "Export desk file…").quiet().small(),
                        )
                        .on_hover_text("Channel names, colours and the patch as a file for an X32, M32 or WING")
                        .clicked();
                }
            },
        );
        if to_desk {
            self.page = Page::DeskFile;
        }
        if csv {
            self.save_csv(&grid);
        }
        let devices = self
            .doc
            .as_ref()
            .map_or(0, |d| d.project.patch.devices.len());
        if devices == 0
            && matches!(
                sheet,
                PatchSheet::Inputs | PatchSheet::Outputs | PatchSheet::Lines
            )
        {
            ui.horizontal(|ui| {
                ui_kit::status(
                    ui,
                    Status::Warn,
                    "Start with the devices: stageboxes, desks, recorders.",
                    ui_kit::ts::BODY,
                );
                if ui
                    .add(button(Icon::Right, "Go to Devices").quiet().small())
                    .clicked()
                {
                    self.page = Page::Patch(PatchSheet::Devices);
                }
            });
        }
        if matches!(sheet, PatchSheet::Inputs | PatchSheet::Outputs) {
            self.problem_line(ui, problems.len(), "in the patch", "");
        }
        ui.add_space(6.0);
        let hint = match sheet {
            PatchSheet::Inputs => "No inputs yet. Click \"Add input\" or paste an input list from a spreadsheet (Ch, Name, Source, Mic …).",
            PatchSheet::Outputs => "No outputs yet. Click \"Add output\": PA, wedges, IEMs, recording and broadcast feeds.",
            PatchSheet::Devices => "No devices yet. Click \"Add device\" or paste a list (Name, Kind, Location, Model, Inputs, Outputs).",
            PatchSheet::Lines => "No lines yet. Click \"Add line\" for a multicore or a network link between two devices.",
            PatchSheet::Pack => "Nothing to pack yet: the list is counted from the inputs, outputs and lines.",
        };
        self.table(ui, &grid, sheet.noun(), hint);
    }
}
