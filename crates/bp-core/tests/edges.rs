//! Edges found in the big check of 1.2.0: each test failed before its fix.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use bp_core::document::Document;
use bp_core::grid::{paste, Grid};
use bp_core::import::{decode, parse_text, read_bytes};
use bp_core::mic::MicView;
use bp_core::mic_grid::{MicGrid, MicSheet};
use bp_core::model::{Project, Role, Scene, Transmitter};
use bp_core::patch::{Feed, Input};
use bp_core::patch_grid::{PatchGrid, PatchSheet};
use bp_core::plans::{add_cast, refresh_packlist, PlanKind, PlanType};
use bp_core::project;
use bp_core::setlist::{timing, SetlistGrid};
use bp_core::time::{format_clock, parse_duration};

fn rows(text: &str) -> Vec<Vec<String>> {
    parse_text(text)
}

// ---------------------------------------------------------------------------
// Import

#[test]
fn semicolon_files_with_many_commas_keep_their_columns() {
    // Decimal commas and commas in the text outnumber the semicolons.
    let r = rows("Name;MHz\nAnna, Berta, Cleo;606,125\nTom, Uwe, Vera;610,3\n");
    assert_eq!(r[1], ["Anna, Berta, Cleo", "606,125"]);
    // The same the other way round, with the commas in quotes.
    let r = rows("Name,Notes\nAnna,\"a; b; c; d\"\nTom,\"e; f; g; h\"\n");
    assert_eq!(r[1], ["Anna", "a; b; c; d"]);
}

#[test]
fn the_separator_line_of_excel_and_bars_are_understood() {
    let r = rows("sep=;\nName;Notes\nAnna;x, y, z\n");
    assert_eq!(r, [vec!["Name", "Notes"], vec!["Anna", "x, y, z"]]);
    let r = rows("Name|Short\nAnna|AN\n");
    assert_eq!(r[1], ["Anna", "AN"]);
}

#[test]
fn one_column_of_text_stays_one_column() {
    let r = rows("Opener\nHello, goodbye\nThird\nFourth\n");
    assert_eq!(r[1], ["Hello, goodbye"]);
}

#[test]
fn utf16_without_a_byte_order_mark() {
    let le: Vec<u8> = "Name;Größe\n"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    let be: Vec<u8> = "Name;Größe\n"
        .encode_utf16()
        .flat_map(u16::to_be_bytes)
        .collect();
    assert_eq!(decode(&le), "Name;Größe\n");
    assert_eq!(decode(&be), "Name;Größe\n");
}

/// A spreadsheet (flat pieces of an ODS) with one row of cells.
fn ods(cells: &str) -> Vec<u8> {
    let content = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0"><office:body><office:spreadsheet><table:table table:name="Songs"><table:table-row>{cells}</table:table-row></table:table></office:spreadsheet></office:body></office:document-content>"#
    );
    zip(&[
        ("mimetype", "application/vnd.oasis.opendocument.spreadsheet"),
        (
            "META-INF/manifest.xml",
            r#"<?xml version="1.0"?><manifest:manifest xmlns:manifest="urn:oasis:names:tc:opendocument:xmlns:manifest:1.0"/>"#,
        ),
        ("content.xml", &content),
    ])
}

/// A stored (uncompressed) zip archive.
fn zip(files: &[(&str, &str)]) -> Vec<u8> {
    let crc = |data: &[u8]| {
        let mut c = !0u32;
        for b in data {
            c ^= u32::from(*b);
            for _ in 0..8 {
                c = if c & 1 == 1 {
                    (c >> 1) ^ 0xedb8_8320
                } else {
                    c >> 1
                };
            }
        }
        !c
    };
    let mut out = Vec::new();
    let mut dir = Vec::new();
    for (name, text) in files {
        let at = out.len() as u32;
        let (n, d) = (name.as_bytes(), text.as_bytes());
        let mut head = Vec::new();
        for v in [20u16, 0, 0, 0, 0x21] {
            head.extend(v.to_le_bytes());
        }
        for v in [crc(d), d.len() as u32, d.len() as u32] {
            head.extend(v.to_le_bytes());
        }
        head.extend((n.len() as u16).to_le_bytes());
        head.extend(0u16.to_le_bytes());
        out.extend(b"PK\x03\x04");
        out.extend(&head);
        out.extend(n);
        out.extend(d);
        dir.extend(b"PK\x01\x02");
        dir.extend(20u16.to_le_bytes());
        dir.extend(&head);
        dir.extend([0u8; 10]);
        dir.extend(at.to_le_bytes());
        dir.extend(n);
    }
    let (start, n) = (out.len() as u32, files.len() as u16);
    out.extend(&dir);
    out.extend(b"PK\x05\x06");
    out.extend([0u8; 4]);
    out.extend(n.to_le_bytes());
    out.extend(n.to_le_bytes());
    out.extend((dir.len() as u32).to_le_bytes());
    out.extend(start.to_le_bytes());
    out.extend([0u8; 2]);
    out
}

#[test]
fn lengths_from_a_spreadsheet_keep_their_seconds() {
    let cell = |v: &str, shown: &str| {
        format!(
            r#"<table:table-cell office:value-type="time" office:time-value="{v}"><text:p>{shown}</text:p></table:table-cell>"#
        )
    };
    let cells = [cell("PT00H04M05S", "04:05"), cell("PT01H02M03S", "1:02:03")].concat();
    let t = read_bytes("songs.ods", &ods(&cells)).unwrap();
    let got: Vec<Option<f64>> = t[0].rows[0].iter().map(|c| parse_duration(c)).collect();
    assert_eq!(got, [Some(245.0), Some(3723.0)], "{:?}", t[0].rows);
}

// ---------------------------------------------------------------------------
// Project files

#[test]
fn a_file_with_repeated_or_missing_ids_gets_its_own_ones() {
    // Two people with the same id (a hand-merged file): both must stay
    // apart, the first keeps the references.
    let p = project::parse(
        r#"{"cast":[{"id":3,"name":"Ben"},{"id":3,"name":"Cleo"},{"name":"Dana"}],
            "roles":[{"id":4,"name":"Mara"},{"id":4,"name":"Tom"}]}"#,
    )
    .unwrap();
    let mut ids: Vec<u64> = p.cast.iter().map(|x| x.id).collect();
    ids.extend(p.roles.iter().map(|x| x.id));
    let mut unique = ids.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), ids.len(), "{ids:?}");
    assert_eq!((p.cast[0].id, p.roles[0].id), (3, 4));
    assert!(!ids.contains(&0) && ids.iter().all(|i| *i < p.next_id));
}

#[test]
fn the_highest_id_does_not_overflow() {
    let text = format!(r#"{{"cast":[{{"id":{},"name":"Ben"}}]}}"#, u64::MAX);
    let mut p = project::parse(&text).unwrap();
    let (a, b) = (p.alloc_id(), p.alloc_id());
    assert!(a != b && a != p.cast[0].id && b != p.cast[0].id);
}

#[test]
fn a_byte_order_mark_does_not_stop_a_project() {
    let p = project::parse("\u{feff}{\"cast\":[{\"id\":7,\"name\":\"Ben\"}]}").unwrap();
    assert_eq!(p.cast[0].name, "Ben");
}

#[test]
fn a_damaged_stage_is_brought_back_to_usable_sizes() {
    fn put(v: &mut serde_json::Value, size: f64, grid: f64) {
        match v {
            serde_json::Value::Object(o) => {
                if o.contains_key("depth") && o.contains_key("grid") {
                    o.insert("width".into(), size.into());
                    o.insert("depth".into(), size.into());
                    o.insert("grid".into(), grid.into());
                }
                o.values_mut().for_each(|x| put(x, size, grid));
            }
            serde_json::Value::Array(a) => a.iter_mut().for_each(|x| put(x, size, grid)),
            _ => {}
        }
    }
    let mut base = Project::default();
    base.add_plan(PlanType::StagePlot);
    let text = project::to_string(&base).unwrap();
    for (size, grid) in [(1e300, 1e-300), (0.0, 0.0), (-5.0, -1.0)] {
        let mut v: serde_json::Value = serde_json::from_str(&text).unwrap();
        put(&mut v, size, grid);
        let p = project::parse(&v.to_string()).unwrap();
        let PlanKind::StagePlot(s) = &p.plans[0].kind else {
            panic!("no stage");
        };
        assert!(s.width > 0.0 && s.width <= 500.0, "{}", s.width);
        assert!(s.depth > 0.0 && s.depth <= 500.0, "{}", s.depth);
        assert!(s.grid >= 0.05 && s.grid <= 500.0, "{}", s.grid);
    }
}

#[test]
fn backups_of_a_project_with_a_similar_name_stay() {
    let dir = tempfile::tempdir().unwrap();
    let backups = dir.path().join("backups");
    std::fs::create_dir_all(&backups).unwrap();
    // "Show.v2" has its own backups in the same folder.
    let other = backups.join("Show.1000000000.v2.1000000001.blueprint");
    let other2 = backups.join("Show.1.v2.1700000000.blueprint");
    std::fs::write(&other, "{}").unwrap();
    std::fs::write(&other2, "{}").unwrap();
    let path = dir.path().join("Show.blueprint");
    let p = Project::default();
    for _ in 0..project::MAX_BACKUPS + 6 {
        project::save(&p, &path).unwrap();
    }
    assert!(
        other.exists() && other2.exists(),
        "another project's backup"
    );
    let mine = std::fs::read_dir(&backups).unwrap().count() - 2;
    assert_eq!(mine, project::MAX_BACKUPS);
}

#[test]
fn the_oldest_backups_go_first() {
    let dir = tempfile::tempdir().unwrap();
    let backups = dir.path().join("backups");
    std::fs::create_dir_all(&backups).unwrap();
    // Saved many times within one second: -10 is newer than -9.
    for n in 0..project::MAX_BACKUPS {
        let name = match n {
            0 => "Show.1700000000.blueprint".to_string(),
            n => format!("Show.1700000000-{n}.blueprint"),
        };
        std::fs::write(backups.join(name), n.to_string()).unwrap();
    }
    let path = dir.path().join("Show.blueprint");
    project::save(&Project::default(), &path).unwrap();
    project::save(&Project::default(), &path).unwrap();
    assert!(!backups.join("Show.1700000000.blueprint").exists());
    assert!(backups.join("Show.1700000000-1.blueprint").exists());
    assert!(backups.join("Show.1700000000-10.blueprint").exists());
}

// ---------------------------------------------------------------------------
// Mic plan

/// Two scenes, two roles on their own transmitters.
fn mic_project() -> Project {
    let mut p = Project::default();
    for (n, ch) in [("Mara", "1"), ("Tom", "2")] {
        let id = p.alloc_id();
        p.roles.push(Role {
            id,
            name: n.into(),
            ..Role::default()
        });
        let tx = p.alloc_id();
        p.transmitters.push(Transmitter {
            id: tx,
            channel: ch.into(),
            ..Transmitter::default()
        });
        p.mic.track_mut(id).tx = Some(tx);
    }
    for n in ["1", "2"] {
        let id = p.alloc_id();
        p.scenes.push(Scene {
            id,
            number: n.into(),
            roles: p.roles.iter().map(|r| r.id).collect(),
            ..Scene::default()
        });
    }
    p
}

#[test]
fn pasting_two_roles_swapped_keeps_both() {
    let mut p = mic_project();
    let view = MicView::build(&p);
    let g = MicGrid {
        sheet: MicSheet::Plot,
        view: &view,
    };
    let (_, errors) = paste(&g, &mut p, 0, 2, "Tom\tMara");
    assert!(errors.is_empty(), "{errors:?}");
    let (scene, mara, tom) = (p.scenes[0].id, p.roles[0].id, p.roles[1].id);
    let (t1, t2) = (p.transmitters[0].id, p.transmitters[1].id);
    assert_eq!(p.mic.tx_in(scene, mara), Some(t2), "Mara lost the mic");
    assert_eq!(p.mic.tx_in(scene, tom), Some(t1));
}

#[test]
fn editing_a_cell_with_a_second_pack_leaves_the_first_alone() {
    let mut p = mic_project();
    // Mara wears transmitter 1 and, as a second pack, transmitter 3.
    let tx = p.alloc_id();
    p.transmitters.push(Transmitter {
        id: tx,
        channel: "3".into(),
        ..Transmitter::default()
    });
    let mara = p.roles[0].id;
    p.mic.track_mut(mara).tx_b = Some(tx);
    let view = MicView::build(&p);
    let g = MicGrid {
        sheet: MicSheet::Plot,
        view: &view,
    };
    let col = 2 + view.column_of(tx).unwrap();
    let shown = g.text(&p, 0, col);
    assert!(shown.contains("(B)"), "{shown}");
    let before = p.clone();
    g.set(&mut p, 0, col, &shown).unwrap();
    assert_eq!(p, before, "nothing was changed in the cell");
}

// ---------------------------------------------------------------------------
// Setlists, patch, plans, numbers

#[test]
fn a_break_turned_into_a_song_takes_the_songs_length() {
    let mut p = Project::default();
    let id = p.add_setlist("Set");
    let g = SetlistGrid(id);
    paste(&g, &mut p, 0, 1, "Break\tEncore call\t\t\t15:00");
    g.set(&mut p, 0, 1, "Song").unwrap();
    g.set(&mut p, 0, 5, "3:30").unwrap();
    assert_eq!(g.text(&p, 0, 5), "3:30");
}

#[test]
fn huge_lengths_do_not_break_the_clock() {
    assert_eq!(parse_duration("1e300"), None);
    assert!(!format_clock(f64::MAX).is_empty());
    let mut p = Project::default();
    let id = p.add_setlist("Set");
    paste(&SetlistGrid(id), &mut p, 0, 1, "Song\tLong");
    p.songs[0].duration = Some(1e300);
    if let Some(s) = p.setlist_mut(id) {
        s.start = Some(72_000.0);
    }
    let s = p.setlist(id).unwrap();
    let t = timing(&p, s);
    assert!(!t.summary().is_empty());
}

#[test]
fn the_highest_channel_numbers_do_not_overflow() {
    let mut p = Project::default();
    let id = p.alloc_id();
    p.patch.inputs.push(Input {
        id,
        no: u32::MAX,
        port: Some(u32::MAX),
        feeds: vec![Feed {
            device: 99,
            channel: u32::MAX,
        }],
        ..Input::default()
    });
    let g = PatchGrid {
        sheet: PatchSheet::Inputs,
        problems: &[],
    };
    g.insert(&mut p, 1);
    assert_eq!(p.patch.inputs.len(), 2);
}

#[test]
fn counting_again_without_changes_is_no_change() {
    let mut p = bp_core::demo::musical();
    let pack = p.add_plan(PlanType::Packlist);
    let list = p.add_plan(PlanType::Contacts);
    refresh_packlist(&mut p, pack);
    add_cast(&mut p, list);
    let mut d = Document::new(p);
    d.edit("count", |p| refresh_packlist(p, pack));
    d.edit("cast", |p| add_cast(p, list));
    assert!(!d.dirty && !d.can_undo(), "an undo step that does nothing");
}

#[test]
fn a_new_plan_gets_a_name_of_its_own() {
    let mut p = Project::default();
    let first = p.add_plan(PlanType::Contacts);
    p.add_plan(PlanType::Contacts);
    p.plans.retain(|x| x.id != first);
    p.add_plan(PlanType::Contacts);
    assert_ne!(p.plans[0].name, p.plans[1].name);
}
