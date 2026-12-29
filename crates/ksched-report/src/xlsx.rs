//! Excel back-end: every section becomes a sheet, every line of a row an Excel row.

use rust_xlsxwriter::{Color, Format, FormatAlign, Formula, Workbook, XlsxError};

use crate::doc::{Align, Cell, Document};

fn sheet_name(raw: &str, taken: &[String]) -> String {
    let clean: String = raw
        .chars()
        .filter(|c| !"[]:*?/\\".contains(*c))
        .take(28)
        .collect();
    let base = if clean.trim().is_empty() {
        "Sheet".to_string()
    } else {
        clean.trim().to_string()
    };
    let mut name = base.clone();
    let mut n = 2;
    while taken.iter().any(|t| t.eq_ignore_ascii_case(&name)) {
        name = format!("{base} {n}");
        n += 1;
    }
    name
}

fn format_for(cell: &Cell, row_fill: Option<[u8; 3]>, header: bool) -> Format {
    let mut f = Format::new();
    if cell.bold || header {
        f = f.set_bold();
    }
    if cell.italic {
        f = f.set_italic();
    }
    f = match cell.align {
        Align::Left => f.set_align(FormatAlign::Left),
        Align::Center => f.set_align(FormatAlign::Center),
        Align::Right => f.set_align(FormatAlign::Right),
    };
    if let Some(c) = cell.fill.or(row_fill) {
        f = f.set_background_color(Color::RGB(
            u32::from(c[0]) << 16 | u32::from(c[1]) << 8 | u32::from(c[2]),
        ));
    }
    if let Some(c) = cell.color {
        f = f.set_font_color(Color::RGB(
            u32::from(c[0]) << 16 | u32::from(c[1]) << 8 | u32::from(c[2]),
        ));
    }
    if cell.wrap || cell.text.contains('\n') {
        f = f.set_text_wrap();
    }
    f
}

/// A plain integer or decimal is written as a number.
fn as_number(text: &str) -> Option<f64> {
    let t = text.trim();
    let ok = !t.is_empty()
        && t.chars().all(|c| c.is_ascii_digit() || c == '.')
        && t.matches('.').count() <= 1
        && !(t.len() > 1 && t.starts_with('0') && !t.starts_with("0."));
    ok.then(|| t.parse().ok()).flatten()
}

/// Turns `[0]` into the number of the row, counted from 1, and `[-2]` into that of two rows above.
fn place(formula: &str, row: u32) -> String {
    let mut out = String::new();
    let mut rest = formula;
    while let Some((before, after)) = rest.split_once('[') {
        let Some((offset, tail)) = after.split_once(']') else {
            break;
        };
        let offset: i64 = offset.parse().unwrap_or_default();
        out.push_str(before);
        out.push_str(&(i64::from(row) + 1 + offset).to_string());
        rest = tail;
    }
    out + rest
}

pub fn write(doc: &Document) -> Result<Vec<u8>, XlsxError> {
    let mut wb = Workbook::new();
    let mut names: Vec<String> = Vec::new();
    let title_format = Format::new().set_bold().set_font_size(14);
    let sub_format = Format::new().set_italic();
    for section in &doc.sections {
        let name = sheet_name(&section.name, &names);
        names.push(name.clone());
        let ws = wb.add_worksheet();
        ws.set_name(&name)?;
        let mut r: u32 = 0;
        if !doc.header.production.is_empty() {
            ws.write_string_with_format(r, 0, &doc.header.production, &Format::new().set_bold())?;
            if !doc.header.printed.is_empty() {
                ws.write_string_with_format(r, 1, &doc.header.printed, &sub_format)?;
            }
            r += 1;
        }
        ws.write_string_with_format(r, 0, &doc.title, &title_format)?;
        ws.write_string_with_format(r, 1, &doc.subtitle, &sub_format)?;
        r += 2;
        let mut widths: Vec<f64> = Vec::new();
        for row in &section.rows {
            let header = row.kind == crate::doc::RowKind::Header;
            for line in &row.lines {
                for (c, cell) in line.iter().enumerate() {
                    let col = c as u16;
                    let fmt = format_for(cell, row.fill, header);
                    if let Some(formula) = &cell.formula {
                        // With its value, for programs that do not work formulas out.
                        let formula = Formula::new(place(formula, r)).set_result(&cell.text);
                        ws.write_formula_with_format(r, col, formula, &fmt)?;
                        continue;
                    }
                    match as_number(&cell.text) {
                        Some(n) => ws.write_number_with_format(r, col, n, &fmt)?,
                        None => ws.write_string_with_format(r, col, &cell.text, &fmt)?,
                    };
                    let longest = cell
                        .text
                        .lines()
                        .map(|l| l.chars().count())
                        .max()
                        .unwrap_or(0) as f64;
                    if widths.len() <= c {
                        widths.resize(c + 1, 0.0);
                    }
                    widths[c] = widths[c].max(longest);
                }
                r += 1;
            }
        }
        for (c, w) in widths.iter().enumerate() {
            ws.set_column_width(c as u16, (w * 1.15 + 2.0).clamp(6.0, 60.0))?;
        }
    }
    if doc.sections.is_empty() {
        wb.add_worksheet();
    }
    wb.save_to_buffer()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::build;
    use crate::defs::{ReportDef, ReportKind};
    use crate::doc::{Row, Section};
    use crate::fixture::production;
    use calamine::{Reader, Xlsx, open_workbook_from_rs};
    use jiff::civil::date;
    use std::io::Cursor;

    fn read(bytes: Vec<u8>) -> Xlsx<Cursor<Vec<u8>>> {
        open_workbook_from_rs(Cursor::new(bytes)).expect("a readable workbook")
    }

    #[test]
    fn sections_become_sheets_and_cells_keep_their_text_and_numbers() {
        let f = production();
        let doc = build(
            f.history.schedule(),
            &ReportDef::new(ReportKind::DailyCategoryTotal),
            date(2026, 10, 13),
        )
        .unwrap();
        let mut wb = read(write(&doc).unwrap());
        assert_eq!(wb.sheet_names(), ["Daily Totals"]);
        let range = wb.worksheet_range("Daily Totals").unwrap();
        let cell = |r: u32, c: u32| {
            range
                .get_value((r, c))
                .map(|v| v.to_string())
                .unwrap_or_default()
        };
        assert_eq!(cell(0, 0), "Night Train");
        assert_eq!(cell(1, 0), "Daily Category Total");
        // Production, title, a blank row, then the column headings.
        assert_eq!(cell(3, 0), "Day");
        assert_eq!(cell(4, 1), "Fri Oct 16");
        assert_eq!(cell(4, 2), "2", "counts are numbers");
        assert!(matches!(
            range.get_value((4, 2)),
            Some(calamine::Data::Float(_) | calamine::Data::Int(_))
        ));
    }

    #[test]
    fn one_sheet_per_section_with_safe_unique_names() {
        let sections = ["A/B:C", "A/B:C", "", "x".repeat(40).as_str()]
            .iter()
            .map(|n| Section {
                name: (*n).into(),
                rows: vec![Row::single(vec![
                    Cell::new("1A", 1.0, 9.0),
                    Cell::new("007", 1.0, 9.0),
                    Cell::new("3.5", 1.0, 9.0),
                ])],
                ..Default::default()
            })
            .collect();
        let doc = Document {
            title: "T".into(),
            sections,
            ..Default::default()
        };
        let mut wb = read(write(&doc).unwrap());
        let names = wb.sheet_names();
        assert_eq!(names.len(), 4);
        assert_eq!(names[0], "ABC");
        assert_eq!(names[1], "ABC 2");
        assert_eq!(names[2], "Sheet");
        assert!(names[3].chars().count() <= 31);
        let range = wb.worksheet_range("ABC").unwrap();
        assert_eq!(range.get_value((2, 0)).unwrap().to_string(), "1A");
        assert_eq!(
            range.get_value((2, 1)).unwrap().to_string(),
            "007",
            "leading zeros stay text"
        );
        assert_eq!(range.get_value((2, 2)).unwrap().to_string(), "3.5");
    }

    #[test]
    fn every_excel_capable_report_exports() {
        let f = production();
        for kind in ReportKind::ALL.into_iter().filter(|k| k.exports_excel()) {
            let doc = build(
                f.history.schedule(),
                &ReportDef::new(kind),
                date(2026, 10, 13),
            )
            .unwrap();
            let bytes = write(&doc).unwrap_or_else(|e| panic!("{kind:?}: {e}"));
            assert!(!read(bytes).sheet_names().is_empty(), "{kind:?}");
        }
    }
}
