//! Our own toolbar icons, drawn as lines in a 16 x 16 box so they stay sharp at any interface
//! size and take the theme's colour. One weight for all of them.

use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    First,
    Previous,
    Next,
    Last,
    Up,
    Down,
    Caret,
    Close,
    More,
    Grip,
    Plus,
    Search,
    Replace,
    Undo,
    Redo,
    Print,
    Export,
    Trash,
    Cut,
    Copy,
    Paste,
    Flag,
    Conflict,
    Settings,
    Menu,
    Calendar,
    Swap,
    Collapse,
    List,
    Turn,
    Clock,
    Home,
    Edit,
}

impl Icon {
    pub const ALL: [Icon; 33] = [
        Icon::First,
        Icon::Previous,
        Icon::Next,
        Icon::Last,
        Icon::Up,
        Icon::Down,
        Icon::Caret,
        Icon::Close,
        Icon::More,
        Icon::Grip,
        Icon::Plus,
        Icon::Search,
        Icon::Replace,
        Icon::Undo,
        Icon::Redo,
        Icon::Print,
        Icon::Export,
        Icon::Trash,
        Icon::Cut,
        Icon::Copy,
        Icon::Paste,
        Icon::Flag,
        Icon::Conflict,
        Icon::Settings,
        Icon::Menu,
        Icon::Calendar,
        Icon::Swap,
        Icon::Collapse,
        Icon::List,
        Icon::Turn,
        Icon::Clock,
        Icon::Home,
        Icon::Edit,
    ];
}

/// Draws `icon` centred in `rect`, as large as fits.
pub fn paint(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let unit = rect.width().min(rect.height()) / 16.0;
    let origin = rect.center() - vec2(8.0, 8.0) * unit;
    let p = |x: f32, y: f32| origin + vec2(x, y) * unit;
    let stroke = Stroke::new(1.5 * unit, color);
    let line = |points: &[(f32, f32)]| {
        let points: Vec<Pos2> = points.iter().map(|(x, y)| p(*x, *y)).collect();
        painter.add(Shape::line(points, stroke));
    };
    let closed = |points: &[(f32, f32)]| {
        let points: Vec<Pos2> = points.iter().map(|(x, y)| p(*x, *y)).collect();
        painter.add(Shape::closed_line(points, stroke));
    };
    let solid = |points: &[(f32, f32)]| {
        let points: Vec<Pos2> = points.iter().map(|(x, y)| p(*x, *y)).collect();
        painter.add(Shape::convex_polygon(points, color, Stroke::NONE));
    };
    let dot = |x: f32, y: f32, r: f32| {
        painter.circle_filled(p(x, y), r * unit, color);
    };
    let ring = |x: f32, y: f32, r: f32| {
        painter.circle_stroke(p(x, y), r * unit, stroke);
    };
    // Part of a circle, in degrees, clockwise from the right.
    let arc = |x: f32, y: f32, r: f32, from: f32, to: f32| {
        let points: Vec<Pos2> = (0..=16)
            .map(|i| {
                let a = (from + (to - from) * i as f32 / 16.0).to_radians();
                p(x + r * a.cos(), y + r * a.sin())
            })
            .collect();
        painter.add(Shape::line(points, stroke));
    };
    match icon {
        Icon::Previous => line(&[(10.0, 3.0), (5.0, 8.0), (10.0, 13.0)]),
        Icon::Next => line(&[(6.0, 3.0), (11.0, 8.0), (6.0, 13.0)]),
        Icon::First => {
            line(&[(12.0, 3.0), (7.0, 8.0), (12.0, 13.0)]);
            line(&[(4.0, 3.0), (4.0, 13.0)]);
        }
        Icon::Last => {
            line(&[(4.0, 3.0), (9.0, 8.0), (4.0, 13.0)]);
            line(&[(12.0, 3.0), (12.0, 13.0)]);
        }
        Icon::Up => line(&[(3.0, 10.0), (8.0, 5.0), (13.0, 10.0)]),
        Icon::Down => line(&[(3.0, 6.0), (8.0, 11.0), (13.0, 6.0)]),
        Icon::Caret => solid(&[(4.0, 6.0), (12.0, 6.0), (8.0, 10.5)]),
        Icon::Close => {
            line(&[(4.0, 4.0), (12.0, 12.0)]);
            line(&[(12.0, 4.0), (4.0, 12.0)]);
        }
        Icon::More => {
            for x in [3.5, 8.0, 12.5] {
                dot(x, 8.0, 1.3);
            }
        }
        Icon::Grip => {
            for x in [6.0, 10.0] {
                for y in [4.0, 8.0, 12.0] {
                    dot(x, y, 1.0);
                }
            }
        }
        Icon::Plus => {
            line(&[(8.0, 3.0), (8.0, 13.0)]);
            line(&[(3.0, 8.0), (13.0, 8.0)]);
        }
        Icon::Search => {
            ring(7.0, 7.0, 4.2);
            line(&[(10.2, 10.2), (14.0, 14.0)]);
        }
        Icon::Replace => {
            ring(6.0, 6.0, 3.4);
            line(&[(8.6, 8.6), (11.0, 11.0)]);
            line(&[(10.0, 3.0), (14.0, 3.0), (14.0, 7.0)]);
            line(&[(2.0, 11.0), (2.0, 14.0), (7.0, 14.0)]);
        }
        Icon::Undo => {
            line(&[(6.0, 2.5), (2.5, 6.0), (6.0, 9.5)]);
            line(&[(2.5, 6.0), (9.5, 6.0)]);
            arc(9.5, 9.8, 3.8, -90.0, 90.0);
            line(&[(9.5, 13.6), (6.0, 13.6)]);
        }
        Icon::Redo => {
            line(&[(10.0, 2.5), (13.5, 6.0), (10.0, 9.5)]);
            line(&[(13.5, 6.0), (6.5, 6.0)]);
            arc(6.5, 9.8, 3.8, 90.0, 270.0);
            line(&[(6.5, 13.6), (10.0, 13.6)]);
        }
        Icon::Print => {
            line(&[(4.5, 6.0), (4.5, 2.5), (11.5, 2.5), (11.5, 6.0)]);
            line(&[
                (4.5, 11.0),
                (2.5, 11.0),
                (2.5, 6.0),
                (13.5, 6.0),
                (13.5, 11.0),
                (11.5, 11.0),
            ]);
            closed(&[(4.5, 9.0), (11.5, 9.0), (11.5, 13.5), (4.5, 13.5)]);
        }
        Icon::Export => {
            line(&[(8.0, 2.0), (8.0, 10.0)]);
            line(&[(4.8, 7.0), (8.0, 10.2), (11.2, 7.0)]);
            line(&[(2.5, 10.5), (2.5, 13.5), (13.5, 13.5), (13.5, 10.5)]);
        }
        Icon::Trash => {
            line(&[(2.5, 4.5), (13.5, 4.5)]);
            line(&[(6.0, 4.5), (6.0, 2.5), (10.0, 2.5), (10.0, 4.5)]);
            line(&[(4.0, 4.5), (4.7, 13.5), (11.3, 13.5), (12.0, 4.5)]);
        }
        Icon::Cut => {
            ring(4.5, 12.0, 1.9);
            ring(11.5, 12.0, 1.9);
            line(&[(5.6, 10.4), (11.0, 2.5)]);
            line(&[(10.4, 10.4), (5.0, 2.5)]);
        }
        Icon::Copy => {
            closed(&[(5.5, 5.5), (13.0, 5.5), (13.0, 13.5), (5.5, 13.5)]);
            line(&[(3.0, 10.5), (3.0, 2.5), (10.5, 2.5)]);
        }
        Icon::Paste => {
            closed(&[(3.0, 3.5), (13.0, 3.5), (13.0, 14.0), (3.0, 14.0)]);
            line(&[(6.0, 3.5), (6.0, 2.0), (10.0, 2.0), (10.0, 3.5)]);
            line(&[(5.5, 8.0), (10.5, 8.0)]);
            line(&[(5.5, 11.0), (10.5, 11.0)]);
        }
        Icon::Flag => {
            line(&[(4.0, 2.0), (4.0, 14.0)]);
            solid(&[(4.0, 2.5), (13.0, 5.5), (4.0, 9.0)]);
        }
        Icon::Conflict => {
            closed(&[(8.0, 2.0), (14.5, 13.5), (1.5, 13.5)]);
            line(&[(8.0, 6.0), (8.0, 9.5)]);
            dot(8.0, 11.6, 0.9);
        }
        Icon::Settings => {
            ring(8.0, 8.0, 3.0);
            for i in 0..8 {
                let a = (i as f32 * 45.0).to_radians();
                let (x, y) = (a.cos(), a.sin());
                line(&[
                    (8.0 + 4.6 * x, 8.0 + 4.6 * y),
                    (8.0 + 6.4 * x, 8.0 + 6.4 * y),
                ]);
            }
        }
        Icon::Menu => {
            for y in [4.0, 8.0, 12.0] {
                line(&[(2.5, y), (13.5, y)]);
            }
        }
        Icon::Calendar => {
            closed(&[(2.5, 3.5), (13.5, 3.5), (13.5, 13.5), (2.5, 13.5)]);
            line(&[(2.5, 6.8), (13.5, 6.8)]);
            line(&[(5.5, 2.0), (5.5, 4.5)]);
            line(&[(10.5, 2.0), (10.5, 4.5)]);
        }
        Icon::Swap => {
            line(&[(2.5, 5.0), (13.0, 5.0)]);
            line(&[(10.5, 2.5), (13.0, 5.0), (10.5, 7.5)]);
            line(&[(13.5, 11.0), (3.0, 11.0)]);
            line(&[(5.5, 8.5), (3.0, 11.0), (5.5, 13.5)]);
        }
        Icon::Collapse => {
            closed(&[(2.5, 2.5), (13.5, 2.5), (13.5, 13.5), (2.5, 13.5)]);
            line(&[(6.5, 5.5), (9.0, 8.0), (6.5, 10.5)]);
        }
        Icon::List => {
            for y in [4.0, 8.0, 12.0] {
                dot(3.0, y, 1.0);
                line(&[(6.0, y), (13.5, y)]);
            }
        }
        Icon::Turn => {
            arc(8.0, 8.0, 5.2, -60.0, 210.0);
            line(&[(10.2, 1.0), (10.6, 3.6), (8.0, 4.4)]);
        }
        Icon::Clock => {
            ring(8.0, 8.0, 5.6);
            line(&[(8.0, 4.8), (8.0, 8.0), (10.4, 9.4)]);
        }
        Icon::Home => {
            line(&[(2.0, 8.0), (8.0, 2.5), (14.0, 8.0)]);
            line(&[(4.0, 6.5), (4.0, 13.5), (12.0, 13.5), (12.0, 6.5)]);
        }
        Icon::Edit => {
            closed(&[
                (3.0, 13.0),
                (3.8, 9.8),
                (11.0, 2.6),
                (13.4, 5.0),
                (6.2, 12.2),
            ]);
        }
    }
}
