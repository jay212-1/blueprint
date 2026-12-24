//! Prints with very long texts and very many rows: nothing may run off the
//! page. `BLUEPRINT_SHOTS=<folder>` writes the pages as PNG.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use bp_core::model::Project;
use bp_core::plans::{PlanKind, PlanType};
use bp_print::{options_for, print, Doc, Options, Printed, Theme};

const LONG: &str = "Donaudampfschifffahrtsgesellschaftskapitaen with a rather long description of everything that has to be known about it before the doors open";

fn out(name: &str, printed: &Printed) {
    let Some(dir) = std::env::var_os("BLUEPRINT_SHOTS").map(std::path::PathBuf::from) else {
        return;
    };
    let _ = std::fs::create_dir_all(&dir);
    for i in 0..printed.pages().min(3) {
        std::fs::write(
            dir.join(format!("long-{name}-{i}.png")),
            printed.png(i, 1.4).unwrap(),
        )
        .unwrap();
    }
}

/// The lowest row of a page with ink on it, as a share of the page height,
/// leaving out the foot (the bottom 1.6 cm); and the ink at the right edge.
fn ink(printed: &Printed, page: usize) -> (f32, f32) {
    let (w, h, px) = printed.render(page, 1.0).unwrap();
    let dark = |x: u32, y: u32| {
        let i = ((y * w + x) * 4) as usize;
        px[i] < 200 || px[i + 1] < 200 || px[i + 2] < 200
    };
    let (mut low, mut right) = (0, 0);
    for y in 0..h {
        for x in 0..w {
            if dark(x, y) {
                right = right.max(x);
                if (y as f32) < h as f32 - 46.0 {
                    low = low.max(y);
                }
            }
        }
    }
    (low as f32 / h as f32, right as f32 / w as f32)
}

/// Ink at the very bottom, below the foot line.
fn runs_off(printed: &Printed, page: usize) -> bool {
    let (w, h, px) = printed.render(page, 1.0).unwrap();
    let from = ((h - 8) * w * 4) as usize;
    px[from..].chunks(4).any(|p| p[0] < 200)
}

fn long_project() -> Project {
    let mut p = bp_core::demo::musical();
    let band = bp_core::demo::band();
    p.patch = band.patch;
    p.locations = band.locations;
    p.cast.extend(band.cast);
    p.meta.production = LONG.into();
    p.meta.venue = LONG.into();
    p.meta.company = LONG.into();
    p.meta.dates = LONG.into();
    for x in &mut p.cast {
        x.notes = LONG.into();
        x.name = format!("{} {LONG}", x.name);
    }
    for r in &mut p.roles {
        r.name = format!("{} {LONG}", r.name);
    }
    for s in &mut p.scenes {
        s.title = LONG.into();
    }
    for i in &mut p.patch.inputs {
        i.name = LONG.into();
        i.notes = LONG.into();
        i.mic = LONG.into();
    }
    for o in &mut p.patch.outputs {
        o.name = LONG.into();
        o.target = LONG.into();
        o.mix_notes = LONG.into();
        o.notes = LONG.into();
    }
    p
}

#[test]
fn long_texts_stay_on_the_page() {
    let p = long_project();
    for doc in Doc::MIC.into_iter().chain(Doc::PATCH) {
        let printed = print(&p, doc, &Options::for_doc(doc)).unwrap();
        out(&format!("{doc:?}"), &printed);
        for i in 0..printed.pages().min(6) {
            let (_, right) = ink(&printed, i);
            assert!(right < 0.985, "{doc:?} page {}: ink up to {right}", i + 1);
        }
    }
}

#[test]
fn long_notes_go_on_on_the_next_page() {
    let mut p = Project::default();
    for t in PlanType::ALL {
        let id = p.add_plan(t);
        if let Some(x) = p.plan_mut(id) {
            x.notes = (1..=150)
                .map(|i| format!("Line {i}"))
                .collect::<Vec<_>>()
                .join("\n");
        }
        let doc = Doc::Plan(id);
        let printed = print(&p, doc, &options_for(&p, doc)).unwrap();
        out(&format!("notes-{t:?}"), &printed);
        // 150 lines do not fit on two A4 pages at this size.
        assert!(
            printed.pages() >= 2,
            "{t:?}: the end of the notes is cut off"
        );
        for i in 0..printed.pages() {
            let (low, _) = ink(&printed, i);
            assert!(low < 0.96, "{t:?}: text runs into the foot");
            assert!(!runs_off(&printed, i), "{t:?}: page {} is cut off", i + 1);
        }
    }
}

#[test]
fn a_big_production_prints() {
    let mut p = bp_core::demo::musical();
    let scenes = p.scenes.clone();
    for k in 0..12 {
        for s in &scenes {
            let mut s = s.clone();
            s.id = p.alloc_id();
            s.number = format!("{k}.{}", s.number);
            p.scenes.push(s);
        }
    }
    let t = std::time::Instant::now();
    let printed = print(&p, Doc::MicPlot, &Options::for_doc(Doc::MicPlot)).unwrap();
    println!(
        "{} scenes, {} pages in {:?}",
        p.scenes.len(),
        printed.pages(),
        t.elapsed()
    );
    assert!(printed.pages() > 4);
    let set = p.add_setlist("Long");
    for i in 0..120 {
        use bp_core::grid::Grid;
        let g = bp_core::setlist::SetlistGrid(set);
        let at = g.insert(&mut p, i);
        g.set(&mut p, at, 2, &format!("Song {i} {LONG}")).unwrap();
    }
    for theme in [Theme::Stage, Theme::Technical, Theme::Elegant] {
        let o = Options {
            theme,
            ..Options::for_doc(Doc::Setlist(set))
        };
        let printed = print(&p, Doc::Setlist(set), &o).unwrap();
        out(&format!("setlist-{theme:?}"), &printed);
        assert!(printed.pages() > 1);
        assert!(printed.warnings.iter().any(|w| w.contains("does not fit")));
    }
}

#[test]
fn a_stage_with_a_long_front_label() {
    let mut p = Project::default();
    let id = p.add_plan(PlanType::StagePlot);
    if let Some(PlanKind::StagePlot(s)) = p.plan_mut(id).map(|x| &mut x.kind) {
        s.front = LONG.into();
        s.width = 60.0;
        s.depth = 4.0;
    }
    let doc = Doc::Plan(id);
    let printed = print(&p, doc, &options_for(&p, doc)).unwrap();
    out("stage-front", &printed);
    assert!(ink(&printed, 0).1 < 0.985);
}

#[test]
fn a_card_with_long_notes_grows_instead_of_running_over_the_next_one() {
    let mut p = bp_core::demo::musical();
    let doc = Doc::MicCards;
    let before = print(&p, doc, &Options::for_doc(doc)).unwrap().pages();
    for x in &mut p.cast {
        x.notes = (1..=30)
            .map(|i| format!("Line {i}"))
            .collect::<Vec<_>>()
            .join("\n");
    }
    let printed = print(&p, doc, &Options::for_doc(doc)).unwrap();
    out("cards-notes", &printed);
    assert!(printed.pages() > before, "the cards did not grow");
}
