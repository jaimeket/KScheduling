# Behaviour notes

Where the MMS manual is silent, KScheduling implements the most natural reading. Each choice is
marked **unverified** until a scheduler or a real MMS install confirms it (plan §5.2).

## M2: Breakdown and Elements

| Area | Choice | Status |
|---|---|---|
| Duplicate Sheet | The copy is numbered `<number>A` and added at the end of the scene list. | unverified |
| Scene order | Sheets are listed in creation order. Strip order belongs to the Board (M3). | by design |
| Merge Sheet | The selected sheet absorbs the next one: elements are united, pages and screen time added, synopses joined with a newline, the other sheet is deleted. The kept sheet keeps its own header fields. | unverified |
| Merge Element | Sheets using the absorbed element use the kept one at the same position, or drop it if they already have it. Since M13 events, red flags and links to it are kept too. | unverified |
| Default category settings | Cast Members: Automatic Board ID on, Allow Drop/Pickup on, Use in Daily Quantity off (the manual states the last one). Other categories: all off except Use in Daily Quantity. | partly unverified |
| Renumber ID | Numbers elements in the displayed sort order from the chosen start, skipping numbers held by locked elements. Alphanumeric IDs are renumbered too if unlocked (the manual says they are not handled). | unverified |
| Sunrise / Sunset | Sunrise must be 00:00-11:59, sunset 12:00-23:59, both validated. Shoot Time and Screen Time are validated as well (MMS accepts anything). | by design |
| Header fields | Were plain text on the sheet; elements of built-in header categories since M11 (below). | replaced |
| Import | Speaking characters become Cast Members. The `.fdx` `Length` attribute is read as pages in eighths; its exact format in real Final Draft exports is unchecked. | unverified |
| Header field order, panel order | Per session only for now (not saved in the file). | gap |

## M3: Board, day breaks, strips

| Area | Choice | Status |
|---|---|---|
| New schedule | One Board "Stripboard" with Sub-Board "Sub-Board 1" and the Boneyard. These default names are data in English (editable), not translated. | by design |
| New sheet | Goes after the selected strip of the active Sub-Board, and at the end of the Boneyard of every other Board. Imported scenes go to the Boneyards. | per manual |
| Automatic day breaks | A day ends when the next strip would exceed the limit. A strip over the limit alone gets its own day. The last day is closed with a break. Banners directly above the strip that starts a day move to that day. Existing breaks are replaced. | unverified |
| Day date | Day 1 is the start date if it is a working day, else the next working day. Day N is the Nth working day (week days, off days and holidays skipped). The Boneyard has no dates. | unverified |
| Estimated time | The sum of the strips' Shoot Time read as a duration, plus banner durations. | unverified |
| Sort | Up to 3 keys. Banners stay on top in their order, day breaks are removed, empty values last, digit runs compare as numbers (EP9 before EP10). | per manual |
| Paste | Cut items land below the selected item. For copies, see M12. | per manual |
| Delete strip | Deletes the sheet from every Board, after a warning. | per manual |
| Merge strips | The first selected strip (in board order) absorbs the others, after a warning. | unverified |
| Strip colours | I/E x time-of-day rules, first match wins, editable. Defaults: ext/day yellow, ext/night green, int/day white, int/night blue. Text colour is chosen for contrast. | conventional |
| Designer | Replaced in M12 (below). | replaced |
| Deviations | Board Find highlights and steps through matches but searches only the text fields listed in `find_matches`. Board print and export are part of M5. Conflict and red-flag icons are M6. | gap |

## M4: Calendar and Day-Out-of-Days

The manual describes the DOOD rules in prose only, so each reading below is **unverified** until a scheduler or a real MMS confirms it. Every rule has a named test in `crates/ksched-engine/src/dood.rs`.

| Area | Choice |
|---|---|
| Work days | The dates of the shoot days (Day Breaks) whose strips contain the element. Only Sub-Boards with a start date have dates. |
| Codes | `SW` first work day, `WF` last, `SWF` a single day, `W` between. `WD`/`SWD` last work day before a drop, `PW`/`PWF`/`PWD` first work day after a drop. The manual's `S` is always written `SW`. |
| Holds (`H`) | With Allow Hold Days: every company *working* day strictly between the first and last work day on which the element does not work and that is not inside a drop. Weekends, off days, holidays and move days are never holds. |
| Drops | Need holds on and Allow Drop/Pickup. A gap between two consecutive work days is dropped when the calendar days strictly between them are at least the minimum (and at least 1). Only the first qualifying gap is dropped (every one was, until M11). A Travel, Fitting or Rehearsal event inside a gap blocks it; Unavailable does not. Days inside a drop are blank and not tallied. |
| `/` and `M` | Shown only strictly between the first and last work day and outside a drop (otherwise grey). Counted as worked only when holds are on. Company holidays are set company-wide; **move days** (`M`) are company-wide too. Both stop being working days. |
| Events | Travel (`TR`), Fitting (`FT`), Rehearsal (`R`) always show and count as worked. Unavailable shows `U`, is not tallied, and does not block drops. None and Camera Test do not reach the DOOD. A work day wins over an event on the same day. |
| First/last day | Taken from work days only, not from events. |
| Rule resolution | The Sub-Board's rule for the element if set, else the element's Allow Hold Days with the category's drop default and minimum days. |
| Columns | Every calendar day, padded to whole weeks, weeks starting Sunday (a preference later). Rows: elements of the category that work or have a DOOD event on the Sub-Board, in scene order since M13. |
| Totals | Worked, held, travel, fitting, rehearsal. |

## M5: Reports and printing

| Area | Choice | Status |
|---|---|---|
| PDF | `krilla` 0.8 (spike result): fonts are embedded and subset, pages and sizes verified by re-reading the file. Print font is Liberation Sans (SIL OFL), bundled. | decided |
| Print | See M15. | by design |
| Paper | Letter or A4, portrait or landscape per report, 0.5 in margins. Page numbers read `n / total`. | by design |
| One-line Schedule | One row per layout row of the Board's layout, strip colours kept. Shoot Day (black) and End of Day (totals) rows follow each day's strips, as on the Board. Date range keeps whole days whose date is inside it, and drops the unscheduled tail. Several Sub-Boards: see M15. | unverified |
| Shooting Schedule | The One-line rows with the categories of each scene under its strip. See M15. | unverified |
| DOOD Report | Two weeks per page width, Sunday first, totals (worked, held, travel, fitting, total) on the last part. One section per category that has rows. Without a start date the report asks for one instead of printing a partial grid. | unverified |
| Daily Category Total | Needs Day Breaks. For what *Daily* and *Full* count, see M11. | partly unverified |
| Breakdown Report | By strip: one sheet per page. By day: one block per day with each element once and the scenes it is in, `ANA [1, 3]`. | unverified |
| Calendar Report | One month per page, Sunday first, with shoot day number, scenes, pages, estimated time, events, holidays and shaded off days. | unverified |
| Element List | Board ID, name, scene count and numbers, day count and numbers. Element Detail: date, day, scene and set for each appearance. | unverified |
| Excel | One sheet per section; integers and decimals are numbers, other text stays text (so `007` and `1A` keep their form). Not offered for the Calendar and Breakdown reports. | by design |

## M6: Red flags, conflicts, linking, Find & Replace, split screen

| Area | Choice | Status |
|---|---|---|
| Conflict | The same element on the same date in two or more Sub-Boards of a Board. Only Sub-Boards with day breaks and dates count; the Boneyard never does. Elements (or categories) marked *Exclude from Board* are left out. Events never cause conflicts. | unverified |
| Flagged elements | A conflict on an element that has a red flag that date is not listed as a conflict: it appears only in the Red Flag Report, as the manual says. | per manual |
| Red flag hit | A flagged element that works on the flagged date. | per manual |
| Red flag types | Seeded with DOOD (cannot be renamed or deleted, colour only), Unavailable, On hold, Travel. The built-in DOOD type is not used by any automatic rule yet; what MMS does with it is not in the manual. Deleting a type deletes its flags (one undo step). | partly unverified |
| Red flags in views | On the Calendar, *red flag clashes* are flags whose element works that day (filled), and *all red flags* are the rest too (hollow). They were two modes until M13 and are separate switches now. Several flags per element per day are allowed. | per manual |
| Linking | Materialised: adding A to a sheet also adds B (and B's own links) for the episodes the link covers. *Retroactive* adds B to sheets that already have A. Deleting a link leaves B where it is. Episode scope is a list of episode names matched case-insensitively. Only the Breakdown's Quick Add and its suggestions add links; the script import does not. | unverified |
| Find & Replace | Rules join with AND or OR. For a replace, each chosen rule only changes the sheets it matched itself. *Equals / not equals* replace the whole field, *starts with / contains* replace the found text. For categories the matching elements are swapped for the element named in the replacement (created if missing, case-insensitive). A blank replacement blanks a text field entirely, or unlinks the found elements, and asks first. | unverified |
| Split screen | The View menu puts a second pane on the right: Board, Breakdown, Calendar, or Advanced Find & Replace. Matching sheets are marked in red on the Board. Dragging strips between two Board panes of the same Board moves them (a Board's strips cannot move between Boards); dropping a strip on a shoot day in the Calendar moves it into that day. Images panes come with M7. | partial |
| Icons | Conflict (amber triangle) and red flag (circle in the flag's colour) on strips, with a per-layout switch in the Strip Designer; on Calendar days; as corner marks on DOOD cells. The flyout button in the menu bar counts conflicts plus red flag hits and jumps to the strip. | by design |
| Not built yet | A "DOOD red flag" that is created from the Day-Out-of-Days automatically, drag between Board panes of *different* Boards (impossible by the data model), conflict resolution (alert only, as in the manual). | gap |

## M7: Interchange, images, preferences, polish

| Area | Choice | Status |
|---|---|---|
| `.sex` import | Rewritten in M14, see below. | |
| `.fdx` `Length` | Still read as pages in eighths; unchecked against a real export. | unverified |
| Layout files | `.kslayout` holds a strip layout with categories by built-in key or name. Importing into another schedule matches them again; a missing category leaves its cell empty and is listed. Strip colours are not in the file. | by design |
| Report settings | `.ksreport` holds the report's look and dates, its categories by name and, since M15, its layouts. It names no Board, Sub-Board or element. | by design |
| Images | PNG and JPEG, up to 25 MB, stored once by content hash inside the `.ksched` ZIP (`images/<hash>.<ext>`), shown on elements and sheets. A picture whose bytes are missing or damaged stays listed and shows a placeholder, and the file still opens. Templates drop pictures. | by design |
| Pictures in reports | Element Detail shows the element's first picture in its heading (at most 80 pt tall). Other reports and Excel have no pictures yet. | partial |
| One-line Vertical | A cover page lists the cast IDs; the schedule has one column per ID (at most 36), a white box with the ID where the person is in the scene, grey where not. The grid category is the first chosen one (default: Cast Members). IDs are the Board IDs, or the column number when an element has none. | unverified |
| Preferences | Language, week start (Sunday, Monday, Saturday), date format, show-keys mode and "Reload translations", saved in the user's config folder. Translation files are found in `<config>/KScheduling/locales`, next to the program, or in `./locales`. Not covered: shortcut display style. | partial |
| Keyboard | Board: arrows, Home, End and Page keys move the selection (Shift extends), Enter opens a strip, Esc clears. Cmd/Ctrl+1 to 7 switch tabs. Icon-only buttons have accessible names. | by design |
| Performance | Measured on a 600-scene feature and a 10 x 60 series: every screen under 6 ms a frame, a 600-page PDF in 140 ms, in a debug build (`crates/ksched-testkit/tests/perf.rs`, `apps/kscheduling/tests/perf_ui.rs`). | measured |
| Command line | `ksched-cli validate`, `import` (scripts, optionally from a template) and `report` (PDF or Excel). | by design |

## M9: Safety net

| Area | Choice | Status |
|---|---|---|
| Recovery copy | Written on a background thread after a 1 s pause, 5 s at most, to `Recovery/`. A lock file held by each running app tells a live copy from an abandoned one. Removed on save, on undo back to the saved state, when another schedule is opened, and on a normal quit. Text still being typed in a field is not covered until the field is left. | by design |
| If the system closes the app with unsaved changes | The copy stays and is offered at the next start. | by design |
| Restore | Opens with its original file if that folder still exists, marked unsaved. The abandoned copy is deleted only after the new one is on disk. | by design |
| Backups | Made on save: the file about to be replaced, then the result. Skipped when identical to the newest. A failed backup is reported and does not stop the save. Kept: newest 10, then hourly for a day, daily for 30 days, weekly after that with no end. | by design |
| Automatic saving to the user's file | Off by default. Backed up before the first write and at most every 10 minutes. | by design |
| Unsaved-changes question | Also asked before the sample, a template, a recent file, a backup or recovered work replaces the open schedule. | by design |
| Drop minimum | *Midnight Express* showed that our default (Cast Members: drops on, minimum 0 days) turns a one-day gap into `SWD PWF` as soon as holds are allowed. The manual gives no default. Settled in M11: 10 days. | unverified |

## M10: New look

| Area | Choice | Status |
|---|---|---|
| Arrangement | Placed after the four modern screenshots of the reference. Colours, icons and wording are ours. | by design |
| Yellow | Bright yellow is a surface under black text. Where yellow is read or seen as a line on light grey it is `#6B4D00`. | by design |
| Total in the Day-Out-of-Days | Worked + Held. Travel and Fitting are already in Worked, and get a column only when somebody has them. | per manual |
| Calendar cells | A week grows to fit its busiest day. Cast IDs are sorted by number there; the Board keeps the order of the sheet. | by design |
| Default strip colours | DAWN, DUSK, MORNING, EVENING and MAGIC HOUR now have their own. Existing schedules keep theirs. | by design |
| Spanish words | A scene that no rule names is coloured by the English word that means the same: DÍA, NOCHE, MADRUGADA (night), AMANECER, ALBA, MAÑANA, TARDE (evening), ATARDECER, ANOCHECER, HORA MÁGICA, INTERIOR, EXTERIOR. The scene keeps its own word, and the rules in the file do not change. | by design |
| Pictures of the screens | `KSCHED_SHOTS=<folder> cargo test -p kscheduling --test screens` saves every screen in both themes, compact, and at 150%. Without it the test only lays the screens out, because drawing needs a graphics device. | by design |

## M11: Model version 2

| Area | Choice | Status |
|---|---|---|
| Header fields are elements | Int/Ext, Set, Day/Night, Location, Unit, Script Day, Sequence and Episode. A sheet has at most one of each. Typing a name finds the element whatever the case, and keeps its spelling; a new name makes a new element. Renaming the element changes every sheet. An element no sheet uses any more stays in the list. | per manual, details unverified |
| Header elements and links | They can have pictures, red flags and a Day-Out-of-Days, but take no part in Element Linking: a sheet has room for one only. | by design |
| Header conflicts | Only a Set or a Location can cause one: two units may share a time of day. This is new, so an existing schedule may show conflicts it did not have. | per manual |
| Version 1 files | Spellings that differ only in case, or in spaces at the ends, become one element with the spelling of the first sheet. The first save copies the old file to `name (format 1).ksched` beside it. | by design |
| Drops | One per element, in the first gap that is long enough and has no Travel, Fitting or Rehearsal in it. Other gaps are held. The manual says "the first available slot"; a guide says the longest gap. Opening an older file in which somebody was dropped more than once says so in the status line. | per manual, to check in MMS |
| Drop minimum | 10 days for Cast Members in a new schedule, a common figure in performers' agreements. Existing schedules keep theirs. The manual gives no default. | unverified |
| Daily quantity | Adds the number on every sheet of the day where "Use in Daily Qty" is ticked: 30 extras in four scenes are 120, or 30 if three are unticked. `*` marks a total that leaves something out, and stands alone where the number would be 0 or 1. The grand total of the report always shows the number. | per manual |
| Full quantity | The same, reuse included, with no `*`. | per manual |
| No number entered | The element counts once a day in *Daily* and once a scene in *Full*. If only some sheets of the day give a number, those numbers count. | unverified |
| Category with "Use in Daily Quantity" off | The Breakdown shows no quantities or boxes for it. Its totals stay the same, without `*`. | per manual |
| Element Quantity on a strip | The same count for that one scene. | unverified |
| Omitted scenes | They stay in the Boneyard and count for nothing: days, totals, Day-Out-of-Days, conflicts, flags. The command to omit one is in the strip's menu since M12. | per manual |
| Unit Banner | A Banner that names a Unit element. It totals the strips down to the next one or the Day Break; the Day Break still totals the whole day. Made and shown on the Board from M12. | per manual |
| Stored before it was shown | Everything the new model holds went into the file at once, so that it does not have to change again. The last of it, saved reports and header layouts, has its screens since M15. | done |

## M12: The Board

| Area | Choice | Status |
|---|---|---|
| Copied strips | Pasting makes a new sheet with the same number, header, elements and quantities. It also lands at the end of the Boneyard of every other Board. The clipboard lasts until another Board is shown. | per manual, scene number unverified |
| Split Scene | Parts are named `12 pt1`, `12 pt2` and can be renamed. Their pages must add up to the scene's. Shoot time and screen time are divided in proportion to the pages; everything else is copied to every part. | unverified |
| Mark as Omitted | The strip goes to the Boneyard of every Board, turns grey and reads `OMITTED (set)`. It cannot leave until it is restored. | per manual, look unverified |
| Above and Below | Counted from the strip whose menu is open, or the last one selected. The buttons in the toolbar insert below. | per manual |
| Editing a banner | On the strip itself: the pencil, or a double-click. Changes are in the schedule as they are typed, and one Undo takes back the whole edit. A new banner and its first texts undo together. | per manual, undo by design |
| Unit Banner | A new one takes the first unit in the Elements list, or "Main Unit" if there is none. Naming a unit that does not exist makes the element. | unverified |
| Day bars | The Shoot Day is above its Day Break, not at the start of the day. | per manual |
| Shape of the End of Day | Without a design of its own it shows number, date, strips, pages, estimated time, Cast Members and Background Actors. | unverified |
| Sunrise and Sunset of a day | The earliest sunrise and the latest sunset of its scenes, `00:00` when none is entered. | per manual |
| Merged cells | A cell says how many rows it covers ("Rows covered"). The cells below share the room that is left. | by design |
| Lines | All, Vertical, Horizontal (only between strips) or None (no border either), solid or dotted, for each strip type. | per manual |
| Scale Height to Content | Wraps the text and makes that strip taller, at the width it is drawn at. | per manual |
| Thin banners | Half the height, with smaller text. | per manual, text size unverified |
| Print | The Board, the designer, the report preview and the PDF draw the same list of operations. On paper the strip is scaled to the report's font size: 12 pt on the Board is 9 pt in a report of the usual size. | by design |
| Report lines | The report can remove the layout's lines or dot them. It does not add lines the layout does not have. | by design |
| Print Selected | Selected day breaks print too, with the totals of their whole day. | unverified |

## M13: Calendar, Day-Out-of-Days, Elements, Red Flags, Find

| Area | Choice | Status |
|---|---|---|
| Calendar strips | One design for the whole schedule, saved in the file. Without one: scene, set and cast IDs on the colours of the day. | look unverified |
| Calendar filter | Hides the strips and events that do not have the chosen category or elements. The day's totals still count everything. | unverified |
| Dragging on the Calendar | A strip can be dropped on a shoot day only: a day without one has nothing to hold it. An event moves by the days between the one grabbed and the one it is dropped on. | unverified |
| Narrow days | Totals that do not fit beside the day number are left out, the scene count first. A click on the day shows them all. | by design |
| Day panel | Opens after the time of a double-click, because it moves the days. | by design |
| Order of the Day-Out-of-Days | Scene order. A sort lasts until another tab or Sub-Board is opened; the report is sorted by Board ID. Empty values go last in both directions. | order per manual, rest unverified |
| Letters of the codes | Up to three characters each, for the whole schedule, used on screen and in the reports. `SWF` is made from the letters for S, W and F. | unverified |
| Custom order of elements | Dragging is on when Sort is Custom. New elements go last. | by design |
| Moving elements | Their property values are lost, because each category has its own properties. It warns first when there are some to lose. | unverified |
| Merging elements | The one kept gets the scenes, events, red flags and incoming links of the others. Their own links, properties, pictures and hold rules go. | unverified |
| Report picture | The marked one, or the newest. | unverified |
| Names in a category | Two header elements cannot have the same name; two Cast Members can. | by design |
| Red Flag export | Opens the Red Flag Report with the flags of the filtered list. That choice is not kept in saved settings. | by design |
| Red flag on several dates | One flag for each element and date, made in one undo step. | by design |
| Find by pages or screen time | From and to, both included; one may be empty. A sheet without a screen time never matches one. These fields cannot be replaced. | unverified |
| Preview before replacing | Lists each change, up to 200 of them, with the old and new text. | by design |

## M14: Scripts and revisions

| Area | Choice | Status |
|---|---|---|
| Import Revisions | Nothing in the manual describes it; the guides only name it. Scenes are matched by number, without the case. Renumbered scenes therefore show as one removed and one added. | unverified |
| Script without scene numbers | Matched by heading, in order, with a warning. | by design |
| Cast without lines | Listed, not ticked: a script says who speaks, not who is there. | by design |
| Split scenes | `12 pt1` and `12 pt2` count as scene 12. Header and cast changes go to every part; new pages are divided by hand. | by design |
| Page colours | White, Blue, Pink, Yellow, Green, Goldenrod, Buff, Salmon, Cherry, then Blue again. The next one is suggested, or the one the script names. | common usage |
| A revision with nothing accepted | Is not kept. | by design |
| Final Draft tags | Final Draft does not document how it stores them. Worked out from how two other open programs read them, and never tested on a tagged script: none was available. Tags that match nothing are left out and the status line says so. | needs a sample |
| `.sex` | The format is not published. Read by the layout that OpenDraft worked out, checked on two public sample files and an export of 146 scenes from Filmustage. That one showed that a length is whole pages and eighths apart, not one number. If all scenes are in the file the same number of times, one of each is kept. Notes of three numbers (`0 2 0`) are left out: their meaning is not known. Labelled text (`KEY: value`) and Final Draft XML with that extension still work. | needs an export from Final Draft |
| `.sex` export | Categories go out under our names. Lengths of a page or more were written wrongly until the Filmustage export showed the layout. Omitted scenes and quantities stay behind, letters outside Mac Roman are simplified, and the status line says so. | not yet opened in Movie Magic |
| `.uss` import | Makes a new schedule: it never mixes with the open one. Categories are matched by name, then by number. The samples of the standard differ from its text, and both are read. A holiday or company move in every calendar belongs to the whole schedule. A banner used on no day waits in the Boneyard of the first Board. | tested on the four public samples |
| `.uss` dates | We write noon UTC, which is the same date almost everywhere. A time after 13:00 UTC is read as midnight of the next day, east of London. | by design |
| `.uss` export | Follows version 1.0.0, checked against its schema. If Sub-Boards have different calendars, the first one of each Board is written and the status line says so. | not yet opened in another program |
| Tagged elements | A name the category already has is reused, whatever the case. New categories are made. Imported sheets go to the end of the Boneyard of every Board. | per manual |
| CSV import | Separated by commas, semicolons or tabs, whichever the first line has most of. Cells that cannot be read stay empty and are counted in the status line. Rows never change scenes that exist. | by design |
| CSV export | Column names are in English in every language, so that the file can be read back. Days and dates are those of the current Board. | by design |
| Templates | The categories, sorts and limits (4, 7, 12 and 12 pages, or 12 hours for commercials) are ours, from common practice. An AD should confirm them. | unverified |

## M16: Several schedules

| Area | Choice | Status |
|---|---|---|
| Opening | Adds a schedule. An empty one that nothing was done with gives way. | by design |
| The same file twice | Shows the one that is open. Saving another schedule over an open file is refused. | by design |
| A copy of unsaved work whose file is open | Is restored without its file, so that Save asks for a name. | by design |
| Quitting | Asks about each unsaved schedule in turn, and Cancel forgets the answers given so far. | by design |

## M15: Reports and printing

| Area | Choice | Status |
|---|---|---|
| Order and own reports | Reports are dragged into order, and any of them can be saved under a new name. Both are kept in the schedule, and so in its templates. Our twelve can be changed but not deleted or renamed. | per manual |
| Unsaved changes | Changes to a report stay while the program is open, and are marked, until **Save**. They print either way. | by design |
| Which Sub-Boards | The current one, until others are ticked. Movie Magic starts with all of them. | by design, differs |
| Several Sub-Boards | One document ordered by date. The unit's name is above its strips of each day, and in its own End of Day row. A unit that does not shoot that day has no row. Strips without a date come last. | per manual |
| Page breaks per day | Units that shoot on the same date share the page. | unverified |
| Filter by element | A scene stays if it has any of the chosen elements, and days without a match are left out. End of Day still totals the whole day, not only the scenes shown. | first part per manual, totals unverified |
| Departments | There is no department in the model. A department's report is a saved report with its categories, or its elements in the filter. | by design |
| Categories in the Shooting Schedule | Four columns that line up from scene to scene, or one category to a line. A day stays on one page where it fits; a longer one starts where it falls. | columns per manual, their number unverified |
| Strip layout | A report uses the Board's, or any other of the schedule. The designer is that of the Board, and a change shows wherever the layout is used. | per manual |
| Header layouts | Three texts at the top and three at the foot, with fields between braces. A line whose fields are all empty is left out. "Usual" is our own header, for reports without a layout. | per manual, fields ours |
| Cover page | The title and the details of the production. It has no page number and is not counted. | unverified |
| DOOD | Starts with Cast Members. The Summary follows the grid unless unticked. | per manual |
| DOOD per episode | A grid for each Episode, with starts and finishes counted inside it, then one of the whole block. | unverified |
| DOOD in Excel | One sheet per category, all days side by side. Totals are formulas that count the codes. *Worked* includes travel and fitting days, *Total* is worked plus held. If a count of the codes would not give our number, as with codes renamed to the same letter, the number is written instead. | by design |
| Print dialog | Printer, copies, pages and two-sided, sent through the system's own print command on macOS and Linux. Elsewhere, or without a printer, the PDF opens in the viewer. The temporary PDF is removed after sending. | by design |
