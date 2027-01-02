//! The Blueprint window: start page, navigation, the open project with undo,
//! saving, autosave and recovery. The pages live in `app_*.rs`.

use crate::settings::{self, Settings};
use crate::table::TableState;
use crate::theme;
use crate::ui_buttons::{button, Icon};
use crate::ui_kit::{self, c, sp, ts, Status};
use bp_core::document::Document;
use bp_core::grid::Grid;
use bp_core::mic::MicView;
use bp_core::mic_grid::{MicGrid, MicSheet};
use bp_core::model::Id;
use bp_core::model::Project;
use bp_core::patch_grid::{PatchGrid, PatchSheet};
use bp_core::plan_grid::PlanGrid;
use bp_core::project;
use bp_core::setlist::{SetlistGrid, SongGrid};
use bp_core::sheet::Sheet;
use egui::{Key, KeyboardShortcut, Modifiers, RichText, ViewportCommand};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Unsaved changes are written to the autosave file this often.
const AUTOSAVE_EVERY: Duration = Duration::from_secs(20);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Production,
    Sheet(Sheet),
    Mic(MicSheet),
    Checks,
    Print,
    Songs,
    Setlist(Id),
    Patch(bp_core::patch_grid::PatchSheet),
    /// Names, colours and the patch as a file for the desk.
    DeskFile,
    Plan(Id),
}

/// What to do once unsaved changes are dealt with.
#[derive(Clone, Debug, PartialEq)]
enum After {
    New,
    Demo,
    DemoBand,
    Open(Option<PathBuf>),
    Close,
    Quit,
}

/// Done at the end of the frame: the page has taken over what was typed into
/// its fields by then.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Later {
    Go(Page),
    Save,
    SaveAs,
    Undo,
    Redo,
    NewSetlist,
    NewPlan(bp_core::plans::PlanType),
    Quit,
}

enum Modal {
    /// An autosave newer than the file (or of an untitled project) exists.
    Recover {
        path: Option<PathBuf>,
        project: Box<Project>,
    },
    Unsaved(After),
    /// Throw the untitled project of last time away?
    DiscardRecovery,
    Message(String),
}

pub struct App {
    pub doc: Option<Document>,
    pub page: Page,
    pub tables: HashMap<String, TableState>,
    pub settings: Settings,
    /// File dialogs (off in tests).
    pub dialogs: bool,
    modal: Option<Modal>,
    toast: Option<(String, bool, Instant)>,
    last_autosave: Instant,
    allow_close: bool,
    window_title: String,
    /// An untitled project that was not saved last time.
    pub untitled_recovery: Option<Project>,
    /// The file it is kept in until it is dealt with.
    recovery_file: Option<PathBuf>,
    /// The untitled autosave on disk is the open project's.
    untitled_saved: bool,
    /// The state of the project last written as an autosave.
    autosaved: u64,
    later: Vec<Later>,
    /// The mic plan worked out for a document generation.
    pub(crate) mic_cache: Option<(u64, std::sync::Arc<MicView>)>,
    pub(crate) patch_cache: Option<(u64, std::sync::Arc<Vec<bp_core::patch::PatchProblem>>)>,
    /// Transmitter out and spare chosen in the spare panel.
    pub(crate) spare_pick: (Option<Id>, Option<Id>),
    pub print: crate::app_print::PrintState,
    pub desk: crate::app_desk::DeskState,
    /// The table shown for plans with two of them.
    pub(crate) plan_part: HashMap<Id, bp_core::plan_grid::Part>,
    pub stage: crate::app_stage::StageState,
    /// An import waiting for its columns (shown above its table).
    pub import: Option<crate::app_import::ImportState>,
    /// The new-project form of the start screen.
    pub start: crate::app_start::StartState,
}

impl App {
    pub fn new(ctx: &egui::Context, open: Option<PathBuf>) -> Self {
        theme::apply(ctx);
        settings::set_untitled_aside();
        let recovery = settings::set_aside()
            .into_iter()
            .find_map(|p| project::load(&p).ok().map(|x| (p, x)));
        let (recovery_file, untitled_recovery) = recovery.unzip();
        let mut app = App {
            doc: None,
            page: Page::Production,
            tables: HashMap::new(),
            settings: Settings::load(),
            dialogs: true,
            modal: None,
            toast: None,
            last_autosave: Instant::now(),
            allow_close: false,
            window_title: String::new(),
            untitled_recovery,
            recovery_file,
            untitled_saved: false,
            autosaved: 0,
            later: Vec::new(),
            mic_cache: None,
            patch_cache: None,
            spare_pick: (None, None),
            print: Default::default(),
            desk: Default::default(),
            plan_part: HashMap::new(),
            stage: Default::default(),
            import: None,
            start: Default::default(),
        };
        if let Some(p) = open {
            app.open_path(&p);
        }
        app
    }

    // ------------------------------------------------------------------
    // Project actions

    pub fn new_project(&mut self) {
        self.request(After::New);
    }

    /// The demo musical, as an untitled project.
    pub fn open_demo(&mut self) {
        self.request(After::Demo);
    }

    /// The demo band show (song library and two setlists), as an untitled project.
    pub fn open_demo_band(&mut self) {
        self.request(After::DemoBand);
    }

    /// Open a project file (asks first when there are unsaved changes).
    pub fn open(&mut self, path: Option<PathBuf>) {
        self.request(After::Open(path));
    }

    pub fn close_project(&mut self) {
        self.request(After::Close);
    }

    fn request(&mut self, after: After) {
        if self.doc.as_ref().is_some_and(|d| d.dirty) {
            self.modal = Some(Modal::Unsaved(after));
        } else {
            self.run(after);
        }
    }

    /// Go on: the changes are saved, or the person does not want them.
    fn run(&mut self, after: After) {
        match after {
            After::New => {
                // Back to the start screen with the form open.
                self.forget_current();
                self.open_new_form();
            }
            After::Demo => {
                self.set_doc(Document::new(bp_core::demo::musical()));
                self.page = Page::Mic(MicSheet::Plot);
            }
            After::DemoBand => {
                let p = bp_core::demo::band();
                let first = p.setlists.first().map(|s| s.id);
                self.set_doc(Document::new(p));
                self.page = first.map_or(Page::Songs, Page::Setlist);
            }
            After::Open(Some(path)) => self.open_path(&path),
            After::Open(None) => {
                if let Some(path) = self.pick_open() {
                    self.open_path(&path);
                }
            }
            After::Close => self.forget_current(),
            After::Quit => {
                self.forget_current();
                self.allow_close = true;
            }
        }
    }

    /// Close the open project; its autosave goes with it. Only once nothing
    /// can stop the step any more (a cancelled file dialog keeps the project
    /// and its changes).
    fn forget_current(&mut self) {
        if let Some(d) = self.doc.take() {
            if let (Some(p), true) = (&d.path, d.dirty) {
                let _ = std::fs::remove_file(project::autosave_path(p));
            }
            if d.path.is_none() {
                self.discard_untitled_autosave();
            }
        }
    }

    /// Work on a new project (not saved yet).
    pub(crate) fn start_new_document(&mut self, project: Project) {
        self.set_doc(Document::new(project));
        self.page = Page::Production;
    }

    fn set_doc(&mut self, doc: Document) {
        self.forget_current();
        self.start.form = false;
        self.start.error = None;
        self.import = None;
        self.doc = Some(doc);
        // Ids repeat from project to project: nothing kept per id may stay.
        self.tables.clear();
        self.plan_part.clear();
        self.stage = Default::default();
        self.spare_pick = (None, None);
        self.print.new_project();
        self.desk = Default::default();
        self.last_autosave = Instant::now();
    }

    /// Open `path` directly (no unsaved-changes question).
    pub fn open_path(&mut self, path: &Path) {
        match Document::open(path) {
            Ok(doc) => {
                self.settings.remember(path);
                self.set_doc(doc);
                self.page = Page::Production;
                if let Some(p) = project::recoverable(path) {
                    if self.doc.as_ref().is_some_and(|d| d.project != p) {
                        self.modal = Some(Modal::Recover {
                            path: Some(path.to_path_buf()),
                            project: Box::new(p),
                        });
                    }
                }
            }
            Err(e) => {
                let mut text = format!("Could not open the project.\n\n{e}");
                if let Some(b) = project::newest_backup(path) {
                    text.push_str(&format!(
                        "\n\nThe newest backup that can be opened is\n{}",
                        b.display()
                    ));
                }
                self.modal = Some(Modal::Message(text));
            }
        }
    }

    /// Continue the untitled project that was not saved.
    pub fn recover_untitled(&mut self) {
        if let Some(p) = self.untitled_recovery.take() {
            let mut doc = Document::new(p);
            doc.dirty = true;
            self.set_doc(doc);
            self.page = Page::Production;
            // It is this project's autosave now.
            if self.write_autosave().is_ok() {
                if let Some(f) = self.recovery_file.take() {
                    let _ = std::fs::remove_file(f);
                }
            }
        }
    }

    /// Save; asks for a file when the project has none yet. True when saved.
    pub fn save(&mut self) -> bool {
        let has_path = self.doc.as_ref().is_some_and(|d| d.path.is_some());
        if has_path {
            self.save_to(None)
        } else {
            self.save_as()
        }
    }

    pub fn save_as(&mut self) -> bool {
        match self.pick_save() {
            Some(p) => self.save_to(Some(&p)),
            None => false,
        }
    }

    /// Save to `path` (or the current file).
    pub fn save_to(&mut self, path: Option<&Path>) -> bool {
        let Some(doc) = self.doc.as_mut() else {
            return false;
        };
        let was_untitled = doc.path.is_none();
        match doc.save(path) {
            Ok(saved) => {
                self.settings.remember(&saved);
                if was_untitled {
                    self.discard_untitled_autosave();
                }
                self.notify(format!("Saved {}", saved.display()), false);
                true
            }
            Err(e) => {
                self.modal = Some(Modal::Message(format!("Could not save.\n\n{e}")));
                false
            }
        }
    }

    fn discard_untitled_autosave(&mut self) {
        if std::mem::take(&mut self.untitled_saved) {
            if let Some(p) = settings::untitled_autosave() {
                let _ = std::fs::remove_file(p);
            }
        }
    }

    fn autosave(&mut self) {
        let Some(doc) = self.doc.as_ref() else { return };
        if !doc.dirty
            || doc.generation == self.autosaved
            || self.last_autosave.elapsed() < AUTOSAVE_EVERY
        {
            return;
        }
        self.last_autosave = Instant::now();
        if let Err(e) = self.write_autosave() {
            self.notify(format!("Autosave failed: {e}"), true);
        }
    }

    fn write_autosave(&mut self) -> Result<(), project::FileError> {
        let Some(doc) = self.doc.as_ref() else {
            return Ok(());
        };
        match &doc.path {
            Some(p) => project::autosave(&doc.project, p)?,
            None => {
                if let Some(p) = settings::untitled_autosave() {
                    let text = project::to_string(&doc.project)?;
                    project::atomic_write(&p, text.as_bytes())?;
                    self.untitled_saved = true;
                }
            }
        }
        self.autosaved = doc.generation;
        Ok(())
    }

    /// The program ends. Unsaved changes that nobody was asked about (the
    /// system shuts down, Cmd+Q) are there again next time.
    pub fn on_exit(&mut self) {
        self.commit_edit(false);
        if self.doc.as_ref().is_some_and(|d| d.dirty) {
            let _ = self.write_autosave();
        }
    }

    /// Take over what is typed in the open table cell, before something else
    /// happens (a click elsewhere, saving, closing). `focus`: the keyboard
    /// stays with the table.
    pub(crate) fn commit_edit(&mut self, focus: bool) {
        if !self.tables.values().any(TableState::is_editing) {
            return;
        }
        match self.page {
            Page::Sheet(s) => self.commit_in(&s, focus),
            Page::Mic(sheet) => {
                let view = self.mic_view();
                self.commit_in(&MicGrid { sheet, view: &view }, focus);
            }
            Page::Patch(sheet) => {
                let problems = self.patch_problems();
                self.commit_in(
                    &PatchGrid {
                        sheet,
                        problems: &problems,
                    },
                    focus,
                );
            }
            Page::Songs => self.commit_in(&SongGrid, focus),
            Page::Setlist(id) => self.commit_in(&SetlistGrid(id), focus),
            Page::Plan(plan) => {
                if let Some(part) = self.part_of(plan) {
                    self.commit_in(&PlanGrid { plan, part }, focus);
                }
            }
            Page::Production | Page::Checks | Page::Print | Page::DeskFile => {}
        }
        // Whatever is left belongs to a table that is not shown.
        for t in self.tables.values_mut() {
            let _ = t.take_edit();
        }
    }

    fn commit_in(&mut self, grid: &dyn Grid, focus: bool) {
        let Some(t) = self.tables.get_mut(&grid.key()) else {
            return;
        };
        let action = t.take_edit();
        if focus {
            t.take_focus();
        }
        if let Some(a) = action {
            self.apply(grid, a);
        }
    }

    /// The part of a plan that is shown.
    pub(crate) fn part_of(&self, plan: Id) -> Option<bp_core::plan_grid::Part> {
        let kind = &self.doc.as_ref()?.project.plan(plan)?.kind;
        let parts = bp_core::plan_grid::Part::of(kind);
        self.plan_part
            .get(&plan)
            .copied()
            .filter(|p| parts.contains(p))
            .or(parts.first().copied())
    }

    pub fn undo(&mut self) {
        if let Some(d) = self.doc.as_mut() {
            d.undo();
        }
    }

    pub fn redo(&mut self) {
        if let Some(d) = self.doc.as_mut() {
            d.redo();
        }
    }

    pub fn notify(&mut self, text: String, error: bool) {
        self.toast = Some((text, error, Instant::now()));
    }

    fn pick_open(&self) -> Option<PathBuf> {
        if !self.dialogs {
            return None;
        }
        let mut d = rfd::FileDialog::new()
            .set_title("Open project")
            .add_filter("Blueprint project", &[project::EXTENSION]);
        if let Some(dir) = &self.settings.last_dir {
            d = d.set_directory(dir);
        }
        d.pick_file()
    }

    fn pick_save(&self) -> Option<PathBuf> {
        if !self.dialogs {
            return None;
        }
        let name = self
            .doc
            .as_ref()
            .map(|d| d.title())
            .unwrap_or_else(|| "Untitled".into());
        let mut d = rfd::FileDialog::new()
            .set_title("Save project")
            .add_filter("Blueprint project", &[project::EXTENSION])
            .set_file_name(format!("{name}.{}", project::EXTENSION));
        if let Some(dir) = &self.settings.last_dir {
            d = d.set_directory(dir);
        }
        d.save_file().map(|p| project::with_extension(&p))
    }

    // ------------------------------------------------------------------
    // Frame

    /// Everything that is not drawing: shortcuts, autosave, title, closing.
    pub fn logic(&mut self, ctx: &egui::Context) {
        let cmd = |key| KeyboardShortcut::new(Modifiers::COMMAND, key);
        let cmd_shift = |key| KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, key);
        let (save_as, save, open, new) = ctx.input_mut(|i| {
            (
                i.consume_shortcut(&cmd_shift(Key::S)),
                i.consume_shortcut(&cmd(Key::S)),
                i.consume_shortcut(&cmd(Key::O)),
                i.consume_shortcut(&cmd(Key::N)),
            )
        });
        if self.modal.is_none() {
            if save || save_as || open || new {
                self.commit_edit(true);
            }
            if (save || save_as) && self.doc.is_some() {
                leave_field(ctx);
                self.later
                    .push(if save_as { Later::SaveAs } else { Later::Save });
            }
            if open {
                self.open(None);
            }
            if new {
                self.new_project();
            }
            // Undo / redo, unless a text field handles them itself.
            if !ctx.text_edit_focused() {
                let (redo, undo) = ctx.input_mut(|i| {
                    (
                        i.consume_shortcut(&cmd_shift(Key::Z)) || i.consume_shortcut(&cmd(Key::Y)),
                        i.consume_shortcut(&cmd(Key::Z)),
                    )
                });
                if redo {
                    self.redo();
                } else if undo {
                    self.undo();
                }
            }
        }
        // Files dropped on the window or handed over by the system.
        let mut files = crate::open_files::take();
        files.extend(ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect::<Vec<_>>()
        }));
        if let Some(p) = files
            .into_iter()
            .find(|p| p.extension().and_then(|e| e.to_str()) == Some(project::EXTENSION))
        {
            if self.modal.is_none() {
                self.commit_edit(false);
                self.open(Some(p));
            }
        }
        self.autosave();

        let title = match &self.doc {
            Some(d) => format!(
                "{}{} - Blueprint",
                d.title(),
                if d.dirty { " *" } else { "" }
            ),
            None => "Blueprint".to_string(),
        };
        if title != self.window_title {
            ctx.send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.window_title = title;
        }

        // Closing the window with unsaved changes asks first.
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close {
            self.commit_edit(true);
            if leave_field(ctx) {
                // What is typed there counts too: ask once it is taken over.
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.later.push(Later::Quit);
            } else if self.doc.as_ref().is_some_and(|d| d.dirty) {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                if self.modal.is_none() {
                    self.modal = Some(Modal::Unsaved(After::Quit));
                }
            }
        }
        if self.allow_close {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        if self.doc.as_ref().is_some_and(|d| d.dirty) {
            ctx.request_repaint_after(AUTOSAVE_EVERY);
        }
    }

    pub fn ui_root(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        // A click or a drag outside the open cell ends the editing first, so
        // that what was clicked works on the table as it is shown.
        let elsewhere = ctx.input(|i| {
            let p = &i.pointer;
            (p.any_click() || p.is_decidedly_dragging())
                .then(|| p.press_origin().or(p.interact_pos()))
                .flatten()
        });
        if let Some(pos) = elsewhere {
            if self
                .tables
                .values()
                .any(|t| t.is_editing() && !t.edits_at(pos))
            {
                self.commit_edit(false);
            }
        }
        if self.doc.is_none() {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE.fill(theme::BG))
                .show(ui, |ui| self.start_page(ui));
        } else {
            egui::Panel::top("top_bar")
                .frame(
                    egui::Frame::NONE
                        .fill(theme::PANEL)
                        .inner_margin(egui::Margin::symmetric(12, 7)),
                )
                .show(ui, |ui| self.top_bar(ui));
            egui::Panel::left("nav")
                .resizable(false)
                .exact_size(210.0)
                .frame(
                    egui::Frame::NONE
                        .fill(theme::PANEL)
                        .inner_margin(egui::Margin::symmetric(8, 4)),
                )
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| self.nav(ui));
                });
            egui::CentralPanel::default()
                .frame(
                    egui::Frame::NONE
                        .fill(theme::BG)
                        .inner_margin(egui::Margin::symmetric(18, 14)),
                )
                .show(ui, |ui| match self.page {
                    Page::Production => self.production_page(ui),
                    Page::Sheet(s) => self.sheet_page(ui, s),
                    Page::Mic(s) => self.mic_page(ui, s),
                    Page::Checks => self.checks_page(ui),
                    Page::Print => self.print_page(ui),
                    Page::Songs => self.songs_page(ui),
                    Page::Setlist(id) => self.setlist_page(ui, id),
                    Page::Patch(s) => self.patch_page(ui, s),
                    Page::DeskFile => self.desk_page(ui),
                    Page::Plan(id) => self.plan_page(ui, id),
                });
        }
        for l in std::mem::take(&mut self.later) {
            match l {
                Later::Go(page) => self.page = page,
                Later::Save => {
                    self.save();
                }
                Later::SaveAs => {
                    self.save_as();
                }
                Later::Undo => self.undo(),
                Later::Redo => self.redo(),
                Later::NewSetlist => self.new_setlist(),
                Later::NewPlan(t) => {
                    self.new_plan(t);
                }
                Later::Quit => self.request(After::Quit),
            }
            ctx.request_repaint();
        }
        self.modals(&ctx);
        self.draw_toast(&ctx);
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        let (title, dirty, can_undo, can_redo) = match &self.doc {
            Some(d) => (d.title(), d.dirty, d.can_undo(), d.can_redo()),
            None => return,
        };
        let size = egui::vec2(ui.available_width(), crate::ui_buttons::H);
        ui.allocate_ui_with_layout(
            size,
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
                let save = button(Icon::Save, "Save");
                // The colour comes with the changes.
                let save = if dirty { save } else { save.quiet() };
                if ui.add(save).on_hover_text("Save (Cmd/Ctrl+S)").clicked() {
                    self.later.push(Later::Save);
                }
                ui.add_space(sp::S);
                if ui
                    .add_enabled(can_redo, button(Icon::Redo, "Redo").quiet())
                    .on_hover_text("Redo (Cmd/Ctrl+Shift+Z)")
                    .clicked()
                {
                    self.later.push(Later::Redo);
                }
                if ui
                    .add_enabled(can_undo, button(Icon::Undo, "Undo").quiet())
                    .on_hover_text("Undo (Cmd/Ctrl+Z)")
                    .clicked()
                {
                    self.later.push(Later::Undo);
                }
                ui.add_space(sp::S);
                let size = ui.available_size_before_wrap();
                ui.allocate_ui_with_layout(
                    size,
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        let (rect, _) =
                            ui.allocate_exact_size(egui::Vec2::splat(26.0), egui::Sense::hover());
                        crate::app_start::blueprint_mark(ui.painter(), rect);
                        ui.label(
                            RichText::new("Blueprint")
                                .color(theme::BRAND)
                                .size(ts::TITLE),
                        );
                        ui.add_space(sp::XS);
                        let file = ui.add(button(Icon::Folder, "File").quiet());
                        egui::Popup::menu(&file).show(|ui| self.file_menu(ui));
                        ui.add_space(sp::XS);
                        ui.scope(|ui| {
                            ui.set_max_width((ui.available_width() - 90.0).max(60.0));
                            ui.add(egui::Label::new(ui_kit::strong(title)).truncate());
                        });
                        if dirty {
                            ui_kit::status(ui, Status::Warn, "unsaved", ts::META);
                        }
                    },
                );
            },
        );
    }

    /// The File menu: like the other suite apps.
    fn file_menu(&mut self, ui: &mut egui::Ui) {
        ui.set_min_width(220.0);
        if ui.button("Start screen").clicked() {
            ui.close();
            self.close_project();
        }
        ui.separator();
        if ui
            .add(egui::Button::new("New project…").shortcut_text("Cmd/Ctrl+N"))
            .clicked()
        {
            ui.close();
            self.new_project();
        }
        if ui
            .add(egui::Button::new("Open…").shortcut_text("Cmd/Ctrl+O"))
            .clicked()
        {
            ui.close();
            self.open(None);
        }
        let recent = self.settings.recent.clone();
        ui.add_enabled_ui(!recent.is_empty(), |ui| {
            ui.menu_button("Open recent", |ui| {
                for p in &recent {
                    let name = p
                        .file_stem()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_default();
                    let there = p.is_file();
                    let r = ui
                        .add_enabled(there, egui::Button::new(name))
                        .on_hover_text(p.display().to_string());
                    if r.clicked() {
                        ui.close();
                        self.open(Some(p.clone()));
                    }
                }
                ui.separator();
                if ui.button("Clear list").clicked() {
                    ui.close();
                    self.settings.recent.clear();
                    self.settings.save();
                }
            });
        });
        ui.separator();
        if ui
            .add(egui::Button::new("Save").shortcut_text("Cmd/Ctrl+S"))
            .clicked()
        {
            ui.close();
            self.later.push(Later::Save);
        }
        if ui
            .add(egui::Button::new("Save as…").shortcut_text("Shift+Cmd/Ctrl+S"))
            .clicked()
        {
            ui.close();
            self.later.push(Later::SaveAs);
        }
        ui.separator();
        if ui.button("Close project").clicked() {
            ui.close();
            self.close_project();
        }
    }

    fn nav(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing.y = 2.0;
        let problems = self.mic_view().problems.len() + self.patch_problems().len();
        let Some(doc) = self.doc.as_ref() else { return };
        let p = &doc.project;
        let page = self.page;
        let mut later = None;
        let mut item = |ui: &mut egui::Ui, to: Page, icon: Icon, label: &str, n: Option<usize>| {
            if theme::nav_row(ui, Some(icon), label, n, page == to, None).clicked() {
                later = Some(Later::Go(to));
            }
        };
        ui.add_space(sp::XS);
        item(ui, Page::Production, Icon::File, "Production", None);
        // The checks in view at any window height, in amber when there is something.
        let (icon, label, color) = match problems {
            0 => (Icon::Check, "Checks: all fine".to_string(), None),
            n => (
                Icon::Warning,
                format!("Checks: {n} problem{}", if n == 1 { "" } else { "s" }),
                Some(theme::WARN),
            ),
        };
        if theme::nav_row(ui, Some(icon), &label, None, page == Page::Checks, color).clicked() {
            later = Some(Later::Go(Page::Checks));
        }
        let mut item = |ui: &mut egui::Ui, to: Page, icon: Icon, label: &str, n: Option<usize>| {
            if theme::nav_row(ui, Some(icon), label, n, page == to, None).clicked() {
                later = Some(Later::Go(to));
            }
        };
        item(ui, Page::Print, Icon::Print, "Print / PDF", None);

        theme::group(ui, "Master data");
        for s in Sheet::ALL {
            item(ui, Page::Sheet(s), sheet_icon(s), s.title(), Some(s.len(p)));
        }
        theme::group(ui, "Mic plan");
        for s in MicSheet::ALL {
            item(ui, Page::Mic(s), mic_icon(s), s.title(), None);
        }
        theme::group(ui, "Patch");
        for s in PatchSheet::ALL {
            item(ui, Page::Patch(s), patch_icon(s), s.title(), None);
        }
        item(ui, Page::DeskFile, Icon::Save, "Desk file", None);
        theme::group(ui, "Setlists");
        item(
            ui,
            Page::Songs,
            Icon::Music,
            "Song library",
            Some(p.songs.len()),
        );
        for s in &p.setlists {
            let name = match s.name.trim() {
                "" => "Untitled setlist",
                n => n,
            };
            item(ui, Page::Setlist(s.id), Icon::List, name, None);
        }
        let add = ui.add(button(Icon::Plus, "New setlist").quiet().small());
        theme::group(ui, "More plans");
        for x in &p.plans {
            let t = x.kind.plan_type();
            let name = match x.name.trim() {
                "" => t.label(),
                n => n,
            };
            item(ui, Page::Plan(x.id), plan_icon(t), name, None);
        }
        if add.clicked() {
            later = Some(Later::NewSetlist);
        }
        let r = ui.add(button(Icon::Plus, "New plan").quiet().small());
        egui::Popup::menu(&r).show(|ui| {
            for t in bp_core::plans::PlanType::ALL {
                if ui.button(t.label()).on_hover_text(t.hint()).clicked() {
                    later = Some(Later::NewPlan(t));
                    ui.close();
                }
            }
        });
        ui.add_space(sp::S);
        self.later.extend(later);
    }

    fn modals(&mut self, ctx: &egui::Context) {
        let Some(modal) = self.modal.take() else {
            return;
        };
        let mut keep = true;
        let mut then: Option<After> = None;
        let frame = egui::Frame::popup(&ctx.global_style()).inner_margin(egui::Margin::same(18));
        let dialog = egui::Modal::new(egui::Id::unique("app_modal")).frame(frame);
        dialog.show(ctx, |ui| {
            ui.set_width(440.0);
            match &modal {
                Modal::Unsaved(after) => {
                    dialog_title(ui, Icon::Save, "Unsaved changes");
                    let name = self.doc.as_ref().map(|d| d.title()).unwrap_or_default();
                    ui.label(format!("Save the changes to \"{name}\" first?"));
                    dialog_buttons(ui, |ui| {
                        if ui.add(button(Icon::Save, "Save").primary()).clicked() {
                            keep = false;
                            if self.save() {
                                then = Some(after.clone());
                            }
                        }
                        if ui.add(button(Icon::Close, "Cancel").quiet()).clicked() {
                            keep = false;
                        }
                        if ui.add(button(Icon::Trash, "Don't save").danger()).clicked() {
                            keep = false;
                            then = Some(after.clone());
                        }
                    });
                }
                Modal::Recover { path, project } => {
                    dialog_title(ui, Icon::Refresh, "Recover unsaved changes?");
                    ui.label(match path {
                        Some(p) => format!(
                            "Blueprint was not closed properly. There are newer, unsaved changes to {}.",
                            p.display()
                        ),
                        None => "There are unsaved changes from last time.".into(),
                    });
                    dialog_buttons(ui, |ui| {
                        if ui.add(button(Icon::Refresh, "Recover").primary()).clicked() {
                            keep = false;
                            if let Some(d) = self.doc.as_mut() {
                                let p = (**project).clone();
                                d.edit("recover", |x| *x = p);
                            }
                        }
                        if ui
                            .add(button(Icon::File, "Keep the saved file").quiet())
                            .clicked()
                        {
                            keep = false;
                            if let Some(p) = path {
                                let _ = std::fs::remove_file(project::autosave_path(p));
                            }
                        }
                    });
                }
                Modal::DiscardRecovery => {
                    dialog_title(ui, Icon::Trash, "Discard the unsaved project?");
                    ui.label("The untitled project from last time is deleted. This cannot be undone.");
                    dialog_buttons(ui, |ui| {
                        if ui.add(button(Icon::Trash, "Discard").danger()).clicked() {
                            keep = false;
                            self.untitled_recovery = None;
                            if let Some(f) = self.recovery_file.take() {
                                let _ = std::fs::remove_file(f);
                            }
                        }
                        if ui.add(button(Icon::Close, "Cancel").quiet()).clicked() {
                            keep = false;
                        }
                    });
                }
                Modal::Message(text) => {
                    egui::ScrollArea::vertical()
                        .max_height((ctx.content_rect().height() - 160.0).max(120.0))
                        .show(ui, |ui| ui.label(text));
                    dialog_buttons(ui, |ui| {
                        if ui.add(button(Icon::Check, "OK").primary()).clicked() {
                            keep = false;
                        }
                    });
                }
            }
        });
        if keep && self.modal.is_none() {
            self.modal = Some(modal);
        }
        if let Some(after) = then {
            self.run(after);
        }
    }

    /// Ask before the untitled project of last time is thrown away.
    pub(crate) fn ask_discard_recovery(&mut self) {
        self.modal = Some(Modal::DiscardRecovery);
    }

    fn draw_toast(&mut self, ctx: &egui::Context) {
        let Some((text, error, since)) = &self.toast else {
            return;
        };
        let ttl = if *error { 8.0 } else { 3.0 };
        if since.elapsed().as_secs_f32() > ttl {
            self.toast = None;
            return;
        }
        let (text, error) = (text.clone(), *error);
        egui::Area::new(egui::Id::unique("toast"))
            .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -18.0])
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(if error {
                        crate::ui_kit::c::dim(theme::ERROR)
                    } else {
                        theme::CARD
                    })
                    .stroke(egui::Stroke::new(
                        1.0,
                        if error { theme::ERROR } else { theme::LINE },
                    ))
                    .corner_radius(crate::ui_kit::r::M)
                    .inner_margin(egui::Margin::symmetric(16, 8))
                    .show(ui, |ui| {
                        ui.set_max_width(640.0);
                        ui.horizontal(|ui| {
                            let (r, _) = ui
                                .allocate_exact_size(egui::Vec2::splat(14.0), egui::Sense::hover());
                            let (icon, color) = if error {
                                (Icon::Warning, theme::ERROR)
                            } else {
                                (Icon::Check, theme::ACCENT)
                            };
                            crate::ui_buttons::paint(ui.painter(), r, icon, color);
                            ui.add(egui::Label::new(ui_kit::strong(text)).wrap());
                        });
                    });
            });
        ctx.request_repaint_after(Duration::from_millis(250));
    }

    /// Show a message the person has to close.
    pub(crate) fn message(&mut self, text: String) {
        self.modal = Some(Modal::Message(text));
    }

    /// The text of the message shown, if any (tests).
    pub fn message_text(&self) -> Option<&str> {
        match &self.modal {
            Some(Modal::Message(t)) => Some(t),
            _ => None,
        }
    }

    /// Whether a modal dialog is open (tests).
    pub fn modal_open(&self) -> bool {
        self.modal.is_some()
    }
}

/// The text field that has the keys gives them up, if it is one that is read
/// when it is left. True when there was one.
fn leave_field(ctx: &egui::Context) -> bool {
    let open = crate::app_setlist::parsed_field_open(ctx);
    if open {
        ctx.memory_mut(|m| m.stop_text_input());
        ctx.request_repaint();
    }
    open
}

fn dialog_title(ui: &mut egui::Ui, icon: Icon, text: &str) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(egui::Vec2::splat(20.0), egui::Sense::hover());
        crate::ui_buttons::paint(ui.painter(), r.shrink(1.5), icon, theme::ACCENT);
        ui.label(RichText::new(text).size(ts::TITLE).color(c::TEXT_STRONG));
    });
    ui.add_space(sp::XS);
}

fn dialog_buttons(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(sp::M);
    ui.horizontal(add);
}

/// The symbols of the pages: the same thing has the same symbol everywhere.
pub(crate) fn sheet_icon(s: Sheet) -> Icon {
    match s {
        Sheet::Cast => Icon::User,
        Sheet::Roles => Icon::Text,
        Sheet::Scenes => Icon::Video,
        Sheet::Transmitters => Icon::Pulse,
        Sheet::Capsules => Icon::Record,
        Sheet::Locations => Icon::Flag,
    }
}

pub(crate) fn mic_icon(s: MicSheet) -> Icon {
    match s {
        MicSheet::Plot => Icon::Grid,
        MicSheet::Tracks => Icon::Pulse,
        MicSheet::Performers => Icon::User,
        MicSheet::Swaps => Icon::Refresh,
        MicSheet::Variants => Icon::Duplicate,
        MicSheet::Dca => Icon::Settings,
        MicSheet::Battery => Icon::Power,
        MicSheet::Frequencies => Icon::Sound,
    }
}

pub(crate) fn patch_icon(s: PatchSheet) -> Icon {
    match s {
        PatchSheet::Inputs => Icon::Import,
        PatchSheet::Outputs => Icon::Export,
        PatchSheet::Devices => Icon::Screen,
        PatchSheet::Lines => Icon::Link,
        PatchSheet::Pack => Icon::List,
    }
}

pub(crate) fn plan_icon(t: bp_core::plans::PlanType) -> Icon {
    use bp_core::plans::PlanType;
    match t {
        PlanType::StagePlot => Icon::Shape,
        PlanType::RunOfShow => Icon::Clock,
        PlanType::Contacts => Icon::User,
        PlanType::Packlist => Icon::Check,
        PlanType::Intercom => Icon::Network,
        PlanType::Table => Icon::Table,
    }
}
