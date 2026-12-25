//! What happens to a text that is still being typed, and other edges of the
//! table editor and the project actions (the big check of 1.2.0). Each test
//! failed before its fix.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use blueprint::{App, Page};
use bp_core::model::{Person, Project, Transmitter};
use bp_core::patch_grid::PatchSheet;
use bp_core::sheet::Sheet;
use egui::accesskit::Role;
use egui::{Event, Key, Modifiers};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;

fn config() -> &'static PathBuf {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let dir = tempfile::tempdir().unwrap().keep();
        std::env::set_var("BLUEPRINT_CONFIG_DIR", &dir);
        dir
    })
}

type H = Harness<'static, App>;

fn harness() -> H {
    config();
    let mut app = App::new(&egui::Context::default(), None);
    app.dialogs = false;
    app.untitled_recovery = None;
    app.start.location = tempfile::tempdir().unwrap().keep();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_ui_state(
            |ui, app: &mut App| {
                app.logic(ui.ctx());
                app.ui_root(ui);
            },
            app,
        );
    settle(&mut h);
    h
}

fn settle(h: &mut H) {
    for _ in 0..6 {
        h.step();
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn key(h: &mut H, key: Key, modifiers: Modifiers) {
    h.key_press_modifiers(modifiers, key);
    settle(h);
}

fn type_text(h: &mut H, text: &str) {
    h.input_mut().events.push(Event::Text(text.into()));
    settle(h);
}

fn project(h: &H) -> &Project {
    &h.state().doc.as_ref().unwrap().project
}

/// The project saved in a folder of its own, opened, at `page`.
fn open(p: &Project, page: Page) -> (H, PathBuf) {
    let path = tempfile::tempdir().unwrap().keep().join("Show.blueprint");
    bp_core::project::save(p, &path).unwrap();
    let mut h = harness();
    h.state_mut().open_path(&path);
    h.state_mut().page = page;
    settle(&mut h);
    (h, path)
}

fn cast(names: &[&str]) -> Project {
    let mut p = Project::default();
    p.meta.production = "Edges".into();
    for n in names {
        let id = p.alloc_id();
        p.cast.push(Person {
            id,
            name: (*n).into(),
            ..Person::default()
        });
    }
    p
}

fn names(p: &Project) -> Vec<&str> {
    p.cast.iter().map(|x| x.name.as_str()).collect()
}

/// Put the cursor of a table on a cell, with the keyboard.
fn cursor(h: &mut H, table: &str, row: usize, col: usize) {
    let t = h.state_mut().tables.entry(table.into()).or_default();
    t.select(&[row]);
    t.cursor = (row, col);
    settle(h);
}

const CAST: Page = Page::Sheet(Sheet::Cast);

fn cast_key() -> String {
    use bp_core::grid::Grid;
    Sheet::Cast.key()
}

/// Click the first button whose name starts with `name` (the side panel).
fn click_nav(h: &mut H, name: &str) {
    h.get_all_by_label_contains(name)
        .next()
        .expect("a button in the side panel")
        .click();
    settle(h);
}

#[test]
fn going_to_another_page_keeps_the_text_being_typed() {
    let (mut h, _) = open(&cast(&["Anna", "Ben"]), CAST);
    cursor(&mut h, &cast_key(), 1, 0);
    type_text(&mut h, "Cleo");
    click_nav(&mut h, "Scenes");
    assert_eq!(h.state().page, Page::Sheet(Sheet::Scenes));
    assert_eq!(names(project(&h)), ["Anna", "Cleo"]);
}

#[test]
fn deleting_the_row_being_edited_does_not_touch_the_next_one() {
    let (mut h, _) = open(&cast(&["Anna", "Ben", "Cleo"]), CAST);
    cursor(&mut h, &cast_key(), 1, 0);
    type_text(&mut h, "XXX");
    h.get_by_label("Delete").click();
    settle(&mut h);
    assert_eq!(names(project(&h)), ["Anna", "Cleo"]);
}

#[test]
fn saving_takes_the_text_being_typed_along() {
    let (mut h, path) = open(&cast(&["Anna"]), CAST);
    cursor(&mut h, &cast_key(), 0, 0);
    type_text(&mut h, "Berta");
    key(&mut h, Key::S, Modifiers::COMMAND);
    assert_eq!(names(&bp_core::project::load(&path).unwrap()), ["Berta"]);
    assert!(!h.state().doc.as_ref().unwrap().dirty);
    // The keyboard is still in the table.
    type_text(&mut h, "Carla");
    h.get_by_label("Save").click();
    settle(&mut h);
    assert_eq!(names(&bp_core::project::load(&path).unwrap()), ["Carla"]);
}

#[test]
fn closing_the_window_while_typing_asks() {
    let (mut h, path) = open(&cast(&["Anna"]), CAST);
    cursor(&mut h, &cast_key(), 0, 0);
    type_text(&mut h, "Berta");
    h.input_mut()
        .viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .events
        .push(egui::ViewportEvent::Close);
    settle(&mut h);
    assert!(h.state().modal_open(), "the text would be lost silently");
    // Two buttons say "Save": the one of the dialog is drawn last.
    h.get_all_by_label("Save").last().unwrap().click();
    settle(&mut h);
    assert_eq!(names(&bp_core::project::load(&path).unwrap()), ["Berta"]);
}

#[test]
fn a_cell_left_as_it_was_does_not_change_the_project() {
    let mut p = Project::default();
    let id = p.alloc_id();
    p.transmitters.push(Transmitter {
        id,
        channel: "1".into(),
        frequency: Some(606.123_456),
        ..Transmitter::default()
    });
    let sheet = Sheet::Transmitters;
    let (mut h, _) = open(&p, Page::Sheet(sheet));
    use bp_core::grid::{ColKind, Grid};
    let col = Grid::columns(&sheet, &p)
        .iter()
        .position(|c| c.kind == ColKind::Number)
        .unwrap();
    cursor(&mut h, &sheet.key(), 0, col);
    key(&mut h, Key::Enter, Modifiers::NONE);
    assert!(h.state().tables[&sheet.key()].is_editing());
    key(&mut h, Key::Enter, Modifiers::NONE);
    assert_eq!(project(&h).transmitters[0].frequency, Some(606.123_456));
    assert!(!h.state().doc.as_ref().unwrap().dirty);
}

#[test]
fn a_new_row_starts_where_one_types() {
    let mut p = Project::default();
    let set = p.add_setlist("Set");
    let (mut h, _) = open(&p, Page::Setlist(set));
    h.get_by_label("Add entry").click();
    settle(&mut h);
    type_text(&mut h, "Opener");
    key(&mut h, Key::Enter, Modifiers::NONE);
    assert_eq!(
        project(&h).songs.first().map(|s| s.title.as_str()),
        Some("Opener"),
        "the title, not the worked out number"
    );
    h.state_mut().page = Page::Patch(PatchSheet::Inputs);
    settle(&mut h);
    h.get_by_label("Add input").click();
    settle(&mut h);
    type_text(&mut h, "Kick");
    key(&mut h, Key::Enter, Modifiers::NONE);
    assert_eq!(project(&h).patch.inputs[0].name, "Kick");
    assert_eq!(project(&h).patch.inputs[0].no, 1);
}

#[test]
fn fast_typing_in_one_frame_loses_nothing() {
    let (mut h, _) = open(&cast(&["", ""]), CAST);
    cursor(&mut h, &cast_key(), 0, 0);
    let enter = |pressed| Event::Key {
        key: Key::Enter,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    for t in ["A", "n", "n", "a"] {
        h.input_mut().events.push(Event::Text(t.into()));
    }
    h.input_mut().events.extend([enter(true), enter(false)]);
    for t in ["B", "e", "n"] {
        h.input_mut().events.push(Event::Text(t.into()));
    }
    settle(&mut h);
    key(&mut h, Key::Enter, Modifiers::NONE);
    assert_eq!(names(project(&h)), ["Anna", "Ben"]);
}

#[test]
fn typing_scrolls_back_to_the_cell() {
    let many: Vec<String> = (0..300).map(|i| format!("Person {i}")).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    let (mut h, _) = open(&cast(&many), CAST);
    cursor(&mut h, &cast_key(), 2, 0);
    // Scroll far away with the wheel, the cursor stays at row 3.
    let over = egui::pos2(700.0, 500.0);
    h.input_mut().events.push(Event::PointerMoved(over));
    h.step();
    for _ in 0..20 {
        h.input_mut().events.push(Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -300.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: Modifiers::NONE,
        });
        h.step();
    }
    settle(&mut h);
    type_text(&mut h, "Zoe");
    type_text(&mut h, " Z");
    key(&mut h, Key::Enter, Modifiers::NONE);
    assert_eq!(project(&h).cast[2].name, "Zoe Z");
}

#[test]
fn a_dialog_keeps_the_keys_from_the_table() {
    let (mut h, _) = open(&cast(&["Anna", "Ben"]), CAST);
    cursor(&mut h, &cast_key(), 0, 0);
    type_text(&mut h, "Berta");
    key(&mut h, Key::Enter, Modifiers::NONE);
    h.state_mut().close_project();
    settle(&mut h);
    assert!(h.state().modal_open());
    type_text(&mut h, "X");
    key(&mut h, Key::Backspace, Modifiers::COMMAND);
    h.get_by_label("Cancel").click();
    settle(&mut h);
    assert_eq!(names(project(&h)), ["Berta", "Ben"]);
}

#[test]
fn a_cancelled_file_dialog_keeps_the_changes() {
    let (mut h, path) = open(&cast(&["Anna"]), CAST);
    let edit = |h: &mut H| {
        h.state_mut()
            .doc
            .as_mut()
            .unwrap()
            .edit("t", |p| p.cast[0].name = "Changed".into());
        settle(h);
    };
    edit(&mut h);
    // No file is chosen (dialogs are off in tests).
    h.state_mut().open(None);
    settle(&mut h);
    h.get_by_label("Don't save").click();
    settle(&mut h);
    let d = h.state().doc.as_ref().unwrap();
    assert_eq!(d.project.cast[0].name, "Changed");
    assert!(d.dirty, "would be lost without a question");
    // A file that cannot be read: the project stays too.
    let bad = path.with_file_name("bad.blueprint");
    std::fs::write(&bad, "{ not a project").unwrap();
    h.state_mut().open(Some(bad));
    settle(&mut h);
    h.get_by_label("Don't save").click();
    settle(&mut h);
    assert!(h.state().message_text().is_some());
    assert!(h.state().doc.as_ref().unwrap().dirty);
}

#[test]
fn a_damaged_file_names_its_backup() {
    let (h, path) = open(&cast(&["Anna"]), CAST);
    drop(h);
    bp_core::project::save(&cast(&["Ben"]), &path).unwrap();
    std::fs::write(&path, "{\"cast\": [{\"id\":").unwrap();
    let mut h = harness();
    h.state_mut().open_path(&path);
    settle(&mut h);
    let text = h.state().message_text().unwrap_or_default().to_string();
    assert!(text.contains("backups"), "{text}");
}

#[test]
fn leaving_a_time_field_through_the_side_panel_keeps_it() {
    let mut p = Project::default();
    let set = p.add_setlist("Set");
    let (mut h, path) = open(&p, Page::Setlist(set));
    let start = |h: &H| project(h).setlists[0].start;
    // Name, band, venue, date, then the start.
    let focus = |h: &mut H| {
        h.get_all_by_role(Role::TextInput)
            .nth(4)
            .expect("the start field")
            .focus();
        settle(h);
    };
    focus(&mut h);
    type_text(&mut h, "19:30");
    click_nav(&mut h, "Scenes");
    assert_eq!(h.state().page, Page::Sheet(Sheet::Scenes));
    assert_eq!(start(&h), Some(19.5 * 3600.0));
    // And saving with the keyboard while it is open.
    h.state_mut()
        .doc
        .as_mut()
        .unwrap()
        .edit("t", |p| p.setlists[0].start = None);
    h.state_mut().page = Page::Setlist(set);
    settle(&mut h);
    focus(&mut h);
    type_text(&mut h, "20:15");
    key(&mut h, Key::S, Modifiers::COMMAND);
    assert_eq!(start(&h), Some(20.25 * 3600.0));
    let saved = bp_core::project::load(&path).unwrap();
    assert_eq!(saved.setlists[0].start, Some(20.25 * 3600.0));
}

#[test]
fn enter_on_cancel_does_not_make_a_project() {
    let mut h = harness();
    h.get_by_label("New project").click();
    settle(&mut h);
    h.get_by_label("Production").focus();
    settle(&mut h);
    type_text(&mut h, "Not wanted");
    h.get_by_label("Cancel").focus();
    settle(&mut h);
    key(&mut h, Key::Enter, Modifiers::NONE);
    assert!(h.state().doc.is_none(), "Cancel had the keyboard");
    let made = std::fs::read_dir(&h.state().start.location)
        .unwrap()
        .count();
    assert_eq!(made, 0);
}

#[test]
fn print_choices_do_not_move_to_another_project() {
    use bp_print::{Doc, Theme};
    let mut h = harness();
    h.state_mut().open_demo_band();
    settle(&mut h);
    let set = project(&h).setlists[0].id;
    let p = project(&h).clone();
    let mut o = h.state().print.options(&p, Doc::Setlist(set));
    o.theme = Theme::Elegant;
    h.state_mut().print.opts.insert(Doc::Setlist(set), o);
    h.state_mut().print.pack = Some(vec![Doc::Setlist(set)]);
    // Another project with the same ids.
    h.state_mut().open_demo_band();
    settle(&mut h);
    let o = h.state().print.options(&p, Doc::Setlist(set));
    assert_eq!(o.theme, Theme::Stage);
    assert!(h.state().print.pack.is_none());
}

#[test]
fn arrows_do_not_lose_an_item_far_off_the_stage() {
    use bp_core::plans::{PlanKind, PlanType};
    let mut p = Project::default();
    let plan = p.add_plan(PlanType::StagePlot);
    let (mut h, _) = open(&p, Page::Plan(plan));
    h.get_by_label("Chair").click();
    settle(&mut h);
    let (origin, scale) = h.state().stage.view.unwrap();
    let item = |h: &H| {
        let PlanKind::StagePlot(s) = &project(h).plans[0].kind else {
            panic!()
        };
        (s.items[0].x, s.width)
    };
    let x = item(&h).0 as f32;
    let y = {
        let PlanKind::StagePlot(s) = &project(&h).plans[0].kind else {
            panic!()
        };
        s.items[0].y as f32
    };
    let at = origin + egui::vec2(x, y) * scale;
    for pressed in [true, false] {
        h.input_mut().events.push(Event::PointerMoved(at));
        h.input_mut().events.push(Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        h.step();
    }
    settle(&mut h);
    for _ in 0..40 {
        h.key_press_modifiers(Modifiers::SHIFT, Key::ArrowRight);
        h.step();
    }
    settle(&mut h);
    let (x, width) = item(&h);
    assert!(x > width / 2.0, "the arrows move it: {x}");
    assert!(x <= width + 1.0, "{x} on a stage of {width} m");
}

fn shot(h: &mut Harness<'static, App>, name: &str) {
    let Some(dir) = std::env::var_os("BLUEPRINT_SHOTS").map(PathBuf::from) else {
        return;
    };
    let _ = std::fs::create_dir_all(&dir);
    match h.render() {
        Ok(img) => {
            let _ = img.save(dir.join(format!("{name}.png")));
        }
        Err(e) => eprintln!("no picture of {name}: {e}"),
    }
}

fn shown(h: &H) -> Vec<usize> {
    h.state().tables[&cast_key()].arrange.order().to_vec()
}

#[test]
fn a_sorted_table_is_edited_in_its_place() {
    let (mut h, _) = open(&cast(&["Cleo", "Anna", "Ben"]), CAST);
    h.get_by_label("Sort by Name").click();
    settle(&mut h);
    assert_eq!(shown(&h), [1, 2, 0]);
    shot(&mut h, "sorted");
    // Down from Anna is Ben, although Ben is two rows further in the plan.
    cursor(&mut h, &cast_key(), 1, 0);
    key(&mut h, Key::ArrowDown, Modifiers::NONE);
    assert_eq!(h.state().tables[&cast_key()].cursor, (2, 0));
    // A new name does not make the row jump away.
    h.input_mut().events.push(egui::Event::Text("Zoe".into()));
    settle(&mut h);
    key(&mut h, Key::Enter, Modifiers::NONE);
    assert_eq!(names(project(&h)), ["Cleo", "Anna", "Zoe"]);
    assert_eq!(shown(&h), [1, 2, 0]);
    assert_eq!(h.state().tables[&cast_key()].cursor, (0, 0));
    // Pasted rows go into the rows as they are shown.
    cursor(&mut h, &cast_key(), 2, 0);
    h.input_mut()
        .events
        .push(egui::Event::Paste("x\ty\nv\tw".into()));
    settle(&mut h);
    assert_eq!(names(project(&h)), ["v", "Anna", "x"]);
    // Turned round, kept, undone.
    h.get_by_label("Sort by Name").click();
    settle(&mut h);
    assert_eq!(shown(&h), [2, 0, 1]);
    h.get_by_label("Keep this order").click();
    settle(&mut h);
    assert_eq!(names(project(&h)), ["x", "v", "Anna"]);
    assert_eq!(shown(&h), [0, 1, 2]);
    h.get_by_label("Undo").click();
    settle(&mut h);
    assert_eq!(names(project(&h)), ["v", "Anna", "x"]);
}

#[test]
fn what_the_filter_hides_is_left_alone() {
    let (mut h, _) = open(&cast(&["Anna", "Ben", "Hanna", "Cleo"]), CAST);
    cursor(&mut h, &cast_key(), 1, 0);
    key(&mut h, Key::A, Modifiers::COMMAND);
    key(&mut h, Key::F, Modifiers::COMMAND);
    h.input_mut().events.push(egui::Event::Text("ann".into()));
    settle(&mut h);
    assert_eq!(shown(&h), [0, 2]);
    shot(&mut h, "filtered");
    // Everything was selected; now only what is shown is.
    key(&mut h, Key::Enter, Modifiers::NONE);
    settle(&mut h);
    key(&mut h, Key::Backspace, Modifiers::COMMAND);
    assert_eq!(names(project(&h)), ["Ben", "Cleo"]);
    assert!(shown(&h).is_empty());
    h.get_by_label("No row contains that text.");
    h.get_by_label("Show as planned").click();
    settle(&mut h);
    assert_eq!(shown(&h), [0, 1]);
}

#[test]
fn cut_empties_the_rows_and_they_come_back_whole() {
    let mut p = cast(&["Anna", "Ben", "Cleo"]);
    p.cast[0].short = "AN".into();
    let (mut h, _) = open(&p, CAST);
    cursor(&mut h, &cast_key(), 0, 1);
    h.input_mut().events.push(egui::Event::Cut);
    settle(&mut h);
    assert_eq!(names(project(&h)), ["", "Ben", "Cleo"]);
    assert_eq!(project(&h).cast[0].short, "");
    // The cursor is on "Short"; the row still goes in from its first column.
    cursor(&mut h, &cast_key(), 2, 1);
    h.input_mut()
        .events
        .push(egui::Event::Paste("Anna\tAN\t\t\t\t".into()));
    settle(&mut h);
    assert_eq!(names(project(&h)), ["", "Ben", "Anna"]);
    assert_eq!(project(&h).cast[2].short, "AN");
}
