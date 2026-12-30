# Coming from Movie Magic Scheduling

KScheduling works the way you already do: breakdown sheets, strips, day breaks, a Boneyard, a
Day-Out-of-Days and printed reports. This page says where things are, what is different, and what is not there.

KScheduling is an independent project. It is not made or approved by Entertainment Partners. The comparison
is with version 10 as its manual describes it, and has not been checked side by side with the program yet.

## Bringing a schedule over

Movie Magic's own files (`.mmsx`) are encrypted, so KScheduling cannot open them. These ways work with what
other programs export:

| You have | Do this | What comes over |
|---|---|---|
| The script | **File > Import Script...** with the Final Draft file (`.fdx`) | Scenes, pages, speaking cast, tagged elements |
| A scheduling export (`.sex`) | **File > Import Script...** | Scenes, pages and elements by category. No Boards or dates |
| Only the `.mmsx` | Turn it into a `.sex` with Filmustage, as below, then **File > Import Script...** | The same as a `.sex` |
| A breakdown as a spreadsheet | Save it as CSV, then **File > Import Table (CSV)...** | Whatever columns it has |
| A Universal Schedule (`.uss`) | **File > Import Universal Schedule (.uss)...** | Boards, days, calendars and elements |

### From `.mmsx` through Filmustage

[Filmustage](https://filmustage.com) is an online service that can import an `.mmsx` file and export it again.

1. Import the `.mmsx` in Filmustage.
2. Export it for Movie Magic Scheduling as **`.sex`**. Its other export, `.mmsx` for version 10, is encrypted too.
3. In KScheduling, choose **File > Import Script...** and the `.sex` file.

Your schedule is uploaded to their service, so check first that the production allows it. We tried this with one
schedule of 146 scenes: scene numbers, script pages, lengths, sets, synopses, locations, cast and elements came over.
Boards, day breaks, dates and cast numbers are not in the file. That export had every scene twice; KScheduling
keeps one of each and says so.

Check the number of scenes and the total pages against your old schedule before you go on.

To send a schedule to others, **File > Export** writes `.sex`, `.uss` and CSV. These files have not been tried
in Movie Magic yet, so test one before you depend on it.

## Where things are

| In Movie Magic | In KScheduling |
|---|---|
| Breakdown Sheets | **Breakdown** tab, Cmd+1 |
| Stripboard, Boneyard | **Board** tab, Cmd+2. The Boneyard is in the **Sub-Board** menu |
| Calendars | **Calendar** tab, Cmd+3. Each Sub-Board has its own start date, working week and days off |
| Day Out of Days | **Day-Out-of-Days** tab, Cmd+4. It is always up to date, and prints from Reports |
| Element Manager, Category Manager | **Elements** tab, Cmd+5 |
| Red Flags | **Red Flags** tab, Cmd+6, and the flag at the top right |
| Print, report layouts | **Reports** tab, Cmd+7 |
| Strip layouts | **Layout > Design** on the Board |

## What works the same

- Pages are in eighths, and a strip is in one place only on each Board.
- **Cmd+B** adds a Banner, and **Shift+Cmd+B** a Unit Banner.
- A Day-Out-of-Days uses `SW`, `W`, `WD`, `H`, `PW`, `WF` and `SWF`. A drop is made once for each element, in its
  first gap that is long enough, not in the longest. Total is Worked and Held together.
- Travel, fittings and rehearsals count as Worked.
- Sets, Locations, Units and the other header fields are elements: rename one, and it changes everywhere.

## What is different

- **The name beside the menus** lists the open schedules. Click one to change to it, or press Ctrl+Tab.
- **Day breaks have no shortcut.** Use **New Day Break** on the Board, or the arrow beside it to put them in by
  pages or by time.
- **Copying a strip** makes a scene of its own, with its own sheet. To put one scene on two days, right-click it
  and choose **Split Scene**.
- **Everything can be undone**, including imports and deleted elements, back to when you opened the file.
- **Your work is copied as you go.** If the computer stops, the next start offers what was not saved.
- **The colours** are dark at first. **File > Preferences** has a light grey theme, larger text and closer spacing.

## What is not there

- Opening or writing `.mmsx` files, and `.msd` files of version 6.
- Export to Movie Magic Budgeting.
- Working on one file with others at the same time, and any cloud account. Files stay on your computer.
- Importing a script from PDF or from Movie Magic Screenwriter's own files.

## The first hour

1. **Help > Guided Tour** goes through the screens with a sample film.
2. Import a script you know well, and compare the number of scenes and pages with your old schedule.
3. Select the scenes in the Boneyard (Cmd+A), use **Move To** to put them on the Sub-Board, and **Sort** them.
4. Put in the day breaks and set the start date in the Calendar.
5. Print a One-line Schedule and a Day-Out-of-Days, and hold them beside the ones you are used to.
