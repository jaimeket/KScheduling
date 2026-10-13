//! The intermediate document every report builds: sections of rows of cells. The page layout,
//! the Excel export and the test dump all read it.

pub type Rgb = [u8; 3];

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
        }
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

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    /// Each entry is a line of cells; a row has one or more lines.
    pub lines: Vec<Vec<Cell>>,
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
