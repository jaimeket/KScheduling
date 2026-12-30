# Notes for the designers of the PDF

| | Text | Pictures |
|---|---|---|
| English | [user-guide.md](user-guide.md) | [images](images) |
| Spanish | [user-guide.es.md](user-guide.es.md) | [images-es](images-es) |

This page is for you; it does not belong in the PDF.

The two guides have the same chapters, pictures and notes in the same order, so one layout serves both. Spanish text is
longer: leave room for it. The names of its pictures are the same, but for the last chapter: `12-spanish` in the English
guide is `12-english` in the Spanish one. The Spanish guide has one more tip, in chapter 3, about colors. The film itself is in English in both.

## The pictures

- All 77 of each language are PNG in RGB, taken at twice the size of the screen. A whole window is 2880 x 1800 pixels: about 24 cm wide at
  300 dpi.
- The number at the start of a name is the chapter: `04-sort.png` belongs to chapter 4. A few are used from
  another chapter (`02-import-table.png` was taken with the Board open).
- Small text in a whole window is hard to read below about 16 cm of width. On a narrow page, crop to the part that the
  text is about.
- Names of cast, places and companies in the pictures are invented or in the public domain. No picture shows a real
  person or somebody's computer.
- They can all be taken again, for example after a change of the app:

```sh
cargo run -p kscheduling --example captures -- samples/user-guide/images
cargo run -p kscheduling --example captures -- samples/user-guide/images board calendar   # only some
cargo run -p kscheduling --example captures -- --lang es samples/user-guide/images-es
```

  The parts are start, import, breakdown, board, strips, designer, calendar, dood, elements, reports, flags, panes, looks and
  revisions. If you need another size, a light theme or a crop, ask the developers: it is a small change in
  `apps/kscheduling/examples/captures.rs`.

## The structure

| In the text | Meant as |
|---|---|
| `##` with a number | A chapter: start on a new page, perhaps with a colored strip |
| `> **Try it.**`, `> **Pruébalo.**` | An exercise with the sample film |
| `> **Tip.**`, `> **Consejo.**` | Advice |
| `> **Careful.**`, `> **Cuidado.**` | A warning: the strongest of the three |
| **Bold** in a sentence | A word on the screen |
| Tables | Reference: keep them whole on a page if you can |

- Good pictures for a full page: `04-board-days` (also the cover), `06-calendar-april`, `07-dood-later`,
  `10-shooting`.
- The eight pictures of one element in chapter 8 work well small, two in a row.
- The report pictures in chapter 10 can become a gallery. The real pages are in
  [samples/dracula/reports](../dracula/reports) as PDF, which stays sharp at any size.
- The checklist and the word list near the end could be tear-out pages.

## Brand

- Yellow `#EFC041`, black `#1A171B`, white `#FFFFFF`. Yellow is a surface under black text; yellow text on white is hard to read.
- Logos and icon: [assets/brand](../../assets/brand). The app uses Inter; it is in [assets/fonts](../../assets/fonts) with
  its license.
- The strips have colors with a meaning, which should not change: white is interior day, blue is interior night, yellow is
  exterior day, green is exterior night.

## Please keep

- The words on the screen as they are, capitals included. Readers look for them.
- The last paragraph of the guide, about the source of *Dracula*.
- The warning in chapter 6 about move days, until the developers say that it is no longer needed.
