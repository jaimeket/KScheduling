# KScheduling User Guide

**From script to shooting schedule, with *Dracula***

English · [Español](user-guide.es.md)

![The Board of Dracula, in Whitby](images/04-board-days.png)

This guide takes one film through the whole of KScheduling: from the script to the reports that go out to the crew.
It is for assistant directors, production managers, coordinators and anyone who is learning to schedule. You do not
need to have used scheduling software before.

The chapters follow the order of the work. You can read them as a course, or go straight to the one you need.

| | Chapter | What you will be able to do |
|---|---|---|
| 1 | [Start](#1-start) | Open the sample, find your way around the window, save safely |
| 2 | [Bring in the script](#2-bring-in-the-script) | Import a script, a revision or a spreadsheet |
| 3 | [Break it down](#3-break-it-down) | Record what each scene needs |
| 4 | [Build the Board](#4-build-the-board) | Turn strips into shooting days |
| 5 | [Design the strips](#5-design-the-strips) | Choose what a strip shows, and its colors |
| 6 | [Put it on the Calendar](#6-put-it-on-the-calendar) | Set dates, holidays, moves and events |
| 7 | [Read the Day-Out-of-Days](#7-read-the-day-out-of-days) | See who works, holds and travels |
| 8 | [Look after the elements](#8-look-after-the-elements) | Tidy names, IDs, links and pictures |
| 9 | [Solve conflicts and red flags](#9-solve-conflicts-and-red-flags) | Find clashes and clear them |
| 10 | [Send out the reports](#10-send-out-the-reports) | Make PDF, Excel and paper for each department |
| 11 | [Work faster](#11-work-faster) | Split the screen, find and replace |
| 12 | [Make it yours](#12-make-it-yours) | Theme, language, keyboard |
| | [Words used in this guide](#words-used-in-this-guide) | |

### The film

*Dracula* is a feature adapted for this guide from Bram Stoker's novel. It is big enough to have real problems:

| | |
|---|---|
| Script | 58 scenes, 94 6/8 pages |
| Main Unit | 29 shoot days, Monday April 5 to Tuesday May 18, 2027 |
| Second Unit | 5 shoot days: the ship in the water tank, the wolf, the river and the road |
| Cast | 19, from Jonathan Harker (1) to the Innkeeper (19) |
| Places | Two stages, a water tank, Hertfordshire, Whitby, London, Surrey, Sussex and Romania |
| Left for you to solve | 5 conflicts, 3 red flags, and one scene without a location |

The files are in the folder `samples/dracula` of the project:

| File | What it is |
|---|---|
| `dracula.ksched` | The finished schedule, used in most chapters |
| `dracula.fdx` | The script, in Final Draft format |
| `dracula-blue.fdx` | The blue revision of the script |
| `dracula-pickups.csv` | Six insert shots, in a spreadsheet |
| `pictures` | Artwork to attach to scenes and elements |

### How to read it

- **Bold** words are what you see on the screen. **File > Save** means the Save command in the File menu.
- Shortcuts are for the Mac. On Windows and Linux, press Ctrl where the guide says Cmd.
- Three kinds of note stand apart from the text:

> **Try it.** A short exercise with *Dracula*.

> **Tip.** A faster or safer way.

> **Careful.** Something that can surprise you.

---

## 1. Start

### The Home screen

![The Home screen](images/01-home.png)

KScheduling opens on Home. The left side starts a schedule: a new one, one from a template, a file you have, the short
sample *Night Train*, or a guided tour of it. The right side lists the schedules you used last. **View > Home** brings
you back here at any time.

> **Try it.** Copy the folder `samples/dracula` to your desktop, so that the original stays as it is. Choose
> **Open...** and pick `dracula.ksched` in your copy.

### The window

![The Board, with the bars above it](images/04-board.png)

From top to bottom:

1. **Menus and the schedule's name.** Several schedules can be open. Click the name to change from one to another, or
   press Ctrl+Tab. A dot and the word *edited* mean there are changes you have not saved.
2. **Flag and triangle**, at the top right. They count red flags and conflicts. Next to them are undo, redo and
   **Preferences** (the gear).
3. **Seven tabs**: Breakdown, Board, Calendar, Day-Out-of-Days, Elements, Red Flags and Reports. Cmd+1 to Cmd+7 open
   them. The button at the far right splits the screen.
4. **Board and Sub-Board.** What you choose here applies to every tab.
5. **The tools of the tab**, and below them the work itself.
6. **The line at the bottom**: strips, pages and days of the Sub-Board, and what the last command did.

All tabs show the same schedule. Move a scene on the Board, and the Calendar, the Day-Out-of-Days and the reports
change with it.

> **Tip.** You can undo everything, as many steps back as you like: Cmd+Z, and Shift+Cmd+Z to do it again. Try things.

### Starting your own film

![The File menu](images/01-file-menu.png)

**File > New Schedule** gives you an empty schedule with 24 categories, from Cast Members to Music.

**File > New from Template...** starts closer to the job:

![The five templates](images/01-templates.png)

| Template | Sorted by | A day is |
|---|---|---|
| Feature Film | Location, I/E, time of day | 4 pages |
| Episodic Series | Location, set, time of day. The episode is on every strip | 7 pages |
| Commercial or Music Video | Location, set, scene. Has categories for product, agency and styling | 12 hours |
| Vertical Series | Location, set, script day, over many short episodes | 12 pages |
| Multi-Camera | Episode, scene. Has Sub-Boards for the pre-shoot and the tape night | 12 pages |

The sort and the size of a day are only what the dialogs suggest first. When a show has settled into its own way of
working, keep it with **File > Save as Template**: the categories, layouts, colors and Boards, without the scenes.

### Saving, and not losing work

- **Save** (Cmd+S) writes a `.ksched` file. The pictures you attach are inside it, so one file is all you need to
  send.
- While you work, a **recovery copy** is written a second or so after each pause. If the computer stops, the next
  start offers to **Restore** what was not saved.
- Every save also keeps a **backup** with its date. **File > Restore a Backup...** opens one as a new schedule and
  leaves your file alone.
- **Preferences** has a switch to save to your own file automatically. It is off at first.

---

## 2. Bring in the script

### Import the scenes

**File > Import Script...** reads a Final Draft script (`.fdx`), or a scheduling export (`.sex`) from another program.

![Dracula just after the import](images/02-imported.png)

Each scene heading becomes a **breakdown sheet**: interior or exterior, set, time of day, number and pages. Everyone
who speaks becomes a Cast Member in that scene. If the script was tagged in Final Draft, props, stunts, animals and the
rest arrive in their categories too, as they do here.

> **Try it.** Choose **File > New Schedule**, then **File > Import Script...** and pick `dracula.fdx`. The line at the
> bottom says *Imported 58 scenes*. Leave this schedule open: chapter 4 uses it.

> **Careful.** A script says who *speaks*, not who is *there*. In scene 14 Harker says nothing and the Count is
> asleep; both are there because the script was tagged. Go through each scene for silent cast before you trust the
> Day-Out-of-Days.

New scenes are not on any shooting day yet. They wait in the **Boneyard**, which is in the **Sub-Board** menu:

![58 strips in the Boneyard](images/02-boneyard.png)

### Import a revision

Scripts change after you have scheduled them. **File > Import Revisions...** compares the new draft with the schedule,
scene number by scene number, and shows what is different. Nothing has happened yet at this point.

![What the blue pages change](images/02-revisions.png)

- **Added** scenes will go to the Boneyard.
- **Changed** scenes will keep their place on the Board and take the new pages, heading or cast.
- **Removed** scenes will be marked Omitted. You can restore them.
- Untick a scene, or one line of it, to leave it as it is.
- Actors who no longer speak in a scene are listed but not ticked. They may still be standing in it.

Give the revision a name, its page color and a date, and press **Accept Changes**. One undo takes all of it back.

> **Try it.** In `dracula.ksched`, import `dracula-blue.fdx`. The harbour scene (24) is longer and now has Lucy in it.
> Scene 29 moves from night to dusk. A scene in the Keeper's Lodge (34A) is new, and the London Docks (51) are
> cut. Accept, then look in the Boneyard:

![The Boneyard after the blue pages](images/02-revised-boneyard.png)

The new scene waits for a day. The omitted one stays there in grey and counts for nothing. Now press Cmd+Z, so that the
rest of the guide matches your screen.

> **Careful.** If you split a scene over two days, a revision updates every part, but you divide its new pages by hand.
> The window tells you when that is needed.

### Import a spreadsheet

Second unit lists, pick-ups and inserts often arrive as a table. Save it as CSV and use **File > Import Table
(CSV)...**

![Matching the columns of the table](images/02-import-table.png)

KScheduling guesses what each column holds and shows an example beside it. Correct the ones that are wrong, and choose
**Do not import** for those you do not need. In one cell, separate names with commas. `35 x Passengers` is a quantity
of 35.

> **Careful.** Every row becomes a *new* scene, even if its number is already in the schedule. For changes to scenes
> that exist, use Import Revisions.

### Files for other programs

**File > Export** writes the breakdown or the Day-Out-of-Days as CSV, and the schedule as `.sex` (scenes and elements)
or `.uss` (Universal Schedule: also the Boards, days and calendars). If something has no place in the file, the line at
the bottom says what was left out. **File > Import Universal Schedule (.uss)...** opens such a file as a new schedule.

---

## 3. Break it down

The **Breakdown** tab (Cmd+1) has a sheet for each scene. What you record here is what every department will read.

![The sheet of scene 24](images/03-breakdown.png)

### Move between scenes

The arrows at the top left go from sheet to sheet. Click the scene's name to jump to another, or the list button to
keep the whole list open:

![The list of scenes](images/03-scene-list.png)

### The header

The top of the sheet has 17 fields. The ones that matter most to the schedule:

| Field | Write | Used for |
|---|---|---|
| **I/E**, **TOD** | `EXT`, `NIGHT` | The color of the strip |
| **Set** and **Location** | `WHITBY HARBOUR` and `Whitby, Yorkshire` | The place in the story, and the place you drive to |
| **Pg(s)** | `2 3/8` | How much there is to shoot. A page has eight eighths |
| **Shoot Time** | `06:00` | How long you need on the day |
| **Screen Time** | `02:00` | How long it will run in the film |
| **Script Day** | `N38` | Continuity: day or night, and which one |
| **Unit** | `Main Unit` | Who shoots it |
| **Sunrise**, **Sunset** | `05:40`, `20:25` | Daylight on the shooting day |

Set, Location, Unit and similar fields remember what you typed. Pick from the list when you can: `Stage A` and
`Stage A, Castle` are two different places to a computer.

The colored block at the right is the date and shoot day of the scene. Double-click it to see the strip on the Board.

> **Tip.** Drag a field by its name to move it, so that the ones you use most come first.

### Add elements

An **element** is anyone or anything a scene needs. There are two ways to add one:

- **Quick Add** (Cmd+K): type a name, choose the category and press Enter.
- **In a category's panel**: pick from its list, or type a new name and press Enter.

![Quick Add finds what you already have](images/03-quick-add.png)

As you type, KScheduling shows the elements that match and are not on this sheet yet. Use them. The same horse under
two names will look like two horses in every report.

> **Try it.** On scene 24, press Cmd+K and type `BLACK`. The film already has a *Black Calèche* and *Black Horses*.
> The *Black Dog* is not offered, because it is already in the scene. Clear the box when you have seen it.

Point at an element to see the button that takes it off the scene. **Hide Empty**, at the right, leaves only the
categories in use. Drag a panel by its dots to change the order.

![Only the categories in use](images/03-hide-empty.png)

### How many

The small box next to an element is its quantity: 50 townspeople, 6 coastguards. Leave it empty for one.

The tick beside it says that the number counts toward the day. If two scenes on the same day use the *same* 50
people, untick it in the second one. The day then needs 50, not 100. Totals that leave something out this way are
marked with `*`.

### Pictures, and other work on a sheet

**Add image...** at the bottom attaches a location photo, a storyboard or a drawing.

At the top right, **Merge** joins the sheet with the next one, and the two buttons beside it duplicate and delete it.
**New Sheet** adds a scene that is not in the script. **New Category** makes a category of your own.

---

## 4. Build the Board

The **Board** tab (Cmd+2) is where the schedule is made. Each scene is a **strip**. Its color shows where and when it
plays:

| | Day | Night |
|---|---|---|
| **Interior** | White | Blue |
| **Exterior** | Yellow | Green |

Dawn and dusk are pink. You can change all of these (chapter 5).

The order of the strips is the order of shooting. A black **day break** ends each day, with its number, date, strips,
pages and estimated time.

### A first schedule in four steps

This is what you do with a script you have just imported.

> **Try it.** Use the schedule you made in chapter 2. (In a new one, the first Sub-Board is called *Sub-Board 1*.)

**Step 1. Take the strips out of the Boneyard.** Choose **Boneyard** in the **Sub-Board** menu, press Cmd+A to select
everything, and choose **Move To > Sub-Board 1**.

![All the strips, on their way to Sub-Board 1](images/04-move-to.png)

**Step 2. Sort.** Go to Sub-Board 1 and press **Sort**. Location first, then I/E, puts everything you shoot in one place
together.

![Sort by location, then by interior and exterior](images/04-sort.png)

**Step 3. Make the days.** Open the arrow beside **New Day Break** and choose **Insert by page 8ths**. Say how much fits
in a day: four pages is usual for a feature.

![Four pages a day](images/04-auto-days.png)

You can also fill the days by shoot time or by screen time. Those need times on the sheets, and a script does not have
them.

**Step 4. Read the result.**

![A first schedule of 32 days](images/04-auto-days-done.png)

*Dracula* now takes 32 days. It is a start, not a schedule: look at Highgate Cemetery, with a day scene and a night
scene together. The rest is your judgement, one strip at a time.

> **Careful.** **Sort** removes the day breaks, and an automatic insert replaces them. Use both early, before you
> arrange days by hand.

### Move strips

| To | Do this |
|---|---|
| Select | Click a strip. Cmd-click adds one, Shift-click takes a range |
| Move | Drag. A line shows where the strips will land |
| Move a long way | **Move To > Top** or **Bottom**, or cut (Cmd+X) and paste (Cmd+V) below the selected strip |
| Send to another unit | **Move To**, and the name of the Sub-Board |
| Take out of the schedule | **Move To > Boneyard** |
| Open the sheet | Double-click, or press Enter |

> **Careful.** Delete is not the way to unschedule a scene. It deletes the scene from every Board, with its breakdown
> sheet. KScheduling warns you first, and Cmd+Z brings it back.

Right-click a strip for everything else you can do with it:

![The menu of a strip](images/04-context-menu.png)

### Day breaks and banners

**New Day Break** ends the day below the selected strip. The arrow beside it has the automatic ways, and removes them
all.

![More ways to make days](images/04-day-break-menu.png)

A **banner** (Cmd+B) is a note between strips: a company move, a meal, a call time. Double-click it to change its text,
color, size and duration. The duration is added to the estimated time of the day. In *Dracula*, *NIGHT SHOOT: call
17:00* has one hour for the wait until sunset.

A **Unit Banner** (Shift+Cmd+B) marks where a unit begins inside a day, and totals the strips below it.

### Split a scene

Some scenes do not fit in a day. Right-click the strip and choose **Split Scene...**

![Scene 9 in two parts](images/04-split-scene.png)

Name the parts and divide the pages. They have to add up to the original. Each part is a strip of its own, with the
same cast and elements. The duel at the castle gate (scene 57) is split this way over May 13 and 14.

### Omit a scene

**Mark as Omitted**, in the same menu, sends a cut scene to the Boneyard in grey. It keeps its breakdown but counts for
nothing. **Restore Omitted Scene** brings it back.

### Units: Sub-Boards

A **Sub-Board** is a line of strips with its own days and calendar. *Dracula* has two, the Main Unit and the Second
Unit.

![Main Unit, Second Unit and the Boneyard](images/04-sub-board-menu.png)

**Sub-Board Settings** has the start date, the days of the working week and the days off of that unit:

![The settings of the Main Unit](images/04-sub-board-settings.png)

### Another plan: Boards

A **Board** is one complete way to shoot the film. Every scene is in every Board, and what you do in one does not touch
the others.

![Two plans for the same film](images/04-board-menu.png)

What if Whitby went first, before the summer visitors? Make a copy with **Duplicate Board**, and move the strips there:

![Plan B: Whitby first](images/04-plan-b.png)

The flag and the triangle now count for this plan: 1 red flag and 3 conflicts, instead of 3 and 5. You have something to
compare when you meet the producer.

> **Tip.** Duplicate the Board before any big change. If the idea is bad, delete the copy.

### Find a strip

Cmd+F looks in the current Sub-Board, marks what it finds and steps through it with the arrows.

![Two strips in the harbour](images/04-find.png)

---

## 5. Design the strips

The **Layout** menu chooses how strips look. *Dracula* has two layouts. *Locations and Times* adds a line with the
location, story day, sequence and shoot time:

![The second layout, with three lines](images/04-layout-locations.png)

**Layout > Design** opens the Strip Designer.

![The Strip Designer](images/05-designer.png)

- Drag a field from the list on the left onto the strip. Drag a cell to move it, or off the strip to remove it.
- Drag the borders to change widths and heights.
- Select a cell to set its font size, bold, color and alignment, and how many rows it covers.
- **Preview** shows your own scenes. What you see here is also what prints.

Strips are not the only thing you can design. **Type** has the day break, the shoot day and the two banners:

![The day break has its own fields](images/05-designer-day-break.png)

### Colors

![The rules for colors](images/05-strip-colors.png)

**Strip Colors** has a list of rules. The first one that fits a scene gives it its color, so put special cases above
general ones. The last rule, *Any* and *Any*, catches everything else.

> **Tip.** **Export layout...** saves a layout as a file for your other films. Colors stay with the schedule, or in a
> template.

---

## 6. Put it on the Calendar

The Board says *day 17*. The **Calendar** (Cmd+3) says *Tuesday, April 27*.

![April 2027, Main Unit](images/06-calendar-april.png)

Each shoot day has a bar with its number, scenes, pages and estimated time. Below it are the scenes, with the Board
IDs of the cast. Type the **Start** date at the top, and all the days find their dates. They skip weekends, holidays and
days off by themselves.

![May 2027, with a holiday and the move to Romania](images/06-calendar-may.png)

### Days when you do not shoot

Right-click a day:

![The menu of a day](images/06-day-menu.png)

| Choose | When | Applies to |
|---|---|---|
| **Off day** | This unit rests | This Sub-Board |
| **Company holiday** | Nobody works. *Dracula*: May 3 | Every unit |
| **Company move day** | The company travels. *Dracula*: May 10 and 11 | Every unit |
| **Working day** | You changed your mind | Whatever was set |

> **Careful.** In this version a *move day* is only a mark: the shoot days do not step around it. Mark the same day as an
> **off day** too, on each Sub-Board, as *Dracula* does. The simplest place is **Sub-Board Settings > Off days**.

The days of the week that the unit works are in **Actions > Working Week**:

![Actions: the working week and more](images/06-actions.png)

### Look at one day

Click a day to see its scenes, events and problems. Here, Jonathan Harker is wanted by two units on May 12:

![May 12: Harker is needed twice](images/06-day-details.png)

### Events

Fittings, rehearsals, camera tests and flights are **events**. Double-click a day, or press **Add Event**.

![A new event](images/06-add-event.png)

Choose the type, the dates and the elements it concerns. Travel, Fitting and Rehearsal also show in the Day-Out-of-Days
of each person, and count as worked days. Camera Test and None are only on the Calendar.

### Move things

Drag a scene from one shoot day to another, or an event to any day. The Board follows. The **View** menu decides what
the days show, and **Filter**, at the left, keeps one category or a few elements: useful when you want only Dracula's
days.

---

## 7. Read the Day-Out-of-Days

The **Day-Out-of-Days** (Cmd+4), or DOOD, shows when each person works. You do not fill it in. It follows from the
Board and the Calendar.

![The first weeks of the cast](images/07-dood.png)

| Code | Meaning |
|---|---|
| `SW` | Start: the first day of work |
| `W` | Work |
| `H` | Hold: a working day between two days of work, when the actor waits |
| `WF` | Finish: the last day of work |
| `SWF` | One day only: start and finish |
| `WD` | The last day before a drop |
| `PW` | Picked up: the first day after a drop |
| `TR` `FT` `R` | Travel, fitting, rehearsal (from your events) |
| `/` | Company holiday |
| `M` | Company move day |

A small red corner is a red flag on that date.

The totals at the left stay in view. **Worked** includes travel, fittings and rehearsals. **Total** is Worked plus Held,
and it is close to what you pay for. Lucy (4) has 6 shoot days and one fitting, so 7 worked, 4 held and 11 in all.

### Holds and drops

An actor who waits is often on salary. When the wait is long, you can let the actor go and pick them up again. That is
a **drop**.

![Harker is dropped on April 23 and picked up on May 4](images/07-dood-later.png)

Jonathan Harker (1) finishes on April 23 (`WD`) and comes back on May 4 (`PW`). There are ten days between, which is the
minimum in this schedule, so nobody pays him to wait. KScheduling drops a person once at most, in the first gap that is
long enough.

Point at a name and click the pencil to change the rule for one person on this Sub-Board:

![The rules of the First Bride](images/07-dood-rules.png)

> **Try it.** Change Harker's minimum from 10 to 11 days. The drop is gone, and the week of April 26 fills with holds.
> Undo it.

> **Careful.** The minimum depends on the actor's contract and on the union. Ten days is only where a new schedule
> starts. Ask before you count on a drop.

### Other views

**Category**, at the top, does the same for animals, vehicles, stunts, or for sets and locations. How long do you hire
the grey wolf? Choose *Animals*.

The two arrows swap rows and columns, so that you read down the days:

![The same, day by day](images/07-dood-by-day.png)

**Sort** orders the rows by Board ID, name, days worked or first day. Without it they are in scene order.

![Sorting the rows](images/07-dood-sort.png)

**Codes** changes the letters, if your office uses others. The reports use them too.

![Your own letters](images/07-dood-codes.png)

---

## 8. Look after the elements

The **Elements** tab (Cmd+5) lists everyone and everything in the film, once. A name you correct here is corrected on
every sheet, strip and report.

![The cast](images/08-elements.png)

### Tidy up after an import

1. **Merge doubles.** Tick *THE COUNT* and *COUNT DRACULA*, press **Merge**, and choose which one stays. It takes over
   the scenes, events and flags of the other.
2. **Move** what is in the wrong category with **Move To**.
3. **Number the cast.** Set **Sort** to **Custom** and drag the rows into order, leads first. Then press **Renumber**.
4. **Lock IDs** once the numbers have gone out to the crew. A locked number survives the next Renumber.

> **Tip.** Set, Location and Unit are at the end of the categories. Merge the two spellings of a location here, and the
> strips sort properly.

### One element in full

The pencil opens an element. Lucy Westenra has a tab for each thing you may want to know.

**Details**: her name and Board ID. *Exclude from Board* keeps an element off the strips and out of the conflicts.

![Details](images/08-element-details.png)

**DOOD**: whether she can be held, with another rule for one Sub-Board if you need it.

![Hold days](images/08-element-dood.png)

**Properties**: facts that this category keeps for each element. *Dracula* has a coach, prosthetics and fittings for the
cast.

![Properties](images/08-element-properties.png)

**Days & Dates**: her shoot days and events.

![Shoot days and events](images/08-element-days.png)

**Scenes**: where she appears, and when it is shot.

![Scenes](images/08-element-scenes.png)

**Red Flags**: the days when she cannot work (chapter 9).

![Red flags](images/08-element-flags.png)

**Images**: reference pictures with a note. The one with the printer mark goes into the Element Detail report.

![The seal ring](images/08-element-images.png)

**Links**: what always comes along. The Grey Wolf never works without the Wolf Wrangler, so adding the wolf to a scene
adds the wrangler too.

![The wolf brings the wrangler](images/08-element-links.png)

Tick **Retroactive** to add the linked element to scenes that already have the first one.

### A category

The pencil beside the title of the list opens the category: what new elements start with, how long a gap must be for a
drop, and the names of the properties.

![The settings of Cast Members](images/08-category.png)

---

## 9. Solve conflicts and red flags

KScheduling watches for two kinds of trouble.

- A **conflict** is the same person, thing or place on the same date in two units.
- A **red flag** is a date you marked because someone cannot work. It becomes a problem when a scene needs them on
  that day.

The flag and the triangle at the top right count them. Click either one for the list. Click a line in the list to go
to the strip.

![The problems of Dracula](images/09-conflicts.png)

The triangle counts the whole Board. The flag counts the Sub-Board you are looking at.

### Add red flags

![The Red Flags tab](images/09-red-flags.png)

In the **Red Flags** tab (Cmd+6), tick the elements, click the dates (Shift-click for a range), choose a type, write
why, and press **New Red Flag**. The list below shows which ones are a problem: *Works, day 8*. **Export / Print** sends
the list to a report.

> **Tip.** Enter the red flags as soon as the deals are made, before you arrange the days. It is easier to schedule
> around a date than to repair it.

### Exercise: clear the Board

*Dracula* has 3 red flags and 5 conflicts. This is one way to solve them all without adding a shoot day. Try your own
first.

> **Tip.** Start with **Duplicate Board**, so that you can compare the two.

**The red flags, on the Main Unit**

| Problem | What to do | Why it works |
|---|---|---|
| Quincey Morris is flying in on April 14, and works in scene 44 | Move 44 to day 10, with the banner about the rehearsal. Move 26 and 47 from day 10 to day 8 | All of them are on Stage B, and Quincey has landed |
| Arthur Holmwood is on stage on April 30, and works in scene 41 | Move 41 to day 19, with scene 38. Move 29 from day 21 to day 20 | Both scenes of Highgate Cemetery are now on one day, first in daylight and then at night |
| Count Dracula has a press day on May 7, and works in scene 39 | Move 39 to day 22 | The street in Piccadilly joins the house in Piccadilly |

Look at the estimated times. Day 22 is now 12 hours: possible, but tell the producer.

**The conflicts, on the Second Unit**

| Problem | What to do | Why it works |
|---|---|---|
| The Grey Wolf and its Wrangler are at the zoo and at Hillingham on April 21 | On the Second Unit's Calendar, make April 21 an **off day** and April 26 a **working day** | The zoo is shot after the wolf's rest days |
| Jonathan Harker is needed twice on May 12 | Move 53 to day 5 of the Second Unit, with scene 6 | Scene 56, which stays on May 12, has no cast |
| Harker and his Double are needed twice on May 17 | Make May 17 and 18 **off days** for the Second Unit. Its day 5 becomes May 19 | The Main Unit has finished, so everyone is free |

The counters now show 0 and 0. The Main Unit still has 29 days and still finishes on May 18.

> **Careful.** No conflict does not mean no problem. Harker, Arthur and Dracula now stay in Romania until May 19, and nobody
> has booked their flight home. Look at the Day-Out-of-Days after every change like this.

---

## 10. Send out the reports

The **Reports** tab (Cmd+7) shows the pages as they will print. Choose a report on the left, and its options below it.

![The Shooting Schedule](images/10-shooting.png)

### Which report, and for whom

| Report | What it answers | Usually for |
|---|---|---|
| **One-line Schedule** | What do we shoot, in what order? | Everyone |
| **One-line Vertical** | Who is in which scene, at a glance? | ADs, casting |
| **Shooting Schedule** | What does each scene need? | All departments |
| **DOOD Report** | Who works on which day? | Production, casting, accounts |
| **DOOD Summary** | How many days does each person work? | Accounts, producers |
| **Daily Category Total** | How many of each thing do we need per day? | Catering, transport, wardrobe |
| **Breakdown Report** | Everything about one scene, or one day | Heads of department |
| **Calendar Report** | The shoot, month by month | The office wall |
| **Element List** | In which scenes and days is it needed? | Props, animals, vehicles |
| **Element Detail** | All the scenes of one element | One actor, one vendor |
| **Conflict Report** | Where do the units clash? | ADs of both units |
| **Red Flag Report** | Who is not available, and when? | ADs, casting |

![One-line Schedule](images/10-one-line.png)

![One-line Vertical: the cast as columns](images/10-vertical.png)

![DOOD Report](images/10-dood.png)

![DOOD Summary](images/10-dood-summary.png)

![Daily Category Total](images/10-daily-total.png)

![Breakdown Report](images/10-breakdown.png)

![Calendar Report](images/10-calendar.png)

![Element List](images/10-element-list.png)

![Element Detail](images/10-element-detail.png)

![Conflict Report](images/10-conflicts.png)

![Red Flag Report](images/10-red-flags.png)

### Choose what is in it

- **Sub-Boards**: tick both units to get one schedule in the order of the dates.
- **From** and **To**: next week only, for example.
- **Categories**: which ones are listed.
- **Filter...**: only the scenes with certain elements. For a stunt coordinator, tick the stunts.
- **Layout**: which strip design is used.
- **Page breaks**: continuous, or a new page for each day.
- **Paper**, **Font size**, **Lines**, and the **Title**.

![Only the scenes with the chosen elements](images/10-filter.png)

### A report for each department

Set up a report once and keep it. *Dracula* has two: *For Wardrobe and Makeup* and *For Stunts and Effects*.

![Wardrobe and makeup see only what is theirs](images/10-wardrobe.png)

**This Report > Save as New Report...** adds your version to the list. It follows the schedule, so it is up to date
each time you open it. **Save settings...** writes it to a file, for your next film.

![This Report](images/10-this-report.png)

### Header, cover and details of the production

**Production Info...** has the title, the company, and the names of the producer, director and First AD. **Header**
chooses what is at the top and foot of each page, and **Edit...** next to it lets you write your own. **Cover page** adds
a first page with the title and the details of the production.

### Export and print

**Export PDF** makes the file to send. **Export Excel** gives a spreadsheet; it is not offered for the Calendar and
Breakdown reports. In Excel, the totals of the DOOD are formulas, so they follow if you change a code.

**Print** asks for the printer, copies and pages:

![Printing](images/10-print.png)

---

## 11. Work faster

### Two panes

The button at the right of the tabs, or the **View** menu, opens a second pane. With the Board and the Calendar side by
side, you can drop a strip on a date:

![The Board and the Calendar](images/11-split-calendar.png)

With two Boards you can move strips between units. Choose another Sub-Board in the second pane, then drag:

![The Main Unit and the Second Unit](images/11-split-board.png)

The Breakdown and the pictures of a scene can go in the second pane too.

### Find and replace everywhere

**View > Advanced Find & Replace** searches the whole schedule by any field or category.

![Fifteen scenes have CASTLE in the set](images/11-find-replace.png)

Add rules, and choose whether a scene has to match all of them or any of them. The scenes that match are marked in red
on the Board and listed below. Pages and screen time are found by range: all the scenes under 4/8, for example.

To replace, tick the box at the end of the rule and type the new text. You see every change before it is made.

> **Careful.** A blank replacement removes: text is emptied, and elements are taken off the scenes. The preview shows
> what will go.

---

## 12. Make it yours

The gear at the top right, or Cmd+comma, opens **Preferences**.

![Preferences](images/12-preferences.png)

- **Theme**: Dark, or Light Grey for a bright office.
- **Interface size** and **Compact rows**: larger to read, or tighter to see more.
- **Language**: English or Spanish. The names in your schedule stay as you wrote them.
- **Week starts on** and **Date format**.
- **Saving**: whether your own file is saved automatically.

![Light Grey](images/12-light-grey.png)

![KScheduling in Spanish](images/12-spanish.png)

### Keyboard

**Help > Keyboard Shortcuts** has the list.

![Keyboard shortcuts](images/12-shortcuts.png)

The ones worth learning first:

| Keys | Do |
|---|---|
| Cmd+1 to 7 | Go to a tab |
| Cmd+Z, Shift+Cmd+Z | Undo, redo |
| Cmd+K | Quick Add, in the Breakdown |
| Cmd+B | Banner, on the Board |
| Cmd+F | Find, on the Board |
| Cmd+X, Cmd+V | Move strips a long way |
| Ctrl+Tab | The next open schedule |

---

## A checklist before you publish

- [ ] The Boneyard has only scenes that are meant to be there. (In *Dracula*, the London Docks still need a location.)
- [ ] The flag and the triangle are at 0 on every Sub-Board, or you know why not.
- [ ] No day is longer than the crew can work. Read **Est. time** down the Board.
- [ ] There is enough rest between a night shoot and the next call.
- [ ] Silent cast and doubles are on their sheets.
- [ ] Holidays, days off and moves are on the Calendar of each unit.
- [ ] You have checked the Day-Out-of-Days of the most expensive people for holds.
- [ ] Board IDs are locked.
- [ ] The Production Info is right, and the reports have the right date.
- [ ] You saved, and sent PDFs rather than the schedule file.

---

## Words used in this guide

| Word | Meaning |
|---|---|
| **Banner** | A note between strips, such as a company move |
| **Board** | One complete plan for shooting all the scenes |
| **Board ID** | The number of a cast member or other element on strips and reports |
| **Boneyard** | Where scenes wait that are not on a shooting day |
| **Breakdown sheet** | The page of one scene, with everything it needs |
| **Category** | A kind of element: Cast Members, Props, Animals |
| **Conflict** | One element needed by two units on the same date |
| **Day break** | The line that ends a shooting day |
| **DOOD** | Day-Out-of-Days: who works on which day |
| **Drop, pick up** | To let an actor go during a long gap, and to bring them back |
| **Eighth** | An eighth of a script page, the usual measure of a scene |
| **Element** | Any person, thing or place in the schedule |
| **Hold** | A day when an actor waits between days of work |
| **Omitted** | Cut from the script, with the number kept |
| **Red flag** | A date when an element is not available |
| **Script day** | The day in the story, not the day of the shoot |
| **Strip** | One scene on the Board |
| **Sub-Board** | The strips and calendar of one unit |

---

*Dracula*, as used here, is an original adaptation written for KScheduling after the novel by Bram Stoker (1897), which
is in the public domain. All names of companies, units and arrangements are invented; the places are real, and none of
them is connected with this project. KScheduling is free software under the MIT license.
