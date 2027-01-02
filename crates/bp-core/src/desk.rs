//! Desk files from the patch: a snippet for the Behringer X32 / Midas M32
//! (`.snp`) or the Behringer WING (`.snip`) with channel names, colours,
//! sources and more. A snippet holds single values, so a desk that recalls
//! it keeps everything that is not in the file (faders, EQ, gains …).
//! Where the syntax comes from: `docs/blueprint/desk-files.md`.

use crate::model::{Id, Project};
use crate::patch::{DeviceKind, LinkKind};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeskType {
    X32,
    Wing,
}

impl DeskType {
    pub const ALL: [DeskType; 2] = [DeskType::X32, DeskType::Wing];

    pub fn label(self) -> &'static str {
        match self {
            DeskType::X32 => "X32 / M32",
            DeskType::Wing => "WING",
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            DeskType::X32 => "snp",
            DeskType::Wing => "snip",
        }
    }

    pub fn channels(self) -> u32 {
        match self {
            DeskType::X32 => 32,
            DeskType::Wing => 40,
        }
    }

    pub fn buses(self) -> u32 {
        16
    }

    pub fn matrices(self) -> u32 {
        match self {
            DeskType::X32 => 6,
            DeskType::Wing => 8,
        }
    }

    pub fn dcas(self) -> u32 {
        match self {
            DeskType::X32 => 8,
            DeskType::Wing => 16,
        }
    }

    /// Characters in a name.
    pub fn name_len(self) -> usize {
        match self {
            DeskType::X32 => 12,
            DeskType::Wing => 16,
        }
    }

    /// From the name and model of the device ("Behringer X32 Rack").
    pub fn guess(text: &str) -> Option<DeskType> {
        let t = text.to_ascii_lowercase();
        if t.contains("x32") || t.contains("m32") {
            Some(DeskType::X32)
        } else if t.split(|c: char| !c.is_alphanumeric()).any(|w| w == "wing") {
            Some(DeskType::Wing)
        } else {
            None
        }
    }

    /// Where a line can be plugged in.
    pub fn sockets(self) -> &'static [Socket] {
        match self {
            DeskType::X32 => &[Socket::Local, Socket::A, Socket::B, Socket::Card],
            DeskType::Wing => &[Socket::Local, Socket::A, Socket::B, Socket::C, Socket::Card],
        }
    }

    /// The desk's colour for a colour of the plan: value and name.
    fn color(self, name: &str) -> Option<(&'static str, &'static str)> {
        Some(match (self, name) {
            (DeskType::X32, "red") => ("RD", "red"),
            // The X32 has no orange; yellow stays free for yellow.
            (DeskType::X32, "orange") => ("YEi", "yellow, inverted"),
            (DeskType::X32, "yellow") => ("YE", "yellow"),
            (DeskType::X32, "green") => ("GN", "green"),
            (DeskType::X32, "blue") => ("BL", "blue"),
            (DeskType::X32, "purple") => ("MG", "magenta"),
            // 1 to 12 only: older firmware has no more.
            (DeskType::Wing, "red") => ("9", "red"),
            (DeskType::Wing, "orange") => ("8", "brown orange"),
            (DeskType::Wing, "yellow") => ("7", "yellow"),
            (DeskType::Wing, "green") => ("5", "green"),
            (DeskType::Wing, "blue") => ("2", "blue"),
            (DeskType::Wing, "purple") => ("12", "purple"),
            _ => return None,
        })
    }
}

/// A group of inputs at the desk.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Socket {
    Local,
    A,
    B,
    C,
    /// X32: expansion card. WING: audio module.
    Card,
}

impl Socket {
    pub fn label(self, ty: DeskType) -> &'static str {
        match (self, ty) {
            (Socket::Local, _) => "Local inputs",
            (Socket::A, _) => "AES50 A",
            (Socket::B, _) => "AES50 B",
            (Socket::C, _) => "AES50 C",
            (Socket::Card, DeskType::X32) => "Expansion card",
            (Socket::Card, DeskType::Wing) => "Audio module",
        }
    }

    fn short(self, ty: DeskType) -> &'static str {
        match (self, ty) {
            (Socket::Local, _) => "Local",
            (Socket::Card, DeskType::X32) => "Card",
            (Socket::Card, DeskType::Wing) => "Module",
            _ => self.label(ty),
        }
    }

    pub fn size(self, ty: DeskType) -> u32 {
        match (self, ty) {
            (Socket::Local, DeskType::X32) => 32,
            (Socket::Local, DeskType::Wing) => 24,
            (Socket::Card, DeskType::X32) => 32,
            (Socket::Card, DeskType::Wing) => 64,
            _ => 48,
        }
    }

    /// The number of the X32 preamp of input `n` (1-based).
    fn headamp(self, n: u32) -> Option<u32> {
        match self {
            Socket::Local => Some(n - 1),
            Socket::A => Some(31 + n),
            Socket::B => Some(79 + n),
            Socket::C | Socket::Card => None,
        }
    }

    fn x32_token(self) -> &'static str {
        match self {
            Socket::Local => "AN",
            Socket::A => "A",
            Socket::B => "B",
            // The X32 has no AES50 C; it is never offered there.
            Socket::C | Socket::Card => "CARD",
        }
    }

    fn wing_group(self) -> &'static str {
        match self {
            Socket::Local => "LCL",
            Socket::A => "A",
            Socket::B => "B",
            Socket::C => "C",
            Socket::Card => "MOD",
        }
    }
}

/// Where a line of the plan is plugged in at the desk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plug {
    pub socket: Option<Socket>,
    /// The desk input its channel 1 arrives at.
    pub first: u32,
}

impl Default for Plug {
    fn default() -> Self {
        Plug {
            socket: None,
            first: 1,
        }
    }
}

/// What goes into the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Parts {
    pub names: bool,
    pub colors: bool,
    /// Names (and colours) of the mix buses and matrices.
    pub outputs: bool,
    pub sources: bool,
    pub phantom: bool,
    /// The DCAs as they are in this scene of the mic plan.
    pub dcas: Option<Id>,
}

impl Default for Parts {
    /// Names and colours only: nothing one can hear.
    fn default() -> Self {
        Parts {
            names: true,
            colors: true,
            outputs: true,
            sources: false,
            phantom: false,
            dcas: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Setup {
    pub desk: Id,
    pub ty: DeskType,
    pub parts: Parts,
    pub plugs: BTreeMap<Id, Plug>,
}

impl Setup {
    /// For a desk of the plan, with the lines plugged in where the plan
    /// leaves no doubt.
    pub fn new(p: &Project, desk: Id) -> Setup {
        let text = p
            .patch
            .device(desk)
            .map(|d| format!("{} {}", d.model, d.name))
            .unwrap_or_default();
        Setup {
            desk,
            ty: DeskType::guess(&text).unwrap_or(DeskType::X32),
            parts: Parts::default(),
            plugs: lines(p, desk)
                .into_iter()
                .map(|l| (l, guess_plug(p, desk, l)))
                .collect(),
        }
    }

    pub fn plug(&self, link: Id) -> Plug {
        let mut plug = self.plugs.get(&link).copied().unwrap_or_default();
        plug.socket = plug.socket.filter(|s| self.ty.sockets().contains(s));
        plug
    }
}

/// The desks of the plan a file can be made for.
pub fn desks(p: &Project) -> Vec<(Id, String)> {
    p.patch
        .devices
        .iter()
        .filter(|d| d.kind == DeviceKind::Console)
        .map(|d| (d.id, d.name.clone()))
        .collect()
}

/// The lines that bring inputs to the desk, in the order of the plan.
pub fn lines(p: &Project, desk: Id) -> Vec<Id> {
    let used: BTreeSet<Id> = p
        .patch
        .inputs
        .iter()
        .filter(|i| i.feed(desk).is_some() && i.stagebox != Some(desk))
        .filter_map(|i| p.patch.input_line(i).map(|(l, _)| l))
        .collect();
    p.patch
        .links
        .iter()
        .map(|l| l.id)
        .filter(|l| used.contains(l))
        .collect()
}

/// The only multicore to a desk ends at its local inputs, "AES50 B" at B.
/// Everything else has to be chosen: a wrong guess would patch (or send 48 V
/// to) the wrong inputs.
fn guess_plug(p: &Project, desk: Id, link: Id) -> Plug {
    let here = |id: Id| {
        p.patch
            .link(id)
            .filter(|l| l.from == Some(desk) || l.to == Some(desk))
    };
    let Some(l) = here(link) else {
        return Plug::default();
    };
    let socket = match l.kind {
        LinkKind::Multicore => {
            let n = lines(p, desk)
                .into_iter()
                .filter_map(here)
                .filter(|l| l.kind == LinkKind::Multicore)
                .count();
            (n == 1).then_some(Socket::Local)
        }
        LinkKind::Aes50 => {
            let found: Vec<Socket> = l
                .name
                .to_ascii_lowercase()
                .split(|c: char| !c.is_alphanumeric())
                .filter_map(|w| match w.trim_start_matches("aes50") {
                    "a" => Some(Socket::A),
                    "b" => Some(Socket::B),
                    "c" => Some(Socket::C),
                    _ => None,
                })
                .collect();
            match found[..] {
                [one] => Some(one),
                _ => None,
            }
        }
        _ => None,
    };
    Plug { socket, first: 1 }
}

/// A line of the preview: what is written for one channel, bus or DCA.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Row {
    /// "Ch 1", "Bus 3", "DCA 2".
    pub place: String,
    /// The name in the plan.
    pub plan: String,
    /// The name as on the desk (None: not written).
    pub name: Option<String>,
    /// It does not read like the one in the plan.
    pub changed: bool,
    /// The colour in the plan, and what the desk calls it.
    pub color: Option<(String, &'static str)>,
    /// "AES50 A 3", or the channels on a DCA.
    pub source: String,
    pub phantom: bool,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct DeskFile {
    pub rows: Vec<Row>,
    /// What changes beyond the rows: input blocks, preamps.
    pub effects: Vec<String>,
    pub warnings: Vec<String>,
    /// None: there is nothing to write.
    pub content: Option<String>,
}

/// One value set for a channel.
#[derive(Default)]
struct Strip {
    name: Option<String>,
    color: Option<&'static str>,
    source: Option<(Socket, u32)>,
}

/// Work out the file and its preview. `created` ("2027-01-02 18:30:00") goes
/// into the head of WING files.
pub fn build(p: &Project, setup: &Setup, created: &str) -> DeskFile {
    let ty = setup.ty;
    let parts = setup.parts;
    let mut out = DeskFile::default();
    let mut ch: BTreeMap<u32, Strip> = BTreeMap::new();
    let mut names = Names::new(ty);

    // The inputs on this desk, by channel; the first one in the list wins.
    let mut inputs = BTreeMap::new();
    for i in &p.patch.inputs {
        let Some(c) = i.feed(setup.desk) else {
            continue;
        };
        if c == 0 || c > ty.channels() {
            out.warnings.push(format!(
                "\"{}\" is on channel {c}: {} has channels 1 to {}. Left out.",
                i.name.trim(),
                with_article(ty),
                ty.channels()
            ));
        } else if let Some(first) = inputs.get(&c) {
            let first: &&crate::patch::Input = first;
            out.warnings.push(format!(
                "Channel {c} is used twice: \"{}\" is written, \"{}\" is left out.",
                first.name.trim(),
                i.name.trim()
            ));
        } else {
            inputs.insert(c, i);
        }
    }

    // Where each one comes from.
    let wanted = parts.sources || parts.phantom;
    let mut plugged: BTreeMap<u32, (Socket, u32)> = BTreeMap::new();
    let mut unset: BTreeMap<Id, Vec<u32>> = BTreeMap::new();
    let mut at: BTreeMap<(Socket, u32), BTreeSet<(Id, u32)>> = BTreeMap::new();
    if wanted {
        for (c, i) in &inputs {
            let lost = |why: &str| {
                format!(
                    "Channel {c} \"{}\": {why}. Its source and 48V are left out.",
                    i.name.trim()
                )
            };
            let (line, socket, n) = if i.stagebox == Some(setup.desk) {
                match i.port {
                    Some(port) => (setup.desk, Socket::Local, u64::from(port)),
                    None => {
                        out.warnings.push(lost("no port in the plan"));
                        continue;
                    }
                }
            } else {
                match p.patch.input_line(i) {
                    None => {
                        out.warnings.push(lost("no line to the desk in the plan"));
                        continue;
                    }
                    Some((link, n)) => {
                        let plug = setup.plug(link);
                        let Some(socket) = plug.socket else {
                            unset.entry(link).or_default().push(*c);
                            continue;
                        };
                        let Some(n) = n.filter(|n| *n > 0) else {
                            out.warnings
                                .push(lost("no channel on its line in the plan"));
                            continue;
                        };
                        (
                            link,
                            socket,
                            u64::from(n) + u64::from(plug.first.max(1)) - 1,
                        )
                    }
                }
            };
            let n = u32::try_from(n).unwrap_or(u32::MAX);
            if n == 0 || n > socket.size(ty) {
                out.warnings
                    .push(lost(&format!("{} has no input {n}", socket.label(ty))));
                continue;
            }
            plugged.insert(*c, (socket, n));
            at.entry((socket, n)).or_default().insert((line, n));
        }
        for (link, chans) in &unset {
            let name = p
                .patch
                .link(*link)
                .map(|l| l.name.clone())
                .unwrap_or_default();
            out.warnings.push(format!(
                "Choose where \"{name}\" is plugged in. Until then the source and 48V of {} are left out.",
                channel_list(chans)
            ));
        }
    }
    // Two lines on one socket: one of them must be wrong.
    let clash: BTreeSet<(Socket, u32)> = at
        .iter()
        .filter(|(_, v)| v.len() > 1)
        .map(|(k, _)| *k)
        .collect();
    if !clash.is_empty() {
        out.warnings.push(format!(
            "Two lines arrive at the same inputs ({}). Their sources and 48V are left out: check \"from input\" of the lines.",
            clash
                .iter()
                .map(|(s, n)| format!("{} {n}", s.short(ty)))
                .collect::<Vec<_>>()
                .join(", ")
        ));
        plugged.retain(|_, v| !clash.contains(v));
    }
    let (small, rest) = match ty {
        DeskType::X32 => (16, "Only the full-size X32 and M32 have more than 16"),
        DeskType::Wing => (8, "The full-size WING has only 8"),
    };
    if plugged
        .values()
        .any(|(s, n)| *s == Socket::Local && *n > small)
    {
        out.warnings.push(format!(
            "{rest} local inputs: check that yours has those used here."
        ));
    }

    // X32: inputs reach the channels in blocks of eight.
    let blocks = if ty == DeskType::X32 && parts.sources {
        Blocks::plan(&plugged)
    } else {
        Blocks::default()
    };
    if !blocks.left.is_empty() {
        out.warnings.push(format!(
            "The X32 takes four blocks of eight inputs; the plan needs more. The source of {} is left out.",
            channel_list(&blocks.left)
        ));
    }

    let mut phantom: BTreeMap<(Socket, u32), Vec<String>> = BTreeMap::new();
    let mut split: BTreeMap<String, Vec<u32>> = BTreeMap::new();
    for (c, i) in &inputs {
        let plan = if i.name.trim().is_empty() {
            i.source.trim()
        } else {
            i.name.trim()
        };
        let mut row = Row {
            place: format!("Ch {c}"),
            plan: plan.to_string(),
            ..Row::default()
        };
        let strip = ch.entry(*c).or_default();
        if parts.names && !plan.is_empty() {
            strip.name = names.add(plan, &mut row, &mut out.warnings);
        }
        if parts.colors {
            if let Some((value, label)) = ty.color(&i.color) {
                strip.color = Some(value);
                row.color = Some((i.color.clone(), label));
            }
        }
        let from = plugged.get(c).copied();
        if let (true, Some((s, n))) = (parts.sources, from) {
            if !blocks.left.contains(c) {
                strip.source = from;
                row.source = format!("{} {n}", s.short(ty));
            }
        }
        if parts.phantom && i.phantom {
            if let Some((s, n)) = from {
                if s == Socket::Card {
                    out.warnings.push(format!(
                        "Channel {c} \"{plan}\" needs 48V, but {} has no preamps of the desk: switch it on at the stagebox.",
                        s.label(ty)
                    ));
                } else {
                    row.phantom = true;
                    phantom
                        .entry((s, n))
                        .or_default()
                        .push(format!("Ch {c} {plan}"));
                    for (d, name) in desks(p) {
                        if d != setup.desk && i.feed(d).is_some() {
                            split.entry(name).or_default().push(*c);
                        }
                    }
                }
            }
        }
        out.rows.push(row);
    }

    for (other, chans) in &split {
        out.warnings.push(format!(
            "48V: {} also go to {other}. Only one desk should supply it.",
            channel_list(chans)
        ));
    }

    // Buses and matrices.
    let mut mixes: BTreeMap<(Mix, u32), Strip> = BTreeMap::new();
    if parts.outputs && (parts.names || parts.colors) {
        let mut names = Names::new(ty);
        for o in &p.patch.outputs {
            if o.desk != Some(setup.desk) || o.bus.trim().is_empty() {
                continue;
            }
            let (kind, numbers) = match parse_bus(&o.bus) {
                Bus::Main => {
                    out.warnings.push(format!(
                        "\"{}\" is on {}: the name of the main output is left as it is.",
                        o.name.trim(),
                        o.bus.trim()
                    ));
                    continue;
                }
                Bus::Unknown => {
                    out.warnings.push(format!(
                        "\"{}\": the bus \"{}\" is not clear (write \"Mix 3\" or \"Matrix 1\"). Left out.",
                        o.name.trim(),
                        o.bus.trim()
                    ));
                    continue;
                }
                Bus::Mix(k, n) => (k, n),
            };
            let max = match kind {
                Mix::Bus => ty.buses(),
                Mix::Matrix => ty.matrices(),
            };
            for n in numbers {
                let place = format!("{} {n}", kind.label());
                if n == 0 || n > max {
                    out.warnings.push(format!(
                        "\"{}\" is on {place}: {} has {max}. Left out.",
                        o.name.trim(),
                        with_article(ty)
                    ));
                    continue;
                }
                if mixes.contains_key(&(kind, n)) {
                    out.warnings.push(format!(
                        "{place} is used twice: \"{}\" is left out.",
                        o.name.trim()
                    ));
                    continue;
                }
                let mut row = Row {
                    place,
                    plan: o.name.trim().to_string(),
                    ..Row::default()
                };
                let mut strip = Strip::default();
                if parts.names && !row.plan.is_empty() {
                    let plan = row.plan.clone();
                    strip.name = names.add(&plan, &mut row, &mut out.warnings);
                }
                if parts.colors {
                    if let Some((value, label)) = ty.color(&o.color) {
                        strip.color = Some(value);
                        row.color = Some((o.color.clone(), label));
                    }
                }
                mixes.insert((kind, n), strip);
                out.rows.push(row);
            }
        }
    }

    // DCAs of a scene.
    let mut dcas: BTreeMap<u32, String> = BTreeMap::new();
    let mut groups: BTreeMap<u32, u8> = BTreeMap::new();
    if let Some(scene) = parts.dcas {
        let mut names = Names::new(ty);
        let mut list: Vec<_> = p
            .mic
            .dca
            .iter()
            .filter(|d| d.scene == scene && !(d.label.trim().is_empty() && d.roles.is_empty()))
            .collect();
        list.sort_by_key(|d| d.dca);
        for d in list {
            if d.dca == 0 || d.dca > ty.dcas() {
                out.warnings.push(format!(
                    "DCA {}: {} has {}. Left out.",
                    d.dca,
                    with_article(ty),
                    ty.dcas()
                ));
                continue;
            }
            let plan = if d.label.trim().is_empty() {
                crate::sheet::roles_text(p, &d.roles)
            } else {
                d.label.trim().to_string()
            };
            let mut row = Row {
                place: format!("DCA {}", d.dca),
                plan: plan.clone(),
                ..Row::default()
            };
            if let Some(n) = names.add(&plan, &mut row, &mut out.warnings) {
                dcas.insert(d.dca, n);
            }
            if ty == DeskType::X32 {
                let mut on = Vec::new();
                for label in crate::mic::dca_channels(p, scene, d) {
                    match label.trim().parse::<u32>() {
                        Ok(c) if (1..=ty.channels()).contains(&c) => {
                            *groups.entry(c).or_default() |= 1 << (d.dca - 1);
                            on.push(c);
                        }
                        _ => out.warnings.push(format!(
                            "DCA {}: \"{label}\" is not a channel of the desk. Left out.",
                            d.dca
                        )),
                    }
                }
                if !on.is_empty() {
                    row.source = channel_list(&on);
                }
            }
            out.rows.push(row);
        }
        if ty == DeskType::X32 && !groups.is_empty() {
            let chans: Vec<u32> = groups.keys().copied().collect();
            out.effects.push(format!(
                "DCA groups: {} leave the DCAs they are on now and go to the ones below.",
                channel_list(&chans)
            ));
        }
        if ty == DeskType::Wing {
            out.warnings.push(
                "WING: only the DCA names are written. Channels keep DCAs and mute groups in one value, so assigning them would clear the mute groups."
                    .into(),
            );
        }
    }

    for (slot, (s, b)) in &blocks.slots {
        out.effects.push(format!(
            "Input block {} now takes {} {}. This also changes channels that are not in the plan but use this block.",
            range(*slot),
            s.label(ty),
            range(*b)
        ));
    }
    if !phantom.is_empty() {
        let list: Vec<String> = phantom
            .iter()
            .map(|((s, n), who)| format!("{} {n} ({})", s.short(ty), who.join(", ")))
            .collect();
        out.effects
            .push(format!("48V goes ON at: {}.", list.join(", ")));
    }

    if ty == DeskType::Wing {
        let named: Vec<u32> = ch
            .iter()
            .filter(|(_, s)| s.name.is_some())
            .map(|(c, _)| *c)
            .collect();
        if !named.is_empty() {
            out.effects.push(format!(
                "The link to the source's name and colour is switched off for {}, otherwise the desk would not show the names below.",
                channel_list(&named)
            ));
        } else if ch.values().any(|s| s.color.is_some()) {
            out.warnings.push(
                "Channels that take their look from the source keep showing the source's colour. Write the names too."
                    .into(),
            );
        }
    }
    let renamed: Vec<String> = out
        .rows
        .iter()
        .filter(|r| r.changed)
        .map(|r| r.place.clone())
        .collect();
    if !renamed.is_empty() {
        out.warnings.push(format!(
            "{} name{} written differently, because the desk shows {} plain letters at most: {}.",
            renamed.len(),
            if renamed.len() == 1 { " is" } else { "s are" },
            ty.name_len(),
            renamed.join(", ")
        ));
    }

    out.content = match ty {
        DeskType::X32 => x32(p, &ch, &blocks, &phantom, &mixes, &dcas, &groups),
        DeskType::Wing => wing(&ch, &phantom, &mixes, &dcas, created),
    };
    // Channels nothing is written for need no line.
    out.rows
        .retain(|r| r.name.is_some() || r.color.is_some() || !r.source.is_empty() || r.phantom);
    out
}

fn with_article(ty: DeskType) -> &'static str {
    match ty {
        DeskType::X32 => "the X32",
        DeskType::Wing => "the WING",
    }
}

/// "channels 1-4, 7".
fn channel_list(c: &[u32]) -> String {
    let mut runs: Vec<(u32, u32)> = Vec::new();
    for n in c.iter().copied().collect::<BTreeSet<u32>>() {
        match runs.last_mut() {
            Some((_, end)) if *end + 1 == n => *end = n,
            _ => runs.push((n, n)),
        }
    }
    let text: Vec<String> = runs
        .iter()
        .map(|(a, b)| {
            if a == b {
                a.to_string()
            } else {
                format!("{a}-{b}")
            }
        })
        .collect();
    let one = runs.len() == 1 && runs.iter().all(|(a, b)| a == b);
    format!("channel{} {}", if one { "" } else { "s" }, text.join(", "))
}

/// Block 0 is "1-8".
fn range(block: u32) -> String {
    format!("{}-{}", block * 8 + 1, block * 8 + 8)
}

// ----------------------------------------------------------------------
// Names

/// Names that fit the desk and stay apart.
struct Names {
    max: usize,
    /// As on the desk, and the name in the plan it stands for.
    used: BTreeMap<String, String>,
}

impl Names {
    fn new(ty: DeskType) -> Names {
        Names {
            max: ty.name_len(),
            used: BTreeMap::new(),
        }
    }

    fn add(&mut self, plan: &str, row: &mut Row, warnings: &mut Vec<String>) -> Option<String> {
        let mut name = fit(plan, self.max);
        if name.is_empty() {
            warnings.push(format!(
                "{} \"{plan}\": the desk cannot show these characters. The name is left out.",
                row.place
            ));
            return None;
        }
        // Two names that became the same by shortening get a number.
        let taken = |n: &String, used: &BTreeMap<String, String>| {
            used.get(n).is_some_and(|other| other != plan)
        };
        let base = name.clone();
        let mut n = 2;
        while taken(&name, &self.used) && n < 100 {
            let tail = format!(" {n}");
            let head: String = base.chars().take(self.max - tail.len()).collect();
            name = format!("{}{tail}", head.trim_end());
            n += 1;
        }
        self.used.insert(name.clone(), plan.to_string());
        row.changed = name != plan;
        row.name = Some(name.clone());
        Some(name)
    }
}

/// Plain letters only: the desks' files are ASCII, and a quote would end the name.
fn plain(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        let s = match c {
            '"' | '“' | '”' | '„' | '‘' | '’' | '`' | '´' => "'",
            '\\' => "/",
            '–' | '—' => "-",
            '…' => "...",
            'ä' | 'æ' => "ae",
            'ö' | 'œ' => "oe",
            'ü' => "ue",
            'Ä' | 'Æ' => "Ae",
            'Ö' | 'Œ' => "Oe",
            'Ü' => "Ue",
            'ß' => "ss",
            'à' | 'á' | 'â' | 'ã' | 'å' | 'ą' | 'ă' => "a",
            'À' | 'Á' | 'Â' | 'Ã' | 'Å' => "A",
            'ç' | 'ć' | 'č' => "c",
            'Ç' | 'Ć' | 'Č' => "C",
            'đ' | 'ď' => "d",
            'è' | 'é' | 'ê' | 'ë' | 'ę' | 'ě' => "e",
            'È' | 'É' | 'Ê' | 'Ë' => "E",
            'ğ' => "g",
            'ì' | 'í' | 'î' | 'ï' | 'ı' => "i",
            'Ì' | 'Í' | 'Î' | 'Ï' | 'İ' => "I",
            'ł' => "l",
            'Ł' => "L",
            'ñ' | 'ń' | 'ň' => "n",
            'Ñ' => "N",
            'ò' | 'ó' | 'ô' | 'õ' | 'ő' => "o",
            'ø' => "oe",
            'Ø' => "Oe",
            'Ò' | 'Ó' | 'Ô' | 'Õ' => "O",
            'ř' => "r",
            'Ř' => "R",
            'š' | 'ś' | 'ş' | 'ș' => "s",
            'Š' | 'Ś' | 'Ş' => "S",
            'ť' | 'ţ' | 'ț' => "t",
            'ù' | 'ú' | 'û' | 'ů' | 'ű' => "u",
            'Ù' | 'Ú' | 'Û' => "U",
            'ý' | 'ÿ' => "y",
            'ž' | 'ź' | 'ż' => "z",
            'Ž' | 'Ź' | 'Ż' => "Z",
            c if c.is_ascii_graphic() => {
                out.push(c);
                continue;
            }
            c if c.is_whitespace() || c.is_control() => " ",
            _ => "",
        };
        out.push_str(s);
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Common words and how engineers write them, used only when a name is too long.
const SHORT: [(&str, &str); 30] = [
    ("acoustic", "Ac"),
    ("electric", "El"),
    ("guitar", "Gtr"),
    ("guitars", "Gtrs"),
    ("gitarre", "Gtr"),
    ("keyboard", "Keys"),
    ("keyboards", "Keys"),
    ("backing", "BG"),
    ("vocal", "Vox"),
    ("vocals", "Vox"),
    ("overhead", "OH"),
    ("overheads", "OH"),
    ("bottom", "Btm"),
    ("snare", "SN"),
    ("percussion", "Perc"),
    ("playback", "PB"),
    ("talkback", "TB"),
    ("microphone", "Mic"),
    ("mikrofon", "Mic"),
    ("wireless", "WL"),
    ("handheld", "HH"),
    ("monitor", "Mon"),
    ("trumpet", "Tpt"),
    ("trombone", "Tbn"),
    ("saxophone", "Sax"),
    ("synthesizer", "Synth"),
    ("ambience", "Amb"),
    ("broadcast", "Brdcst"),
    ("left", "L"),
    ("right", "R"),
];

/// The name in at most `max` plain characters. The end stays ("L", "2",
/// "top"), because it tells neighbours apart.
fn fit(text: &str, max: usize) -> String {
    let s = plain(text);
    if s.len() <= max {
        return s;
    }
    let mut words: Vec<String> = s.split(' ').map(str::to_string).collect();
    let len = |w: &[String]| {
        w.iter()
            .map(|x| x.len() + 1)
            .sum::<usize>()
            .saturating_sub(1)
    };
    for i in 0..words.len() {
        if len(&words) <= max {
            break;
        }
        let l = words[i].to_ascii_lowercase();
        if let Some((_, short)) = SHORT.iter().find(|(w, _)| *w == l) {
            words[i] = (*short).to_string();
        }
    }
    let s = words.join(" ");
    if s.len() <= max {
        return s;
    }
    let cut = |s: &str, n: usize| s.chars().take(n).collect::<String>().trim_end().to_string();
    match words.split_last() {
        Some((last, head)) if !head.is_empty() && last.len() <= 4 => {
            format!("{} {last}", cut(&head.join(" "), max - last.len() - 1))
        }
        _ => cut(&s, max),
    }
}

// ----------------------------------------------------------------------
// Buses

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Mix {
    Bus,
    Matrix,
}

impl Mix {
    fn label(self) -> &'static str {
        match self {
            Mix::Bus => "Bus",
            Mix::Matrix => "Matrix",
        }
    }
}

#[derive(Debug, PartialEq)]
enum Bus {
    Mix(Mix, Vec<u32>),
    Main,
    Unknown,
}

/// "Mix 4/5", "Bus 3", "Mtx 1+2", "Main L".
fn parse_bus(text: &str) -> Bus {
    let t = text.trim().to_ascii_lowercase();
    let at = t.find(|c: char| c.is_ascii_digit()).unwrap_or(t.len());
    let (word, numbers) = t.split_at(at);
    let word: String = word.chars().filter(|c| c.is_alphabetic()).collect();
    let kind = match word.as_str() {
        "mix" | "bus" | "mixbus" | "mx" => Mix::Bus,
        "matrix" | "mtx" | "mat" => Mix::Matrix,
        w if w.starts_with("main") || matches!(w, "l" | "r" | "lr" | "master") => return Bus::Main,
        _ => return Bus::Unknown,
    };
    let parsed: Result<Vec<u32>, _> = numbers
        .split(['/', '+', '-', '&', ','])
        .map(|n| n.trim().parse::<u32>())
        .collect();
    match parsed {
        // "7-9" could be a range or a pair: only pairs are clear.
        Ok(n) if n.len() == 1 || (n.len() == 2 && n[0].checked_add(1) == Some(n[1])) => {
            Bus::Mix(kind, n)
        }
        _ => Bus::Unknown,
    }
}

// ----------------------------------------------------------------------
// X32

/// Which block of eight inputs goes to which of the X32's four input blocks.
#[derive(Default)]
struct Blocks {
    slots: BTreeMap<u32, (Socket, u32)>,
    /// Channels that did not fit.
    left: Vec<u32>,
}

impl Blocks {
    /// As many channels as can be take the input of the same number.
    fn plan(plugged: &BTreeMap<u32, (Socket, u32)>) -> Blocks {
        let block = |(s, n): (Socket, u32)| (s, (n - 1) / 8);
        let mut need: BTreeMap<(Socket, u32), usize> = BTreeMap::new();
        for v in plugged.values() {
            *need.entry(block(*v)).or_default() += 1;
        }
        // The four most used ones, if there are more.
        let mut list: Vec<(Socket, u32)> = need.keys().copied().collect();
        list.sort_by_key(|b| std::cmp::Reverse(need.get(b).copied().unwrap_or(0)));
        list.truncate(4);
        list.sort();
        let mut slots = BTreeMap::new();
        while !list.is_empty() {
            let mut best: Option<((usize, usize), u32, usize)> = None;
            for slot in (0..4).filter(|s| !slots.contains_key(s)) {
                for (x, b) in list.iter().enumerate() {
                    let here = plugged
                        .iter()
                        .filter(|(c, v)| block(**v) == *b && (**c - 1) / 8 == slot);
                    let (mut near, mut same) = (0, 0);
                    for (c, (_, n)) in here {
                        near += 1;
                        if (c - 1) % 8 == (n - 1) % 8 {
                            same += 1;
                        }
                    }
                    if best.is_none_or(|(score, _, _)| (same, near) > score) {
                        best = Some(((same, near), slot, x));
                    }
                }
            }
            let Some((_, slot, x)) = best else { break };
            slots.insert(slot, list.remove(x));
        }
        let left = plugged
            .iter()
            .filter(|(_, v)| !slots.values().any(|b| *b == block(**v)))
            .map(|(c, _)| *c)
            .collect();
        Blocks { slots, left }
    }

    /// "In 1" to "In 32" for a desk input.
    fn source(&self, (s, n): (Socket, u32)) -> Option<u32> {
        self.slots
            .iter()
            .find(|(_, b)| **b == (s, (n - 1) / 8))
            .map(|(slot, _)| slot * 8 + (n - 1) % 8 + 1)
    }
}

/// A `.snp` file: a head with the filters, then one value per line. Only the
/// single values are set (`/ch/01/config/name`), never whole lines
/// (`/headamp/000 +0.0 ON` would also set the gain).
fn x32(
    p: &Project,
    ch: &BTreeMap<u32, Strip>,
    blocks: &Blocks,
    phantom: &BTreeMap<(Socket, u32), Vec<String>>,
    mixes: &BTreeMap<(Mix, u32), Strip>,
    dcas: &BTreeMap<u32, String>,
    groups: &BTreeMap<u32, u8>,
) -> Option<String> {
    // Filter bits: 0 preamp, 1 config, 5 groups, 23 routing.
    let (mut events, mut channels, mut buses, mut mains) = (0u32, 0u32, 0u32, 0u32);
    let mut lines: Vec<String> = Vec::new();
    for (slot, (s, b)) in &blocks.slots {
        events |= 1 << 23;
        lines.push(format!(
            "/config/routing/IN/{} {}{}",
            range(*slot),
            s.x32_token(),
            range(*b)
        ));
    }
    for (s, n) in phantom.keys() {
        if let Some(h) = s.headamp(*n) {
            events |= 1;
            lines.push(format!("/headamp/{h:03}/phantom ON"));
        }
    }
    let config = |lines: &mut Vec<String>, path: &str, strip: &Strip| {
        let before = lines.len();
        if let Some(n) = &strip.name {
            lines.push(format!("/{path}/config/name \"{n}\""));
        }
        if let Some(c) = strip.color {
            lines.push(format!("/{path}/config/color {c}"));
        }
        lines.len() > before
    };
    for (c, strip) in ch {
        let path = format!("ch/{c:02}");
        let mut any = config(&mut lines, &path, strip);
        if let Some(n) = strip.source.and_then(|s| blocks.source(s)) {
            lines.push(format!("/{path}/config/source {n}"));
            any = true;
        }
        if any {
            events |= 1 << 1;
            channels |= 1 << (c - 1);
        }
    }
    for (c, mask) in groups {
        events |= 1 << 5;
        channels |= 1 << (c - 1);
        lines.push(format!("/ch/{c:02}/grp/dca %{mask:08b}"));
    }
    for ((kind, n), strip) in mixes {
        let path = match kind {
            Mix::Bus => format!("bus/{n:02}"),
            Mix::Matrix => format!("mtx/{n:02}"),
        };
        if config(&mut lines, &path, strip) {
            events |= 1 << 1;
            match kind {
                Mix::Bus => buses |= 1 << (15 + n),
                Mix::Matrix => mains |= 1 << (n - 1),
            }
        }
    }
    for (n, name) in dcas {
        events |= 1 << 1;
        mains |= 1 << (7 + n);
        lines.push(format!("/dca/{n}/config/name \"{name}\""));
    }
    if lines.is_empty() {
        return None;
    }
    let title = Some(fit(&p.meta.production, 12))
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| "Blueprint".into());
    // The desk writes the filters as signed numbers.
    let head = format!(
        "#4.0# \"{title}\" {} {} {} {} 1",
        events as i32, channels as i32, buses as i32, mains as i32
    );
    lines.insert(0, head);
    Some(lines.join("\n") + "\n")
}

// ----------------------------------------------------------------------
// WING

#[derive(Serialize)]
struct WingFile<'a> {
    #[serde(rename = "type")]
    kind: &'a str,
    creator_fw: &'a str,
    creator_sn: &'a str,
    creator_model: &'a str,
    creator_version: &'a str,
    creator_name: &'a str,
    created: &'a str,
    active_show: &'a str,
    active_scene: &'a str,
    num_pars: usize,
    ae_data: WingData,
    ce_data: Empty,
    ae_globals: Empty,
    ce_globals: Empty,
}

#[derive(Serialize)]
struct Empty {}

#[derive(Serialize, Default)]
struct WingData {
    #[serde(skip_serializing_if = "Option::is_none")]
    io: Option<WingIo>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    ch: BTreeMap<u32, WingStrip>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    bus: BTreeMap<u32, WingStrip>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    mtx: BTreeMap<u32, WingStrip>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    dca: BTreeMap<u32, WingStrip>,
}

#[derive(Serialize)]
struct WingIo {
    #[serde(rename = "in")]
    inputs: BTreeMap<&'static str, BTreeMap<u32, WingInput>>,
}

#[derive(Serialize)]
struct WingInput {
    vph: bool,
}

#[derive(Serialize, Default)]
struct WingStrip {
    #[serde(rename = "in", skip_serializing_if = "Option::is_none")]
    input: Option<WingConn>,
    #[serde(skip_serializing_if = "Option::is_none")]
    clink: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    col: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
}

#[derive(Serialize)]
struct WingConn {
    conn: WingPatch,
}

#[derive(Serialize)]
struct WingPatch {
    grp: &'static str,
    #[serde(rename = "in")]
    input: u32,
}

/// A `.snip` file: JSON with only the values to set, as the desk writes it.
fn wing(
    ch: &BTreeMap<u32, Strip>,
    phantom: &BTreeMap<(Socket, u32), Vec<String>>,
    mixes: &BTreeMap<(Mix, u32), Strip>,
    dcas: &BTreeMap<u32, String>,
    created: &str,
) -> Option<String> {
    let mut data = WingData::default();
    let mut count = phantom.len();
    let strip = |s: &Strip, count: &mut usize| {
        let out = WingStrip {
            input: None,
            clink: None,
            col: s.color.and_then(|c| c.parse().ok()),
            name: s.name.clone(),
        };
        *count += usize::from(out.col.is_some()) + usize::from(out.name.is_some());
        out
    };
    for (c, s) in ch {
        let mut x = strip(s, &mut count);
        // A strip linked to its source would go on showing the source's name.
        if x.name.is_some() {
            x.clink = Some(false);
            count += 1;
        }
        if let Some((socket, n)) = s.source {
            x.input = Some(WingConn {
                conn: WingPatch {
                    grp: socket.wing_group(),
                    input: n,
                },
            });
            count += 1;
        }
        if x.input.is_some() || x.name.is_some() || x.col.is_some() {
            data.ch.insert(*c, x);
        }
    }
    for ((kind, n), s) in mixes {
        let x = strip(s, &mut count);
        if x.name.is_some() || x.col.is_some() {
            match kind {
                Mix::Bus => data.bus.insert(*n, x),
                Mix::Matrix => data.mtx.insert(*n, x),
            };
        }
    }
    for (n, name) in dcas {
        count += 1;
        data.dca.insert(
            *n,
            WingStrip {
                name: Some(name.clone()),
                ..WingStrip::default()
            },
        );
    }
    if !phantom.is_empty() {
        let mut inputs: BTreeMap<&'static str, BTreeMap<u32, WingInput>> = BTreeMap::new();
        for (s, n) in phantom.keys() {
            inputs
                .entry(s.wing_group())
                .or_default()
                .insert(*n, WingInput { vph: true });
        }
        data.io = Some(WingIo { inputs });
    }
    if count == 0 {
        return None;
    }
    let file = WingFile {
        kind: "snippet.8",
        // What WING Edit puts there for a file that comes from no desk.
        creator_fw: "VERSION_FULL",
        creator_sn: "NO_SERIAL",
        creator_model: "WING-EDIT",
        creator_version: env!("CARGO_PKG_VERSION"),
        creator_name: "Blueprint",
        created,
        active_show: "",
        active_scene: "",
        num_pars: count,
        ae_data: data,
        ce_data: Empty {},
        ae_globals: Empty {},
        ce_globals: Empty {},
    };
    serde_json::to_string_pretty(&file).ok().map(|s| s + "\n")
}

#[cfg(test)]
#[path = "desk_tests.rs"]
mod tests;
