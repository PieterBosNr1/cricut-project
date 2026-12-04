//! Turning shapes into a Freecut job: placing, ordering, overcut, steps and commands.
//!
//! Coordinates on the mat ("mat mm") are as the mat lies in front of you:
//!   u = across the mat (0..152.4 mm), to the right
//!   v = along the mat (0..304.8 mm), down, the direction the mat rolls
//! The blade head parks at the top right of the mat: that is machine (0, 0).
//! Machine X runs along the mat (the mat is pulled in, so cuts move towards you),
//! machine Y runs across it from right to left. See `mat_to_machine`.

use crate::shapes::Point;

/// Mat mm (u from the left edge, v from the top) to machine mm (X along, Y across from the right).
pub fn mat_to_machine((u, v): Point) -> Point {
    (v, MAT_WIDTH_MM - u)
}

/// Machine steps to mat mm, for drawing machine positions on the mat.
pub fn machine_to_mat((x, y): (i32, i32)) -> Point {
    (
        MAT_WIDTH_MM - y as f64 / STEPS_PER_MM,
        x as f64 / STEPS_PER_MM,
    )
}

pub const STEPS_PER_INCH: f64 = 400.0;
pub const STEPS_PER_MM: f64 = STEPS_PER_INCH / 25.4;
/// Along the mat (machine X), in steps.
pub const MAX_X: i32 = 4800;
/// Across the mat (machine Y), in steps.
pub const MAX_Y: i32 = 2400;
/// Negative machine X at which the mat rolls out.
pub const MAT_EDGE: i32 = 250;

pub const MAT_WIDTH_MM: f64 = MAX_Y as f64 / STEPS_PER_MM;
pub const MAT_LENGTH_MM: f64 = MAX_X as f64 / STEPS_PER_MM;

#[derive(Clone, Debug, PartialEq)]
pub struct CutSettings {
    /// Lower = faster. 100 is safe, below 60 the motors skip steps.
    pub speed: i32,
    /// 0 = maximum pressure, 1023 = minimum.
    pub pressure: i32,
    pub passes: u32,
    /// mm cut past the start point of closed shapes.
    pub overcut_mm: f64,
    /// Drop points that deviate less than this many mm from the line.
    pub simplify_mm: f64,
}

impl Default for CutSettings {
    fn default() -> Self {
        Self {
            speed: 100,
            pressure: 400,
            passes: 1,
            overcut_mm: 1.0,
            simplify_mm: 0.05,
        }
    }
}

/// A path in machine steps (X along the mat, Y across it).
pub type StepPath = Vec<(i32, i32)>;

#[derive(Clone, Debug, Default)]
pub struct Job {
    pub paths: Vec<StepPath>,
    pub commands: Vec<String>,
    pub estimated_seconds: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum JobError {
    Empty,
    OutsideMat { u0: f64, v0: f64, u1: f64, v1: f64 },
}

impl std::fmt::Display for JobError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            JobError::Empty => write!(f, "Nothing to cut yet."),
            JobError::OutsideMat { u0, v0, u1, v1 } => write!(
                f,
                "The design falls outside the mat (width {u0:.1}..{u1:.1} mm, length {v0:.1}..{v1:.1} mm). \
                 The cutting area is {MAT_WIDTH_MM:.0} x {MAT_LENGTH_MM:.0} mm."
            ),
        }
    }
}

fn dist(a: Point, b: Point) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

pub fn is_closed(p: &[Point]) -> bool {
    p.len() > 2 && dist(p[0], p[p.len() - 1]) < 0.05
}

pub fn bbox(polys: &[Vec<Point>]) -> Option<(f64, f64, f64, f64)> {
    let mut it = polys.iter().flatten();
    let first = it.next()?;
    Some(it.fold(
        (first.0, first.1, first.0, first.1),
        |(x0, y0, x1, y1), &(x, y)| (x0.min(x), y0.min(y), x1.max(x), y1.max(y)),
    ))
}

/// Innermost shapes first (holes before outer outlines), nearest neighbour within each level.
pub fn order_paths(polys: Vec<Vec<Point>>) -> Vec<Vec<Point>> {
    let boxes: Vec<_> = polys
        .iter()
        .map(|p| bbox(std::slice::from_ref(p)).unwrap())
        .collect();
    let inside = |a: usize, b: usize| {
        a != b
            && boxes[a].0 >= boxes[b].0
            && boxes[a].1 >= boxes[b].1
            && boxes[a].2 <= boxes[b].2
            && boxes[a].3 <= boxes[b].3
    };
    let depth: Vec<usize> = (0..polys.len())
        .map(|i| {
            (0..polys.len())
                .filter(|&j| is_closed(&polys[j]) && inside(i, j))
                .count()
        })
        .collect();

    let mut levels: Vec<usize> = depth.clone();
    levels.sort_unstable();
    levels.dedup();

    let mut result = Vec::with_capacity(polys.len());
    let mut pos: Point = (0.0, 0.0);
    for &d in levels.iter().rev() {
        let mut todo: Vec<Vec<Point>> = polys
            .iter()
            .zip(&depth)
            .filter(|&(_, &pd)| pd == d)
            .map(|(p, _)| p.clone())
            .collect();
        while !todo.is_empty() {
            let (mut best_i, mut best_rev, mut best_dist) = (0, false, f64::INFINITY);
            for (i, p) in todo.iter().enumerate() {
                let d0 = dist(pos, p[0]);
                if d0 < best_dist {
                    (best_i, best_rev, best_dist) = (i, false, d0);
                }
                if !is_closed(p) {
                    let d1 = dist(pos, p[p.len() - 1]);
                    if d1 < best_dist {
                        (best_i, best_rev, best_dist) = (i, true, d1);
                    }
                }
            }
            let mut p = todo.swap_remove(best_i);
            if best_rev {
                p.reverse();
            } else if is_closed(&p) {
                // start a closed shape at the point nearest to the blade
                let k = (0..p.len() - 1)
                    .min_by(|&a, &b| dist(pos, p[a]).total_cmp(&dist(pos, p[b])))
                    .unwrap_or(0);
                let mut q: Vec<Point> = p[k..p.len() - 1].to_vec();
                q.extend_from_slice(&p[..=k]);
                p = q;
            }
            pos = p[p.len() - 1];
            result.push(p);
        }
    }
    result
}

/// For closed shapes, cut a little past the start point so the shape comes loose.
pub fn add_overcut(mut p: Vec<Point>, overcut_mm: f64) -> Vec<Point> {
    if overcut_mm <= 0.0 || !is_closed(&p) {
        return p;
    }
    let mut extra = Vec::new();
    let mut left = overcut_mm;
    for w in p.windows(2) {
        let (a, b) = (w[0], w[1]);
        let seg = dist(a, b);
        if seg >= left {
            let t = left / seg;
            extra.push((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
            break;
        }
        extra.push(b);
        left -= seg;
    }
    p.extend(extra);
    p
}

/// Ramer-Douglas-Peucker: drop points that deviate less than `eps` steps from the line.
pub fn simplify(pts: &[(i32, i32)], eps: f64) -> StepPath {
    if eps <= 0.0 || pts.len() < 3 {
        return pts.to_vec();
    }
    let mut keep = vec![false; pts.len()];
    keep[0] = true;
    keep[pts.len() - 1] = true;
    let mut stack = vec![(0, pts.len() - 1)];
    while let Some((a, b)) = stack.pop() {
        let (ax, ay) = (pts[a].0 as f64, pts[a].1 as f64);
        let (bx, by) = (pts[b].0 as f64, pts[b].1 as f64);
        let (dx, dy) = (bx - ax, by - ay);
        let norm = dx.hypot(dy);
        let (mut best, mut idx) = (-1.0, None);
        for (i, &(px, py)) in pts.iter().enumerate().take(b).skip(a + 1) {
            let (px, py) = (px as f64, py as f64);
            let d = if norm > 0.0 {
                (dy * (px - ax) - dx * (py - ay)).abs() / norm
            } else {
                (px - ax).hypot(py - ay)
            };
            if d > best {
                best = d;
                idx = Some(i);
            }
        }
        if let Some(i) = idx
            && best > eps
        {
            keep[i] = true;
            stack.push((a, i));
            stack.push((i, b));
        }
    }
    pts.iter()
        .zip(keep)
        .filter(|(_, k)| *k)
        .map(|(p, _)| *p)
        .collect()
}

/// Build the job from polylines in mat mm (u across, v along).
pub fn build(polys: Vec<Vec<Point>>, s: &CutSettings) -> Result<Job, JobError> {
    let polys: Vec<_> = polys.into_iter().filter(|p| p.len() > 1).collect();
    let (u0, v0, u1, v1) = bbox(&polys).ok_or(JobError::Empty)?;
    let eps = 1e-6;
    if u0 < -eps || v0 < -eps || u1 > MAT_WIDTH_MM + eps || v1 > MAT_LENGTH_MM + eps {
        return Err(JobError::OutsideMat { u0, v0, u1, v1 });
    }

    let machine: Vec<Vec<Point>> = polys
        .into_iter()
        .map(|p| p.into_iter().map(mat_to_machine).collect())
        .collect();

    let mut paths = Vec::new();
    for p in order_paths(machine) {
        let p = add_overcut(p, s.overcut_mm);
        let mut steps: StepPath = Vec::with_capacity(p.len());
        for (x, y) in p {
            let q = (
                ((x * STEPS_PER_MM).round() as i32).clamp(0, MAX_X),
                ((y * STEPS_PER_MM).round() as i32).clamp(0, MAX_Y),
            );
            if steps.last() != Some(&q) {
                steps.push(q);
            }
        }
        let steps = simplify(&steps, s.simplify_mm * STEPS_PER_MM);
        if steps.len() > 1 {
            paths.push(steps);
        }
    }
    if paths.is_empty() {
        return Err(JobError::Empty);
    }

    let commands = commands(&paths, s);
    let estimated_seconds = estimate_seconds(&commands);
    Ok(Job {
        paths,
        commands,
        estimated_seconds,
    })
}

pub fn commands(paths: &[StepPath], s: &CutSettings) -> Vec<String> {
    let mut cmds = vec![
        format!("speed {}", s.speed),
        format!("press {}", s.pressure),
    ];
    for _ in 0..s.passes.max(1) {
        for p in paths {
            cmds.push(format!("move {} {}", p[0].0, p[0].1));
            cmds.extend(p[1..].iter().map(|(x, y)| format!("draw {x} {y}")));
        }
    }
    cmds
}

/// One part of a plan: e.g. one layer, with its own pressure and speed.
#[derive(Clone, Debug)]
pub struct PlanPart {
    pub label: String,
    /// Stop before this part, blade up at the origin, until the user continues (e.g. to change tools).
    pub pause_before: bool,
    pub job: Job,
}

/// Everything that is sent for one cut: the parts in order, then back home or roll out.
#[derive(Clone, Debug, Default)]
pub struct Plan {
    pub parts: Vec<PlanPart>,
    pub unload: bool,
}

impl Plan {
    pub fn end_command(&self) -> String {
        if self.unload {
            format!("move {} 0", -MAT_EDGE)
        } else {
            "move 0 0".into()
        }
    }

    pub fn total_commands(&self) -> usize {
        self.parts
            .iter()
            .map(|p| p.job.commands.len())
            .sum::<usize>()
            + 1
    }

    pub fn total_paths(&self) -> usize {
        self.parts.iter().map(|p| p.job.paths.len()).sum()
    }

    pub fn estimated_seconds(&self) -> f64 {
        self.parts.iter().map(|p| p.job.estimated_seconds).sum()
    }

    /// All commands in order, as a text file would hold them.
    pub fn all_commands(&self) -> Vec<String> {
        let mut out = Vec::with_capacity(self.total_commands() + self.parts.len());
        for p in &self.parts {
            out.push(format!(
                "# {}{}",
                p.label,
                if p.pause_before {
                    " (pause before)"
                } else {
                    ""
                }
            ));
            out.extend(p.job.commands.iter().cloned());
        }
        out.push(self.end_command());
        out
    }
}

/// Parse a `move`/`draw` command into (is_draw, x, y).
pub fn parse_motion(cmd: &str) -> Option<(bool, i32, i32)> {
    let mut it = cmd.split_whitespace();
    let draw = match it.next()? {
        "move" => false,
        "draw" => true,
        _ => return None,
    };
    Some((draw, it.next()?.parse().ok()?, it.next()?.parse().ok()?))
}

pub fn estimate_seconds(cmds: &[String]) -> f64 {
    let (mut pos, mut speed, mut total) = ((0, 0), 100.0, 0.0);
    for c in cmds {
        if let Some(n) = c.strip_prefix("speed ") {
            speed = n.trim().parse().unwrap_or(speed);
        } else if let Some((_, x, y)) = parse_motion(c) {
            let d = (x - pos.0).abs().max((y - pos.1).abs()) as f64;
            total += d / (250_000.0 / speed);
            pos = (x, y);
        }
    }
    total
}

pub fn format_duration(secs: f64) -> String {
    if secs < 90.0 {
        format!("{secs:.0} s")
    } else {
        format!("{:.1} min", secs / 60.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(u: f64, v: f64, size: f64) -> Vec<Point> {
        vec![
            (u, v),
            (u + size, v),
            (u + size, v + size),
            (u, v + size),
            (u, v),
        ]
    }

    #[test]
    fn square_becomes_move_and_draws_in_machine_axes() {
        let s = CutSettings {
            overcut_mm: 0.0,
            ..Default::default()
        };
        // a 1 inch square at the right edge, 1 inch down: next to the blade's start point.
        // 25.4 mm = 400 steps; v along -> machine X, distance from the right edge -> machine Y
        let job = build(vec![square(MAT_WIDTH_MM - 25.4, 25.4, 25.4)], &s).unwrap();
        assert_eq!(job.commands[0], "speed 100");
        assert_eq!(job.commands[1], "press 400");
        assert_eq!(job.commands[2], "move 400 0");
        assert_eq!(
            &job.commands[3..7],
            ["draw 800 0", "draw 800 400", "draw 400 400", "draw 400 0"]
        );
        assert_eq!(job.commands.len(), 7);
    }

    #[test]
    fn inner_shapes_are_cut_first() {
        let s = CutSettings::default();
        let outer = square(10.0, 10.0, 100.0);
        let inner = square(40.0, 40.0, 10.0);
        let job = build(vec![outer, inner], &s).unwrap();
        // the first path is the small one (inner square starts at 40 mm)
        let first = &job.paths[0];
        let max_x = first.iter().map(|p| p.0).max().unwrap();
        assert!(max_x < (60.0 * STEPS_PER_MM) as i32);
    }

    #[test]
    fn overcut_extends_closed_paths() {
        let p = add_overcut(square(0.0, 0.0, 10.0), 1.0);
        assert_eq!(p.len(), 6);
        assert!((p[5].0 - 1.0).abs() < 1e-9 && p[5].1.abs() < 1e-9);
    }

    #[test]
    fn outside_the_mat_is_an_error() {
        let s = CutSettings::default();
        assert!(matches!(
            build(vec![square(150.0, 0.0, 10.0)], &s),
            Err(JobError::OutsideMat { .. })
        ));
        assert_eq!(build(vec![], &s).unwrap_err(), JobError::Empty);
    }

    #[test]
    fn simplify_drops_collinear_points() {
        let pts: Vec<_> = (0..=10).map(|i| (i * 10, 0)).collect();
        assert_eq!(simplify(&pts, 0.5), vec![(0, 0), (100, 0)]);
    }

    #[test]
    fn passes_and_unload() {
        let s = CutSettings {
            passes: 2,
            overcut_mm: 0.0,
            ..Default::default()
        };
        let job = build(vec![square(0.0, 0.0, 10.0)], &s).unwrap();
        assert_eq!(
            job.commands
                .iter()
                .filter(|c| c.starts_with("move"))
                .count(),
            2
        );
        let plan = Plan {
            parts: vec![PlanPart {
                label: "cut".into(),
                pause_before: false,
                job,
            }],
            unload: true,
        };
        let all = plan.all_commands();
        assert_eq!(all.first().unwrap(), "# cut");
        assert_eq!(all.last().unwrap(), "move -250 0");
    }
}
