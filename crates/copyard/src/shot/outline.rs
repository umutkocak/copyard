//! The lines and surfaces a mark is made of. The screen and the final picture are drawn from
//! the same outlines, so what is copied is what was shown.

use std::fmt::Write;

use gpui::{LineCap, LineJoin, Path, PathBuilder, PathStyle, Pixels, Point, StrokeOptions, point, px};

use super::{drawing::Mark, geometry::Spot, style::Tool};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Move(Spot),
    Line(Spot),
    /// A curve to the second spot that is pulled towards the first one.
    Curve(Spot, Spot),
    /// A curve to the last spot with a pull at each end.
    Cubic(Spot, Spot, Spot),
    Close,
}

/// How an outline is filled with colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Brush {
    Fill,
    /// A line of this thickness with round ends and corners.
    Stroke(f32),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Outline {
    pub steps: Vec<Step>,
    pub brush: Brush,
}

/// What a mark is drawn with. Text, numbers and the blur are pictures and have none.
pub fn outlines(mark: &Mark, scale: f32) -> Vec<Outline> {
    let (start, end) = (mark.start(), mark.end());
    let line = mark.size.line() * scale;
    match mark.tool {
        Tool::Pen => vec![freehand(&mark.spots, line)],
        Tool::Marker => vec![freehand(&mark.spots, mark.size.marker() * scale)],
        Tool::Line => {
            vec![Outline { steps: vec![Step::Move(start), Step::Line(end)], brush: Brush::Stroke(line) }]
        }
        Tool::Arrow => arrow(start, end, line),
        Tool::Rectangle => vec![rectangle(mark, line)],
        Tool::Ellipse => vec![ellipse(mark, line)],
        Tool::Text | Tool::Number | Tool::Blur => Vec::new(),
    }
}

/// A smooth line through the spots: every spot pulls at the curve between the middles of its
/// neighbours.
fn freehand(spots: &[Spot], thickness: f32) -> Outline {
    let brush = Brush::Stroke(thickness);
    let start = spots.first().copied().unwrap_or_default();
    let mut steps = vec![Step::Move(start)];
    if spots.len() < 3 {
        // A line without length would not be drawn: a dot is a very short one.
        let end = spots.last().copied().filter(|end| *end != start);
        steps.push(Step::Line(end.unwrap_or(point(start.x + 0.1, start.y))));
        return Outline { steps, brush };
    }
    for pair in spots[1..].windows(2) {
        steps.push(Step::Curve(pair[0], middle(pair[0], pair[1])));
    }
    steps.push(Step::Line(spots[spots.len() - 1]));
    Outline { steps, brush }
}

fn middle(a: Spot, b: Spot) -> Spot {
    point((a.x + b.x) / 2., (a.y + b.y) / 2.)
}

/// An arrow that grows from a thin tail to a full head.
fn arrow(start: Spot, end: Spot, line: f32) -> Vec<Outline> {
    let (x, y) = (end.x - start.x, end.y - start.y);
    let length = x.hypot(y).max(0.1);
    let (x, y) = (x / length, y / length);
    // Along the arrow from its tip, and to its side.
    let at = |back: f32, aside: f32| point(end.x - x * back - y * aside, end.y - y * back + x * aside);
    let head = (line * 3.4 + 9.).min(length * 0.6);
    let wing = head * 0.54;
    // The corners are rounded by a line around the shape, so the shape itself is smaller.
    let edge = (line * 0.5).min(head * 0.2);
    let (neck, tail) = ((line * 0.62).min(wing * 0.6), (line * 0.16).min(wing * 0.2));
    let tip = edge * 1.1;
    let steps = vec![
        Step::Move(at(tip, 0.)),
        Step::Line(at(head, wing)),
        Step::Line(at(head * 0.8, neck)),
        Step::Line(at(length, tail)),
        Step::Line(at(length, -tail)),
        Step::Line(at(head * 0.8, -neck)),
        Step::Line(at(head, -wing)),
        Step::Close,
    ];
    vec![Outline { steps: steps.clone(), brush: Brush::Fill }, Outline { steps, brush: Brush::Stroke(edge) }]
}

fn rectangle(mark: &Mark, line: f32) -> Outline {
    let (least, most) = mark.extent();
    // Just enough to look drawn with the same pen as everything else.
    let radius = (line * 1.2).min((most.x - least.x) / 2.).min((most.y - least.y) / 2.);
    rounded(least, most, radius, Brush::Stroke(line))
}

pub fn rounded(least: Spot, most: Spot, radius: f32, brush: Brush) -> Outline {
    let (left, top, right, bottom) = (least.x, least.y, most.x, most.y);
    let steps = vec![
        Step::Move(point(left + radius, top)),
        Step::Line(point(right - radius, top)),
        Step::Curve(point(right, top), point(right, top + radius)),
        Step::Line(point(right, bottom - radius)),
        Step::Curve(point(right, bottom), point(right - radius, bottom)),
        Step::Line(point(left + radius, bottom)),
        Step::Curve(point(left, bottom), point(left, bottom - radius)),
        Step::Line(point(left, top + radius)),
        Step::Curve(point(left, top), point(left + radius, top)),
        Step::Close,
    ];
    Outline { steps, brush }
}

fn ellipse(mark: &Mark, line: f32) -> Outline {
    let (least, most) = mark.extent();
    let center = middle(least, most);
    let (width, height) = ((most.x - least.x) / 2., (most.y - least.y) / 2.);
    // Four curves with this pull are as good as a real ellipse.
    let (pull_x, pull_y) = (width * 0.5523, height * 0.5523);
    let at = |x: f32, y: f32| point(center.x + x, center.y + y);
    let steps = vec![
        Step::Move(at(width, 0.)),
        Step::Cubic(at(width, pull_y), at(pull_x, height), at(0., height)),
        Step::Cubic(at(-pull_x, height), at(-width, pull_y), at(-width, 0.)),
        Step::Cubic(at(-width, -pull_y), at(-pull_x, -height), at(0., -height)),
        Step::Cubic(at(pull_x, -height), at(width, -pull_y), at(width, 0.)),
        Step::Close,
    ];
    Outline { steps, brush: Brush::Stroke(line) }
}

impl Outline {
    /// For the screen. `scale` is how many pixels a point has.
    pub fn path(&self, scale: f32) -> Option<Path> {
        let at = |spot: Spot| -> Point<Pixels> { point(px(spot.x / scale), px(spot.y / scale)) };
        let mut path = match self.brush {
            Brush::Fill => PathBuilder::fill(),
            Brush::Stroke(thickness) => {
                let options = StrokeOptions {
                    line_width: thickness / scale,
                    line_cap: LineCap::Round,
                    line_join: LineJoin::Round,
                    ..StrokeOptions::default()
                };
                PathBuilder::stroke(px(thickness / scale)).with_style(PathStyle::Stroke(options))
            }
        };
        for step in &self.steps {
            match *step {
                Step::Move(to) => path.move_to(at(to)),
                Step::Line(to) => path.line_to(at(to)),
                Step::Curve(pull, to) => path.curve_to(at(to), at(pull)),
                Step::Cubic(first, second, to) => path.cubic_bezier_to(at(to), at(first), at(second)),
                Step::Close => path.close(),
            }
        }
        path.build().ok()
    }

    /// For the final picture, as a path of an SVG file.
    pub fn svg(&self, color: &str) -> String {
        let mut steps = String::new();
        for step in &self.steps {
            let written = match *step {
                Step::Move(to) => write!(steps, "M{} {}", to.x, to.y),
                Step::Line(to) => write!(steps, "L{} {}", to.x, to.y),
                Step::Curve(pull, to) => write!(steps, "Q{} {} {} {}", pull.x, pull.y, to.x, to.y),
                Step::Cubic(a, b, to) => {
                    write!(steps, "C{} {} {} {} {} {}", a.x, a.y, b.x, b.y, to.x, to.y)
                }
                Step::Close => write!(steps, "Z"),
            };
            debug_assert!(written.is_ok(), "text can always be written to");
        }
        match self.brush {
            Brush::Fill => format!(r#"<path d="{steps}" fill="{color}"/>"#),
            Brush::Stroke(thickness) => format!(
                r#"<path d="{steps}" fill="none" stroke="{color}" stroke-width="{thickness}" stroke-linecap="round" stroke-linejoin="round"/>"#
            ),
        }
    }
}

/// How far the pointer may be away from a line and still take it, in points.
const REACH: f32 = 6.;

/// Whether the pointer is on a mark. Shapes are taken by their line, not by the empty middle.
pub fn hits(mark: &Mark, spot: Spot, scale: f32) -> bool {
    let reach = REACH * scale;
    let near = |lines: &[Spot], thickness: f32| {
        lines.windows(2).any(|line| distance(spot, line[0], line[1]) <= thickness / 2. + reach)
    };
    let (least, most) = mark.extent();
    let line = mark.size.line() * scale;
    match mark.tool {
        Tool::Pen | Tool::Line | Tool::Arrow => {
            near(&mark.spots, line) || mark.spots.len() == 1 && near(&[least, most], line)
        }
        Tool::Marker => {
            let thickness = mark.size.marker() * scale;
            near(&mark.spots, thickness) || mark.spots.len() == 1 && near(&[least, most], thickness)
        }
        Tool::Rectangle => {
            let corners = [least, point(most.x, least.y), most, point(least.x, most.y), least];
            near(&corners, line)
        }
        Tool::Ellipse => {
            let center = middle(least, most);
            let around: Vec<Spot> = (0..=32)
                .map(|step| {
                    let angle = step as f32 / 32. * std::f32::consts::TAU;
                    point(
                        center.x + (most.x - least.x) / 2. * angle.cos(),
                        center.y + (most.y - least.y) / 2. * angle.sin(),
                    )
                })
                .collect();
            near(&around, line)
        }
        Tool::Number => {
            let start = mark.start();
            (spot.x - start.x).hypot(spot.y - start.y) <= mark.size.dot() * scale / 2. + reach / 2.
        }
        Tool::Blur | Tool::Text => {
            spot.x >= least.x && spot.y >= least.y && spot.x <= most.x && spot.y <= most.y
        }
    }
}

/// How far a spot is away from a straight line between two others.
fn distance(spot: Spot, from: Spot, to: Spot) -> f32 {
    let (x, y) = (to.x - from.x, to.y - from.y);
    let length = x * x + y * y;
    let along = if length == 0. {
        0.
    } else {
        (((spot.x - from.x) * x + (spot.y - from.y) * y) / length).clamp(0., 1.)
    };
    (spot.x - from.x - along * x).hypot(spot.y - from.y - along * y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shot::style::{Size, Style};

    fn mark(tool: Tool, spots: &[(f32, f32)]) -> Mark {
        let mut mark = Mark::new(tool, Spot::default(), Style { size: Size::Small, ..Style::default() });
        mark.spots = spots.iter().map(|(x, y)| point(*x, *y)).collect();
        mark
    }

    #[test]
    fn lines_are_taken_near_them() {
        let line = mark(Tool::Line, &[(0., 0.), (100., 100.)]);
        assert!(hits(&line, point(50., 52.), 1.));
        assert!(!hits(&line, point(50., 80.), 1.));
        assert!(!hits(&line, point(120., 120.), 1.), "it ends where it ends");
        let dot = mark(Tool::Pen, &[(10., 10.)]);
        assert!(hits(&dot, point(12., 12.), 1.));
    }

    #[test]
    fn shapes_are_taken_by_their_line() {
        let shape = mark(Tool::Rectangle, &[(200., 100.), (0., 0.)]);
        assert!(hits(&shape, point(200., 50.), 1.));
        assert!(!hits(&shape, point(100., 50.), 1.), "the middle belongs to what is below");
        let shape = mark(Tool::Ellipse, &[(0., 0.), (200., 100.)]);
        assert!(hits(&shape, point(100., 0.), 1.));
        assert!(!hits(&shape, point(4., 4.), 1.), "the corner of an ellipse is empty");
        let blur = mark(Tool::Blur, &[(0., 0.), (200., 100.)]);
        assert!(hits(&blur, point(100., 50.), 1.));
    }

    #[test]
    fn an_arrow_ends_at_the_pointer() {
        for end in [(300., 0.), (0., 300.), (-20., -9.), (2., 1.)] {
            let arrow = mark(Tool::Arrow, &[(0., 0.), end]);
            for outline in outlines(&arrow, 1.5) {
                let far = outline.steps.iter().fold(0f32, |far, step| match step {
                    Step::Move(to) | Step::Line(to) => far.max(to.x.hypot(to.y)),
                    _ => far,
                });
                let length = f32::hypot(end.0, end.1);
                assert!(far <= length * 1.3 + 1. && far > length * 0.4, "{end:?}: {far}");
            }
        }
    }

    #[test]
    fn every_drawn_tool_has_lines() {
        for tool in Tool::ALL {
            let mark = mark(tool, &[(0., 0.), (40., 30.), (90., 80.)]);
            let expected = !matches!(tool, Tool::Text | Tool::Number | Tool::Blur);
            assert_eq!(!outlines(&mark, 1.).is_empty(), expected, "{tool:?}");
            for outline in outlines(&mark, 1.) {
                assert!(outline.path(1.).is_some());
                assert!(!outline.svg("#000000").contains("NaN"));
            }
        }
    }
}
