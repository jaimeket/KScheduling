# File formats

KScheduling's files are open and meant to be read by other tools. Everything is ZIP and JSON.

## `.ksched`: a schedule

A ZIP archive with these entries:

| Entry | Content |
|---|---|
| `meta.json` | `{"format_version": 2, "app_version": "1.0.0-rc.1"}` |
| `schedule.json` | The whole document (below). Pretty-printed, keys in a stable order, so it diffs well in Git |
| `images/<blake3>.<png\|jpg>` | One entry per picture, named by the BLAKE3 hash of its bytes |

Saving the same document twice gives identical bytes (ZIP timestamps are fixed). Saves are
atomic: the file is written next to the target and renamed into place.

`format_version` is the version of this layout. A program refuses a file with a higher version
than it knows. Older versions are migrated on load, and the first save over one copies it to
`name (format 1).ksched`. "Version 1 and 2" below lists what changed.

### `schedule.json`

| Key | Content |
|---|---|
| `name` | The schedule's name |
| `next_id` | The next unused numeric ID. IDs are never reused |
| `categories` | `id -> {name, builtin, auto_board_id, exclude_from_board, allow_drop_pickup, min_days_drop_pickup, use_in_daily_quantity, color, order, sort, property_schema}`. `builtin` is the key of a built-in category (`cast_members`, ...) or null. Eight of them are the header categories: `int_ext`, `set`, `time_of_day`, `location`, `unit`, `script_day`, `sequence`, `episode`. `color` is optional, `sort` is `BoardId`, `Name` or `Custom` |
| `elements` | `id -> {category, name, board_id, id_locked, exclude_from_board, allow_hold_days, properties, links, images, image_notes, report_image, order}`. `image_notes` maps a picture's hash to a note, `report_image` is the hash of the one that prints (none: the newest), `order` is the place in a custom sort. All three are left out when empty |
| `sheets` | `id -> {scene_number, status, revision, header, description, pages, sunrise, sunset, shoot_time, screen_time, script_pages, comments, elements, images}`. `header` maps a header category's key to an element ID, at most one each. `elements` is an array, in order, of `{element, quantity, in_daily_qty}`; no `quantity` means none was entered. `status` is `Active` or `Omitted`, `pages` is in eighths, times are minutes or seconds, `images` are hashes |
| `boards` | Array of Boards (below) |
| `holidays`, `move_days` | Company-wide dates, `YYYY-MM-DD` |
| `production` | `title`, `company`, `producer`, `director`, `first_ad`, `prepared_by` |
| `images` | `hash -> {hash, name, ext}`. The bytes are in the `images/` entries |
| `red_flag_types`, `red_flags` | Kinds with a colour, and `element` x `date` x `kind` x `note` |
| `layouts`, `color_rules` | Strip layouts (rows of cells, and `bars`: the designs of day breaks, shoot days, banners and unit banners) and the strip colours by I/E and time of day, with an optional `text` colour. See below |
| `revisions` | Script revisions: `{id, name, color, date}`. A sheet's `revision` is the last one that changed it |
| `saved_reports` | `{name, settings}`, in the order of the list. The settings are those of a `.ksreport` file plus `categories`, `layout` and `elements` as IDs. Without a name it is one of the twelve built-in reports, the one its `kind` says |
| `header_layouts` | `{name, left, center, right, footer}`: lines of text at the top of a report page, and three texts for its foot (left out when empty). Fields are written `{title}`. Reports refer to a layout by its name |
| `labels` | Renamed words: `shoot_day`, and `dood` codes by their usual letters, as in `{"TR": "T"}` |
| `planning` | What the dialogs start with: `{sort, day_limit}`, from the template. `day_limit` is `{"PageEighths": n}`, `{"ShootMinutes": n}` or `{"ScreenSeconds": n}`. Left out when empty |
| `calendar_strip` | The design of the strips on the Calendar, like one of the `bars` of a layout. Left out for the usual look |

**Boards.** A Board is `{id, name, layout, sub_boards, banners, day_breaks}`. A Sub-Board has an
`items` array in order, where each item is `{"Strip": sheet_id}`, `{"Banner": id}` or
`{"DayBreak": id}`, plus `boneyard`, `settings` (start date, working week, off days), `events`
and `dood_rules`.

A banner is `{id, text, size, duration_minutes, unit, style}`. One with a `unit` (an element of the
`unit` category) is a Unit Banner.

**Rules a valid file keeps** (checked on load by `ksched-cli validate`):

- every Board has exactly one Boneyard and at least one other Sub-Board;
- every sheet appears exactly once, as a strip, in every Board;
- every banner and day break appears once and is listed in its Board;
- each sheet's `header` elements belong to the category of their key, its `elements` do not belong to
  a header category, and no two elements of a header category have the same name;
- an omitted sheet is in the Boneyard of every Board;
- every Board's layout, and every picture an element or sheet shows, exists.

Elements and sheets refer to each other by ID, never by name.

**Layouts.** A layout and each of its `bars` have `rows` (up to four rows of cells), `heights` (the least
height of each row in points, 0 for what its text needs), `lines` (`All`, `Vertical`, `Horizontal`,
`None`) and `dotted`; a bar also has `fill`. A cell is `{field, weight, align, size, style}`, with `weight`
its relative width and `style` made of `bold`, `italic`, `valign`, `merge_down` (how many rows below
it also covers), `scale_height` and `color`.

### Version 1 and 2

| Version 1 | Version 2 |
|---|---|
| The eight header fields are texts on the sheet | Elements, named in `header`. Spellings that differ only in case or outer spaces become one |
| `elements` holds bare IDs | Objects with `quantity` and `in_daily_qty`. Bare IDs are still read |
| | New: `status`, `revision`, `revisions`, `saved_reports`, `header_layouts`, `labels`, banner `unit` and `style`, cell `style`, layout `bars`, category `color`, `order` and `sort`. All have defaults |

## `.kstemplate`: a template

The same container as `.ksched`, with the scenes, elements, red flags and pictures removed and
the Boards emptied. Categories, layouts, strip colours, Board and Sub-Board names and dates stay.

## `.kslayout`: a strip layout

JSON. `{"format_version", "kind": "strip-layout", "name", "rows", "heights", "lines", "dotted",
"show_conflicts", "show_red_flags", "day_break", "shoot_day", "banner", "unit_banner"}`, the last four optional. Fields that depend on a category (`Element`, `IdList`, `ElementQuantity`)
name it by `{"builtin": key | null, "name"}` instead of an ID, so the file works in another
schedule. On import a missing category leaves its cell empty and is reported.

## `.ksreport`: report settings

JSON. `{"format_version", "kind": "report-settings", "settings", "categories"}`. The settings
hold the report kind, dates, font, page style, page breaks, header options and look. They contain no
Board, Sub-Board or element, and categories are named as in layouts. `strip_layout` and `header_layout`, both
optional, hold the layouts the report uses, as in a `.kslayout` file and in `header_layouts`.

## `preferences.json`

In the user's config folder (`~/Library/Application Support/KScheduling` on macOS):
`language`, `week_start`, `date_format`, `show_keys`. Unknown keys are ignored, missing ones
default.

## Imports

| File | Read by | Notes |
|---|---|---|
| `.fdx` | `fdx.rs` | Final Draft XML: scenes, speaking cast, tags, omitted scenes, summaries, revision marks |
| `.sex` | `ssi.rs` | A scheduling export: records of bytes after `SSI*`. Its layout, and what Filmustage does differently, is described at the top of the file |
| `.sex` | `sex.rs`, or `fdx.rs` if it is XML | Labelled text in UTF-8 or Mac Roman, as in the samples of some guides |
| `.csv` | `csv.rs` | Any columns, matched by name and corrected by the user |

They all make a list of `ScriptScene` (`scene.rs`), which `add_scenes` puts in the schedule and `revise.rs`
compares with it. A new reader only has to make that list. The files are in `crates/ksched-io/src`.

`.uss` (`uss.rs`) is different: a [Universal Schedule](https://github.com/UniversalScheduleStandard) is a
whole schedule in JSON, with Boards, days and calendars, so `uss::read` makes a new `Schedule`.

## Exports

`crates/ksched-report/src/csv.rs` writes CSV in UTF-8 with a byte order mark and CRLF line ends.

- **Breakdown**, one row for each scene: Scene, Int/Ext, Set, Day/Night, Pages, Synopsis, Location, Script Day,
  Sequence, Episode, Unit, Script Pages, Shoot Time, Screen Time, Comments, Status, Sub-Board, Shoot Day,
  Date, Cast IDs, then each category in use. Names are separated by `; ` and a quantity is `35 x NAME`.
- **Day-Out-of-Days**, one row for each element, with its totals and a column for each date.

`crates/ksched-io/src` writes the files for other scheduling programs:

- **`.sex`** (`ssi::write`): the scenes with their number, script page, heading, length and elements. The format has
  nothing else, so no Boards, no dates and no quantities.
- **`.uss`** (`uss::write`): the whole schedule by version 1.0.0 of the standard. It has no place for omitted
  scenes, quantities, pictures, layouts, reports or the notes of red flags, and it has one calendar for each Board. The
  same schedule gives the same IDs each time.
