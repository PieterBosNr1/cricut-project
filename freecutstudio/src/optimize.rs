//! Making imported outlines friendly for the cutter without changing how they look:
//! fewer points, fewer blade lifts, no duplicate or dust-sized cuts.

use std::collections::HashSet;

use crate::shapes::Point;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Options {
    /// Drop points that deviate less than this from the line (mm). The blade is ~0.3 mm wide,
    /// so 0.05..0.1 mm is invisible.
    pub smoothing_mm: f64,
    /// Remove paths whose bounding box is smaller than this (mm): dust from traced bitmaps.
    pub min_size_mm: f64,
    /// Join open paths whose ends lie within this distance (mm), so the blade stays down.
    pub join_mm: f64,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            smoothing_mm: 0.05,
            min_size_mm: 0.5,
            join_mm: 0.05,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    pub paths_before: usize,
    pub points_before: usize,
    pub paths_after: usize,
    pub points_after: usize,
    pub removed_small: usize,
    pub removed_duplicates: usize,
    pub joined: usize,
}

pub fn optimize(polys: &[Vec<Point>], o: &Options) -> (Vec<Vec<Point>>, Stats) {
    let mut st = Stats {
        paths_before: polys.len(),
        points_before: polys.iter().map(Vec::len).sum(),
        ..Default::default()
    };

    // 1. drop repeated points
    let mut paths: Vec<Vec<Point>> = polys
        .iter()
        .map(|p| {
            let mut q: Vec<Point> = Vec::with_capacity(p.len());
            for &pt in p {
                if q.last().is_none_or(|l| dist(*l, pt) > 1e-4) {
                    q.push(pt);
                }
            }
            q
        })
        .filter(|p| p.len() > 1)
        .collect();

    // 2. join open paths that continue each other
    let before = paths.len();
    paths = join(paths, o.join_mm);
    st.joined = before - paths.len();

    // 3. remove dust
    let before = paths.len();
    paths.retain(|p| {
        let (x0, y0, x1, y1) = crate::job::bbox(std::slice::from_ref(p)).unwrap();
        (x1 - x0).max(y1 - y0) >= o.min_size_mm
    });
    st.removed_small = before - paths.len();

    // 4. remove duplicates (e.g. the same outline drawn as fill and as stroke)
    let mut seen = HashSet::new();
    let before = paths.len();
    paths.retain(|p| seen.insert(fingerprint(p)));
    st.removed_duplicates = before - paths.len();

    // 5. simplify
    for p in &mut paths {
        *p = simplify(p, o.smoothing_mm);
    }

    st.paths_after = paths.len();
    st.points_after = paths.iter().map(Vec::len).sum();
    (paths, st)
}

fn dist(a: Point, b: Point) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

fn closed(p: &[Point], tol: f64) -> bool {
    p.len() > 2 && dist(p[0], p[p.len() - 1]) <= tol
}

/// The same outline gives the same fingerprint, whichever direction or start point.
fn fingerprint(p: &[Point]) -> Vec<(i64, i64)> {
    let mut q: Vec<(i64, i64)> = p
        .iter()
        .map(|&(x, y)| ((x * 100.0).round() as i64, (y * 100.0).round() as i64))
        .collect();
    if q.len() > 2 && q.first() == q.last() {
        q.pop();
    }
    q.sort_unstable();
    q.dedup();
    q
}

fn join(mut paths: Vec<Vec<Point>>, tol: f64) -> Vec<Vec<Point>> {
    if tol <= 0.0 {
        return paths;
    }
    let mut done: Vec<Vec<Point>> = Vec::with_capacity(paths.len());
    let (closed_paths, mut open): (Vec<_>, Vec<_>) = paths.drain(..).partition(|p| closed(p, tol));
    done.extend(closed_paths);

    // grid of open-path endpoints for quick lookups
    let cell = tol.max(1e-3) * 4.0;
    let key = |p: Point| ((p.0 / cell).floor() as i64, (p.1 / cell).floor() as i64);
    let mut alive = vec![true; open.len()];
    let mut grid: std::collections::HashMap<(i64, i64), Vec<usize>> = Default::default();
    for (i, p) in open.iter().enumerate() {
        grid.entry(key(p[0])).or_default().push(i);
        grid.entry(key(p[p.len() - 1])).or_default().push(i);
    }
    let find = |grid: &std::collections::HashMap<(i64, i64), Vec<usize>>,
                open: &[Vec<Point>],
                alive: &[bool],
                at: Point,
                skip: usize|
     -> Option<(usize, bool)> {
        let (kx, ky) = key(at);
        for dx in -1..=1 {
            for dy in -1..=1 {
                for &j in grid.get(&(kx + dx, ky + dy)).into_iter().flatten() {
                    if j == skip || !alive[j] {
                        continue;
                    }
                    let q = &open[j];
                    if dist(q[0], at) <= tol {
                        return Some((j, false));
                    }
                    if dist(q[q.len() - 1], at) <= tol {
                        return Some((j, true));
                    }
                }
            }
        }
        None
    };

    for i in 0..open.len() {
        if !alive[i] {
            continue;
        }
        alive[i] = false;
        let mut path = std::mem::take(&mut open[i]);
        // grow forwards, then backwards
        for _ in 0..2 {
            while !closed(&path, tol) {
                let Some((j, reversed)) = find(&grid, &open, &alive, path[path.len() - 1], i)
                else {
                    break;
                };
                alive[j] = false;
                let mut next = std::mem::take(&mut open[j]);
                if reversed {
                    next.reverse();
                }
                path.extend(next.into_iter().skip(1));
            }
            path.reverse();
        }
        if closed(&path, tol) {
            let first = path[0];
            *path.last_mut().unwrap() = first;
        }
        done.push(path);
    }
    done
}

/// Ramer-Douglas-Peucker in mm. Closed paths stay closed.
pub fn simplify(pts: &[Point], eps: f64) -> Vec<Point> {
    if eps <= 0.0 || pts.len() < 3 {
        return pts.to_vec();
    }
    if closed(pts, 1e-9) && pts.len() > 3 {
        // split a closed path at its farthest point so both halves have distinct ends
        let far = (1..pts.len() - 1)
            .max_by(|&a, &b| dist(pts[0], pts[a]).total_cmp(&dist(pts[0], pts[b])))
            .unwrap();
        let mut a = simplify(&pts[..=far], eps);
        let b = simplify(&pts[far..], eps);
        a.extend_from_slice(&b[1..]);
        return a;
    }
    let mut keep = vec![false; pts.len()];
    keep[0] = true;
    keep[pts.len() - 1] = true;
    let mut stack = vec![(0, pts.len() - 1)];
    while let Some((a, b)) = stack.pop() {
        let (pa, pb) = (pts[a], pts[b]);
        let (dx, dy) = (pb.0 - pa.0, pb.1 - pa.1);
        let norm = dx.hypot(dy);
        let (mut best, mut idx) = (-1.0, 0);
        for (i, &p) in pts.iter().enumerate().take(b).skip(a + 1) {
            let d = if norm > 0.0 {
                (dy * (p.0 - pa.0) - dx * (p.1 - pa.1)).abs() / norm
            } else {
                dist(p, pa)
            };
            if d > best {
                best = d;
                idx = i;
            }
        }
        if best > eps {
            keep[idx] = true;
            stack.push((a, idx));
            stack.push((idx, b));
        }
    }
    pts.iter()
        .zip(keep)
        .filter(|(_, k)| *k)
        .map(|(p, _)| *p)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dense_circle_gets_far_fewer_points_but_stays_round() {
        let n = 5000;
        let circle: Vec<Point> = (0..=n)
            .map(|i| {
                let a = std::f64::consts::TAU * i as f64 / n as f64;
                (50.0 + 40.0 * a.cos(), 50.0 + 40.0 * a.sin())
            })
            .collect();
        let (out, st) = optimize(&[circle], &Options::default());
        assert!(st.points_after < 400, "{} points", st.points_after);
        assert!(crate::job::is_closed(&out[0]));
        for w in out[0].windows(2) {
            let mid = ((w[0].0 + w[1].0) / 2.0, (w[0].1 + w[1].1) / 2.0);
            assert!((dist(mid, (50.0, 50.0)) - 40.0).abs() < 0.06);
        }
    }

    #[test]
    fn segments_that_meet_are_joined() {
        let a = vec![(0.0, 0.0), (10.0, 0.0)];
        let b = vec![(10.0, 10.0), (10.0, 0.0)]; // reversed
        let c = vec![(10.0, 10.0), (0.0, 10.0), (0.0, 0.0)];
        let (out, st) = optimize(&[a, b, c], &Options::default());
        assert_eq!(out.len(), 1);
        assert_eq!(st.joined, 2);
        assert!(crate::job::is_closed(&out[0]));
    }

    #[test]
    fn dust_and_duplicates_are_removed() {
        let sq = vec![
            (0.0, 0.0),
            (10.0, 0.0),
            (10.0, 10.0),
            (0.0, 10.0),
            (0.0, 0.0),
        ];
        let mut rev = sq.clone();
        rev.reverse();
        let speck = vec![(20.0, 20.0), (20.1, 20.0), (20.1, 20.1), (20.0, 20.0)];
        let (out, st) = optimize(&[sq, rev, speck], &Options::default());
        assert_eq!(out.len(), 1);
        assert_eq!(st.removed_small, 1);
        assert_eq!(st.removed_duplicates, 1);
    }
}
