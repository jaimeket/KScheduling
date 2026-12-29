//! The intermediate document every report builds: sections of rows of cells. The page layout,
//! the Excel export and the test dump all read it.

use crate::page::LineMode;
use ksched_layout::ResolvedStrip;
pub use ksched_layout::draw::Rgb;

/// A picture inside a cell (a headshot, a location photo). It sits under the cell's text.
#[derive(Clone, Debug, PartialEq)]
pub struct CellImage {
    /// The picture's content hash: a stable key for caches.
    pub key: String,
    /// The PNG or JPEG bytes.
    pub data: std::sync::Arc<Vec<u8>>,
    /// Size in pixels (to keep the aspect ratio).
    pub width: u32,
    pub height: u32,
    /// The tallest it may be drawn, in points.
    pub max_height: f32,
}

impl CellImage {
    /// Reads the size from the bytes. `None` if they are not a picture.
    pub fn new(key: &str, data: std::sync::Arc<Vec<u8>>, max_height: f32) -> Option<Self> {
        let (width, height) = image::ImageReader::new(std::io::Cursor::new(&data[..]))
            .with_guessed_format()
            .ok()?
            .into_dimensions()
            .ok()?;
        (width > 0 && height > 0).then_some(CellImage {
            key: key.to_string(),
            data,
            width,
            height,
            max_height,
        })
    }

    /// The size to draw at inside `max_width`: scaled to fit, aspect kept, never enlarged past
    /// its pixel size in points.
    pub fn display_size(&self, max_width: f32) -> (f32, f32) {
        let scale = (max_width / self.width as f32)
            .min(self.max_height / self.height as f32)
            .min(1.0);
        (self.width as f32 * scale, self.height as f32 * scale)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    pub text: String,
    /// Relative width within its line.
    pub weight: f32,
    pub align: Align,
    /// Font size in points.
    pub size: f32,
    pub bold: bool,
    pub italic: bool,
    pub color: Option<Rgb>,
    pub fill: Option<Rgb>,
    /// Wrap onto several lines (else the text is cut with an ellipsis).
    pub wrap: bool,
    pub image: Option<CellImage>,
    /// For Excel, instead of the text. `[0]` stands for the row it is on, `[-2]` for two rows above.
    pub formula: Option<String>,
}

impl Cell {
    pub fn new(text: impl Into<String>, weight: f32, size: f32) -> Self {
        Cell {
            text: text.into(),
            weight,
            align: Align::Left,
            size,
            bold: false,
            italic: false,
            color: None,
            fill: None,
            wrap: false,
            image: None,
            formula: None,
        }
    }

    pub fn formula(mut self, formula: Option<String>) -> Self {
        self.formula = formula;
        self
    }

    pub fn with_image(mut self, image: Option<CellImage>) -> Self {
        self.image = image;
        self
    }

    pub fn bold(mut self) -> Self {
        self.bold = true;
        self
    }

    pub fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }

    pub fn wrapped(mut self) -> Self {
        self.wrap = true;
        self
    }

    pub fn color(mut self, color: Rgb) -> Self {
        self.color = Some(color);
        self
    }

    pub fn fill(mut self, fill: Rgb) -> Self {
        self.fill = Some(fill);
        self
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RowKind {
    #[default]
    Normal,
    /// Column headings: repeated at the top of every page of the section.
    Header,
    /// A heading line that should stay with the row after it.
    Heading,
}

/// A strip as the Strip Designer made it.
#[derive(Clone, Debug, PartialEq)]
pub struct StripArt {
    pub strip: ResolvedStrip,
    /// 1.0 is the size on the Board.
    pub scale: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    /// Each entry is a line of cells; a row has one or more lines.
    pub lines: Vec<Vec<Cell>>,
    /// Drawn instead of the lines, which are then for Excel and the tests.
    pub art: Option<StripArt>,
    pub fill: Option<Rgb>,
    pub kind: RowKind,
    pub page_break_before: bool,
    pub keep_with_next: bool,
    /// Rows of the same group share a page if they fit on one.
    pub group: Option<usize>,
    /// Its own lines, instead of the report's.
    pub lines_as: Option<LineMode>,
}

impl Row {
    pub fn single(cells: Vec<Cell>) -> Self {
        Row {
            lines: vec![cells],
            ..Default::default()
        }
    }

    /// A strip or a day bar.
    pub fn strip(strip: ResolvedStrip, scale: f32) -> Self {
        let cell = |c: &ksched_layout::ResolvedCell| {
            let mut cell = Cell::new(c.text.clone(), c.weight as f32, c.pt * scale);
            cell.bold = c.bold;
            cell.italic = c.italic;
            cell.color = Some(c.color.unwrap_or(strip.ink));
            cell.align = match c.align {
                ksched_core::design::Align::Left => Align::Left,
                ksched_core::design::Align::Center => Align::Center,
                ksched_core::design::Align::Right => Align::Right,
            };
            cell
        };
        Row {
            lines: strip
                .rows
                .iter()
                .map(|r| r.iter().map(cell).collect())
                .collect(),
            fill: Some(strip.fill),
            art: Some(StripArt { strip, scale }),
            ..Default::default()
        }
    }

    pub fn with_fill(mut self, fill: Rgb) -> Self {
        self.fill = Some(fill);
        self
    }

    pub fn page_break(mut self) -> Self {
        self.page_break_before = true;
        self
    }

    pub fn keep_with_next(mut self) -> Self {
        self.keep_with_next = true;
        self
    }

    pub fn kind(mut self, kind: RowKind) -> Self {
        self.kind = kind;
        self
    }

    /// Changes the text of a cell of a strip or bar. A longer one gets the room it needs on a page
    /// `width` points wide, up to two fifths of it, and wraps past that.
    pub fn rename(&mut self, from: &str, to: &str, width: f32) {
        if let Some(art) = &mut self.art {
            let (scale, pad) = (art.scale, art.strip.pad_x);
            // Cells that reach into the next row have to stay in line with it.
            let single = art.strip.rows.len() == 1;
            for row in &mut art.strip.rows {
                let Some(at) = row.iter().position(|c| c.text == from) else {
                    continue;
                };
                row[at].wrap = true;
                let total: f32 = row.iter().map(|c| c.weight as f32).sum();
                let cell = &row[at];
                let text = crate::fonts::width(to, cell.pt * scale, cell.bold, cell.italic);
                let needs = ((text + 2.0 * pad * scale + 2.0) / width).min(0.4);
                let has = cell.weight as f32 / total;
                if !single || needs <= has || has >= 1.0 {
                    continue;
                }
                for (i, cell) in row.iter_mut().enumerate() {
                    let share = cell.weight as f32 / total;
                    let share = match i == at {
                        true => needs,
                        false => share * (1.0 - needs) / (1.0 - has),
                    };
                    cell.weight = (share * 10_000.0).round().max(1.0) as u32;
                }
            }
        }
        for cell in self.lines.iter_mut().flatten().filter(|c| c.text == from) {
            cell.text = to.into();
        }
        let art = self
            .art
            .iter_mut()
            .flat_map(|a| &mut a.strip.rows)
            .flatten();
        for cell in art.filter(|c| c.text == from) {
            cell.text = to.into();
        }
    }

    /// The text of all cells, tab-separated, one line per row line (for tests and dumps).
    pub fn text(&self) -> String {
        self.lines
            .iter()
            .map(|l| {
                l.iter()
                    .map(|c| c.text.replace('\n', " / "))
                    .collect::<Vec<_>>()
                    .join("\t")
            })
            .collect::<Vec<_>>()
            .join(" | ")
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Section {
    /// Used as the sheet name in Excel.
    pub name: String,
    pub landscape: bool,
    pub rows: Vec<Row>,
}

/// Production info and options for the page header.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeaderInfo {
    pub production: String,
    pub company: String,
    pub show_production: bool,
    pub show_date: bool,
    pub show_page_numbers: bool,
    /// The date printed in the header.
    pub printed: String,
    /// The header layout the user designed, with its fields filled in but `{page}` and `{pages}`.
    pub layout: Option<PageTexts>,
}

/// The lines at the top and foot of a page.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PageTexts {
    /// Left, centre and right.
    pub top: [Vec<String>; 3],
    pub foot: [String; 3],
}

/// The first page.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cover {
    pub title: String,
    pub company: String,
    pub report: String,
    /// Lines under the title of the report: Sub-Boards, dates.
    pub about: Vec<String>,
    /// `Director`, and the name.
    pub people: Vec<(String, String)>,
}

impl Default for HeaderInfo {
    fn default() -> Self {
        HeaderInfo {
            production: String::new(),
            company: String::new(),
            show_production: true,
            show_date: true,
            show_page_numbers: true,
            printed: String::new(),
            layout: None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Document {
    pub title: String,
    pub subtitle: String,
    pub header: HeaderInfo,
    pub cover: Option<Cover>,
    pub sections: Vec<Section>,
}

impl Document {
    /// All rows' text, one row per line, sections separated by `---` (for tests).
    pub fn dump(&self) -> String {
        let mut out = String::new();
        for (i, s) in self.sections.iter().enumerate() {
            if i > 0 {
                out.push_str("---\n");
            }
            for r in &s.rows {
                out.push_str(&r.text());
                out.push('\n');
            }
        }
        out
    }

    pub fn row_count(&self) -> usize {
        self.sections.iter().map(|s| s.rows.len()).sum()
    }
}
