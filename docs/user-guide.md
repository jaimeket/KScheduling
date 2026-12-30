# KScheduling user guide

A tour in the order most productions work. If you know Movie Magic, see
[Coming from Movie Magic Scheduling](coming-from-movie-magic.md). Every change can be undone (**Edit > Undo**, or
Cmd+Z), and the window title shows a dot when there are unsaved changes.

## 1. Start

- **File > New Schedule** starts with the 24 built-in categories, one Board ("Stripboard") with
  one Sub-Board and the Boneyard.
- **Help > Guided Tour** goes through the screens with *Night Train*, a short sample production.
  **File > Open Sample Schedule** opens it without the tour.
- **File > New from Template...** starts from a kind of production: Feature Film, Episodic Series,
  Commercial or Music Video, Vertical Series or Multi-Camera. Each brings its categories, strip
  layout, usual sort and how much fits in a day. The sort and the day limit are only what the
  dialogs start with, and you can change them there.
- **File > Import Script...** reads a Final Draft script (`.fdx`) or a scheduling export (`.sex`).
  Every scene heading becomes a sheet, and every speaking character becomes a Cast Member.
  Tagged elements go to their categories, and a category that does not exist is made.
  New scenes land in the **Boneyard** of every Board. See "Script revisions and tables" below.
- On a Mac, a double-click on a `.ksched` file in Finder opens it.
- **Production Info...** (a button in the Reports tab) sets the title and company printed on reports.

### Several schedules at once

A schedule opens beside the ones that are open already. The name next to the menus shows which one you are
looking at: click it to change to another, to go to the **Home** screen, or to open a recent one. **Ctrl+Tab** goes to
the next. A dot marks those with unsaved changes.

Each keeps its own undo history, selection and split screen. **File > Close Schedule** (Cmd+W) closes the one you
see. Closing it, or quitting, asks about each schedule with unsaved changes. A file can be open only
once, and no other schedule can be saved over it.

### Your work is protected

- **Unsaved changes** are written to a separate recovery copy about a second after you pause, and at
  least every five seconds while you work. Your own file is not touched. If KScheduling or the
  computer stops, the next start lists what was not saved: **Restore** it, **Delete** it, or
  **Decide Later**.
- **Backups:** each save also keeps a dated copy. **File > Restore a Backup...** lists them and opens
  one as a new, unsaved schedule. The newest ten are always kept; older ones thin out to one an
  hour for a day, one a day for a month, then one a week.
- **Files from KScheduling 1.0** open as they are. The first save writes the new format and keeps the old
  file beside it, as `name (format 1).ksched`. KScheduling 1.0 cannot open the new format.
- **File > Open Recent** lists the last ten schedules.
- **File > Save as Template** keeps the categories, layouts, colours and Boards of a schedule without
  its scenes. To start from one: **File > New from Template... > From a file...**

The copies are in `KScheduling` inside your user data folder (on a Mac,
`~/Library/Application Support/KScheduling`), in `Recovery` and `Backups`.

### Script revisions and tables

**File > Import Revisions...** compares a new version of the script with the schedule, scene number by
scene number, and lists what is different. Nothing changes until you press **Accept Changes**.

- Give the revision a name, a page colour and a date. The colour after the last one is suggested.
- Untick a scene, or one of its changes, to leave it as it is.
- **Added** scenes go to the Boneyard. **Changed** scenes keep their place on the Board. **Removed** scenes
  become Omitted and can be restored.
- Cast who no longer speak in a scene are listed but not ticked: they may still be in it.
- A scene that you split keeps its parts. Its new page count is shown for you to divide by hand.
- In a series, choose the episode the script is for. Otherwise the scenes of the other episodes
  count as removed.
- A script without scene numbers is matched by its headings, and the window says so.
- One Undo takes everything back. The Breakdown shows the last revision of each scene in the date
  block, and a strip layout can show it in a cell (**Revision**).

**File > Import Table (CSV)...** makes scenes from a spreadsheet saved as CSV. Each column is matched by
its name; correct the ones that are wrong and choose **Do not import** for the rest. Several names in one
cell are separated by commas, or by semicolons if a name has a comma. `35 x Passengers` is a quantity.
Every row becomes a new scene, also if that number exists already.

**File > Export** writes the breakdown, or the Day-Out-of-Days of the current Sub-Board, as CSV for a
spreadsheet. A breakdown exported this way can be imported again.

### Other scheduling programs

- **File > Export > Scheduling Export (.sex)...** writes the scenes and their elements in the old exchange format
  of scheduling programs. It has no Boards or dates. **File > Import Script...** reads such a file.
- **File > Export > Universal Schedule (.uss)...** writes the whole schedule, with its Boards, days and
  calendars, for programs that read the Universal Schedule Standard.
- **File > Import Universal Schedule (.uss)...** opens one as a new, unsaved schedule.

If something has no place in the file, such as omitted scenes or quantities, the line at the bottom says what
was left out. Movie Magic's own `.mmsx` files are encrypted and cannot be opened:
see [Coming from Movie Magic Scheduling](coming-from-movie-magic.md) for a way round.

## 2. Break down (Breakdown tab, Cmd+1)

The arrows at the top left step through the sheets. Click the scene name beside them to jump to another,
or the list button to keep the scene list open. **New Sheet** is at the right.

- **Header**: 17 fields. Drag a field by its label to move it. Times are checked (sunrise
  before noon, sunset from noon on), pages look like `2 3/8`. Set, Location, Unit and the like are
  elements too: `stage 1` and `Stage 1` are the same place.
- **Quick Add**: type a name and press Enter. An existing element is reused, a new one is made
  in the chosen category and gets the next Board ID if the category numbers automatically.
  Elements **linked** to it come along (see Elements below).
- **Date block**, at the right of the header, in the colour of the strip: the date and shoot day.
  Double-click it to see the strip on the Board.
- **Category panels**: pick from the list or type a name and press Enter; point at an element for its
  remove button. Drag the dots to reorder panels, **Hide Empty** to hide unused ones.
- **Quantity**: type how many the scene needs in the small box beside an element (35 passengers). Leave
  it empty for one. Untick the box next to it when the scene reuses what another scene of the same day
  already has: the number is then left out of the day's total, which is marked with `*`. Categories
  with **Use in Daily Quantity** off, such as Cast Members, have no boxes.
- **Images** at the bottom: pictures of the scene.
- **Merge** (with the next sheet), Duplicate and Delete are beside New Sheet.

## 3. Arrange (Board tab, Cmd+2)

New scenes sit in the Boneyard. Select them (Cmd+A in the Boneyard), then **Move To** a Sub-Board.

| You want to | Do this |
|---|---|
| Select | Click; Cmd-click toggles; Shift-click selects a range; arrow keys move, Shift+arrow extends |
| Reorder | Drag with the mouse (a line shows where it will land) |
| Cut, copy, paste | Cmd+X, C, V. Paste lands below the selected strip. A copied strip gets a breakdown sheet of its own |
| Delete | Delete or Backspace. Deleting a strip deletes the scene from every Board, after a warning |
| Send strips to an end | **Move To > Top** or **Bottom** |
| Add a banner | Cmd+B, then type. Right-click a strip for **Insert Banner > Above** or **Below** |
| Change a banner | Its pencil, or a double-click: text, duration, size, font, colour. **Done** or Enter closes it |
| Mark the start of a unit | Shift+Cmd+B: a **Unit Banner** totals the strips down to the next one or the end of the day |
| Make shooting days | **New Day Break** for one, or the arrow menu beside it to insert them by page 8ths, shoot time or screen time, or to remove all |
| Split a scene over two days | Right-click > **Split Scene**: name the parts and divide the pages |
| Omit a scene | Right-click > **Mark as Omitted**. It stays in the Boneyard, in grey, and counts for nothing until **Restore Omitted Scene** |
| Sort | **Sort**: up to three header fields. Banners stay on top, day breaks are removed |
| Find | Cmd+F: the search box highlights and steps through matches |
| Change column widths | Drag the marks on the ruler above the strips |
| Open the sheet | Double-click a strip, or press Enter |
| Design the strips | **Layout** menu > **Design** (below) |

The **Strip Designer** has a design for each type: Strip, Day Break, Shoot Day, Banner and Unit Banner.
Drag a field from the list onto the strip, drag a cell to move it, or drag it off to remove it. Drag
the borders to size cells and rows. Select a cell to set its font, colour, alignment, how many rows it
covers, and whether the strip grows to show all of its text. **Strip Colors** has the colours by I/E and
time of day. Spanish words such as DÍA, NOCHE and AMANECER get the colours of DAY, NIGHT and DAWN, unless a rule
names them. The preview uses your own scenes, and reports print the strip as you see it.

Each **Board** is a whole arrangement of the same strips (for example two units, or an episode
block). Each Board has **Sub-Boards**; the Boneyard holds the unscheduled ones. A strip appears
exactly once in every Board.

Day numbers come from the day breaks. Dates need a start date: set it in the Calendar tab, or in
**Sub-Board Settings** (in the **Sub-Board** menu).

## 4. Calendar (Cmd+3)

A month at a time for the selected Sub-Board. Each shoot day has a bar with its number and pages, and
its scenes below: scene, set and cast IDs. Click a day for its details, conflicts and red flags. Drag a
strip to another shoot day, or an event to any day. Right-click a day to set the start date, mark an
off day (this Sub-Board), a company holiday or a move day (all Boards), add an event or a red
flag. Events are Travel, Fitting, Unavailable, Rehearsal, Camera Test or None, with dates, a
colour and elements; a double-click on a day adds one.

**Filter**, at the left, shows only one category or the elements you tick. **Actions** holds the working
week, the red flag types and the **Calendar Strip Designer**, which works like the one on the Board.
**View** has a switch for everything the days show. *Red flag clashes* are flags on days when the element
works; *all red flags* shows the others too.

## 5. Day-Out-of-Days (Cmd+4)

Pick a category. Rows are elements, columns are calendar days. Names and totals (Worked, Held, and Total,
which is the two together) stay in view while you scroll. The arrows move a week at a time.

| Code | Meaning |
|---|---|
| `SW` `W` `WF` `SWF` | start, working, finish, single day |
| `H` | hold: a working day between first and last day, if the element allows holds |
| `WD` `SWD` / `PW` `PWF` | last day before a drop / first day after it |
| `TR` `FT` `R` | travel, fitting, rehearsal events |
| `/` `M` | company holiday, company move day |
| grey | company off day |

An element is dropped at most once, in its first gap that is long enough. Other gaps are holds. For
Cast Members the minimum is 10 days in a new schedule. Sets, Locations and Units are at the end of the
category list.

Point at a row and click its pencil to set **Allow Hold Days**, **Allow Drop/Pickup** and the minimum days
between drop and pickup for this Sub-Board. **Sort** orders the rows by up to three values until you
leave the tab; without it they are in scene order. **Codes** changes the letters, here and in the
reports. The two arrows swap rows and columns.

## 6. Elements (Cmd+5)

Categories on the left, elements on the right, with their scenes, pages, days, first and last day, events,
and conflicts and flags. Edit names and Board IDs in the list. Click a column heading to sort by it, or choose
**Custom** and drag the rows. **Renumber** gives new Board IDs in the order you see, from the number beside it.

Tick one or more elements to **Lock IDs**, **Unlock IDs**, **Merge** them into one, **Move To** another category
or **Delete** them.

The pencil opens an element:

- **Details**: name, Board ID, exclusion from the Board.
- **DOOD**: hold days, and another rule for this Sub-Board.
- **Links**: adding this element to a sheet adds the linked ones, for all episodes or only some.
  *Retroactive* applies it to existing sheets.
- **Properties**, **Images** (with a note each, and the one that prints in reports), and **Scenes**.
- **Days & Dates**: its shoot days and events. **Add Event** makes one for it.
- **Red Flags**.

The pencil beside the title edits the category: its defaults for new elements, its properties, and
**Duplicate Category**.

Set, Location, Unit and the other header fields are at the end of the list. Renaming one here changes
it on every sheet, and **Merge** joins two spellings of the same place. The sort order is kept with
the category and is also used by the reports.

## 7. Conflicts and red flags

The flag and triangle at the top right count red flag hits and conflicts. Click either to open
**Conflicts & Red Flags**. A *conflict* is the same
element, Set or Location scheduled on the same date in two Sub-Boards of a Board. A *red flag hit* is a flagged
element working on a flagged date. Click an entry to jump to the strip. Strips, Calendar days and
Day-Out-of-Days cells show small icons (switch them per layout in the strip designer).

The **Red Flags** tab (Cmd+6) lists every red flag. To add some, tick the elements, click the dates (Shift
for a range), choose a type and press **New Red Flag**: each element gets one on each date. Filter the list
by name, note or type, or to working days only. **Export / Print** opens the Red Flag Report with the
flags in the list.

## 8. Reports (Cmd+7)

Choose a report on the left, set its options, and see the pages as they will print. **Export PDF**,
**Export Excel** (not for the Calendar and Breakdown reports) and **Print** are above the pages.

The reports are One-line Schedule, One-line Vertical, Shooting Schedule, DOOD Report, DOOD Summary, Daily
Category Total, Breakdown Report, Calendar Report, Element List, Element Detail, Conflict Report and
Red Flag Report. Daily Category Total adds the quantities: *Daily* leaves out what is unticked,
*Full* counts everything. On the Board, **Print All** and **Print Selected** open the One-line Schedule.

### Your own reports

- **Save** keeps the options of a report in the schedule. **This Report > Save as New Report...** makes
  one of your own, for example a Shooting Schedule for the wardrobe department.
- Drag the reports into the order you like. **This Report** also renames and deletes your own.
  **Save settings...** and **Load settings...** there carry one to another schedule as a `.ksreport`
  file, with its layouts.

### What is in it

- **Sub-Boards:** tick several to get one schedule in order of date, with the name of each unit.
- **Filter...** keeps only the scenes with the elements you choose. Days without any are left out;
  the totals at the end of a day are still those of the whole day.
- **Categories:** what the Shooting Schedule, the DOOD and the lists show.
- **Layout** picks the strips' look, and **Design...** opens the Strip Designer. A change to a layout shows
  on every Board and report that uses it.
- The DOOD Report ends with the Summary. For a series, tick the option for a grid per episode; the
  whole block follows. In Excel its totals are formulas, so they follow if you change a code.

### Header, foot and cover

**Header** picks what is at the top and the foot of each page, and **Edit...** opens the header
layouts: type any text and add fields such as the title, the dates or the page number. **Cover page**
puts the production's details on a page of its own, from **Production Info...**.

### Print

**Print** asks for the printer, the copies, the pages (`1-3, 5`, or nothing for all) and
whether to use both sides. **Open in the PDF Viewer Instead** leaves printing to your viewer.

## 9. Split screen and Find & Replace

**View**, or the button at the right of the tabs, puts a second pane on the right: Board, Breakdown, Calendar, Images, or **Advanced Find
& Replace**. With two Board panes you can drag strips from one Sub-Board to another; dropping a
strip on a shoot day in the Calendar moves it into that day. Find & Replace marks matching strips
red on the Board; tick a rule's box to replace in it. You see every change before it is made. A blank replacement
blanks text or unlinks elements. Pages and screen time are found by range, `from` and `to`.

## 10. Preferences

**File > Preferences**, Cmd+comma, or the gear at the top right. **Appearance** has the theme (**Dark**, or
**Light Grey**, which is lighter and easier to read), the interface size and compact spacing; changes show at
once. Also: language (translation files are read from the folders listed in the
dialog; **Reload translations** shows edits at once), the first day of the week, the date format, and
**Save changes to my file automatically** (off at first), which also saves a schedule that already
has a file after a five-second pause.

## Keyboard

| Keys | Action |
|---|---|
| Cmd+N, O, W, S, Shift+S | New, open, close, save, save as |
| Ctrl+Tab | The next open schedule |
| Tab, Shift+Tab | The next or previous box or button |
| Arrows, Enter | In a box with a list: pick a name |
| Cmd+Z, Shift+Cmd+Z | Undo, redo |
| Cmd+1 to 7 | Breakdown, Board, Calendar, Day-Out-of-Days, Elements, Red Flags, Reports |
| Cmd+K | Breakdown: Quick Add |
| Cmd+F | Board: find |
| Cmd+P | Print |
| Cmd+, | Preferences |
| Cmd+X, C, V, A, B | Board: cut, copy, paste, select all, insert banner |
| Shift+Cmd+B | Board: insert Unit Banner |
| Arrows, Home, End, Page keys | Board: move the selection (Shift extends) |
| Enter, Esc | Board: open the strip, clear the selection |
| Delete | Board: delete the selection |

**Help > Keyboard Shortcuts** shows this list in the app. (Ctrl replaces Cmd on other systems.)

Every box and button can be reached with Tab and has a name for screen readers such as VoiceOver.

## Command line

```sh
ksched-cli validate film.ksched
ksched-cli import script.fdx -o film.ksched [--template base.kstemplate] [--name "My Film"]
ksched-cli import scenes.csv -o film.ksched --template commercial
ksched-cli import schedule.uss -o film.ksched
ksched-cli export film.ksched -k breakdown -o scenes.csv
ksched-cli export film.ksched -k uss -o film.uss
ksched-cli report film.ksched -k dood -o dood.pdf [--from 2027-03-01 --to 2027-03-31] [--a4]
```

`--template` takes a file or one of ours: feature, episodic, commercial, vertical, multi_camera.
`export` makes `breakdown` or `dood` as a table, or `sex` or `uss` for other programs.

Report names: one-line, vertical, shooting, dood, dood-summary, daily-total, breakdown,
calendar, elements, element-detail, conflicts, red-flags. The name of a report saved in the
schedule works too: `-k "For wardrobe"`. A DOOD written to `.xlsx` has its totals as formulas.
