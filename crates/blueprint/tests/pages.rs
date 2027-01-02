//! Every page and dialog at the usual and at the smallest window size: nothing
//! cut off, no texts on each other. `BLUEPRINT_SHOTS=<folder>` saves pictures.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use blueprint::{App, Page};
use bp_core::mic_grid::MicSheet;
use bp_core::patch_grid::PatchSheet;
use bp_core::plans::PlanType;
use bp_core::sheet::Sheet;
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

type H = Harness<'static, App>;

fn config() -> &'static PathBuf {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let dir = tempfile::tempdir().unwrap().keep();
        std::env::set_var("BLUEPRINT_CONFIG_DIR", &dir);
        dir
    })
}

fn harness(size: [f32; 2]) -> H {
    config();
    let mut app = App::new(&egui::Context::default(), None);
    app.dialogs = false;
    app.untitled_recovery = None;
    app.start.location = tempfile::tempdir().unwrap().keep();
    let mut b = Harness::builder().with_size(egui::vec2(size[0], size[1]));
    if std::env::var_os("BLUEPRINT_SHOTS").is_some() {
        b = b.wgpu();
    }
    let mut h = b.build_ui_state(
        |ui, app: &mut App| {
            app.logic(ui.ctx());
            app.ui_root(ui);
        },
        app,
    );
    // The app's look, as its window has it.
    blueprint::theme::apply(&h.ctx);
    settle(&mut h);
    h
}

fn settle(h: &mut H) {
    for _ in 0..6 {
        h.step();
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn shot(h: &mut H, name: &str) {
    let Some(dir) = std::env::var_os("BLUEPRINT_SHOTS").map(PathBuf::from) else {
        return;
    };
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(img) = h.render() {
        let _ = img.save(dir.join(format!("{name}.png")));
    }
}

/// Text, place and whether it is a plain label, of everything on screen.
fn drawn(h: &H) -> Vec<(String, egui::Rect, bool)> {
    let mut out = Vec::new();
    for node in h.root().children_recursive() {
        let n = node.accesskit_node();
        let Some(b) = n.bounding_box() else { continue };
        let text = n.label().or_else(|| n.value()).unwrap_or_default();
        if text.is_empty() {
            continue;
        }
        let rect = egui::Rect::from_min_max(
            egui::pos2(b.x0 as f32, b.y0 as f32),
            egui::pos2(b.x1 as f32, b.y1 as f32),
        );
        out.push((text.to_string(), rect, format!("{:?}", n.role()) == "Label"));
    }
    out
}

fn check(h: &mut H, name: &str, table: bool, problems: &mut Vec<String>) {
    let window = h.ctx.content_rect();
    let items = drawn(h);
    assert!(items.len() > 3, "{name}: only {} texts", items.len());
    for p in blueprint::ui_kit::layout_problems(window, &items) {
        // Tables scroll sideways; a dialog lies on the page.
        let dialog = name.contains("dialog") && p.contains("lie on each other");
        if !dialog && !(table && p.contains("cut off at the side")) {
            problems.push(format!("{name}: {p}"));
        }
    }
    shot(h, name);
}

#[test]
fn every_page_and_dialog_fits() {
    let mut problems = Vec::new();
    for size in [[1280.0, 800.0], blueprint::MIN_SIZE] {
        let tag = |s: &str| format!("{}-{s}", size[0] as u32);
        let mut h = harness(size);
        check(&mut h, &tag("start"), false, &mut problems);
        h.get_by_label("New project").click();
        settle(&mut h);
        check(&mut h, &tag("start-new"), false, &mut problems);
        h.get_by_label("Cancel").click();
        settle(&mut h);

        h.state_mut().open_demo();
        settle(&mut h);
        let mut pages = vec![
            (Page::Production, "production".to_string(), false),
            (Page::Checks, "checks".into(), false),
            (Page::Print, "print".into(), false),
            (Page::Songs, "songs-empty".into(), true),
        ];
        for s in Sheet::ALL {
            pages.push((Page::Sheet(s), format!("sheet-{s:?}"), true));
        }
        for s in MicSheet::ALL {
            pages.push((Page::Mic(s), format!("mic-{s:?}"), true));
        }
        for (page, name, table) in pages {
            h.state_mut().page = page;
            settle(&mut h);
            check(&mut h, &tag(&name), table, &mut problems);
        }

        h.state_mut().open_demo_band();
        settle(&mut h);
        let mut pages = vec![
            (Page::Songs, "songs".to_string()),
            (Page::Checks, "band-checks".into()),
        ];
        for s in PatchSheet::ALL {
            pages.push((Page::Patch(s), format!("patch-{s:?}")));
        }
        let p = &h.state().doc.as_ref().unwrap().project;
        for s in &p.setlists {
            pages.push((Page::Setlist(s.id), format!("setlist-{}", s.name)));
        }
        for x in &p.plans {
            pages.push((Page::Plan(x.id), format!("plan-{}", x.name)));
        }
        for (page, name) in pages {
            h.state_mut().page = page;
            settle(&mut h);
            check(&mut h, &tag(&name), true, &mut problems);
        }
        // The desk file: as it opens, and with everything switched on.
        h.state_mut().page = Page::DeskFile;
        settle(&mut h);
        check(&mut h, &tag("desk-file"), true, &mut problems);
        let desk = h.state_mut().desk.setup.as_mut().unwrap();
        desk.parts.sources = true;
        desk.parts.phantom = true;
        settle(&mut h);
        check(&mut h, &tag("desk-file-all"), true, &mut problems);
        // Only the table may scroll sideways: the warnings are read in full.
        let right = h.ctx.content_rect().right() - 12.0;
        for text in ["Not tried on a real desk", "also go to MON", "48V goes ON"] {
            let r = h.get_by_label_contains(text).rect();
            assert!(r.right() <= right, "{text}: {r:?}, window to {right}");
        }
        // Every kind of plan, still empty.
        for t in PlanType::ALL {
            if let Some(id) = h.state_mut().new_plan(t) {
                h.state_mut().page = Page::Plan(id);
            }
            settle(&mut h);
            check(&mut h, &tag(&format!("empty-{t:?}")), true, &mut problems);
        }

        // Dialogs: unsaved changes, a file that cannot be read, a note.
        h.state_mut().doc.as_mut().unwrap().dirty = true;
        h.state_mut().close_project();
        settle(&mut h);
        assert!(h.state().modal_open());
        check(&mut h, &tag("dialog-unsaved"), true, &mut problems);
        h.get_by_label("Cancel").click();
        settle(&mut h);
        let bad = tempfile::tempdir().unwrap().keep().join("Bad.blueprint");
        std::fs::write(&bad, "{ not json").unwrap();
        h.state_mut().doc.as_mut().unwrap().dirty = false;
        h.state_mut().open_path(&bad);
        settle(&mut h);
        assert!(h.state().modal_open());
        check(&mut h, &tag("dialog-bad-file"), true, &mut problems);
        h.get_by_label("OK").click();
        settle(&mut h);
        h.state_mut().notify("Saved the test note.".into(), false);
        settle(&mut h);
        check(&mut h, &tag("toast"), true, &mut problems);
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// 1000 scenes, 120 transmitters, 1500 inputs, a setlist of 300 songs: a frame
/// may not hang. The limit is generous (debug build, busy machines); the times
/// are printed.
#[test]
fn a_huge_project_stays_quick() {
    use bp_core::grid::Grid;
    let mut p = bp_core::demo::musical();
    let scenes = p.scenes.clone();
    while p.scenes.len() < 1000 {
        let mut s = scenes[p.scenes.len() % scenes.len()].clone();
        s.id = p.alloc_id();
        p.scenes.push(s);
    }
    let tx = p.transmitters.clone();
    while p.transmitters.len() < 120 {
        let mut t = tx[p.transmitters.len() % tx.len()].clone();
        t.id = p.alloc_id();
        t.channel = (p.transmitters.len() + 1).to_string();
        p.transmitters.push(t);
    }
    let band = bp_core::demo::band();
    p.patch = band.patch;
    p.locations = band.locations;
    let inputs = p.patch.inputs.clone();
    while p.patch.inputs.len() < 1500 {
        let mut i = inputs[p.patch.inputs.len() % inputs.len()].clone();
        i.id = p.alloc_id();
        p.patch.inputs.push(i);
    }
    let set = p.add_setlist("Long");
    for i in 0..300 {
        let g = bp_core::setlist::SetlistGrid(set);
        let at = g.insert(&mut p, i);
        g.set(&mut p, at, 2, &format!("Song {i}")).unwrap();
    }
    let path = tempfile::tempdir().unwrap().keep().join("Huge.blueprint");
    bp_core::project::save(&p, &path).unwrap();
    let mut h = harness([1280.0, 800.0]);
    h.state_mut().open_path(&path);
    let mut slow = Vec::new();
    for page in [
        Page::Sheet(Sheet::Scenes),
        Page::Mic(MicSheet::Plot),
        Page::Mic(MicSheet::Performers),
        Page::Mic(MicSheet::Swaps),
        Page::Mic(MicSheet::Battery),
        Page::Patch(PatchSheet::Inputs),
        Page::Patch(PatchSheet::Pack),
        Page::Setlist(set),
        Page::Checks,
    ] {
        h.state_mut().page = page;
        let t = Instant::now();
        h.step();
        let first = t.elapsed();
        h.step();
        let t = Instant::now();
        for _ in 0..3 {
            h.step();
        }
        let frame = t.elapsed() / 3;
        println!("{page:?}: first {first:?}, then {frame:?} a frame");
        if frame > Duration::from_millis(1500) {
            slow.push(format!("{page:?}: {frame:?}"));
        }
    }
    assert!(slow.is_empty(), "{slow:?}");
}
