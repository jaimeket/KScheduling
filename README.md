# KScheduling

Open-source film and TV production scheduling, by [Ketcom](https://ketcom.co). It does what
production schedulers do in stripboard software: break down a script into scenes and elements,
arrange strips on boards, make shooting days, track who works when, and print the reports.

It is written in Rust (egui) and is MIT licensed. It is an independent project: it uses no
artwork, text or code from any other scheduling product, and has its own open
[file format](docs/file-format.md).

**Status:** version 1.0 release candidate. macOS is the supported platform for now; Windows and
Linux builds are planned (see [plan.md](plan.md), "Future").

## What is in it

| Screen | What you do there |
|---|---|
| Breakdown | Edit each scene: 17 header fields, elements by category, pictures. Quick Add. |
| Board | Strips, banners and day breaks; several Boards and Sub-Boards; strip designer; find, sort, print. |
| Calendar | Start date, working week, off days, holidays, events, red flags. |
| Day-Out-of-Days | Who works, holds, drops and travels on each day, per category. |
| Elements | Categories, Board IDs, merging, linking, red flags, pictures. |
| Reports | Twelve reports with a live preview, to PDF, Excel or print. |

Also: several schedules open at once, a guided tour, import of Final Draft scripts and of `.sex`, `.uss` and CSV
files, Conflicts and Red Flags across units, Advanced Find & Replace, a split screen, undo and
redo for everything, English and a sample Spanish translation.

## Try it

```sh
cargo run --release -p kscheduling            # the app
cargo run --release -p kscheduling samples/night-train.ksched
cargo run -p ksched-cli -- --help             # the command line tool
```

The `samples/` folder has a short original script (`night-train.fdx`) and the schedule built
from it (`night-train.ksched`). In the app, **File > Open Sample Schedule** opens it.

## Build, test, package

```sh
cargo test --workspace                    # unit, property, UI and timing tests
cargo clippy --workspace --all-targets -- -D warnings
cargo xtask i18n-check                    # translation keys and placeholders
cargo xtask guides                        # the guides as web pages, in target/guides
cargo xtask package-macos                 # KScheduling.app and a .dmg in target/macos
```

See [docs/packaging.md](docs/packaging.md) for signing and notarization.

## Documentation

- [User guide](docs/user-guide.md)
- [Coming from Movie Magic Scheduling](docs/coming-from-movie-magic.md)
- [File format](docs/file-format.md)
- [Translation guide](docs/translation-guide.md)
- [Packaging](docs/packaging.md)
- [Behaviour notes](docs/behaviour-notes.md): the scheduling rules the manuals do not spell out,
  and which of them are still unverified
- [Contributing](CONTRIBUTING.md)

## License

MIT, see [LICENSE](LICENSE). Third-party credits are in [ATTRIBUTION.md](ATTRIBUTION.md).
