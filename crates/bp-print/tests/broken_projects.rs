//! A project file edited by hand, merged badly or half written can hold
//! references to things that are gone and numbers far out of range. Loading
//! it, checking it, exporting it and printing it never panics.

use bp_core::{demo, exchange, mic, patch, project, setlist};
use serde_json::Value;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

/// Every array and number in `v`, as JSON pointers.
fn spots(v: &Value, at: String, arrays: &mut Vec<String>, numbers: &mut Vec<String>) {
    match v {
        Value::Array(a) => {
            if !a.is_empty() {
                arrays.push(at.clone());
            }
            for (i, x) in a.iter().enumerate() {
                spots(x, format!("{at}/{i}"), arrays, numbers);
            }
        }
        Value::Object(o) => {
            for (k, x) in o {
                let key = k.replace('~', "~0").replace('/', "~1");
                spots(x, format!("{at}/{key}"), arrays, numbers);
            }
        }
        Value::Number(_) => numbers.push(at),
        _ => {}
    }
}

fn damage(v: &mut Value, rng: &mut Rng) {
    let (mut arrays, mut numbers) = (Vec::new(), Vec::new());
    spots(v, String::new(), &mut arrays, &mut numbers);
    for _ in 0..1 + rng.below(4) {
        if rng.below(2) == 0 && !arrays.is_empty() {
            let at = &arrays[rng.below(arrays.len())];
            if let Some(Value::Array(a)) = v.pointer_mut(at) {
                if !a.is_empty() {
                    let i = rng.below(a.len());
                    a.remove(i);
                }
            }
        } else if !numbers.is_empty() {
            let at = &numbers[rng.below(numbers.len())];
            if let Some(n) = v.pointer_mut(at) {
                *n = match rng.below(6) {
                    0 => Value::from(0),
                    1 => Value::from(-1),
                    2 => Value::from(u32::MAX),
                    3 => Value::from(1e12),
                    4 => Value::from(-0.5),
                    _ => Value::from(rng.next() % 1000),
                };
            }
        }
        let (a, n) = (Vec::new(), Vec::new());
        (arrays, numbers) = (a, n);
        spots(v, String::new(), &mut arrays, &mut numbers);
    }
}

fn use_it(text: &str, print: bool) {
    let Ok(p) = project::parse(text) else {
        return;
    };
    let _ = patch::check(&p);
    let _ = patch::pack_list(&p);
    let _ = mic::frequency_problems(&p);
    let _ = mic::timeline(&p);
    let view = mic::MicView::build(&p);
    let _ = format!("{:?}", view.problems.len());
    for s in &p.setlists {
        let _ = setlist::timing(&p, s);
    }
    let _ = exchange::to_json(&exchange::export(&p, "test"));
    for doc in bp_print::available(&p) {
        let opts = bp_print::options_for(&p, doc);
        let _ = bp_print::build(&p, doc, &opts);
        if print {
            let _ = bp_print::print(&p, doc, &opts);
        }
    }
}

#[test]
fn damaged_projects_load_check_export_and_print_without_panicking() {
    let mut rng = Rng(0x2545_F491_4F6C_DD1D);
    for (n, base) in [demo::musical(), demo::band()].into_iter().enumerate() {
        let Ok(text) = project::to_string(&base) else {
            panic!("the demo project serialises");
        };
        let Ok(json) = serde_json::from_str::<Value>(&text) else {
            panic!("the demo project is JSON");
        };
        for i in 0..400 {
            let mut v = json.clone();
            damage(&mut v, &mut rng);
            use_it(&v.to_string(), i % 40 == n);
        }
    }
}

#[test]
fn cut_off_project_files_are_refused_not_crashed_on() {
    let Ok(text) = project::to_string(&demo::band()) else {
        panic!("the demo project serialises");
    };
    let step = (text.len() / 300).max(1);
    for len in (0..text.len()).step_by(step) {
        if text.is_char_boundary(len) {
            assert!(project::parse(&text[..len]).is_err());
        }
    }
}

#[test]
fn a_mistyped_channel_or_dca_count_stays_within_bounds() {
    let mut p = demo::band();
    let Some(feed) = p.patch.inputs.iter_mut().find_map(|i| i.feeds.first_mut()) else {
        panic!("the demo band has a patched input");
    };
    feed.channel = 4_000_000_000;
    p.mic.dca_count = u32::MAX;
    let Ok(text) = project::to_string(&p) else {
        panic!("the project serialises");
    };
    let Ok(p) = project::parse(&text) else {
        panic!("the project loads");
    };
    assert_eq!(p.mic.dca_count, mic::MAX_DCAS);
    let doc = bp_print::Doc::Labels;
    let labels = bp_print::build(&p, doc, &bp_print::options_for(&p, doc));
    let Some(strips) = labels.get()["strips"].as_array() else {
        panic!("labels have strips");
    };
    for s in strips {
        assert!(s["cells"].as_array().is_some_and(|c| c.len() <= 512));
    }
}
