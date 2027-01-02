#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use super::*;
use crate::model::{Scene, Transmitter};
use crate::patch::{Device, Feed, Input, Link, Output};

const NOW: &str = "2027-01-02 18:30:00";

/// A stagebox on AES50 A, a multicore, one desk, three inputs, two outputs.
fn small() -> (Project, Id) {
    let mut p = Project::default();
    p.meta.production = "Bühne 7".into();
    let dev = |p: &mut Project, name: &str, kind, model: &str| {
        let id = p.alloc_id();
        p.patch.devices.push(Device {
            id,
            name: name.into(),
            kind,
            model: model.into(),
            inputs: 32,
            outputs: 16,
            ..Device::default()
        });
        id
    };
    let sb = dev(&mut p, "SB1", DeviceKind::Stagebox, "S16");
    let drums = dev(&mut p, "Drums", DeviceKind::Stagebox, "16/0");
    let foh = dev(&mut p, "FOH", DeviceKind::Console, "Behringer X32");
    let link = |p: &mut Project, name: &str, kind, from| {
        let id = p.alloc_id();
        p.patch.links.push(Link {
            id,
            name: name.into(),
            kind,
            from: Some(from),
            to: Some(foh),
            channels: 48,
            ..Link::default()
        });
        id
    };
    let aes = link(&mut p, "AES50 A", LinkKind::Aes50, sb);
    let mc = link(&mut p, "MC1", LinkKind::Multicore, drums);
    let input = |p: &mut Project, name: &str, ch, stagebox, link, port, phantom, color: &str| {
        let id = p.alloc_id();
        p.patch.inputs.push(Input {
            id,
            no: ch,
            name: name.into(),
            stagebox: Some(stagebox),
            port: Some(port),
            link: Some(link),
            link_ch: Some(port),
            phantom,
            feeds: vec![Feed {
                device: foh,
                channel: ch,
            }],
            color: color.into(),
            ..Input::default()
        });
    };
    input(&mut p, "Kick", 1, drums, mc, 1, false, "red");
    input(&mut p, "Overhead links", 2, drums, mc, 2, true, "orange");
    input(&mut p, "Vox \"Jörg\"", 9, sb, aes, 3, false, "");
    for (name, bus) in [("Wedge Ida", "Mix 1"), ("Subs", "Matrix 2")] {
        let id = p.alloc_id();
        p.patch.outputs.push(Output {
            id,
            name: name.into(),
            desk: Some(foh),
            bus: bus.into(),
            color: "blue".into(),
            ..Output::default()
        });
    }
    (p, foh)
}

fn all(mut s: Setup) -> Setup {
    s.parts.sources = true;
    s.parts.phantom = true;
    s
}

#[test]
fn x32_names_and_colours_only() {
    let (p, foh) = small();
    let s = Setup::new(&p, foh);
    assert_eq!(s.ty, DeskType::X32);
    assert_eq!(s.parts, Parts::default());
    let f = build(&p, &s, NOW);
    // Channels 1, 2, 9 = 259; bus 1 = bit 16; matrix 2 = bit 1.
    assert_eq!(
        f.content.as_deref(),
        Some(
            "#4.0# \"Buehne 7\" 2 259 65536 2 1\n\
             /ch/01/config/name \"Kick\"\n\
             /ch/01/config/color RD\n\
             /ch/02/config/name \"OH links\"\n\
             /ch/02/config/color YEi\n\
             /ch/09/config/name \"Vox 'Joerg'\"\n\
             /bus/01/config/name \"Wedge Ida\"\n\
             /bus/01/config/color BL\n\
             /mtx/02/config/name \"Subs\"\n\
             /mtx/02/config/color BL\n"
        )
    );
    assert!(f.effects.is_empty(), "{:?}", f.effects);
    assert!(f.rows.iter().all(|r| r.source.is_empty() && !r.phantom));
}

#[test]
fn x32_with_sources_and_phantom() {
    let (p, foh) = small();
    let mut s = all(Setup::new(&p, foh));
    s.parts.outputs = false;
    let f = build(&p, &s, NOW);
    // Filters: preamp 1, config 2, routing 2^23.
    assert_eq!(
        f.content.as_deref(),
        Some(
            "#4.0# \"Buehne 7\" 8388611 259 0 0 1\n\
             /config/routing/IN/1-8 AN1-8\n\
             /config/routing/IN/9-16 A1-8\n\
             /headamp/001/phantom ON\n\
             /ch/01/config/name \"Kick\"\n\
             /ch/01/config/color RD\n\
             /ch/01/config/source 1\n\
             /ch/02/config/name \"OH links\"\n\
             /ch/02/config/color YEi\n\
             /ch/02/config/source 2\n\
             /ch/09/config/name \"Vox 'Joerg'\"\n\
             /ch/09/config/source 11\n"
        )
    );
    assert_eq!(f.rows[2].source, "AES50 A 3");
    assert!(f.rows[1].phantom && !f.rows[0].phantom);
    assert!(f
        .effects
        .iter()
        .any(|e| e.contains("48V goes ON at: Local 2 (Ch 2 Overhead links)")));
}

#[test]
fn wing_writes_only_these_values() {
    let (p, foh) = small();
    let mut s = all(Setup::new(&p, foh));
    s.ty = DeskType::Wing;
    let f = build(&p, &s, NOW);
    let v: serde_json::Value = serde_json::from_str(f.content.as_deref().unwrap()).unwrap();
    assert_eq!(
        v,
        serde_json::json!({
            "type": "snippet.8",
            "creator_fw": "VERSION_FULL",
            "creator_sn": "NO_SERIAL",
            "creator_model": "WING-EDIT",
            "creator_version": env!("CARGO_PKG_VERSION"),
            "creator_name": "Blueprint",
            "created": NOW,
            "active_show": "",
            "active_scene": "",
            "num_pars": 16,
            "ae_data": {
                "io": {"in": {"LCL": {"2": {"vph": true}}}},
                "ch": {
                    "1": {"in": {"conn": {"grp": "LCL", "in": 1}}, "clink": false, "col": 9, "name": "Kick"},
                    "2": {"in": {"conn": {"grp": "LCL", "in": 2}}, "clink": false, "col": 8, "name": "Overhead links"},
                    "9": {"in": {"conn": {"grp": "A", "in": 3}}, "clink": false, "name": "Vox 'Joerg'"}
                },
                "bus": {"1": {"col": 2, "name": "Wedge Ida"}},
                "mtx": {"2": {"col": 2, "name": "Subs"}}
            },
            "ce_data": {}, "ae_globals": {}, "ce_globals": {}
        })
    );
    // In the order the desk writes: the type first.
    assert!(f
        .content
        .unwrap()
        .starts_with("{\n  \"type\": \"snippet.8\","));
}

/// Whatever is chosen, no fader, mute, EQ, gain or send is ever in a file.
#[test]
fn nothing_else_is_ever_written() {
    let mut projects = vec![crate::demo::band(), crate::demo::musical(), small().0];
    let scene = projects[1].mic.dca.first().map(|d| d.scene);
    for p in &mut projects {
        for (desk, _) in desks(p) {
            for ty in DeskType::ALL {
                let mut s = all(Setup::new(p, desk));
                s.ty = ty;
                s.parts.dcas = scene;
                for l in lines(p, desk) {
                    s.plugs.insert(
                        l,
                        Plug {
                            socket: Some(Socket::A),
                            first: 1,
                        },
                    );
                }
                let Some(text) = build(p, &s, NOW).content else {
                    continue;
                };
                assert!(text.is_ascii());
                if ty == DeskType::X32 {
                    for l in text.lines().skip(1) {
                        let path = l.split(' ').next().unwrap();
                        let ok = [
                            "/config/name",
                            "/config/color",
                            "/config/source",
                            "/phantom",
                            "/grp/dca",
                        ]
                        .iter()
                        .any(|e| path.ends_with(e))
                            || path.starts_with("/config/routing/IN/");
                        assert!(ok, "{l}");
                    }
                } else {
                    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
                    let mut keys = BTreeSet::new();
                    fn walk(v: &serde_json::Value, keys: &mut BTreeSet<String>) {
                        for (k, v) in v.as_object().into_iter().flatten() {
                            if v.is_object() {
                                walk(v, keys);
                            } else {
                                keys.insert(k.clone());
                            }
                        }
                    }
                    walk(&v["ae_data"], &mut keys);
                    for k in keys {
                        assert!(
                            ["name", "col", "clink", "grp", "in", "vph"].contains(&k.as_str()),
                            "{k}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn names_are_shortened_sensibly() {
    for (long, short) in [
        ("Snare bottom", "Snare bottom"),
        ("Acoustic guitar L", "Ac guitar L"),
        ("Gesang Jürgen", "Gesang Juerg"),
        ("Großmutter Anna 2", "Grossmutte 2"),
        ("  a\tb  ", "a b"),
        ("Éva \u{1F600} Şule", "Eva Sule"),
        ("\u{1F600}", ""),
        ("x\"y\\z\n", "x'y/z"),
    ] {
        assert_eq!(fit(long, 12), short, "{long}");
    }
    let mut n = Names::new(DeskType::X32);
    let (mut row, mut w) = (Row::default(), Vec::new());
    assert_eq!(
        n.add("Background singer", &mut row, &mut w).unwrap(),
        "Background s"
    );
    assert!(row.changed);
    assert_eq!(
        n.add("Background strings", &mut row, &mut w).unwrap(),
        "Background 2"
    );
    // The same name twice in the plan stays the same name.
    assert_eq!(n.add("Click", &mut row, &mut w).unwrap(), "Click");
    assert_eq!(n.add("Click", &mut row, &mut w).unwrap(), "Click");
    assert!(!row.changed && w.is_empty());
    assert_eq!(n.add("\u{1F600}", &mut row, &mut w), None);
    assert_eq!(w.len(), 1);
}

#[test]
fn limits_and_double_channels() {
    let (mut p, foh) = small();
    p.patch.inputs[0].set_feed(foh, Some(33));
    p.patch.inputs[2].set_feed(foh, Some(2));
    p.patch.outputs[0].bus = "Mix 17".into();
    p.patch.outputs[1].bus = "Stage left".into();
    let f = build(&p, &Setup::new(&p, foh), NOW);
    for part in [
        "is on channel 33: the X32 has channels 1 to 32",
        "Channel 2 is used twice: \"Overhead links\" is written",
        "is on Bus 17: the X32 has 16",
        "the bus \"Stage left\" is not clear",
    ] {
        assert!(
            f.warnings.iter().any(|w| w.contains(part)),
            "{part}: {:?}",
            f.warnings
        );
    }
    assert_eq!(f.rows.len(), 1);
    // Channel 33 is fine on a WING; the last X32 channel sets the sign bit.
    let mut s = Setup::new(&p, foh);
    s.ty = DeskType::Wing;
    assert_eq!(build(&p, &s, NOW).rows.len(), 2);
    p.patch.inputs[0].set_feed(foh, Some(32));
    let text = build(&p, &Setup::new(&p, foh), NOW).content.unwrap();
    assert!(
        text.starts_with("#4.0# \"Buehne 7\" 2 -2147483646 0 0 1\n"),
        "{text}"
    );
}

#[test]
fn a_line_that_is_not_clear_is_left_out() {
    let (mut p, foh) = small();
    let (aes, mc) = (p.patch.links[0].id, p.patch.links[1].id);
    p.patch.links[0].name = "Cat 1".into();
    let mut s = all(Setup::new(&p, foh));
    assert_eq!(s.plug(aes).socket, None);
    let f = build(&p, &s, NOW);
    assert!(f
        .warnings
        .iter()
        .any(|w| w.contains("Choose where \"Cat 1\" is plugged in")));
    assert!(!f.content.unwrap().contains("/ch/09/config/source"));

    // Both lines on the same local inputs: neither source nor 48V.
    p.patch.inputs[2].link_ch = Some(2);
    s.plugs.insert(
        aes,
        Plug {
            socket: Some(Socket::Local),
            first: 1,
        },
    );
    let f = build(&p, &s, NOW);
    assert!(f
        .warnings
        .iter()
        .any(|w| w.contains("Two lines arrive at the same inputs (Local 2)")));
    assert!(!f.content.unwrap().contains("phantom"));

    // With an offset they stand side by side.
    s.plugs.insert(
        aes,
        Plug {
            socket: Some(Socket::Local),
            first: 17,
        },
    );
    let t = build(&p, &s, NOW).content.unwrap();
    assert!(t.contains("/config/routing/IN/9-16 AN17-24\n"), "{t}");
    assert!(t.contains("/ch/09/config/source 10\n"), "{t}");

    // Past the end, and a card without preamps of the desk.
    s.plugs.insert(
        mc,
        Plug {
            socket: Some(Socket::Local),
            first: 32,
        },
    );
    let f = build(&p, &s, NOW);
    assert!(f
        .warnings
        .iter()
        .any(|w| w.contains("Local inputs has no input 33")));
    s.plugs.insert(
        mc,
        Plug {
            socket: Some(Socket::Card),
            first: 1,
        },
    );
    let f = build(&p, &s, NOW);
    assert!(f
        .warnings
        .iter()
        .any(|w| w.contains("has no preamps of the desk")));
    assert!(!f.content.unwrap().contains("phantom"));
}

#[test]
fn more_than_four_blocks_do_not_fit() {
    let (mut p, foh) = small();
    let proto = p.patch.inputs[2].clone();
    p.patch.inputs.clear();
    for (k, n) in [1, 2, 9, 17, 18, 25, 26, 33, 34].into_iter().enumerate() {
        let mut i = proto.clone();
        i.link_ch = Some(n);
        i.feeds[0].channel = k as u32 + 1;
        p.patch.inputs.push(i);
    }
    let f = build(&p, &all(Setup::new(&p, foh)), NOW);
    assert!(
        f.warnings
            .iter()
            .any(|w| w.contains("source of channel 3 is left out")),
        "{:?}",
        f.warnings
    );
    let t = f.content.unwrap();
    assert_eq!(t.matches("/config/routing/IN/").count(), 4);
    assert!(!t.contains("/ch/03/config/source"));
}

#[test]
fn preamps_by_socket() {
    assert_eq!(Socket::Local.headamp(32), Some(31));
    assert_eq!(Socket::A.headamp(1), Some(32));
    assert_eq!(Socket::A.headamp(48), Some(79));
    assert_eq!(Socket::B.headamp(1), Some(80));
    assert_eq!(Socket::B.headamp(48), Some(127));
    assert_eq!(Socket::Card.headamp(1), None);
}

#[test]
fn buses_as_people_write_them() {
    assert_eq!(parse_bus("Mix 4/5"), Bus::Mix(Mix::Bus, vec![4, 5]));
    assert_eq!(parse_bus("bus 12"), Bus::Mix(Mix::Bus, vec![12]));
    assert_eq!(parse_bus("Mtx 1+2"), Bus::Mix(Mix::Matrix, vec![1, 2]));
    assert_eq!(parse_bus("Main L"), Bus::Main);
    for t in ["Mix", "Mix 1-4", "Aux 3", "Mix 99999999999", "7"] {
        assert_eq!(parse_bus(t), Bus::Unknown, "{t}");
    }
}

#[test]
fn dcas_of_a_scene() {
    use crate::mic::{DcaAssign, MicPlan};
    let (mut p, foh) = small();
    let scene = p.alloc_id();
    p.scenes.push(Scene {
        id: scene,
        ..Scene::default()
    });
    let mut tx = Vec::new();
    for ch in ["2", "S1"] {
        let id = p.alloc_id();
        p.transmitters.push(Transmitter {
            id,
            channel: ch.into(),
            ..Transmitter::default()
        });
        tx.push(id);
    }
    let mut roles = Vec::new();
    for (name, t) in [("Mara", tx[0]), ("Tobias", tx[1])] {
        let id = p.alloc_id();
        p.roles.push(crate::model::Role {
            id,
            name: name.into(),
            ..Default::default()
        });
        p.mic.tracks.push(crate::mic::Track {
            role: id,
            tx: Some(t),
            ..Default::default()
        });
        p.scenes[0].roles.push(id);
        roles.push(id);
    }
    p.mic.dca = vec![
        DcaAssign {
            scene,
            dca: 8,
            label: "Leads".into(),
            roles,
        },
        DcaAssign {
            scene,
            dca: 9,
            label: "Band".into(),
            roles: vec![],
        },
    ];
    let _: &MicPlan = &p.mic;
    let mut s = Setup::new(&p, foh);
    s.parts = Parts {
        names: false,
        colors: false,
        outputs: false,
        sources: false,
        phantom: false,
        dcas: Some(scene),
    };
    let f = build(&p, &s, NOW);
    // DCA 8 is the leftmost bit; filters config and groups.
    assert_eq!(
        f.content.as_deref(),
        Some("#4.0# \"Buehne 7\" 34 2 0 32768 1\n/ch/02/grp/dca %10000000\n/dca/8/config/name \"Leads\"\n")
    );
    assert!(f
        .warnings
        .iter()
        .any(|w| w.contains("\"S1\" is not a channel")));
    assert!(f
        .warnings
        .iter()
        .any(|w| w.contains("DCA 9: the X32 has 8")));
    s.ty = DeskType::Wing;
    let t = build(&p, &s, NOW).content.unwrap();
    assert!(t.contains("\"9\"") && !t.contains("tags"));
}

#[test]
fn nothing_chosen_makes_no_file() {
    let (p, foh) = small();
    let mut s = Setup::new(&p, foh);
    s.parts = Parts {
        names: false,
        colors: false,
        outputs: true,
        sources: false,
        phantom: false,
        dcas: None,
    };
    for ty in DeskType::ALL {
        s.ty = ty;
        let f = build(&p, &s, NOW);
        assert!(f.content.is_none() && f.rows.is_empty());
    }
}

#[test]
fn the_demo_band() {
    let p = crate::demo::band();
    let list = desks(&p);
    assert_eq!(
        list.iter().map(|d| d.1.as_str()).collect::<Vec<_>>(),
        ["FOH", "MON"]
    );
    let foh = list[0].0;
    let mut s = all(Setup::new(&p, foh));
    let ids = lines(&p, foh);
    assert_eq!(ids.len(), 2);
    // The multicore is clear, the Dante line has to be chosen.
    assert_eq!(s.plug(ids[0]).socket, Some(Socket::Local));
    assert_eq!(s.plug(ids[1]).socket, None);
    s.plugs.insert(
        ids[1],
        Plug {
            socket: Some(Socket::A),
            first: 1,
        },
    );
    let f = build(&p, &s, NOW);
    let t = f.content.unwrap();
    assert!(
        t.contains(
            "/ch/01/config/name \"Kick in\"\n/ch/01/config/color RD\n/ch/01/config/source 1\n"
        ),
        "{t}"
    );
    // 48V exactly where the plan has it.
    let planned = p
        .patch
        .inputs
        .iter()
        .filter(|i| i.phantom && i.feed(foh).is_some())
        .count();
    assert!(planned > 0);
    assert_eq!(t.matches("/phantom ON\n").count(), planned);
    assert!(!t.contains("OFF"));
    // Every 48V input is split to the monitor desk: said once.
    assert_eq!(
        f.warnings
            .iter()
            .filter(|w| w.contains("also go to MON"))
            .count(),
        1
    );
}
