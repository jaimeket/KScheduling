# KScheduling: Implementation Plan (`plan.md`)

Step 2 of `idea.md`. It turns the research in [program.md](program.md) into a build order: tools, architecture, milestones, and testing. Feature names and priorities (P0/P1/P2) refer to `program.md` §3. Decisions already made (program.md §9) are treated as fixed:

- Rust, **MIT** license, open source.
- GUI, colors and logos follow **KDCP** (`../KDCP`).
- Keep **MMS terminology and shortcuts**.
- **English first**, with all text in [locales/en.toml](locales/en.toml).
- **No multi-user editing.**
- **`.mmsx` import is a future feature** (no sample files yet), so we use our own open file format.

---

## 1. Guiding principles

1. **Model first, UI second.** The scheduling logic (strips, days, DOOD, conflicts) is a pure Rust library with no UI dependency. It is testable in milliseconds and usable from a CLI.
2. **Derived data is never edited.** Shooting days, dates, DOOD, conflicts and totals are computed from the document. The UI only changes the document through **commands**.
3. **Every change is a command.** This gives undo/redo for free from day one. Retrofitting it later is very expensive.
4. **Bottom-up, always runnable.** Each milestone ends with something a person can open and use. No long stretches without a working app.
5. **One layout engine for screen and print.** The strip designer drives the Board on screen and the reports on paper. Build it once.
6. **Match MMS behaviour, not MMS code or assets.** We work from the observed behaviour documented in `program.md`. We copy no EP text, artwork or file formats we have not been given the right to read.
7. **Reuse KDCP.** Same workspace conventions, same `Tokens` theme structure, same brand pipeline, so the two apps feel like one family.

---

## 2. Tools and dependencies

### 2.1 Toolchain (same as KDCP)

| Item | Choice |
|---|---|
| Language | Rust stable, edition 2024, `rust-version = "1.88"`, `rust-toolchain.toml` with `rustfmt` and `clippy` |
| Workspace | Cargo workspace, `resolver = "3"`, crates under `crates/`, binaries under `apps/`, plus an `xtask` crate |
| License | MIT, `LICENSE` file, `license = "MIT"` in every crate |
| CI | GitHub Actions: `fmt --check`, `clippy -D warnings`, `test`, build on macOS, Windows and Linux |
| Lint policy | `#![forbid(unsafe_code)]` in all crates except where a dependency needs it (none planned) |

### 2.2 Dependencies (versions pinned to what KDCP already uses where it overlaps)

| Purpose | Crate | Notes |
|---|---|---|
| GUI | `egui` + `eframe` (0.36) | Same as KDCP, with `persistence` for window state |
| UI tests | `egui_kittest` (snapshot) | Same as KDCP |
| SVG / brand art | `resvg`, `tiny-skia`, `usvg` | Same as KDCP's `brand.rs` |
| Serialization | `serde`, `serde_json` | Document format |
| Errors / logging | `thiserror`, `anyhow`, `tracing`, `tracing-subscriber` | As KDCP |
| IDs | `uuid` (v4) or a small integer-ID newtype | See §3.2 |
| Dates | `jiff` | Time zones are not needed. Civil dates and weekday math are. |
| Container | `zip` (deflate) | `.ksched` = ZIP of JSON and images (§3.3) |
| Images | `image` (png, jpeg) | Element and scene images |
| Hashing | `blake3` | Content-addressed images, backup dedupe |
| File dialogs | `rfd` | Open/save |
| Directories | `dirs` | Locale folder, backups, preferences |
| XML | `quick-xml` | Final Draft `.fdx` import |
| i18n | `toml` + a small in-house loader (§3.6) | Reads `locales/*.toml` |
| PDF | candidates: `krilla`, `pdf-writer`, `printpdf` | Decide in the M7 spike (§6) |
| Excel | `rust_xlsxwriter` | Report export |
| Text shaping | egui's built-in plus `ab_glyph` (as KDCP) | PDF font embedding needs a bundled font with a permissive license |
| Property tests | `proptest` | DOOD, day-break, undo |
| Snapshot tests | `insta` (+ `egui_kittest`) | Reports and UI |

All dependencies must have MIT, Apache-2.0 or similarly permissive licenses. A `cargo-deny` check in CI enforces this.

### 2.3 Assets

- **Brand (decided):** two separate identities, kept in `assets/brand/`, exactly as in KDCP.
  - **KScheduling app icon:** `kscheduling-icon.svg` (supplied by the owner, from `img/icono.svg`). It is the app's identity everywhere: Dock/taskbar and window icon, packaged app icon, header bar (as a tinted mark, derived from the same artwork and tinted with the accent so it is never black on black) and empty states. `cargo xtask icons` generates the icon set (256 px window icon on the Apple icon grid) and the cropped mark.
  - **Ketcom logo:** `logo.svg` and `logo-simple.svg` (copied from KDCP, `color.md` alongside). Shown **only in the About page** (and credits), never as the app icon.
- **Fonts:** one UI font and one print font, both with licenses that allow bundling (e.g. an OFL typeface). Needed for consistent PDF output.
- **Attribution:** `ATTRIBUTION.md`, carrying forward KDCP's FilmCraft credit wherever its layout code is reused.

---

## 3. Architecture

### 3.1 Workspace layout

```
KScheduling/
├── Cargo.toml  rust-toolchain.toml  rustfmt.toml  LICENSE  ATTRIBUTION.md
├── program.md  plan.md  idea.md
├── locales/                  en.toml  (+ any user translations)
├── assets/brand/             logos, icon, color.md, generated/
├── apps/
│   ├── kscheduling/          the GUI binary
│   └── ksched-cli/           headless: import, report, validate (P1)
├── crates/
│   ├── ksched-core/          document model, IDs, commands, undo/redo. NO UI.
│   ├── ksched-engine/        derived data: days, dates, DOOD, conflicts, totals
│   ├── ksched-io/            file format, templates, .fdx/.sex import, backups
│   ├── ksched-i18n/          locale loading, key lookup, fallback, plurals
│   ├── ksched-layout/        strip/report layout model + rendering to a draw list
│   ├── ksched-report/        report definitions, PDF and Excel back-ends
│   ├── ksched-ui/            Tokens, theme, brand, shared widgets
│   ├── ksched-screen-breakdown/   Breakdown screen
│   ├── ksched-screen-board/       Board + strip designer
│   ├── ksched-screen-calendar/    Calendar
│   ├── ksched-screen-dood/        DOOD
│   ├── ksched-screen-elements/    Elements manager
│   ├── ksched-screen-reports/     Reports tab
│   └── ksched-testkit/       fixtures, sample schedules, assertions
├── testdata/                 sample scripts (.fdx), golden reports, DOOD cases
└── xtask/                    icons, i18n key check, release packaging
```

Dependency direction (no cycles, UI is a leaf):

```
ksched-core ◄── ksched-engine ◄── ksched-layout ◄── ksched-report
     ▲                ▲                 ▲                ▲
     └── ksched-io    └────────── screens ──────────── apps/kscheduling
                          ksched-ui, ksched-i18n used by all screens
```

### 3.2 Document model (`ksched-core`)

Implements `program.md` §2. Key choices:

- **Arena/ID model.** Each entity type has a typed ID (`SheetId`, `ElementId`, `CategoryId`, `BoardId`, `SubBoardId`, `BannerId`, `DayBreakId`, `EventId`, `RedFlagId`). Entities live in maps (`IndexMap` or sorted `Vec` + index) owned by the `Schedule`. Sheets reference elements by ID, never by name. This makes merge, rename, move-to-category and find & replace safe.
- **Sheet is the source of truth**; a Sub-Board holds an **ordered list of items**: `Strip(SheetId) | Banner(BannerId) | DayBreak(DayBreakId)`. This mirrors MMS, where banners and day breaks are movable like strips and the Boneyard is just a Sub-Board with a flag.
- **Header categories are elements.** Set, Location, Unit, Episode, Script Day, Sequence, I/E and TOD are stored as built-in categories whose elements carry counts, images, DOOD rows and red flags, as in MMS.
- **Value types** with validation: `PageCount` (whole pages + eighths, rolls over past 8), `ClockTime` (HH:MM for Shoot Time, Sunrise 00–11, Sunset 12–23), `ScreenTime` (MM:SS), `BoardId` (number or alphanumeric, lockable). Unlike MMS, Shoot Time and Screen Time are **validated**.
- **Schema versioning:** every file carries `format_version`. Migrations live in `ksched-io`.

### 3.3 File format (`ksched-io`)

Our own open format, so it can be documented and diffed:

- `.ksched` = ZIP containing `schedule.json` (the model), `images/<blake3>.<ext>` (content-addressed), and `meta.json` (format version, app version, created/saved times).
- Pretty-printed, stable key order, so files diff cleanly in Git.
- Templates `.kstemplate` use the same container with scenes, strips, boards, locations, sets, episodes and red flags cleared, and categories, designs and colors kept (matches `program.md` §3.1).
- Layout files: `.kslayout` (board) and `.ksreport` (report), as JSON.
- **Pluggable readers.** A `Format` trait (`detect`, `read`, `write`) so that future readers slot in without touching the core:
  - `.fdx` (P0), `.sex` (P1)
  - `.mmsx` (**future**, blocked on sample files)
  - `.msd` (P2), `.mbl` export (P2)
- **Autosave and backups:** write to a temp file and rename atomically. Keep N versioned local backups under the user data folder (our replacement for EP Cloud Backup).

### 3.4 Engine (`ksched-engine`)

Pure functions of `&Schedule` (plus a cache). Outputs:

| Output | Depends on |
|---|---|
| **Shoot calendar** per Sub-Board: day number and date for each Day Break | Start date, working week, off days, holidays, day break order |
| **Day totals**: pages, estimated time, screen time, element quantities, earliest sunrise, latest sunset | Strips between day breaks |
| **Auto day-break** proposals (by page eighths, shoot time or screen time) | Strip order, limits. Returns a *proposal* so the UI can preview it before replacing breaks. |
| **DOOD grid** per Sub-Board and category | Shoot calendar, element rules (hold, drop/pickup), events, holidays |
| **Conflicts** (same active element, same day, 2+ Sub-Boards of a Board) | Shoot calendars of all Sub-Boards in a Board |
| **Red-flag hits** (flagged element scheduled on a flagged date) | Red flags, shoot calendar |
| **Linked-element expansion** | Link graph, episode scoping, retroactive flag |
| **Daily quantity** (Daily and Full) | Category flags, element quantities |

Incremental recompute: cache keyed by Sub-Board, invalidated by the commands that touch it. Start simple (recompute on change) and optimise only when a profile shows a problem. A 600-scene film should recompute in milliseconds.

### 3.5 Commands and undo (`ksched-core`)

- `Command` trait: `apply(&mut Schedule) -> Inverse` where the inverse is itself a command (or a stored delta). Compound commands group multi-step actions (e.g. auto day-break = remove all + insert N).
- A `History` with undo/redo stacks, and a "dirty" marker for save.
- Every UI action goes through `Schedule::execute(cmd)`. Direct mutation from the UI is not allowed (enforced by visibility: model fields are `pub(crate)`, reads go through accessors).
- **Property test:** for any random command sequence, applying then undoing everything returns the original document.

### 3.6 Internationalisation (`ksched-i18n`)

Implements the decision to keep all text in editable files.

- `locales/en.toml` is embedded in the binary (`include_str!`) as the guaranteed fallback. Other `.toml` files are discovered at runtime from `<user data dir>/KScheduling/locales/` and the app folder.
- API: `t!("board.boneyard")`, `t!("files.import_done", count = 3)`. Keys are dotted paths (`table.key`). Named placeholders use `{name}`. Plurals pick `key_one` / `key_other` (extensible with `_zero/_few/_many`).
- **A missing key falls back to English and logs once.** A missing English key is a build error.
- Language picker in Preferences, with a **"Reload translations"** button so edits show without restarting, and a **"Show keys"** debug mode.
- **`cargo xtask i18n-check`** (runs in CI):
  - every `t!("…")` key used in the code exists in `en.toml`,
  - no hard-coded user-facing literal in UI crates (lint),
  - every locale's placeholders match English,
  - reports unused and untranslated keys.
- Strip colors, shortcuts and file extensions are *not* translated. Shortcuts stay as in MMS and are displayed with platform symbols.

### 3.7 Layout and rendering (`ksched-layout`, `ksched-report`)

- **Cell-grid model:** a layout is up to four rows × N columns of cells. Each cell holds a field (Scene #, Set, Element(category), ID List(category), Custom Text, …), alignment, font size and merge flags (vertical or horizontal, never both).
- The model renders to a **draw list** (rectangles, text runs, lines, images) with absolute positions in points. Three back-ends consume it:
  1. egui (Board and preview),
  2. PDF,
  3. a test back-end (text dump) for snapshot tests.
- Shared **layout library**: Board layouts and the One-line Schedule report read and write the same set, as in MMS.
- Report definitions (`program.md` §3.10) are data (`ReportDef`: type, board/sub-board, date range, filters, layout, header layout) and a `build(&Schedule, &ReportDef) -> Document` function. Excel export walks the same intermediate document.

### 3.8 UI (`ksched-ui` and screens)

- **`Tokens`** copied from KDCP's structure with KDCP's palette (yellow `#EFC041`, black `#1A171B`, white; extras in `program.md` §7). Dark theme only for the app. A separate **print theme** (white paper, black text) for reports.
- **Strip colors are data, not theme.** Defaults are a conventional palette (day/night × int/ext) editable by the user and stored with the schedule and templates. A contrast helper warns when a strip color is unreadable on the dark board.
- **Screens** are separate crates implementing a small `Screen` trait (`ui(&mut self, ctx, &mut AppState)`), as KDCP's `Mode`. The app shell owns the tab bar (Breakdown, Board, Calendar, DOOD, Elements, Reports), the Board/Sub-Board selector, the global Conflicts & Red Flags flyout, and the split-screen host.
- **Virtualised board:** only visible strips are laid out, so thousands of strips scroll smoothly.
- **Keyboard first:** shortcuts exactly as MMS (Ctrl/Cmd+B banner, X/C/V, Delete/Backspace, N/O/S, Enter in Quick Add), kept in one table (`shortcuts.rs`) so they are testable and displayable in menus.

---

## 4. Milestones

Each milestone ends in a runnable, tested state. Sizes are relative (S ≈ days, M ≈ 1–2 weeks, L ≈ 3–5 weeks, for one full-time developer) and are estimates, to be revised after M1.

### M0: Foundation (S)

- Workspace, toolchain, CI, license, `cargo-deny`, lint rules.
- `ksched-ui`: `Tokens` and theme ported from KDCP, brand pipeline (KScheduling icon and mark via `xtask icons`; Ketcom logo in About only).
- `ksched-i18n` with `en.toml` embedded, `t!` macro and `xtask i18n-check`.
- Empty app window with header bar with the KScheduling mark, tab bar, and About with the Ketcom logo. Snapshot test for the shell.
- **Exit:** `cargo run` shows the branded shell with translated tab names. CI is green on three OSes.

### M1: Core model, commands, file I/O (M)

- Entities and IDs, value types with validation (`PageCount`, `ClockTime`, `ScreenTime`, `BoardId`).
- 24 built-in categories and built-in header categories; default Day/Night and Int/Ext elements with colors.
- Command/undo framework with property tests.
- `.ksched` read/write (ZIP + JSON), atomic save, autosave, local backups, `format_version`.
- Templates (save as, new from).
- `ksched-testkit` with a hand-built sample schedule.
- **Exit:** a CLI test creates, edits, undoes, saves and reloads a schedule byte-for-byte.

### M2: Script import and Breakdown (M)

- `.fdx` import (`quick-xml`): scene headings → sheets (I/E, Set, TOD, Scene #), speaking characters → Cast Members elements. New sheets go to the end of the Boneyard of every Board. Matching to existing elements by name (case-insensitive).
- Breakdown screen:
  - sheet header editor (all 17 fields, drag-reorder),
  - category panels with Hide Empty and drag-reorder,
  - **Quick Add** (type-ahead, "+ ADD", pick or create category),
  - New/Duplicate/Merge/Delete sheet, previous/next/first/last.
- Elements screen: add/edit/delete, merge, move to category, Board ID (auto, lock, renumber), per-category properties schema.
- **Exit:** import a real screenplay and break down a few scenes by keyboard alone.

### M3: The Board (L)

- Boards, Sub-Boards, Boneyard, board selector (add, rename, duplicate Board, delete, reorder).
- Strips: select (single, multi), drag-drop with drop line, cut/copy/paste, Move To, Merge, Delete (cross-board warning), sort (up to 3 fields), Board Find.
- Banners (Ctrl/Cmd+B, text, size standard/thin, duration) and Day Breaks (single and automatic with preview, remove all) with Shoot Day strips.
- **Strip Designer v1:** field drag onto a grid, up to 4 rows, column resize, alignment, font size, lines, cell merging, strip colors by I/E and TOD. Layout create/duplicate/delete.
- Engine: day totals and the shoot calendar (start date, working week).
- Virtualised list, View menu (Total Strips, Banners, Shoot Day).
- **Exit:** schedule a feature-length script into shoot days on screen, with correct day totals.

### M4: Calendar and DOOD (M–L)

- Calendar tab: start date, working week, off days, holidays, month navigation, Today, Go-to-Date, drag strips onto dates (split view), calendar strip designer, estimated time per day.
- Events (all six types) with date ranges, colors and elements.
- DOOD engine with the full rule table from `program.md` §3.7 and its UI (vertical and horizontal view, sorting by up to four rules, hold and drop/pickup dialogs, category defaults).
- **This milestone has the highest logic risk.** Build the rule engine test-first from a table of cases (§5.2).
- **Exit:** DOOD for Cast Members matches hand-worked examples for every code (W, SW, WF, SWF, H, WD, PW, TR, FT, R, `/`, M).

### M5: Reports and printing (L)

- Spike first: choose the PDF library and font embedding (a week at most).
- `ReportDef` and the draw-list pipeline. Reports in priority order:
  1. One-line Schedule,
  2. Shooting Schedule,
  3. DOOD Report and DOOD Summary,
  4. Daily Category Total,
  5. Breakdown Report (by strip, by day),
  6. Calendar Report,
  7. Element List and Element Detail.
- Header layouts from Production Info, line and font settings, date range, Sub-Board selection, page-break modes. PDF export and system print. Excel export for the reports that support it.
- Board print and export (All / Selected).
- **Exit:** a one-line schedule, shooting schedule and DOOD that a real AD would accept on paper.

### M6: Multi-unit, conflicts, red flags (M)

- Red Flag types (add/delete/reorder, color), element × date × type × note, standard and list calendar views, multiple flags per element per day.
- Conflict detection across Sub-Boards, the global flyout, icons on Board, Calendar and DOOD, with the visibility toggles per layout.
- Conflict Report, Red Flag Report, and multi-Sub-Board one-line output (one PDF, unit banners).
- Element Linking (episode scoping, retroactive), Advanced Find & Replace (split-screen), split-screen host (Breakdown/Board, Board/Board, Calendar/Board, Images).
- **Exit:** two units shooting in parallel with a deliberately double-booked actor flagged correctly.

### M7: Interchange and polish (M)

- `.sex` (tagged script) import: needs a Final Draft Tagger or Final Draft export to study (§7). Falls back gracefully when the structure is unrecognized.
- Layout files (`.kslayout`, `.ksreport`) save and load, with the missing-category warning.
- Images: element and scene images, Breakdown/Images and Board/Images panes, Element Detail image.
- One-line Vertical with the cast ID grid.
- Preferences (language, week start, date format, shortcuts display), "Reload translations", accessibility pass (focus, contrast, keyboard reachability).
- Performance pass on a 600-scene and a 10 × 60 series schedule.
- **Exit: v1.0 release candidate.**

### M8: Packaging and release (S): macOS only

Windows and Linux packaging are moved to **Future** for now. The code and CI still build and test
on all three systems.

- `cargo xtask package-macos`: `KScheduling.app` (icon made from the brand SVG, `Info.plist`,
  translations, sample, license) and a `.dmg`. Ad-hoc signed by default; Developer ID signing and
  notarization through `KSCHED_SIGN_IDENTITY` and `KSCHED_NOTARY_PROFILE`
  ([docs/packaging.md](docs/packaging.md)).
- `cargo xtask sample` and `cargo xtask icons`.
- Docs: [README](README.md), [user guide](docs/user-guide.md), [file format](docs/file-format.md),
  [translation guide](docs/translation-guide.md), [packaging](docs/packaging.md),
  [contributing](CONTRIBUTING.md).
- Sample schedule (*Night Train*, File > Open Sample Schedule) and a sample Spanish translation
  that proves the pipeline end to end.
- A release workflow for tagged builds (`.github/workflows/release.yml`).
- **Exit:** a signed disk image that opens on a clean Mac. *Ad-hoc signing and the disk image are
  verified here; a Developer ID build and notarization need your Apple credentials.*

### Future (not scheduled)

- **Windows:** installer (MSI or MSIX, signed), `xtask package-windows`, a release job.
- **Linux:** AppImage or Flatpak, desktop entry and icons, `xtask package-linux`, a release job.
- **macOS extras:** a universal (arm64 + x86_64) binary, opening `.ksched` by double-click in
  Finder (file association and the open-document event), automatic updates.

- **`.mmsx` import**, blocked on obtaining sample files from the project owner (see §7). Plan when samples exist: study the container, write the reader behind the `Format` trait, add golden tests built from real files, then consider export.
- MMS 6 `.msd` import and export, `.mbl` budget export for Movie Magic Budgeting.
- Optional, local, opt-in script auto-tagging.
- Mobile read-only viewer.

---

## 5. Testing strategy

### 5.1 Layers

| Layer | Tool | What it covers |
|---|---|---|
| Unit | `cargo test` | Value types (eighths rollover, time ranges), ID handling, each command |
| Property | `proptest` | Undo restores state, day-break auto-insert invariants (no day exceeds the limit unless a single strip does), DOOD counts (W+H+… consistent), board ordering stays a permutation |
| Table / golden | fixtures in `testdata/` | DOOD cases, report output (text dump of draw list), `.fdx` import of sample scripts |
| UI snapshot | `egui_kittest` | Board, Breakdown, DOOD screens in the KDCP theme |
| i18n | `xtask i18n-check` | Keys, placeholders, no hard-coded strings |
| Round-trip | `ksched-io` | Save → load → save is identical; old format versions migrate |
| Performance | `criterion` | Recompute time, board scroll with 5,000 strips |
| Manual | checklist per milestone | Compared against `program.md` features and, when possible, a real MMS install |

### 5.2 Verification against MMS

Because MMS is closed, correctness comes from **the manual's described behaviour plus real use**. Concretely:

1. Every rule in `program.md` §3.7 (DOOD) becomes a named test case before its code is written.
2. Where the manual is silent (§10 of `program.md`: auto day-break, first-available-slot for drops, shoot-day numbering with banners), implement the most natural reading, document the choice in `docs/behaviour-notes.md`, and **mark it as unverified** until checked against a real MMS or by an experienced scheduler.
3. Ask for a **review session with an experienced AD or scheduler** after M3 and again after M5. This is the cheapest way to catch semantic mistakes.

---

## 6. Risks and mitigations

| Risk | Impact | Mitigation |
|---|---|---|
| Strip and report designers are a layout engine in their own right | Schedule slip | One shared draw-list engine, built early (M3), reused by reports. Cut features (4 rows → 2) before cutting correctness. |
| DOOD edge cases differ from production expectations | Wrong schedules | Test-first rule table, scheduler review, behaviour notes (§5.2) |
| PDF generation in Rust is less mature than the GUI stack | M5 slip | Time-boxed spike at M5 start; keep the draw list backend-agnostic so the library can be swapped |
| Virtualised, drag-and-drop board is hard in immediate-mode egui | Poor UX with large schedules | Prototype a 5,000-strip board in M0 or M1 as a throwaway spike. If egui cannot do it well, wrap a custom scroll widget. |
| Legal: EP trademark, copied content | Takedown | No EP artwork or text, "compatible with" wording only, own file format. Keep `utils/mms-docs/` out of the repository (add to `.gitignore`) as it is EP-copyrighted. |
| `.sex` and `.mmsx` formats unknown | Interchange delayed | Pluggable readers. `.fdx` first (plain XML). `.mmsx` explicitly deferred. Reverse-engineering only with lawful samples and after checking local law and license terms. |
| Scope creep from MMS's long feature tail | Never ships | Strict P0/P1/P2 tiers. v0.1 = M0–M4 plus basic M5. |
| Translation keys drift as UI grows | Hard-coded strings | CI `i18n-check` from M0 |

---

## 7. What we need from you

1. **Sample files:** `.mmsx` (future), `.msd`, and a `.sex` or Final Draft Tagger output when you can get them. Also a couple of real `.fdx` screenplays (any script you are free to use) for import tests.
2. **A scheduler to review** after M3 and M5, if you can arrange one.
3. ~~App icon~~ **Done:** `assets/brand/kscheduling-icon.svg`. Still to confirm: the header mark is derived from it by cropping the artwork (as KDCP's `kdcp-mark.svg`). If you want a different header mark, supply an SVG.
4. **Name check:** "KScheduling" in the binary, window title and `en.toml`, with "Ketcom Scheduling" in About.

---

## 8. Immediate next steps

1. Create the git repo, workspace skeleton, and CI (M0).
2. Port KDCP's `Tokens`, theme and brand pipeline into `ksched-ui`.
3. Add `ksched-i18n` loading `locales/en.toml`, plus `xtask i18n-check`.
4. Run the 5,000-strip virtual board spike in egui.
5. Start `ksched-core`: IDs, value types and the command framework (M1).

---

## 9. What changed while building (decisions and deviations)

- **XML:** `roxmltree` instead of `quick-xml` (it resolves entities for us).
- **PDF:** `krilla` (spike result, M5); print font Liberation Sans; text measured with `ab_glyph`
  at the em size. Excel: `rust_xlsxwriter`. Images: `image` (PNG and JPEG only).
- **Dates:** `jiff`, civil dates only. Date format and week start are preferences.
- **Header categories** (Location, Unit, Sequence, Episode, Script Day) are plain text on the sheet,
  not elements of built-in categories as in MMS. Revisit if scheduling by them is needed.
- **Linking** is materialised (adding A to a sheet adds B), not expanded at read time.
- **`.sex` import** reads scenes and cast only; tags need a real sample (see `docs/behaviour-notes.md`).
- **Saved report and layout files** are `.kslayout` and `.ksreport`; saved reports are not stored
  inside the schedule.
- **Not built:** cell merging and line styles in the strip designer, a calendar strip designer,
  pictures in reports other than Element Detail, an in-app print dialog (Print opens the PDF).
- Every scheduling rule the manuals leave open is listed in `docs/behaviour-notes.md` with its
  status. Anything marked *unverified* should be reviewed by an experienced scheduler (plan §5.2).
