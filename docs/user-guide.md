# KScheduling user guide

A tour in the order most productions work. Every change can be undone (**Edit > Undo**, or
Cmd+Z), and the window title shows a dot when there are unsaved changes.

## 1. Start

- **File > New Schedule** starts with the 24 built-in categories, one Board ("Stripboard") with
  one Sub-Board and the Boneyard.
- **File > Open Sample Schedule** opens *Night Train*, a short sample production.
- **File > Import Script...** reads a Final Draft script (`.fdx`, or a `.sex` tagging export).
  Every scene heading becomes a sheet, and every speaking character becomes a Cast Member.
  New scenes land in the **Boneyard** of every Board. A `.sex` file is read as a script too, but
  the tags in it are not imported yet and the status line says so.
- **Production Info...** (a button in the Reports tab) sets the title and company printed on reports.

### Your work is protected

- **Unsaved changes** are written to a separate recovery copy about a second after you pause, and at
  least every five seconds while you work. Your own file is not touched. If KScheduling or the
  computer stops, the next start lists what was not saved: **Restore** it, **Delete** it, or
  **Decide Later**.
- **Backups:** each save also keeps a dated copy. **File > Restore a Backup...** lists them and opens
  one as a new, unsaved schedule. The newest ten are always kept; older ones thin out to one an
  hour for a day, one a day for a month, then one a week.
- **File > Open Recent** lists the last ten schedules.
- **File > Save as Template** keeps the categories, layouts, colours and Boards of a schedule without
  its scenes. **File > New from Template** starts from one.

The copies are in `KScheduling` inside your user data folder (on a Mac,
`~/Library/Application Support/KScheduling`), in `Recovery` and `Backups`.

## 2. Break down (Breakdown tab, Cmd+1)

Pick a scene on the left. On the right:

- **Scene Header**: 17 fields. Drag the `≡` handle to reorder them. Times are checked (sunrise
  before noon, sunset from noon on), pages look like `2 3/8`.
- **Quick Add**: type a name and press Enter. An existing element is reused, a new one is made
  in the chosen category and gets the next Board ID if the category numbers automatically.
  Elements **linked** to it come along (see Elements below).
- **Category panels**: drag to reorder, **Hide Empty** to hide unused ones.
- **Images** at the bottom: pictures of the scene.
- Buttons: first/previous/next/last, **Merge** (with the next sheet), Duplicate, Delete.

## 3. Arrange (Board tab, Cmd+2)

New scenes sit in the Boneyard. Select them (Cmd+A in the Boneyard), then **Move To** a Sub-Board.

| You want to | Do this |
|---|---|
| Select | Click; Cmd-click toggles; Shift-click selects a range; arrow keys move, Shift+arrow extends |
| Reorder | Drag with the mouse (a line shows where it will land) |
| Cut, copy, paste | Cmd+X, C, V. Paste lands below the selected strip. Only banners and day breaks can be copied |
| Delete | Delete or Backspace. Deleting a strip deletes the scene from every Board, after a warning |
| Add a banner | Cmd+B |
| Make shooting days | **+ DAY BREAK** for one, or **Automatic Day Breaks** by pages, shoot time or screen time |
| Sort | **Sort Strips**: up to three header fields. Banners stay on top, day breaks are removed |
| Find | The search box highlights and steps through matches |
| Open the sheet | Double-click a strip, or press Enter |
| Design the strip | **Design**: rows, fields, widths, colours, import and export of layouts |

Each **Board** is a whole arrangement of the same strips (for example two units, or an episode
block). Each Board has **Sub-Boards**; the Boneyard holds the unscheduled ones. A strip appears
exactly once in every Board.

Day numbers come from the day breaks. Dates need a start date: set it in the Calendar tab, or in
**Sub-Board Settings** (the `⋯` menu next to the Sub-Board tabs).

## 4. Calendar (Cmd+3)

A month at a time for the selected Sub-Board. Right-click a day to set the start date, mark an
off day (this Sub-Board), a company holiday or a move day (all Boards), add an event or a red
flag. Events are Travel, Fitting, Unavailable, Rehearsal, Camera Test or None, with dates, a
colour and elements. The gear menu sets the working week and the red flag view (Standard shows a
flag only when the element is scheduled that day, List shows every flagged date).

## 5. Day-Out-of-Days (Cmd+4)

Pick a category. Rows are elements, columns are calendar days.

| Code | Meaning |
|---|---|
| `SW` `W` `WF` `SWF` | start, working, finish, single day |
| `H` | hold: a working day between first and last day, if the element allows holds |
| `WD` `SWD` / `PW` `PWF` | last day before a drop / first day after it |
| `TR` `FT` `R` | travel, fitting, rehearsal events |
| `/` `M` | company holiday, company move day |
| grey | company off day |

Click an element's name to set **Allow Hold Days**, **Allow Drop/Pickup** and the minimum days
between drop and pickup for this Sub-Board. **Switch view** swaps rows and columns.

## 6. Elements (Cmd+5)

Categories on the left, elements on the right. Edit names and Board IDs, lock IDs, **Renumber
ID** from a number in the current sort order, Move To another category, Merge into another
element, Delete. Click an element's scene count to open its editor: exclusion from the Board,
hold days, property values, **pictures**, **linked elements** (adding this element to a sheet adds
the linked ones, for all episodes or only some; *Retroactive* applies it to existing sheets) and
**red flags**. **Red Flag Types...** manages the kinds and colours.

## 7. Conflicts and red flags

The `⚠ n` button in the menu bar opens **Conflicts & Red Flags**. A *conflict* is the same
element scheduled on the same date in two Sub-Boards of a Board. A *red flag hit* is a flagged
element working on a flagged date. Click an entry to jump to the strip. Strips, Calendar days and
Day-Out-of-Days cells show small icons (switch them per layout in the strip designer).

## 8. Reports (Cmd+6)

Choose a report on the left, set its options, and see the pages as they will print.

One-line Schedule, One-line Vertical, Shooting Schedule, DOOD Report, DOOD Summary, Daily Category
Total, Breakdown Report, Calendar Report, Element List, Element Detail, Conflict Report, Red Flag
Report. **Export PDF**, **Export Excel** (not for the Calendar and Breakdown reports) and
**Print** (opens the PDF in your viewer). **Save settings...** and **Load settings...** keep a
report's look in a `.ksreport` file. On the Board, **Print All** and **Print Selected** open the
One-line Schedule.

## 9. Split screen and Find & Replace

**View** puts a second pane on the right: Board, Breakdown, Calendar, Images, or **Advanced Find
& Replace**. With two Board panes you can drag strips from one Sub-Board to another; dropping a
strip on a shoot day in the Calendar moves it into that day. Find & Replace marks matching strips
red on the Board; tick a rule's box to replace in it. A blank replacement asks first, because it
blanks text or unlinks elements.

## 10. Preferences

**File > Preferences**: language (translation files are read from the folders listed in the
dialog; **Reload translations** shows edits at once), the first day of the week, the date format, and
**Save changes to my file automatically** (off at first), which also saves a schedule that already
has a file after a five-second pause.

## Keyboard

| Keys | Action |
|---|---|
| Cmd+N, O, S, Shift+S | New, open, save, save as |
| Cmd+Z, Shift+Cmd+Z | Undo, redo |
| Cmd+1 to 6 | Breakdown, Board, Calendar, Day-Out-of-Days, Elements, Reports |
| Cmd+X, C, V, A, B | Board: cut, copy, paste, select all, insert banner |
| Arrows, Home, End, Page keys | Board: move the selection (Shift extends) |
| Enter, Esc | Board: open the strip, clear the selection |
| Delete | Board: delete the selection |

(Ctrl replaces Cmd on other systems.)

## Command line

```sh
ksched-cli validate film.ksched
ksched-cli import script.fdx -o film.ksched [--template base.kstemplate] [--name "My Film"]
ksched-cli report film.ksched -k dood -o dood.pdf [--from 2027-03-01 --to 2027-03-31] [--a4]
```

Report names: one-line, vertical, shooting, dood, dood-summary, daily-total, breakdown,
calendar, elements, element-detail, conflicts, red-flags.
