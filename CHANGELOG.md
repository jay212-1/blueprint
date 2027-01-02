# Changelog

## 1.4.1

- Windows: the installer does not open Blueprint afterwards when Showtime Suite asks it not to (`/START=0`).

## 1.4.0

- **Desk files:** Patch > Desk file (or "Export desk file…" on the input and output patch) writes channel, bus and
  matrix names and colours for a Behringer X32 / Midas M32 or WING, so nobody has to type them at the desk. If
  you want, also the input patch, 48V where the plan says so and the DCAs of a scene.
- The file is a snippet: it holds only what the preview lists. Faders, mutes, EQ, gains and sends are never in it.
  Names that are too long for the desk or have accents are changed, and shown as they will be on the desk. Double
  channels, channels the desk does not have and lines whose socket is not clear are listed and left out.
- **Not tried on a real desk yet.** Save the desk's current state first. Sources and limits:
  `docs/blueprint/desk-files.md`.

## 1.3.1

- **Linux:** runs on Ubuntu 22.04 and newer (and other distributions from glibc 2.31 on), not only on the newest
  ones like Arch.
- On desktops that leave the window frame to the program (Ubuntu's GNOME under Wayland) the window has a proper
  title bar with its name and the usual buttons.

## 1.3.0

- **Sorting:** a click on the head of a column sorts the table by it, a second one turns it round, a third
  shows the plan's own order again. Numbers, times and "TX 2" / "TX 10" are sorted by what they mean, empty
  cells come last. It is only the view; "Keep this order" makes it the order of the project (can be undone).
- **Filter:** every table has a filter field (Cmd/Ctrl+F) that shows only the rows with that text. Rows that
  are hidden are never selected, deleted or pasted over.
- **Cut:** Cmd/Ctrl+X empties the selected rows as well as copying them. Before, it only copied.
- **Paste:** whole rows go in as whole rows, wherever the cursor is. Before, they started at the cursor's
  column and everything was shifted.

## 1.2.0

The big check: every page was gone through for faults, and the window got the suite's new buttons.

**Nothing typed gets lost any more**

- **Fix:** a text still being typed in a table cell is kept when you click another page, a button, Save or
  Cmd/Ctrl+S, or close the window. Before, it was dropped, and deleting a row while typing could write the
  text into the next row. The same goes for the start time and gap of setlists and the sizes of a stage.
- **Fix:** "Don't save" followed by a cancelled (or failed) Open kept the project on screen but no longer
  knew that it had changes. They are only dropped once the project is really closed.
- **Fix:** an untitled project waiting for "Recover" survives opening a demo or another new project. It can
  be thrown away with "Discard…". Unsaved changes are also kept when the system ends Blueprint.
- **Fix:** very fast typing (or a slow moment of the computer) no longer loses letters or the Enter key.

**Tables**

- **Fix:** Enter twice on a cell without a change no longer rounds numbers or pins times that are worked out.
- **Fix:** a new row starts in its first empty text (the title of a setlist entry, the name of an input)
  instead of the number.
- **Fix:** typing scrolls back to the cell; dialogs keep the keys to themselves.
- **Fix:** pasting swapped roles into the mic plot keeps both microphones; a cell with a second pack "(B)"
  can be edited without moving the first.
- **Fix:** a break turned into a song takes over later changes of its length.
- Wide tables and long lists of checks draw only what is in sight.

**Files**

- **Fix:** CSV files whose semicolons are outnumbered by commas keep their columns; "sep=;", bars and
  UTF-16 without a mark are understood. Lengths from spreadsheets keep their seconds.
- **Fix:** project files with repeated ids, a byte order mark or absurd stage sizes open; a damaged one names
  its newest backup that can be opened.
- **Fix:** the backups of "Show" and "Show.v2" no longer push each other out.
- **Fix:** a new project that could not be saved can be tried again; Enter on "Cancel" cancels.

**Print**

- **Fix:** mic cards with long notes grow instead of printing over the next card; a long name gets smaller.
- **Fix:** long notes of a plan go on on the next page instead of running off the paper.
- **Fix:** very long words (compounds, links, file names) break instead of running over the next column.
- **Fix:** paper and theme chosen for a setlist or plan no longer carry over to another project.

**The look**

- New buttons: a block with a drawn symbol, the word beside it. Blueprint's blue is now the only blue: it
  marks the page you are on, selected rows, tabs and focus.
- The checks and "Print / PDF" moved to the top of the side panel; the plans and lists have symbols.
- Stage plot: the symbols to add stand beside the stage, which leaves it more height.
- Print page: paper, theme and "Export PDF…" stay in view under the list of prints.
- The how-to of a table is behind the info symbol beside the title, which leaves room for another row.

## 1.1.0

- Calmer window on the Showtime Suite's shared design tokens (`ui_kit.rs`, the same file in every suite
  app): one set of surfaces, text greys and status colours with WCAG AA contrast, 4/8 px spacing, five
  text sizes, small radii. Nothing under 12 px any more.
- Sidebar groups and other labels are written normally ("Master data", "Mic plan") instead of small
  spaced capitals.
- The how-to lines under table titles moved behind a "?" (rest the pointer on it).
- Table cells that do not fit end in "…"; the pointer on the cell shows the whole text.
- The window opens where it was closed, at its last size (not on a monitor that is gone).
- With the keyboard (Tab) the focused control gets a visible ring; animations follow the system's
  "reduce motion".
- New UI test: start page and the demo's pages at the minimum size, 1280×720, 1920×1080 and 2560×1440,
  each at 100, 150 and 200 % scaling – nothing cut off at the sides (spreadsheets scroll sideways), no
  texts on each other. Printing and PDFs are unchanged.

## 1.0.2

- **Fix:** a mistyped desk channel (e.g. 1000000) made printing the labels use up all memory and hang Blueprint. Label strips stop at channel 512; channels beyond the desk are still reported by the patch check.
- **Fix:** a project file with a huge DCA count is limited to 96 DCAs on load (as in the window).
- Robustness test: 800 damaged projects (missing entries, extreme numbers) load, check, export and print without a crash; cut-off files are refused.
- Source formatted with rustfmt.

## 1.0.1

- The exchange file carries the song library and the setlists (for Maestro).

## 1.0.0

- First stable release: the development phase is complete. From here on there are fixes and smaller
  improvements.

## 0.2.4

- Devices get an Address column (IP address or host name on the show network, optional).
- The exchange file lists the devices of the patch (name, kind, location, model, address, notes),
  so Pulse can take them over as its inventory. Still version 1: older readers ignore the new list.

## 0.2.3

- Back to the fully optimised release build for local installs: `install-mac.sh` and `install.sh`
  build with `--release` again, the `local` profile of 0.2.2 is gone.

## 0.2.2

- Faster local installs: `install-mac.sh` and `install.sh` build with the new `local` profile (no
  link-time optimisation, incremental). After the first build a change takes seconds instead of
  about 3½ minutes (a version bump about 35 s). Releases still use the fully optimised `release`
  profile; `PROFILE=release bash install-mac.sh` builds a local copy the same way.

## 0.2.1

- Cast: a "Vocal range" column (soprano, baritone …); it is matched on import ("Stimmlage",
  "Range", "Voice") and printed on the mic cards. The demo musical has ranges for its cast.
- Mic plot: who is on stage when. Bright cells are scenes on stage; between two scenes of the same
  performer the transmitter's cell stays faint with a coloured bar and the role name: off stage, still
  wearing the transmitter (channel down). The same in the printed mic plot, with a line in its legend.

## 0.2.0

- New start screen in the style of the other suite apps: a blueprint backdrop with a stage plan,
  big cards for New project and Open project (and Recover, when an untitled project was not saved),
  recently opened projects with their folder and date (missing ones are marked, the list can be
  cleared). The demos moved to the corner at the bottom.
- New project asks for the production name and a location (Documents/Blueprint by default) and makes
  a folder of its own with the project file in it, saved right away.
- File menu: Start screen, New project, Open, Open recent, Save, Save as, Close project.
- `.blueprint` files open when dropped on the window or opened from Finder (macOS) while Blueprint
  is running.

## 0.1.0

- Import and export (M6): every table imports rows from CSV, TSV, text (UTF-8, UTF-16 or Windows-1252,
  the delimiter is guessed) and spreadsheets (XLSX, XLS, ODS). The columns are matched by their
  titles (English and German) and can be changed before importing; values that do not fit are
  listed, and one undo takes the import back. Every table exports as CSV.
- Production pack: a cover with the contents and the chosen prints (each with its own paper and
  theme) in one PDF.
- Exchange file for the live tools of the Showtime Suite (`.showtime.json`, version 1): channel
  names, patch, mic plan per scene and DCAs. Described in `docs/blueprint/exchange-format.md`.
- More plans (M5): stage plot (symbol library, grid, snap, drag, turn, inputs linked to the patch with
  channel badges, PNG export), run of show (times follow on), contacts (add the cast), packing list
  (counted from patch and mic plan, packed marks kept), intercom / radio (channels, who talks or
  listens), free tables (Text, Number, Time, Duration, Check box, Choice, Colour columns). Every plan
  prints in the three themes; the band demo has one of each.
- First version: the groundwork. Start page (new, open, recent, recovery of an unsaved project),
  navigation for the production data, master data and (later) the plans.
- Project file `.blueprint` (JSON with a schema version), atomic saving with backups, autosave every
  20 seconds and recovery after a crash, undo and redo.
- Master data: production, cast, roles with casting (lead, alternate, cover, swing), scenes,
  transmitters, capsules and locations.
- Table editor: keyboard (arrows, Tab, Enter, typing), multiple selection, reorder by dragging,
  copy and paste with Excel / Numbers (TSV), colours per row, context menu.
- Packaging for macOS (DMG), Windows (Inno Setup) and Linux (tar.gz); `release.sh` with a dry run.
- Mic plan: matrix scene × transmitter with colours per performer, the usual transmitter per role
  (plus a B transmitter for A/B miking) and exceptions typed straight into the matrix (role or
  performer names), who is on stage per scene.
- Performers: capsule, B capsule and position per person, the transmitters they wear over the show.
- Swaps worked out from the plan with the time there is (from scene start and length), where and
  who swaps; casts of the day (double casting, cover and swing shows) change who wears what.
- Spares: "Swap in the spare" moves a broken transmitter's whole plan to a spare and marks it
  defect.
- DCA programming per scene ("Label: Role, Role", desk channels follow from the plan), battery
  plan, frequency list by band.
- Checks: transmitter on two people at once, role on stage without a mic or without a performer,
  one person in two roles at once, swap too short (configurable), spare or defect transmitter in
  the plan, duplicate frequencies, optional third order intermodulation. Problems are framed red in
  the tables and listed under Checks with a jump to the place.
- Printing with embedded Typst and its own fonts (Inter, JetBrains Mono, Source Serif): mic plot
  (wide plans split over pages, scene columns repeated), mic cards to cut out, swap list, frequency
  list, DCA sheet, battery plan. A4, A3 and Letter, portrait or landscape, themes Stage, Technical
  and Save ink, head and foot with production, venue, revision and page numbers. Preview in the app,
  PDF export.
- Revisions: "Issue Rev N" stamps the prints; the mic plot marks what changed since the revision
  before.
- Demo project "The Lighthouse Keeper" (start page): 12 performers, 15 scenes, 16 transmitters with
  2 spares, swaps, A/B miking, two casts of the day.
- Scenes: a column for the roles on stage; capsules can be marked as spares.
- Setlists: a song library (title, key, tempo, length, lead vocal, line-up, light and sound cue,
  colour, notes) and any number of setlists that use its songs, so a change shows everywhere.
  Titles typed into a setlist go into the library. Special entries: break, announcement,
  changeover, encore. Transitions gap, attacca and segue; start time and gap per setlist give the
  time of day of every entry, set lengths, music time, total and end. Duplicate a setlist (e.g. for
  a shorter festival set), a logo per setlist.
- Setlist prints on one page with the type as large as fits (warning when it does not fit even at
  the smallest size): themes Stage (big titles and keys for the floor), Technical / FOH (times,
  tempo, line-up, cues) and Elegant (serif, centred).
- Demo band show "Northbound Static" (start page): 16 songs, a club show and a festival set.
- Patch: devices at the locations (stageboxes, I/O racks, consoles, splitters, amps, recorders,
  IEM transmitters) with their port counts and connectors, lines between them (multicore, Dante,
  AES50, MADI, AVB, AES/EBU) with channel count and cable label.
- Input patch: channel, name, source, mic or DI, stand, 48V, player, stagebox and port, line and
  line channel (an analog multicore uses the port; a stagebox with one line uses it), one column
  per desk and recorder for splits, and the whole signal path. New rows follow on from the row
  above; known condenser mics switch 48V on.
- Output patch: desk bus or matrix, line, device and port, where it goes (PA, monitor, IEM,
  recording, broadcast), for whom and the mix notes.
- Patch checks: a port or desk channel used twice, two signals on one line channel, a port, desk
  channel or line channel above the count, a full line, an input that reaches no desk, an output
  that goes nowhere, a condenser mic without 48V. Listed under Checks with the mic plan.
- Patch prints: input list, a page per stagebox to tape on, output list, monitor / IEM list per
  musician, cables and stands counted from the patch as a packing list, scribble strips for the
  desks and port labels for the stageboxes.
- The demo band show has a full patch: 26 inputs on two stageboxes, split to FOH, monitors and the
  recording, 12 outputs.
- Tables: the menu button of a choice cell no longer blinks when the pointer moves onto it, and an
  open menu stays put when the pointer leaves the cell.
