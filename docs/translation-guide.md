# Translating KScheduling

All text is in `locales/*.toml`. `locales/en.toml` is the source of truth and the fallback:
anything a translation leaves out shows in English. `locales/es.toml` is complete, but no
scheduler who works in Spanish has reviewed it yet.

## Make a translation

1. Copy `locales/en.toml` to `locales/<code>.toml` (`fr.toml`, `pt-BR.toml`, ...). You can keep
   only the sections you want to translate.
2. Set `[meta] language_code` and `language_name` (the name in that language: it is what the
   language list shows).
3. Change only the text on the **right** of each `=`. Never change the keys on the left.
4. Keep placeholders such as `{count}`, `{date}` or `{number}` exactly as written. You may move
   them. A placeholder must not be added or removed.
5. Plurals: `import_done_one` and `import_done_other` are the singular and plural forms. Add
   `_zero`, `_few` or `_many` if your language needs them.
6. Check it: `cargo xtask i18n-check` reports unknown keys, placeholder mismatches and how many
   keys are still untranslated. For Spanish a missing key is an error: add new text to both files.

The `[dates]` section sets the order of the words in a date, such as `{weekday} {day} {month}`. Months are
shortened to their first three letters.

## Use it

Put the file in one of the folders listed in **File > Preferences** (the first is
`~/Library/Application Support/KScheduling/locales` on macOS), then choose the language.
Edit the file and press **Reload translations** to see changes without restarting. **Show
translation keys** replaces every text with its key, so you can find where a string appears.

The macOS app also looks in `KScheduling.app/Contents/Resources/locales`, which is where release
builds ship their languages.

## What is not translated

Shortcuts, file extensions, and the report and file-format keywords are the same in every
language. Production terms follow Movie Magic Scheduling's names so scheduling teams find the
words they know; where your department uses another word, use that word.

Default names stored in a new schedule (the Board "Stripboard", "Sub-Board 1", the layout
"Default") are data, not interface text: they are written in English when the schedule is made
and can be renamed.

## Send it back

A translation is one file. Open a pull request, or send it to the maintainers.
