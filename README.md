<p align="center"><img src="assets/brand/kscheduling-icon.svg" width="96" alt=""></p>

<h1 align="center">KScheduling</h1>

<p align="center">Open-source film and TV production scheduling, by <a href="https://ketcom.co">Ketcom</a>.<br>
From the script to the strips, the calendar, the Day-Out-of-Days and the reports.</p>

![The Board of a feature film: colored strips, day breaks and banners](samples/user-guide/images/04-board-days.png)

KScheduling does what assistant directors do in stripboard software: break a script down into scenes and elements,
arrange the strips into shooting days, see who works when, find the clashes, and print the schedule for each
department. It is a native desktop app written in Rust, in English and Spanish, and MIT licensed.

It is an independent project. It uses no artwork, text or code from any other scheduling product, and it has its own open
[file format](docs/file-format.md).

**Status:** version 1.0 release candidate. macOS is the supported platform for now; Windows and Linux builds are planned
(see [plan.md](plan.md), "Future").

**Contents:** [Try it](#try-it) · [Tour](#a-tour-in-pictures) · [All features](#all-features) ·
[The samples](#the-samples) · [Command line](#command-line) · [Build and test](#build-test-package) ·
[How it is organized](#how-it-is-organized) · [Documentation](#documentation) · [License](#license)

## Try it

You need [Rust](https://rustup.rs) (stable). On macOS nothing else is needed.

```sh
git clone https://github.com/jaimeket/KScheduling.git
cd KScheduling
cargo run --release -p kscheduling samples/dracula/dracula.ksched
```

This opens *Dracula*, a complete feature of 58 scenes with two units. The
**[User Guide](samples/user-guide/user-guide.md)** goes through the whole app with it, in 12 chapters and with exercises.
It is also [in Spanish](samples/user-guide/user-guide.es.md).

Without a file the app opens on its Home screen. **Help > Guided Tour** there takes a few minutes, with a short film.

## A tour in pictures

### Break down the script

Import a Final Draft script, with its tags. Each scene gets a sheet with 17 header fields, elements in 24 categories or your
own, quantities and pictures. Quick Add finds what the film already has, so nothing is entered twice.

![A breakdown sheet](samples/user-guide/images/03-breakdown.png)

When new pages arrive, KScheduling compares them with the schedule and lists what is different. You accept what you want,
and scenes keep their place on the Board.

![The blue pages compared with the schedule](samples/user-guide/images/02-revisions.png)

### Arrange the strips

Drag strips, sort them, and let KScheduling fill the days by pages or by time. Keep a Sub-Board for each unit, and as many
Boards as you have plans. The Strip Designer decides what a strip shows, on the screen and on paper.

![The Strip Designer](samples/user-guide/images/05-designer.png)

### Give the days a date

Set a start date, a working week, holidays and days off. Add fittings, rehearsals and travel. Drag a scene to another day and the
Board follows.

![The Calendar](samples/user-guide/images/06-calendar-april.png)

### See who works when

The Day-Out-of-Days follows from the Board by itself: starts, work, holds, finishes, and drops with their minimum number of
days.

![The Day-Out-of-Days](samples/user-guide/images/07-dood-later.png)

### Find the clashes

The same actor, prop or place in two units on one day is a conflict. A date when somebody cannot work is a red flag. Both are counted
in the corner of every screen, and a click takes you to the strip.

![Conflicts and red flags](samples/user-guide/images/09-conflicts.png)

### Send out the reports

Twelve reports with a live preview, to PDF, Excel or the printer. Save your own versions for each department.

![The Shooting Schedule](samples/user-guide/images/10-shooting.png)

| | |
|---|---|
| ![Two units side by side](samples/user-guide/images/11-split-board.png) | ![Find and replace](samples/user-guide/images/11-find-replace.png) |
| Two units side by side | Find and replace in the whole schedule |
| ![Light Grey](samples/user-guide/images/12-light-grey.png) | ![Spanish](samples/user-guide/images/12-spanish.png) |
| The Light Grey theme | In Spanish |

## All features

| Screen | What you do there |
|---|---|
| Breakdown | Edit each scene: header fields, elements by category, quantities, pictures. Quick Add, merge, duplicate. |
| Board | Strips, banners, unit banners and day breaks. Boards and Sub-Boards. Split and omit scenes, sort, find, print. Strip Designer. |
| Calendar | Start date, working week, off days, holidays, events, red flags. Drag scenes and events between days. |
| Day-Out-of-Days | Who works, holds, drops and travels, for any category. Rules for each person, your own code letters. |
| Elements | Categories and their properties, Board IDs, merging, linking, pictures. |
| Red Flags | Dates when an element is not available, and which ones are a problem. |
| Reports | Twelve reports, saved versions, filters, header layouts, cover page. |

**In and out**

| Format | Read | Write |
|---|---|---|
| Final Draft (`.fdx`), with tags and revisions | yes | |
| Scheduling export (`.sex`) | yes | yes |
| Universal Schedule (`.uss`) | yes | yes |
| Table (`.csv`) | scenes | breakdown, Day-Out-of-Days |
| PDF, Excel | | reports |

Movie Magic's own `.mmsx` files are encrypted and cannot be opened directly, but Filmustage can turn one into a `.sex`. See
[Coming from Movie Magic Scheduling](docs/coming-from-movie-magic.md).

**Everywhere:** several schedules open at once, a split screen, undo and redo for every change, recovery copies while you work and dated
backups, templates for five kinds of production, two themes, keyboard control and names for screen readers.

## The samples

| | |
|---|---|
| [`samples/dracula`](samples/dracula) | A feature: 58 scenes, 19 cast, two units, 29 days, with conflicts and red flags to solve. The script, a blue revision, a CSV of pick-ups, pictures, and finished [reports](samples/dracula/reports) |
| [`samples/night-train.ksched`](samples/night-train.ksched) | A short film of 18 scenes, used by the guided tour. **File > Open Sample Schedule** opens it |

*Dracula* is our own adaptation of Bram Stoker's novel of 1897, which is in the public domain. `cargo xtask sample` builds
both samples from their source in `crates/ksched-testkit`.

## Command line

```sh
cargo run -p ksched-cli -- --help

ksched-cli import script.fdx -o film.ksched --template feature
ksched-cli report film.ksched -k shooting -o shooting.pdf
ksched-cli report film.ksched -k dood -o dood.xlsx --from 2027-04-05 --to 2027-04-30
ksched-cli export film.ksched -k uss -o film.uss
ksched-cli validate film.ksched
```

## Build, test, package

```sh
cargo test --workspace                    # unit, property, UI and timing tests
cargo clippy --workspace --all-targets -- -D warnings
cargo xtask i18n-check                    # translation keys and placeholders
cargo xtask guides                        # the guides as web pages, in target/guides
cargo xtask package-macos                 # KScheduling.app and a .dmg in target/macos
```

The pictures on this page are the real window, drawn without a screen. After a change of the interface, take them again:

```sh
cargo run -p kscheduling --example captures -- samples/user-guide/images
cargo run -p kscheduling --example captures -- --lang es samples/user-guide/images-es
```

See [docs/packaging.md](docs/packaging.md) for signing and notarization.

## How it is organized

| | |
|---|---|
| `crates/ksched-core` | The document. Every change is a command with its inverse. No interface |
| `crates/ksched-engine` | What follows from it: dates, Day-Out-of-Days, conflicts |
| `crates/ksched-io` | Files, import and export, backups, preferences |
| `crates/ksched-layout`, `ksched-report` | Strips and reports, as PDF and Excel |
| `crates/ksched-screen-*`, `ksched-ui` | One crate for each screen, and the shared look |
| `apps/kscheduling`, `apps/ksched-cli` | The app and the command line tool |
| `locales` | All the text of the interface |
| `samples` | The sample films and the user guide |

[CONTRIBUTING.md](CONTRIBUTING.md) has the setup, the rules we keep and the checks to run. Translations are welcome, and need no
programming: see the [translation guide](docs/translation-guide.md).

## Documentation

- **[User Guide](samples/user-guide/user-guide.md)**: the whole app in depth, with pictures and *Dracula*
- **[Guía de usuario](samples/user-guide/user-guide.es.md)**: the same guide in Spanish, with the app in Spanish
- [Short guide](docs/user-guide.md): every command in brief. It is also in the app, under **Help**
- [Coming from Movie Magic Scheduling](docs/coming-from-movie-magic.md)
- [File format](docs/file-format.md)
- [Translation guide](docs/translation-guide.md)
- [Packaging](docs/packaging.md)
- [Behaviour notes](docs/behaviour-notes.md): the scheduling rules the manuals do not spell out, and which of them are
  still unverified

## License

MIT, see [LICENSE](LICENSE). Third-party credits are in [ATTRIBUTION.md](ATTRIBUTION.md). "Movie Magic" is a trademark of its
owner, who has no connection with this project.
