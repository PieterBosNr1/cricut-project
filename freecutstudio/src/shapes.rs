//! Simple shapes placed on the mat, in mat mm (u across the mat, v along it).

use std::f64::consts::TAU;

pub type Point = (f64, f64);

/// Maximum chord deviation when flattening curves, in mm.
const TOLERANCE_MM: f64 = 0.05;

#[derive(Clone, Debug, PartialEq)]
pub enum ShapeKind {
    Rectangle {
        width: f64,
        height: f64,
        corner_radius: f64,
    },
    Circle {
        diameter: f64,
    },
    Polygon {
        sides: u32,
        diameter: f64,
    },
    Star {
        points: u32,
        diameter: f64,
        inner_ratio: f64,
    },
}

impl ShapeKind {
    pub fn label(&self) -> &'static str {
        match self {
            ShapeKind::Rectangle { width, height, .. } if width == height => "Square",
            ShapeKind::Rectangle { .. } => "Rectangle",
            ShapeKind::Circle { .. } => "Circle",
            ShapeKind::Polygon { .. } => "Polygon",
            ShapeKind::Star { .. } => "Star",
        }
    }

    /// Width and height of the bounding box in mm.
    pub fn size(&self) -> (f64, f64) {
        match *self {
            ShapeKind::Rectangle { width, height, .. } => (width, height),
            ShapeKind::Circle { diameter }
            | ShapeKind::Polygon { diameter, .. }
            | ShapeKind::Star { diameter, .. } => (diameter, diameter),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub id: u64,
    pub kind: ShapeKind,
    /// Top left of the bounding box on the mat, in mm.
    pub u: f64,
    pub v: f64,
    /// Cut this shape with its own pressure (test bench: pressure ladders).
    pub pressure: Option<i32>,
}

impl Shape {
    pub fn size(&self) -> (f64, f64) {
        self.kind.size()
    }

    /// The cutting outline as polylines in mat mm. Closed shapes end on their start point.
    pub fn polylines(&self) -> Vec<Vec<Point>> {
        let (w, h) = self.size();
        let (cu, cv) = (self.u + w / 2.0, self.v + h / 2.0);
        let pts = match self.kind {
            ShapeKind::Rectangle {
                width,
                height,
                corner_radius,
            } => rounded_rect(self.u, self.v, width, height, corner_radius),
            ShapeKind::Circle { diameter } => {
                let r = diameter / 2.0;
                let n = segments_for_radius(r);
                (0..=n)
                    .map(|i| polar(cu, cv, r, TAU * i as f64 / n as f64))
                    .collect()
            }
            ShapeKind::Polygon { sides, diameter } => {
                let sides = sides.max(3);
                let r = diameter / 2.0;
                // first vertex at the top, so a triangle points up
                (0..=sides)
                    .map(|i| polar(cu, cv, r, -TAU / 4.0 + TAU * i as f64 / sides as f64))
                    .collect()
            }
            ShapeKind::Star {
                points,
                diameter,
                inner_ratio,
            } => {
                let points = points.max(3);
                let r = diameter / 2.0;
                let n = points * 2;
                (0..=n)
                    .map(|i| {
                        let rr = if i % 2 == 0 {
                            r
                        } else {
                            r * inner_ratio.clamp(0.05, 1.0)
                        };
                        polar(cu, cv, rr, -TAU / 4.0 + TAU * i as f64 / n as f64)
                    })
                    .collect()
            }
        };
        vec![pts]
    }
}

fn polar(cu: f64, cv: f64, r: f64, a: f64) -> Point {
    (cu + r * a.cos(), cv + r * a.sin())
}

/// Segments needed so the chord deviates at most TOLERANCE_MM from a full circle.
fn segments_for_radius(r: f64) -> usize {
    if r <= TOLERANCE_MM {
        return 8;
    }
    let step = 2.0 * (1.0 - TOLERANCE_MM / r).acos();
    // a multiple of 4, so the extremes (top, bottom, left, right) are exact vertices
    ((TAU / step).ceil() as usize)
        .next_multiple_of(4)
        .clamp(8, 720)
}

fn rounded_rect(u: f64, v: f64, w: f64, h: f64, radius: f64) -> Vec<Point> {
    let r = radius.clamp(0.0, w.min(h) / 2.0);
    if r <= 0.0 {
        return vec![(u, v), (u + w, v), (u + w, v + h), (u, v + h), (u, v)];
    }
    let n = (segments_for_radius(r) / 4).max(2);
    // corner centres clockwise from the top left (v points down, so angles run clockwise on screen)
    let corners = [
        (u + r, v + r, TAU / 2.0),
        (u + w - r, v + r, 3.0 * TAU / 4.0),
        (u + w - r, v + h - r, 0.0),
        (u + r, v + h - r, TAU / 4.0),
    ];
    let mut pts = Vec::with_capacity(4 * (n + 1) + 1);
    for (cu, cv, start) in corners {
        for i in 0..=n {
            pts.push(polar(cu, cv, r, start + TAU / 4.0 * i as f64 / n as f64));
        }
    }
    pts.push(pts[0]);
    pts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shape(kind: ShapeKind) -> Shape {
        Shape {
            id: 1,
            kind,
            u: 10.0,
            v: 20.0,
            pressure: None,
        }
    }

    fn bounds(p: &[Point]) -> (f64, f64, f64, f64) {
        crate::job::bbox(&[p.to_vec()]).unwrap()
    }

    #[test]
    fn circle_is_closed_and_fits_its_box() {
        let s = shape(ShapeKind::Circle { diameter: 50.0 });
        let p = &s.polylines()[0];
        assert!(crate::job::is_closed(p));
        let (u0, v0, u1, v1) = bounds(p);
        assert!((u0 - 10.0).abs() < 0.01 && (u1 - 60.0).abs() < 0.01);
        assert!((v0 - 20.0).abs() < 0.01 && (v1 - 70.0).abs() < 0.01);
    }

    #[test]
    fn rounded_rectangle_keeps_its_size() {
        let s = shape(ShapeKind::Rectangle {
            width: 40.0,
            height: 30.0,
            corner_radius: 5.0,
        });
        let p = &s.polylines()[0];
        assert!(crate::job::is_closed(p));
        let (u0, v0, u1, v1) = bounds(p);
        assert!((u0 - 10.0).abs() < 1e-9 && (u1 - 50.0).abs() < 1e-9);
        assert!((v0 - 20.0).abs() < 1e-9 && (v1 - 50.0).abs() < 1e-9);
    }

    #[test]
    fn star_has_two_vertices_per_point() {
        let s = shape(ShapeKind::Star {
            points: 5,
            diameter: 40.0,
            inner_ratio: 0.4,
        });
        assert_eq!(s.polylines()[0].len(), 11);
    }
}
