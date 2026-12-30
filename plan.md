# KScheduling: Implementation Plan, phase 2 (`plan.md`)

Phase 1 (milestones M0 to M8) is built: a working app with boards, breakdown, calendar, DOOD, red
flags, reports, PDF/Excel export and a macOS package. This plan covers **phase 2: making it
professional**. It has three goals:

1. **Work and look like MMS**, so an assistant director who knows MMS can sit down and use it.
2. **Close the feature gaps** against MMS 10.16, the current version.
3. **Be safe to run a real production on**: autosave, backups, templates, printing, signed releases.

The phase 1 plan is in git history (`git show 371aeea:plan.md`). Section numbers §2.3, §3.2 to §3.8
and §5.2 keep their meaning, because code comments cite them.

Decisions that stay fixed: Rust, MIT, our own open file format, MMS terminology and shortcuts,
English first with all text in `locales/`, single user (no multi-user editing), and no EP code, artwork,
text or logos.

---

## 0. Starting point

### 0.1 What the reference material is worth

| Source | What it is | How far to trust it |
|---|---|---|
| Official MMS manual (`utils/mms-docs/`, 10.15a; live site, 10.16) | EP's own documentation | **Authoritative.** Wins every disagreement. |
| `_guides etc/UI/` | Five small screenshots: Board, Breakdown, Calendar, DOOD, and MMS 6 | Authoritative for layout. Too small to read exact sizes or colours. |
| `_guides etc/01_Guides`, `MMS27_Master_Engineering_Edition` | Unofficial, generated study notes | Good for workflow, colour conventions and media types. Wrong in places (§0.2). |
| `04_mms_engine_simulator.py` | An unofficial model of the DOOD and conflicts | Useful as a second opinion. Not real MMS output. |
| *Midnight Express* samples (`.sex`, CSV, JSON, PDF, XLSX) | One six-scene invented film in several formats | Good fixture: the inputs and expected totals agree with each other (12 2/8 pages, 3 days). |
| `Midnight_Express_Schedule.mmsx` and `.sex` (comparison bundle) | From the same study kit | **Not evidence of the real formats.** The `.mmsx` claims to be made by MMS 10.16.13 but holds only a 5 KB invented-looking JSON, with no layouts, calendar settings or reports. EP's own demo file is not a ZIP at all, so this one is invented. Do not build an importer on it. |
| `Wonderful-Life-Demo-V7.mmsx` | EP's official demo schedule | **Genuine, but not readable by us.** It starts with the signature `MMS2`; the rest is indistinguishable from random data, matches no common compression, and is almost certainly encrypted. Opened in MMS, it is our best reference schedule (§5.3). |
| `sample-01.fdx` | A real Final Draft document, one scene | **Trustworthy.** It imports correctly today and confirms that `Length="2/8"` means pages and eighths. It has no scene number, tags or revisions, so those stay untested. |
| MMS 10.16.13, in `/Applications` | The real program | The best way to settle open questions, by using it (§5.3). |

### 0.2 Where the guides and the manual disagree

| Topic | Guides say | Manual says | We do |
|---|---|---|---|
| Cmd/Ctrl+B | Inserts a Day Break | Inserts a **Banner** | Banner (already correct) |
| Shift+Cmd/Ctrl+B | Banner in one guide, Unit Banner in another | **Unit Banner** (10.16) | Unit Banner |
| Day Break shortcut | Cmd/Ctrl+B | None documented | Button, arrow menu and right-click. No invented shortcut. |
| Where a drop goes | The single *longest* gap | The *first available slot* | **First qualifying gap.** Today we drop every qualifying gap, so this changes (§3.4). |
| Drop days | `D` in every cell of the gap | `WD` / `SWD` on the last work day, gap not tallied | Manual (already correct) |
| `/` holiday before start or after finish | Shown on every row | Not shown | Manual (already correct) |
| TR, FT, R totals | Separate from Worked | Added to **Worked** | Manual (already correct). Total = Worked + Held. |
| Element on both units | Any element conflicts | From 10.16, Int/Ext, Day/Night, Script Day, Unit, Sequence and Episode never raise conflicts. Set and Location do. | Manual, once header fields are elements (§3.2) |

### 0.3 What the app lacks today

Checked in the code. All 251 existing tests pass, so this is missing scope, not breakage.

| Area | Gap |
|---|---|
| **Data safety** | No autosave, no backups, no crash recovery. Phase 1 planned them, but they were never built. |
| **App basics** | Templates work only from the command line. No Home screen, recent files, second open schedule, Help or shortcut list. |
| **Look** | One dark theme with faint field borders (1.3:1). Several screens hard-code colours. MMS has denser toolbars, flat tables and the same controls in the same place on every screen. |
| **Navigation** | Red Flags is a dialog, not a tab. Split screen has no swap or collapse button. |
| **Model** | No element **quantities** (35 passengers). No "Use in Daily Qty". Location, Unit, Episode, Script Day and Sequence are plain text, so they have no DOOD, images, links or red flags. No Omitted status. |
| **Board** | No Unit Banners. Shoot strips cannot be copied. No designer for Day Break, Shoot Day or Banner. No cell merging, line styles, dragged borders or bold/italic. No daily element counts. |
| **Calendar** | No strip designer and no filter by category or element. |
| **Script import** | No script revisions. `.sex` accepts only XML, so the sample is refused ("not an XML file"). Final Draft tags are ignored. (Solved in M14; genuine `.sex` files, which are binary, after M15.) |
| **Reports** | No header layouts, cover page or footer designer, no element filter, no multi-unit merge by date, no saved custom reports in the schedule, no print dialog. |

---

## 1. Guiding principles

1. **Model first, UI second.** Scheduling logic stays in pure crates with no UI dependency.
2. **Derived data is never edited.** Days, dates, DOOD, conflicts and totals are computed.
3. **Every change is a command**, so everything can be undone.
4. **Always runnable.** Each milestone ends in an app someone can use.
5. **One layout engine** for the Board, its designers and the reports.
6. **Same workflow, own identity.** Match MMS's layout, terms and behaviour. Use our own icon, wording
   and drawn icons, and **Ketcom yellow, never MMS's blue**.
7. **The manual decides.** Anything it leaves open is recorded in `docs/behaviour-notes.md`.
8. **Never lose work.** A crash costs the user seconds, and opening an older file never damages it.

---

## 2. Tools and dependencies

### 2.1 Toolchain

Unchanged: Rust stable (edition 2024), Cargo workspace, `xtask`, CI on three systems.

### 2.2 New dependencies

| Purpose | Candidate | Notes |
|---|---|---|
| Native macOS menu bar | `muda` | **Not adopted in M10**, and not tried: the in-window menus are the same on every system and already carry the shortcuts. Look again in M16 if the owner misses the Mac menu bar. |
| Mac Roman text in `.sex` | `encoding_rs` | |
| Print dialog | Our own, over the system's `lp` command | No new dependency. Without it, the PDF opens in the default viewer. |

Licences stay MIT, Apache-2.0 or similar, checked by `cargo-deny`.

### 2.3 Assets

- App icon and Ketcom logo are used as before.
- **New:** 33 toolbar icons of our own, drawn as lines in code (`ksched-ui/src/icons.rs`) instead of SVG files, so they stay sharp at every size and take their colour from the theme.
- Fonts unchanged (Inter, JetBrains Mono, Liberation Sans for print).

### 2.4 Repository hygiene

**EP's application (124 files) and its coursebook PDF are committed to this repository**, in
`utils/course/`. The repository is private, which limits the exposure, but it must be clean before it
is ever shared or made public. `_guides etc/` is not committed yet and contains MMS screenshots.

1. **Done:** MMS moved out of the repository, to `/Applications`.
2. **Done:** `utils/course/` and `_guides etc/` are in `.gitignore`, and `utils/course/` is no longer
   tracked (staged, takes effect with the next commit).
3. The files stay in git history. Removing them means rewriting history and force-pushing. This is
   **not scheduled**. It is required before the repository goes public (§7).

We use MMS as any user would. We do not unpack or decompile it, or copy its resources.

---

## 3. Architecture

### 3.1 Workspace layout

The crates stay as they are. The Home screen lives in the app crate, because everything on it is an app
action. `ksched-ui` grows the shared
toolbar, table, field and dialog widgets that every screen uses. `ksched-screen-flags` becomes a full
screen.

### 3.2 Document model (`ksched-core`), format version 2

| Change | Detail |
|---|---|
| **Header fields become elements** | Set, Location, I/E, Time of Day, Unit, Script Day, Sequence and Episode become built-in header categories. Each sheet holds at most one element of each. This unlocks their DOOD rows, page and day counts, images, links and red flags. |
| **Assignments replace the plain element list** | `Assignment { element, quantity: Option<u32>, in_daily_qty: bool }`, with `in_daily_qty` on by default. |
| **Sheet status** | `Active` or `Omitted`. An omitted sheet keeps its number, goes to the Boneyard and counts for nothing. |
| **Script revision** | Colour and date on the schedule, and the last revision that changed each sheet. |
| **Unit Banner** | A `Banner` with a `unit`, naming a Unit element. (Planned as a new `Item`; it moves, copies and prints as a banner does, so it is one.) |
| **Banner style** | Font style, size, alignment and colour, beside the existing text, size and duration. |
| **Layouts hold five designs** | Strip, Day Break, Shoot Day, Banner, Unit Banner. Plus cell merging, bold/italic, vertical alignment, borders, line mode and style, scale-to-content, font colour. |
| **Saved reports and header layouts** | Stored in the schedule and carried by templates. |
| **Labels** | Shoot Day label and DOOD letter codes can be renamed per schedule. |
| **Category colour, order and element sort** | The colour is the bar on each Breakdown panel. |

### 3.3 File format (`ksched-io`)

- `.ksched` moves to `format_version: 2`. Version 1 files migrate when opened. The first save over a
  version 1 file keeps a copy of the original beside it.
- Migration turns each distinct Location, Unit, and so on into one element, matched ignoring case.
- **Autosave:** a recovery file written shortly after changes stop, outside the user's document. On the
  next launch after a crash, the app offers to restore it. Writing over the user's own file
  automatically is a separate preference, as in MMS.
- **Backups:** dated copies in the user data folder, thinned with age, with a "Restore a backup" list.

### 3.4 Engine (`ksched-engine`)

| Change | Detail |
|---|---|
| **Drop rule** | One drop per element, in the first qualifying gap. The rule is an engine parameter (`First`, `Longest`, `Every`) so that a check against real MMS is a one-line change. Not shown to users. |
| **Unit segments** | A Unit Banner totals the strips below it, down to the next Unit Banner or Day Break. Day Breaks still total the whole day. |
| **Daily quantity** | Day totals add quantities where "Use in Daily Qty" is ticked on the sheet. A `*` marks a total that leaves something out. A separate *Full* quantity counts everything. With the category's own switch off, the boxes are hidden and its totals are unaffected (10.16 manual, which corrects an earlier version of this row). |
| **Conflicts** | Header categories follow the 10.16 rule in §0.2. |
| **Omitted sheets** | Excluded from days, totals, DOOD and conflicts. |
| **DOOD for header categories** | Set, Location, Unit and Episode rows, plus a Total column. |

A full recompute is already fast enough (every screen draws in under 6 ms on a 600-scene film), so the
incremental index the guides describe is not planned.

### 3.5 Commands and undo

Unchanged. New commands cover quantities, status, unit banners, saved reports, and revision import as
one undo step.

### 3.6 Internationalisation

Unchanged. All new text goes to `locales/en.toml`, with Spanish kept complete.

### 3.7 Layout and rendering

The draw list gains merged cells, borders, dotted lines, vertical alignment, bold/italic and wrapped
cells. The Board switches to the same draw list as the reports, so **what is designed on screen is what
prints**.

### 3.8 User interface

#### Themes (Preferences > Appearance)

Both themes use the **MMS arrangement** and **Ketcom yellow**. Neither uses blue for the interface.

| Theme | Look |
|---|---|
| **Dark** (default, for everyone) | Black bars and panels with yellow accents, as today, rearranged like MMS. Field borders become clearly visible. |
| **Light Grey** (option) | Light grey work area, near-black text, strong borders. Black title and tab bars keep the brand. |

"Grey but clearer" is read here as *lighter and easier to read*. Theme changes apply immediately. The
same section has **interface size** (90 to 150%) and **density** (Compact or Comfortable).

| Token | Dark | Light Grey |
|---|---|---|
| Title bar / tab bar | `#1A171B` / `#1A171B` | `#1A171B` / `#2A262B` |
| Work area / header band | `#1A171B` / `#1E1B1F` | `#F4F4F5` / `#DCDDDF` |
| Field border | `#7A757B` (was `#2E2A2F`) | `#70757C` |
| Text / secondary text | `#D1D1D1` / `#B0B0B0` | `#111214` / `#3C4046` |
| Selected row | `#3A321C` | `#EAD9A6` |
| **Yellow fill** (main buttons, tab underline), black text | `#EFC041` | `#EFC041`, with a `#7A5800` edge on buttons |
| **Yellow as text, links, icons, focus** | `#EFC041` | **`#6B4D00`** (darker) |
| Conflict and warning | `#F08A3B` (more orange, so it is not mistaken for the accent) | `#744400` |

**Why two yellows.** Brand yellow is excellent on black (10.4:1) but nearly invisible on light grey
(1.6:1). So bright yellow is only ever a *fill* with black text in the grey theme, and anything
yellow that must be read or seen as a line uses the darker one (at least 5.6:1). `Tokens` therefore
gets separate `accent_fill` and `accent_ink` colours.

**Yellow against strips.** EXT DAY strips are yellow too, so a yellow outline would vanish on them
(1.2:1). The selected strip gets a **double outline, yellow outside and black inside**, plus the
margin arrow. That stays visible on every strip colour, including black day strips.

Blue stays in one place: INT NIGHT strips. That is the film industry's colour code, and users can
change it.

The contrast test in `theme.rs` runs on both themes. Hard-coded colours in the Board, Calendar, DOOD,
Find, Flags and Images screens move into `Tokens`. Report previews stay white, because they are paper.

#### Window

```
┌────────────────────────────────────────────────────────────────────────────┐
│ [mark] KScheduling   Night Train ▾  ● edited           ⚑ 3  ▲ 1 │ ↶ ↷ │ ⚙ │ title bar
├────────────────────────────────────────────────────────────────────────────┤
│ BREAKDOWN  BOARD  CALENDAR  DOOD  ELEMENTS  RED FLAGS  REPORTS          ☰  │ tabs, split menu
├────────────────────────────────────────────────────────────────────────────┤
│ BOARD: Stripboard ▾    SUB-BOARD: 1st Unit ▾    LAYOUT: Standard ▾         │ same place on
│ START 12 Oct ▾  VIEW ▾  OFF DAYS  MOVE TO ▾  MERGE  SORT ▾  ✂ 🗑 🔍 ⊕🔍    │ every screen
│                                    ⭳ ⎙  [NEW BANNER ▾]  [NEW DAY BREAK ▾]  │
├────────────────────────────────────────────────────────────────────────────┤
│   screen                                                                   │
├────────────────────────────────────────────────────────────────────────────┤
│ 42 strips · 61 4/8 pages · 18 days · 3 selected (4 2/8 pages)              │ status bar
└────────────────────────────────────────────────────────────────────────────┘
```

- The schedule name opens the **schedule switcher**. Flag and conflict counts are separate buttons.
- The ☰ menu holds the split views. Every split has swap, collapse and a draggable divider.
- The status bar comes from MMS 6, which showed page and day totals there.
- Dialogs share one frame: title, content, and Cancel and Save & Close at bottom right.

#### Screens

| Screen | Target |
|---|---|
| **Breakdown** | Sheet arrows left, **New Sheet** right. Header band with labelled fields in rows. At its right, a block in the strip's colour with date and shoot day (double-click goes to the strip). Quick Add, Hide Empty and New Category in one row. Category panels flow in columns, each with a coloured bar, count, picker and numbered elements. |
| **Board** | Full-width strips with thin cell lines and a resizable column ruler on top. Black Shoot Day and Day Break strips. A margin arrow and double outline mark the selection, and the strip keeps its colour. |
| **Calendar** | Boards on the left rail, month grid with a black "Day N" bar and strips as small columns (scene, set, cast IDs). Actions, View, Start and Go To at the top right. |
| **DOOD** | Frozen name and total columns (Worked, Held, Total). Weeks grouped, a row of shoot day numbers, solid cells for work days, lighter cells for holds, shaded off days. |
| **Elements** | Categories left, table right, with checkboxes for bulk actions. Edit dialog with tabs: Details, DOOD, Links, Properties, Images, Days & Dates, Scenes, Red Flags. |
| **Red Flags** | Element picker, calendar with multi-select, type and note, and a list with filter and export. |
| **Reports** | Report list left (drag to reorder), page preview right, header layout and dates on top. |
| **Home** | New, New from Template, Open, recent schedules, sample, recovered files. |

#### Default strip colours

| Strip | Colour |
|---|---|
| INT DAY / EXT DAY | White / yellow |
| INT NIGHT / EXT NIGHT | Blue / green |
| DAWN, DUSK, MORNING, EVENING, MAGIC HOUR | Pink to peach |
| Banner / Unit Banner | Orange / teal |
| Shoot Day, Day Break | Black, white text |
| Omitted | Grey |

They remain per-schedule data and never change with the theme. Existing schedules keep theirs.

#### Shortcuts

One table drives the shortcuts, the menus and a new **Help > Keyboard Shortcuts** window. Added to
today's set: Shift+Cmd/Ctrl+B Unit Banner, Cmd/Ctrl+K Quick Add, Cmd/Ctrl+F Find, Cmd/Ctrl+P Print,
Cmd/Ctrl+, Preferences, and Ctrl+Y for Redo on Windows.

---

## 4. Milestones

Sizes are relative: S, M, L. Every milestone ends with green tests, updated docs and behaviour notes,
and a build to try.

### M9: Safety net and clean repository (S): built, awaiting owner's try-out

- Repository hygiene (§2.4).
- Autosave recovery file, dated backups, restore list.
- File menu: New from Template, Save as Template, Open Recent.
- *Midnight Express* added to the tests as a fixture, rebuilt from the CSV/JSON.
- **Done when:** killing the app mid-edit loses at most the last few seconds, and a test proves it.

### M10: New look (L): built, awaiting owner's review

- `Tokens` for Dark and Light Grey, Appearance preferences, hard-coded colours removed.
- New shell: title bar, seven tabs, shared Board/Sub-Board row, status bar, split menu.
- Shared toolbar, table, field and dialog widgets, plus the icon set.
- Screens rearranged to the targets above, using today's features.
- Shortcut table and Help window. (Native menu bar: see §2.2.)
- Screenshot tests of every screen in every theme.
- **Done when:** the four modern screenshots in `_guides etc/UI` and ours place the same things in the
  same places, no interface element is blue, and switching theme needs no restart. The owner asked for M11 to
  follow directly, so the review covers both.

### M11: Model version 2 (L): built, awaiting owner's review

- Everything in §3.2 and §3.3, with migration.
- Engine changes from §3.4.
- Choose the default minimum gap for a drop. Today it is 0 days, so a one-day gap becomes `SWD PWF`
  once holds are on. The *Midnight Express* fixture records this. **Chosen: 10 days** for new schedules.
- Quantity and "Use in Daily Qty" in the Breakdown. Set, Location and the rest in Elements and DOOD.
- **Done when:** phase 1 files open with no data lost, checked field by field in tests, and saved
  schedules round-trip exactly.
- Left for the milestones that draw them (the data is stored already): category colour and panel order, revisions,
  saved reports, header layouts and labels, banner styles and the bar designs, and the commands to omit a
  scene or add a Unit Banner.

### M12: The Board (L): built, awaiting owner's review

- **Unit Banners** with segment totals.
- Banner styling and in-place editing. Insert above or below for banners and day breaks.
- Copy and paste of shoot strips. A pasted strip gets its own new sheet.
- Split a scene into parts, dividing its pages. Mark as Omitted.
- Move To > Top or Bottom, bulk day-break menu, element counts on day strips.
- **Strip Designer v2:** five strip types, up to four rows, drag from a field list, merged cells, lines,
  dragged borders, font styles and colours, live preview.
- Print All and Print Selected from the Board.
- **Done when:** the layouts in the Board screenshot and the MMS 6 screenshot can both be rebuilt in the
  designer, and the PDF matches the screen. A test builds both and compares what is drawn.

### M13: Calendar, DOOD, Elements, Red Flags (M): built, awaiting owner's review

- Calendar: strip designer, category and element filter, drag strips between days, drag events,
  scenes and pages per day, separate toggles for flags, clashes and conflicts.
- DOOD: header categories, Total column, custom letter codes, rule editing in the grid.
- Elements: tabbed dialog, custom sort, bulk lock, merge and move, duplicate category, image notes and
  a chosen report image, events created from an element.
- Red Flags tab with multi-date selection, filter and PDF export.
- Find: page-count and screen-time ranges, scene and comment fields, a preview before replacing.

### M14: Scripts and revisions (M): built, awaiting owner's review

- **Import Revisions:** compare a new `.fdx` with the schedule by scene number, then show Added, Changed
  and Removed scenes for the user to accept. Added scenes go to the Boneyard, changed scenes keep
  their place on the Board, removed scenes become Omitted. One undo step.
- Final Draft tags into categories, creating missing ones. Needs a tagged script (§7).
- `.sex` as labelled text, as in the sample, in Mac Roman or UTF-8, keeping the XML reader. Marked
  **unverified** until a real export is tested, or until MMS itself accepts the sample (§5.3).
- *Added after M15:* genuine `.sex` files are binary (`SSI*`), not text. Now read and written (`ssi.rs`).
  Universal Schedule files (`.uss`) are read and written too (`uss.rs`).
- CSV import with column matching, and CSV export of breakdown and DOOD.
- Templates: Feature, Episodic, Commercial/Music Video, Vertical Series, Multi-Camera. Each sets
  categories, layout, sort and day limits (pages, or shoot time for commercials).

### M15: Reports and printing (L): built, awaiting owner's review

- Report designer built on the Board's designer. Saved, named and reorderable reports.
- Header layouts, cover page and footer with page number. Department filters.
- One-line: several Sub-Boards merged by date with unit names, element filter, days with no match dropped.
- Shooting Schedule: aligned category columns, and a day kept on one page where it fits.
- DOOD Report with the Summary appended. DOOD per episode and for the whole block.
- Unit Banners and quantities in every report that shows strips.
- A real print dialog. Excel DOOD with live formulas, as in the sample workbook.
- **Done when:** *Midnight Express* reproduces the sample one-liner, shooting schedule and DOOD, and a
  working AD accepts the printed pages.

### M16: Release 1.0 (M): built except signing, awaiting owner's review

- Several schedules open at once, through the switcher.
- `.ksched` opens by double-click. Universal macOS build, Developer ID signing and notarization.
- Accessibility pass: keyboard reach, focus, screen-reader names, contrast.
- Guided sample project, updated user guide, "Coming from MMS" page.
- Speed check on a 1,500-strip board with four-row strips.
- **Done when:** one real or realistic production is scheduled from script to printed reports without
  leaving the app.

Built: all of the list but the Developer ID signature and notarization, which need the owner's
certificate (`docs/packaging.md`). The "done when" is a test (`apps/kscheduling/tests/production.rs`); a real
production is still the owner's to try. Notes:

- Opening never replaces a schedule now, so only Close and Quit ask about unsaved changes.
- Text being typed goes into the schedule before a shortcut such as Cmd+S runs. Before, it was left out.
- Every control has a name for screen readers, in every dialog that the tests open, and Tab reaches all on the
  seven screens. VoiceOver itself has not been tried.
- 1,500 strips of four rows: under 20 ms a frame on every screen, without optimization.
- The Intel half of the universal app has not run on an Intel Mac.

### Last: check against MMS with a licence

The owner plans to buy an MMS licence around the end of February 2027. We then go through §5.3 together,
correct what differs, and decide on `.msd` and `.mbl` import. No milestone waits for this: until then the manual
decides, and what it leaves open stays marked "unverified".

### Order

M9 comes first because it protects work. M10 comes before the model change because it is what users
see and what the owner should judge early. M11 must precede M12 to M15. After it, M13 and M14 can swap.

### Later, not scheduled

- **Bringing schedules over from MMS.** Direct `.mmsx` import is **dropped**: the file appears to be encrypted, and
  reading it would mean extracting a key from EP's program, which we will not do. It comes back only if
  EP publishes the format or gives permission. The route instead is what MMS itself exports: `.msd`
  (File > MMS6 export) and Excel. Feasibility is decided once we have those exports (§5.3).
  `.uss` may be a second route, through a program that opens `.mmsx` and writes `.uss`: not tested.
  **Working route:** Filmustage imports an `.mmsx` and exports a `.sex`, which we read. Tried with EP's demo: 146
  scenes with their elements, without Boards or dates. Its own `.mmsx` export is encrypted like EP's.
- Done: opening an `.mmsx` says that it is encrypted and how to convert it.
- Budget export (`.mbl`). Movie Magic Screenwriter and PDF script import.
- Local change history: a filterable list of edits, like MMS's Schedule History, without sharing.
- Turnaround and meal checks. The guides mention them, but MMS's manual does not describe them.
- Windows and Linux packages. Script auto-tagging. Read-only mobile viewer.

---

## 5. Testing strategy

### 5.1 Layers

Existing unit, property, golden and round-trip tests continue. New in phase 2:

| Test | Covers |
|---|---|
| Migration | Stored version 1 files, including the shipped sample, open with identical content |
| Screenshots | Every screen in both themes, at 100% and 150% |
| Contrast | Text, borders, focus and the selection outline, in both themes |
| *Midnight Express* | Days, pages, times, DOOD codes and totals against the sample outputs |
| Crash recovery | The process is killed during edits and during saves |
| Revision import | Added, changed, removed, renumbered and split scenes |

### 5.2 Verification against MMS

1. The manual is the first authority, the guides the second. Disagreements go in
   `docs/behaviour-notes.md` with the choice made.
2. The simulator is run on the same cases as our engine. Every difference must be explained by a
   manual rule, as in §0.2.
3. Questions neither source settles wait for a **real MMS** (§5.3) and are marked "unverified" until then.
4. An experienced AD reviews after M12 and after M15.

### 5.3 Session with the installed MMS (last, once there is a licence)

MMS 10.16.13 is installed, so behaviour can be observed instead of guessed. It needs a licence, an EP
sign-in and someone at the screen, so it comes at the end of the plan (§4). We prepare one small `.fdx` whose scenes are designed to expose each rule. The
session, in order of value:

| Do this in MMS | It settles |
|---|---|
| Open EP's *Wonderful Life* demo. Export it as MMS6 `.msd` and budget `.mbl`, the one-line schedule as Excel and PDF, and the DOOD, shooting schedule and element list as PDF | **Reference outputs from the real program**, and samples of the formats we might import |
| Import our `.fdx` and add day breaks and one of everything | The base for the checks below |
| Give an actor two gaps, the second one longer, with drops allowed | Drop rule: first, longest or every gap |
| Import the sample `.sex`, then one that KScheduling exported | Whether the text form is real, and whether MMS opens ours |
| Copy and paste a shoot strip | Whether it creates a new sheet, and its scene number |
| Automatic day breaks with a scene longer than the limit, and with banners | Day-break rules |
| One element in two scenes on a day, "Use in Daily Qty" on and off | *Daily* and *Full* quantity |
| Renumber with locked and lettered IDs | Renumbering |
| Screenshot every tab and designer at full size | Exact layout. The current screenshots are only about 350 to 740 px wide. |

Results go into `docs/behaviour-notes.md`, replacing "unverified". The demo and its exports are
EP's material: they stay out of the repository, and only facts we check against them go into our tests.
Before writing an importer for `.msd`, check EP's licence terms.

---

## 6. Risks and mitigations

| Risk | Mitigation |
|---|---|
| EP material in the repository | §2.4. Private for now, history cleaned before any publication. |
| Yellow interface competes with yellow strips | Double selection outline, darker yellow for lines and text in the grey theme (§3.8) |
| Generated samples taken for real formats | §0.1 marks them. Importers need a file saved by the real program. |
| Looking too much like MMS | Same arrangement and terms, but our own palette, icons, wording and name. No EP assets. |
| Migration damages a user's file | Original kept, field-by-field tests, version 1 fixtures stored permanently |
| Header fields as elements touch every crate | Own milestone, with no visual work mixed in |
| The designer grows without end | Fixed scope: the fields and options in the manual, nothing more |
| The guides mislead us | Source order in §5.2, disagreements listed in §0.2 |
| Changing the drop rule alters existing DOODs | Noted in the release notes and on first open of an affected schedule |
| egui limits native feel | Early `muda` spike, with the in-window menu as fallback |

---

## 7. What we need from the owner

Settled: the repository is private, Dark is the default theme, yellow replaces blue, and the MMS
session waits for a licence.

1. **A review of the new look** at the end of M10's first step (§8).
2. **Script files:** a longer `.fdx` with scene numbers, a later revision of the same script, and one
   with tags. A `.sex` exported by Final Draft, if you can get one.
3. **Git history:** a decision on removing EP's files, before the repository is shared or published.
4. **An AD** to review after M12 and M15.
5. **Apple Developer ID**, for M16.
6. **Last: the MMS session** in §5.3, about one sitting, once the licence is bought.

---

## 8. Immediate next steps

M9 to M16 are built, but for signing. Next:

1. Owner tries the new look in both themes, and opens a copy of a real schedule to check that nothing is missing.
2. Owner tries the Board: Strip Designer, banners, split and omitted scenes, a printed page.
3. Owner tries the Calendar, Day-Out-of-Days, Elements and Red Flags tabs.
4. Owner imports a real script, its next revision and, if there is one, a script with tags or a `.sex`
   exported by Final Draft: neither could be tested on a real file. An AD checks the limits of the five templates.
5. Owner prints a One-line, a Shooting Schedule and a DOOD on a real printer: no test does that. An AD
   checks the printed pages, which closes M15.
6. Owner joins the Apple Developer Program for a Developer ID; then the app is signed and notarized, and 1.0 released.

---

## 9. Decisions carried over from phase 1

- `roxmltree` for XML, `krilla` for PDF, `rust_xlsxwriter` for Excel, `jiff` civil dates.
- Element linking adds the linked element to the sheet, rather than resolving it when read.
- Layout and report files are `.kslayout` and `.ksreport`.
- Shoot Time, Screen Time, Sunrise and Sunset are validated, though MMS accepts anything.
- Replaced in phase 2: header fields as plain text (M11), the single theme (M10), and dropping
  every qualifying gap (M11).
