# Contributing

Thanks for helping. KScheduling is MIT licensed; contributions are accepted under the same
license.

## Setup

Rust stable (see `rust-toolchain.toml`). On macOS nothing else is needed.

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
cargo xtask i18n-check
```

All four must pass before a change is merged (CI runs them on macOS, Windows and Linux).

## How the code is organised

- `ksched-core`: the document, every change as a `Command` with its inverse, undo and redo. **No
  UI.** Read this first. `History::execute` is the only way the document changes.
- `ksched-engine`: derived data computed from the document (shoot calendar, dates, Day-Out-of-Days,
  conflicts). Never stored, never edited.
- `ksched-io`: files, import, preferences. `ksched-layout` and `ksched-report`: strips and reports,
  PDF and Excel.
- `ksched-screen-*`: one crate per screen. `ksched-ui`: theme, fonts, shared widgets.
  `apps/kscheduling`: the window and menus. `apps/ksched-cli`: the command line.
- `ksched-macos`: receives the files that Finder opens. The only crate where `unsafe` is allowed; keep it small.
- `ksched-testkit`: sample and large productions for tests.

## Rules we keep

1. **Every change is a command.** The UI never edits the document directly. Give new operations
   an inverse, and add them to the random test in `crates/ksched-core/tests/undo_property.rs`:
   any sequence of commands, undone, must give back the starting document.
2. **No text in code.** User-facing text goes in `locales/en.toml` and is read with `t!("a.b")`.
   Run `cargo xtask i18n-check`.
3. **Behaviour from the manuals, not the code.** Where a scheduling rule is not documented, pick
   the most natural reading, test it by name, and add a line to `docs/behaviour-notes.md`
   marked *unverified*. Do not copy text, artwork or file layouts from other scheduling products.
4. **Tests for behaviour.** UI behaviour is tested with `egui_kittest` (see any
   `crates/ksched-screen-*/src/lib.rs`). Reports are tested on their document and on the PDF.
5. **Keyboard and accessibility.** Icon-only buttons use `ksched_ui::widgets::icon_button` so
   screen readers get a name. Colours come from `Tokens`.

## Pull requests

Keep them small and say what changed and why. Mention anything that changes a scheduling
behaviour, and update `docs/behaviour-notes.md`.
