# Desk files (X32 / M32, WING)

The page **Patch > Desk file** writes what Blueprint knows about a desk into a file the desk can load.
Code: `crates/bp-core/src/desk.rs`, page: `crates/blueprint/src/app_desk.rs`.

> **Not tried on a real desk yet.** The syntax comes from the sources below, no file of Blueprint has been
> loaded by a desk so far. Save the desk's current state first (scene or snapshot, also to a USB stick), then
> load the file into an empty place, before the show and with the outputs muted.

## Why snippets

Both desks know a file that holds only some values: the **snippet**. Loading one changes those values and
leaves everything else. A scene or a snapshot is meant to describe the whole desk, so Blueprint never writes
one. Each value has its own line or key, never a group: `/headamp/000 +0.0 ON` would set the gain too,
`/headamp/000/phantom ON` does not. A test makes sure that nothing but the values below is ever written.

| Part (check box) | X32 / M32 (`.snp`) | WING (`.snip`) | On at first |
|---|---|---|---|
| Channel names | `/ch/01/config/name "Kick"` | `ch.1.name`, `ch.1.clink: false` | yes |
| Colours | `/ch/01/config/color RD` | `ch.1.col` | yes |
| Buses, matrices | `/bus/01/config/…`, `/mtx/01/config/…` | `bus.1.…`, `mtx.1.…` | yes |
| Input patch | `/config/routing/IN/1-8 A1-8`, `/ch/01/config/source 1` | `ch.1.in.conn` (`grp`, `in`) | no |
| 48V | `/headamp/032/phantom ON` | `io.in.A.1.vph: true` | no |
| DCAs of a scene | `/dca/1/config/name "Leads"`, `/ch/01/grp/dca %00000001` | `dca.1.name` | no |

Not written: icons (the plan has none), names of the main outputs, output routing, WING DCA assignment (it
shares one value, `tags`, with the mute groups, which would be lost).

## X32 / M32

- Head: `#4.0# "name" <eventtyp> <channels> <auxbuses> <maingrps> 1`, signed 32-bit bit fields that say what
  the snippet touches. Used here: eventtyp bit 0 preamp, 1 config, 5 groups, 23 routing; channels bit 0 =
  channel 1; auxbuses bit 16 = bus 1; maingrps bit 0 = matrix 1, bit 8 = DCA 1.
- Names: 12 characters, ASCII, no double quote.
- Colours: `RD GN YE BL MG CY WH`, with `i` inverted. Orange becomes `YEi`, purple `MG`.
- Inputs reach the channels in four blocks of eight (`AN1-8`, `A1-8`, `B1-8`, `CARD1-8` …). Blueprint takes
  the blocks the plan needs, puts each where most of its channels already have the same number, and sets the
  source of each channel (`1` to `32` = input 1 to 32 of these blocks). A plan that needs more than four
  blocks does not fit; the rest is left out with a warning. **A block also feeds channels that are not in the
  plan**; the page lists each block that changes.
- Preamps: 000-031 local, 032-079 AES50 A, 080-127 AES50 B. The card has none.

## WING

- JSON with the head the desk writes (`"type": "snippet.8"`, firmware 2.0) and under `ae_data` only the values
  to set.
- Names: 16 characters. Colours: only 1 to 12, which every firmware has.
- `clink` (the strip shows the name and colour of its source) is on in the desk's default. With it on, the
  channel name would not be seen, so it is switched off for channels that get a name.
- Sources: `LCL`, `A`, `B`, `C`, `MOD` (audio module, e.g. Dante).

## Where the lines are plugged in

The plan knows the line an input travels on, not the socket at the desk. Only two cases are taken as given: the
single multicore to a desk (local inputs from 1) and an AES50 line with A, B or C in its name. Everything else is
chosen on the page; until then the source and 48V of those channels are left out. Two lines on the same input are
left out as well. 48V is only ever switched on, never off.

## Sources

X32 / M32

- Patrick-Gilles Maillot, *Unofficial X32/M32 OSC Remote Protocol*, v4.09-03 (Dec 2026), linked from
  <https://sites.google.com/site/patrickmaillot/x32>: snippet head and filters (pp. 48/49, 134), channel, bus,
  matrix and DCA config, routing, head amps, colours, name length, text commands. Not by the manufacturer,
  it continues Behringer's OSC document of 2012.
- Real snippets of Games Done Quick, <https://github.com/GamesDoneQuick/digital-mixer-configs> (commit
  91ba649): `Road/X32 Snippets/HD Patch.snp` (input blocks, names, colours and sources with the filter
  `8388611`), `Studio/X32 Snippets/09RTMP1.snp` (single values `config/name`, `config/source`, `grp/dca`),
  `Studio/X32 Snippets/17Reset_DCAs.snp` (signed filter, DCA bits).
- Drew Brashler, [X32 Snippets, Scenes & Cues](https://drewbrashler.com/2016/behringer-x32-snippets-scenes-cues/):
  a snippet changes only what it contains and can be edited as text.
- [show-file-skills](https://github.com/michaelkeithlewis/show-file-skills), `behringer/x32`: limits of names,
  preamp numbers, generated files in X32-Edit.

WING

- Real snippets written by a desk, same Games Done Quick repository: `Road/Wing Snippets/Far Game HD.snip`
  (only name, colour, icon, tags and `in.conn` of two channels), `DiscordFar.snip`, `Full Stage.snip`.
- [libwing](https://github.com/dannyfiresnake/libwing), `propmap.jsonl`, read out of a WING: keys, name length
  16, colours 1 to 12, input groups.
- [show-file-skills](https://github.com/michaelkeithlewis/show-file-skills), `behringer/wing`: colours and
  `clink`, checked in WING Edit 3.3.3. It also says that no generated *snapshot* is known to have been loaded by a
  real WING.
- Drew Brashler, [WING Snapshots, Snippets & Shows](https://drewbrashler.com/?p=43975): a snippet changes only its
  own parameters.
- `vph` in real snapshots: `Road/Wing Snapshots/GDQonsite.snap` (Games Done Quick).

## How sure is this

| | |
|---|---|
| X32 names, sources, blocks, DCAs | good: the same lines are in real snippets |
| X32 colours and 48V as single values | fairly good: documented addresses, but no real snippet found that sets exactly these alone |
| WING names, colours, sources | good for the format (a desk wrote the same keys), open whether the desk accepts a file it did not write |
| WING `clink`, 48V, buses, matrices, DCA names | fairly good: keys from real snapshots, not seen in a real snippet |

## First test on a real desk

1. Save the scene or snapshot, also to a USB stick.
2. Names and colours only. Check the strips, and that faders, mutes, EQ and gains did not move.
3. Input patch, outputs muted. Compare the routing page with the table in Blueprint.
4. 48V last, with one condenser mic, and look at which preamp lights up.
