//! An untitled project that was not saved survives until it is dealt with.
//! One test in a program of its own: it needs the settings folder to itself.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use blueprint::App;
use bp_core::model::Project;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

fn start() -> Harness<'static, App> {
    let mut app = App::new(&egui::Context::default(), None);
    app.dialogs = false;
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

fn settle(h: &mut Harness<'static, App>) {
    for _ in 0..6 {
        h.step();
    }
}

fn waiting(h: &Harness<'static, App>) -> Option<String> {
    let p = h.state().untitled_recovery.as_ref()?;
    Some(p.meta.production.clone())
}

#[test]
fn an_untitled_project_is_not_lost() {
    let dir = tempfile::tempdir().unwrap();
    std::env::set_var("BLUEPRINT_CONFIG_DIR", dir.path());
    let mut lost = Project::default();
    lost.meta.production = "Lost show".into();
    std::fs::write(
        dir.path().join("untitled.blueprint.autosave"),
        bp_core::project::to_string(&lost).unwrap(),
    )
    .unwrap();

    // Looking at a demo first does not throw it away …
    let mut h = start();
    assert_eq!(waiting(&h).as_deref(), Some("Lost show"));
    h.state_mut().open_demo_band();
    settle(&mut h);
    h.state_mut().close_project();
    settle(&mut h);
    assert!(h.state().doc.is_none());
    drop(h);
    let mut h = start();
    assert_eq!(waiting(&h).as_deref(), Some("Lost show"));

    // … nor does another untitled project that is not saved either.
    h.state_mut().open_demo();
    settle(&mut h);
    let edit = |h: &mut Harness<'static, App>, name: &str| {
        h.state_mut()
            .doc
            .as_mut()
            .unwrap()
            .edit("t", |p| p.meta.production = name.into());
    };
    edit(&mut h, "Second");
    h.state_mut().on_exit();
    drop(h);
    let mut h = start();
    assert_eq!(waiting(&h).as_deref(), Some("Second"));
    // Thrown away on purpose: the first one is there again.
    h.get_by_label("Discard…").click();
    settle(&mut h);
    h.get_by_label("Discard").click();
    settle(&mut h);
    assert_eq!(waiting(&h), None);
    drop(h);
    let mut h = start();
    assert_eq!(waiting(&h).as_deref(), Some("Lost show"));

    // Recovered and saved: nothing is left over.
    h.get_by_label("Recover").click();
    settle(&mut h);
    let d = h.state().doc.as_ref().unwrap();
    assert!(d.dirty && d.project.meta.production == "Lost show");
    let file = dir.path().join("Saved.blueprint");
    assert!(h.state_mut().save_to(Some(&file)));
    drop(h);
    let h = start();
    assert_eq!(waiting(&h), None);
    let left: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .filter_map(|e| e.unwrap().file_name().into_string().ok())
        .filter(|n| n.contains("untitled"))
        .collect();
    assert!(left.is_empty(), "{left:?}");
}
