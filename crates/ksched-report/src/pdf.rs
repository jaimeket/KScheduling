//! PDF back-end (krilla). The pages come from [`crate::page::paginate`].

use std::sync::Arc;

use krilla::Document as PdfDocument;
use krilla::color::rgb;
use krilla::geom::{PathBuilder, Point, Rect, Size, Transform};
use krilla::image::Image;
use krilla::num::NormalizedF32;
use krilla::page::PageSettings;
use krilla::paint::{Fill, Stroke, StrokeDash};
use krilla::text::{Font, TextDirection};

use crate::fonts;
use crate::page::{Op, Page};

#[derive(Debug, thiserror::Error)]
pub enum PdfError {
    #[error("could not build the PDF: {0}")]
    Build(String),
}

fn color(c: [u8; 3]) -> rgb::Color {
    rgb::Color::new(c[0], c[1], c[2])
}

fn font(bold: bool, italic: bool) -> Result<Font, PdfError> {
    Font::new(Arc::new(fonts::font_bytes(bold, italic).to_vec()).into(), 0)
        .ok_or_else(|| PdfError::Build("the bundled font could not be loaded".into()))
}

/// Writes the pages as a PDF.
pub fn write(pages: &[Page]) -> Result<Vec<u8>, PdfError> {
    let mut doc = PdfDocument::new();
    let faces = [
        ((false, false), font(false, false)?),
        ((true, false), font(true, false)?),
        ((false, true), font(false, true)?),
        ((true, true), font(true, true)?),
    ];
    let face = |bold: bool, italic: bool| {
        faces
            .iter()
            .find(|(k, _)| *k == (bold, italic))
            .map(|(_, f)| f.clone())
            .expect("all four faces exist")
    };
    for page in pages {
        let settings = PageSettings::from_wh(page.width, page.height)
            .ok_or_else(|| PdfError::Build("bad page size".into()))?;
        let mut p = doc.start_page_with(settings);
        let mut surface = p.surface();
        for op in &page.ops {
            match op {
                Op::Rect { x, y, w, h, fill } => {
                    let Some(r) = Rect::from_xywh(*x, *y, *w, *h) else {
                        continue;
                    };
                    let mut pb = PathBuilder::new();
                    pb.push_rect(r);
                    let Some(path) = pb.finish() else { continue };
                    surface.set_stroke(None);
                    surface.set_fill(Some(Fill {
                        paint: color(*fill).into(),
                        opacity: NormalizedF32::ONE,
                        rule: Default::default(),
                    }));
                    surface.draw_path(&path);
                }
                Op::Line {
                    x1,
                    y1,
                    x2,
                    y2,
                    color: c,
                    width,
                    dotted,
                } => {
                    let mut pb = PathBuilder::new();
                    pb.move_to(*x1, *y1);
                    pb.line_to(*x2, *y2);
                    let Some(path) = pb.finish() else { continue };
                    surface.set_fill(None);
                    surface.set_stroke(Some(Stroke {
                        paint: color(*c).into(),
                        width: *width,
                        dash: dotted.then(|| StrokeDash {
                            array: vec![1.0, 2.0],
                            offset: 0.0,
                        }),
                        ..Default::default()
                    }));
                    surface.draw_path(&path);
                }
                Op::Mark { points, fill } => {
                    let mut pb = PathBuilder::new();
                    for (i, (x, y)) in points.iter().enumerate() {
                        if i == 0 {
                            pb.move_to(*x, *y);
                        } else {
                            pb.line_to(*x, *y);
                        }
                    }
                    pb.close();
                    let Some(path) = pb.finish() else { continue };
                    surface.set_fill(Some(Fill {
                        paint: color(*fill).into(),
                        opacity: NormalizedF32::ONE,
                        rule: Default::default(),
                    }));
                    surface.set_stroke(Some(Stroke {
                        paint: color([0, 0, 0]).into(),
                        width: 0.5,
                        ..Default::default()
                    }));
                    surface.draw_path(&path);
                }
                Op::Image {
                    x, y, w, h, data, ..
                } => {
                    let png = data.starts_with(b"\x89PNG");
                    let bytes: krilla::Data = data.clone().into();
                    let picture = if png {
                        Image::from_png(bytes, true)
                    } else {
                        Image::from_jpeg(bytes, true)
                    };
                    // A picture that cannot be read leaves a gap rather than failing the report.
                    if let (Ok(picture), Some(size)) = (picture, Size::from_wh(*w, *h)) {
                        surface.push_transform(&Transform::from_translate(*x, *y));
                        surface.draw_image(picture, size);
                        surface.pop();
                    }
                }
                Op::Text {
                    x,
                    y,
                    text,
                    size,
                    bold,
                    italic,
                    color: c,
                } => {
                    surface.set_stroke(None);
                    surface.set_fill(Some(Fill {
                        paint: color(*c).into(),
                        opacity: NormalizedF32::ONE,
                        rule: Default::default(),
                    }));
                    surface.draw_text(
                        Point::from_xy(*x, *y),
                        face(*bold, *italic),
                        *size,
                        text,
                        false,
                        TextDirection::Auto,
                    );
                }
            }
        }
        surface.finish();
        p.finish();
    }
    doc.finish().map_err(|e| PdfError::Build(format!("{e:?}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::{Cell, Document, Row, Section};
    use crate::page::{PageStyle, paginate};

    #[test]
    fn a_document_becomes_a_pdf_with_the_right_pages_and_sizes() {
        let rows: Vec<Row> = (0..150)
            .map(|i| {
                Row::single(vec![
                    Cell::new(format!("Scene {i} — ÁÉÍ"), 1.0, 10.0),
                    Cell::new("KITCHEN", 2.0, 10.0).bold(),
                ])
            })
            .collect();
        let doc = Document {
            title: "One-line Schedule".into(),
            sections: vec![
                Section {
                    name: "A".into(),
                    landscape: false,
                    rows,
                },
                Section {
                    name: "B".into(),
                    landscape: true,
                    rows: vec![Row::single(vec![Cell::new("wide", 1.0, 10.0)])],
                },
            ],
            ..Default::default()
        };
        let pages = paginate(&doc, &PageStyle::default());
        let bytes = write(&pages).unwrap();
        assert!(bytes.starts_with(b"%PDF-"));
        let parsed = lopdf::Document::load_mem(&bytes).expect("a valid PDF");
        assert_eq!(parsed.get_pages().len(), pages.len());
        // The last page is the landscape section: MediaBox is wider than tall.
        let (_, id) = parsed.get_pages().into_iter().next_back().unwrap();
        let page = parsed.get_dictionary(id).unwrap();
        let media = page.get(b"MediaBox").unwrap().as_array().unwrap();
        let num = |i: usize| media[i].as_float().unwrap();
        assert!(num(2) > num(3), "landscape: {} x {}", num(2), num(3));
    }

    #[test]
    fn fonts_are_embedded_so_the_pdf_prints_the_same_everywhere() {
        let doc = Document {
            sections: vec![Section {
                rows: vec![Row::single(vec![Cell::new("Embedded", 1.0, 12.0).bold()])],
                ..Default::default()
            }],
            ..Default::default()
        };
        let bytes = write(&paginate(&doc, &PageStyle::default())).unwrap();
        let text = String::from_utf8_lossy(&bytes);
        assert!(
            text.contains("FontFile2") || text.contains("FontFile3"),
            "no embedded font program"
        );
    }
}
