//! The intermediate document every report builds: sections of rows of cells. The page layout,
//! the Excel export and the test dump all read it.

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
        }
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
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Document {
    pub title: String,
    pub subtitle: String,
    pub header: HeaderInfo,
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
