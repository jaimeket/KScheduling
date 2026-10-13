# Behaviour notes

Where the MMS manual is silent, KScheduling implements the most natural reading. Each choice is
marked **unverified** until a scheduler or a real MMS install confirms it (plan §5.2).

## M2: Breakdown and Elements

| Area | Choice | Status |
|---|---|---|
| Duplicate Sheet | The copy is numbered `<number>A` and added at the end of the scene list. | unverified |
| Scene order | Sheets are listed in creation order. Strip order belongs to the Board (M3). | by design |
| Merge Sheet | The selected sheet absorbs the next one: elements are united, pages and screen time added, synopses joined with a newline, the other sheet is deleted. The kept sheet keeps its own header fields. | unverified |
| Merge Element | Sheets using the absorbed element use the kept one at the same position, or drop it if they already have it. | unverified |
| Default category settings | Cast Members: Automatic Board ID on, Allow Drop/Pickup on, Use in Daily Quantity off (the manual states the last one). Other categories: all off except Use in Daily Quantity. | partly unverified |
| Renumber ID | Numbers elements in the displayed sort order from the chosen start, skipping numbers held by locked elements. Alphanumeric IDs are renumbered too if unlocked (the manual says they are not handled). | unverified |
| Sunrise / Sunset | Sunrise must be 00:00-11:59, sunset 12:00-23:59, both validated. Shoot Time and Screen Time are validated as well (MMS accepts anything). | by design |
| Header fields | Location, Unit, Sequence, Episode and Script Day are plain text on the sheet. MMS stores them as elements of built-in header categories; that moves to M3 with boards. | deviation |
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
| Paste | Cut items land below the selected item. Copy works for banners and day breaks only (a sheet has exactly one strip per Board). | per manual |
| Delete strip | Deletes the sheet from every Board, after a warning. | per manual |
| Merge strips | The first selected strip (in board order) absorbs the others, after a warning. | unverified |
| Strip colours | I/E x time-of-day rules, first match wins, editable. Defaults: ext/day yellow, ext/night green, int/day white, int/night blue. Text colour is chosen for contrast. | conventional |
| Designer | Rows (max 4), cells with field, width, alignment, size; strip colours; layouts can be created, duplicated and deleted. Not yet: cell merging, line modes and styles, drag-resizing of borders, separate Day Break, Shoot Day and Banner designs, scale-to-content. | partial |
| Deviations | Board Find highlights and steps through matches but searches only the text fields listed in `find_matches`. Board print and export are part of M5. Conflict and red-flag icons are M6. | gap |

## M4: Calendar and Day-Out-of-Days

The manual describes the DOOD rules in prose only, so each reading below is **unverified** until a scheduler or a real MMS confirms it. Every rule has a named test in `crates/ksched-engine/src/dood.rs`.

| Area | Choice |
|---|---|
| Work days | The dates of the shoot days (Day Breaks) whose strips contain the element. Only Sub-Boards with a start date have dates. |
| Codes | `SW` first work day, `WF` last, `SWF` a single day, `W` between. `WD`/`SWD` last work day before a drop, `PW`/`PWF`/`PWD` first work day after a drop. The manual's `S` is always written `SW`. |
| Holds (`H`) | With Allow Hold Days: every company *working* day strictly between the first and last work day on which the element does not work and that is not inside a drop. Weekends, off days, holidays and move days are never holds. |
| Drops | Need holds on and Allow Drop/Pickup. A gap between two consecutive work days is dropped when the calendar days strictly between them are at least the minimum (and at least 1). **Every** qualifying gap is dropped, not only the first. A Travel, Fitting or Rehearsal event inside a gap blocks it; Unavailable does not. Days inside a drop are blank and not tallied. |
| `/` and `M` | Shown only strictly between the first and last work day and outside a drop (otherwise grey). Counted as worked only when holds are on. Company holidays are set company-wide; **move days** (`M`) are company-wide too. Both stop being working days. |
| Events | Travel (`TR`), Fitting (`FT`), Rehearsal (`R`) always show and count as worked. Unavailable shows `U`, is not tallied, and does not block drops. None and Camera Test do not reach the DOOD. A work day wins over an event on the same day. |
| First/last day | Taken from work days only, not from events. |
| Rule resolution | The Sub-Board's rule for the element if set, else the element's Allow Hold Days with the category's drop default and minimum days. |
| Columns | Every calendar day, padded to whole weeks, weeks starting Sunday (a preference later). Rows: elements of the category that work or have a DOOD event on the Sub-Board. |
| Totals | Worked, held, travel, fitting, rehearsal. |
| Not built yet | Linked-element expansion (M6), DOOD Report and Summary (M5), red flags and conflicts on the grid (M6), the calendar strip designer (day cells use fixed content), dragging strips onto calendar dates (needs the split screen, M6), calendar print/export (M5). |

## M5: Reports and printing

| Area | Choice | Status |
|---|---|---|
| PDF | `krilla` 0.8 (spike result): fonts are embedded and subset, pages and sizes verified by re-reading the file. Print font is Liberation Sans (SIL OFL), bundled. | decided |
| Print | "Print" writes the PDF to the system temp folder and opens it in the default viewer, which prints. There is no in-app print dialog yet. | by design |
| Paper | Letter or A4, portrait or landscape per report, 0.5 in margins. Page numbers read `n / total`. | by design |
| One-line Schedule | One row per layout row of the Board's layout, strip colours kept. Shoot Day (black) and End of Day (totals) rows follow each day's strips, as on the Board. Several Sub-Boards print one after the other, each with a banner and a new page. Date range keeps whole days whose date is inside it, and drops the unscheduled tail. | unverified |
| Shooting Schedule | The One-line rows plus a line per category under each strip. | unverified |
| DOOD Report | Two weeks per page width, Sunday first, totals (worked, held, travel, fitting) on the last chunk. One section per category that has rows. Without a start date the report asks for one instead of printing a partial grid. | unverified |
| Daily Category Total | *Daily* counts distinct elements per category per day. *Full* counts every appearance on every strip of the day. Both are guesses at the manual's wording. Needs Day Breaks. | unverified |
| Breakdown Report | By strip: one sheet per page. By day: one block per day with each element once and the scenes it is in, `ANA [1, 3]`. | unverified |
| Calendar Report | One month per page, Sunday first, with shoot day number, scenes, pages, estimated time, events, holidays and shaded off days. | unverified |
| Element List | Board ID, name, scene count and numbers, day count and numbers. Element Detail: date, day, scene and set for each appearance. | unverified |
| Excel | One sheet per section; integers and decimals are numbers, other text stays text (so `007` and `1A` keep their form). Not offered for the Calendar and Breakdown reports. | by design |
| Not built yet | Saved report layouts and `.ksreport` files and the Conflict and Red Flag reports (M6/M7), One-line Vertical with the cast ID grid (M7), images in Element Detail (M7), "Header menu" beyond title, date and page numbers, drag-reordering of report pages, per-report category column choices in Excel. | gap |
