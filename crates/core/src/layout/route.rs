// SPDX-License-Identifier: AGPL-3.0-or-later
//! Routing of jumps (`break`, `continue`, `goto`) once everything else is
//! drawn.
//!
//! A jump is a line from the point where the jump happens to one of the
//! cells where it may join its target (the exit line of a loop, the back
//! edge, a label...). The search (A*) runs on the cell grid: symbols and
//! labels are walls, a line may cross another straight line at a right
//! angle, and every bend and crossing costs extra, so the shortest clean
//! route wins.

use super::geom::{DOWN, Dir, End, LEFT, Label, Path, Pt, RIGHT, Shape, UP, step};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

#[derive(Debug, Clone)]
pub(crate) struct Route {
    pub from: Pt,
    /// Cells the jump may end on, with the direction it must travel to
    /// enter them.
    pub targets: Vec<(Pt, Dir)>,
}

impl Route {
    pub fn moved(mut self, dx: i32, dy: i32) -> Route {
        self.from = (self.from.0 + dx, self.from.1 + dy);
        for t in &mut self.targets {
            t.0 = (t.0.0 + dx, t.0.1 + dy);
        }
        self
    }
}

const BEND: u32 = 4;
const CROSS: u32 = 25;
/// Extra cost of a cell next to a line that runs the same way, so two
/// parallel lines keep a blank column (or row) between them.
const ALONG: u32 = 3;
/// Extra cost of crossing a guarded line, the chain of cases of a `switch`:
/// a line through the chain reads as one more case.
const GUARD: u32 = 20;
const MARGIN: i32 = 8;

struct Grid {
    x0: i32,
    y0: i32,
    w: i32,
    h: i32,
    wall: Vec<bool>,
    mask: Vec<u8>,
    guard: Vec<bool>,
}

impl Grid {
    fn idx(&self, p: Pt) -> Option<usize> {
        let (x, y) = (p.0 - self.x0, p.1 - self.y0);
        (x >= 0 && y >= 0 && x < self.w && y < self.h)
            .then(|| usize::try_from(y * self.w + x).expect("inside the grid"))
    }

    fn add(&mut self, path: &Path) {
        for (p, m) in path.masks() {
            if let Some(i) = self.idx(p) {
                self.mask[i] |= m;
            }
        }
        if let Some((p, _)) = path.arrow()
            && let Some(i) = self.idx(p)
        {
            self.wall[i] = true;
        }
    }
}

/// Routes every jump and adds its line to `paths`. A jump that finds no
/// route is left out; returns how many were.
pub(crate) fn route_all(
    shapes: &[Shape],
    labels: &[Label],
    paths: &mut Vec<Path>,
    routes: &[Route],
    guards: &[Pt],
) -> usize {
    if routes.is_empty() {
        return 0;
    }
    let mut min = (i32::MAX, i32::MAX);
    let mut max = (i32::MIN, i32::MIN);
    let mut add = |p: Pt| {
        min = (min.0.min(p.0), min.1.min(p.1));
        max = (max.0.max(p.0), max.1.max(p.1));
    };
    for s in shapes {
        add((s.x, s.y));
        add((s.right(), s.bottom()));
    }
    for p in paths.iter() {
        p.points.iter().for_each(|&q| add(q));
    }
    for r in routes {
        add(r.from);
        r.targets.iter().for_each(|t| add(t.0));
    }
    let (x0, y0) = (min.0 - MARGIN, min.1 - 2);
    let (w, h) = (max.0 - x0 + MARGIN + 1, max.1 - y0 + MARGIN);
    let size = usize::try_from(w * h).expect("positive size");
    let mut grid = Grid {
        x0,
        y0,
        w,
        h,
        wall: vec![false; size],
        mask: vec![0; size],
        guard: vec![false; size],
    };
    for &p in guards {
        if let Some(i) = grid.idx(p) {
            grid.guard[i] = true;
        }
    }
    for s in shapes {
        for y in s.y..=s.bottom() {
            for x in s.x - 1..=s.right() + 1 {
                if let Some(i) = grid.idx((x, y)) {
                    grid.wall[i] = true;
                }
            }
        }
    }
    for l in labels {
        for x in l.x - 1..=l.right() + 1 {
            if let Some(i) = grid.idx((x, l.y)) {
                grid.wall[i] = true;
            }
        }
    }
    for p in paths.iter() {
        grid.add(p);
    }
    let mut failed = 0;
    // Jumps already routed, by their targets: a later jump to the same place
    // may join one of their lines instead of reaching the target itself,
    // whose entry the first line may have taken.
    let mut done: Vec<(&[(Pt, Dir)], Path)> = Vec::new();
    for orig in routes {
        let mut r = orig.clone();
        for (_, p) in done.iter().filter(|(t, _)| *t == orig.targets.as_slice()) {
            r.targets.extend(join_targets(p));
        }
        if let Some(p) = search(&grid, &r) {
            grid.add(&p);
            paths.push(p.clone());
            done.push((orig.targets.as_slice(), p));
        } else {
            failed += 1;
        }
    }
    failed
}

/// The cells where another line may join `p` from the side: its straight
/// cells, without the first one (where the jump starts) and the arrowhead.
fn join_targets(p: &Path) -> Vec<(Pt, Dir)> {
    let cells = p.cells();
    let inner = cells.len().saturating_sub(2);
    let masks = p.masks();
    cells
        .iter()
        .take(inner)
        .skip(1)
        .flat_map(|c| match masks.get(c) {
            Some(&m) if m == UP | DOWN => vec![(*c, Dir::Left), (*c, Dir::Right)],
            Some(&m) if m == LEFT | RIGHT => vec![(*c, Dir::Up), (*c, Dir::Down)],
            _ => vec![],
        })
        .collect()
}

fn search(g: &Grid, r: &Route) -> Option<Path> {
    let start = g.idx(r.from)?;
    let states = g.mask.len() * 4;
    let mut cost = vec![u32::MAX; states];
    let mut prev = vec![usize::MAX; states];
    let mut heap = BinaryHeap::new();
    let state = |i: usize, d: Dir| i * 4 + d.index();
    let pt = |i: usize| -> Pt {
        let w = usize::try_from(g.w).expect("positive width");
        (
            g.x0 + i32::try_from(i % w).expect("fits"),
            g.y0 + i32::try_from(i / w).expect("fits"),
        )
    };
    let h = |p: Pt| -> u32 {
        r.targets
            .iter()
            .map(|(t, _)| (t.0 - p.0).unsigned_abs() + (t.1 - p.1).unsigned_abs())
            .min()
            .unwrap_or(0)
    };
    let straight = |m: u8| m == UP | DOWN || m == LEFT | RIGHT;
    // Whether a line moving in direction `d` through `p` runs right next to
    // a line parallel to it.
    let along = |p: Pt, d: Dir| -> bool {
        let (axis, sides) = if d.vertical() {
            (UP | DOWN, [(p.0 - 1, p.1), (p.0 + 1, p.1)])
        } else {
            (LEFT | RIGHT, [(p.0, p.1 - 1), (p.0, p.1 + 1)])
        };
        sides
            .iter()
            .any(|&q| g.idx(q).is_some_and(|i| g.mask[i] & axis == axis))
    };
    // A cell the line may enter while moving in direction `d`, and what
    // crossing a line there costs.
    let enter = |p: Pt, d: Dir| -> Option<(usize, u32)> {
        let i = g.idx(p)?;
        if g.wall[i] {
            return None;
        }
        match g.mask[i] {
            0 => Some((i, 0)),
            m if straight(m) && m & d.bit() == 0 => {
                Some((i, CROSS + if g.guard[i] { GUARD } else { 0 }))
            }
            _ => None,
        }
    };

    for d in Dir::ALL {
        if g.mask[start] & d.bit() != 0 {
            continue;
        }
        if let Some((i, cross)) = enter(step(r.from, d), d) {
            let c = 1 + cross;
            let s = state(i, d);
            cost[s] = c;
            prev[s] = usize::MAX - 1;
            heap.push(Reverse((c + h(pt(i)), c, s)));
        }
    }

    let mut goal: Option<(usize, Pt)> = None;
    while let Some(Reverse((_, c, s))) = heap.pop() {
        if c > cost[s] {
            continue;
        }
        let (i, d) = (s / 4, Dir::ALL[s % 4]);
        let p = pt(i);
        let crossing = g.mask[i] != 0;
        // The arrowhead goes on this cell, so it must be free.
        if !crossing
            && let Some(&(t, _)) = r.targets.iter().find(|(t, td)| {
                // The last move is straight, so the arrowhead is no corner.
                *td == d
                    && step(p, *td) == *t
                    && g.idx(*t)
                        .is_some_and(|ti| !g.wall[ti] && g.mask[ti] & td.opposite().bit() == 0)
            })
        {
            goal = Some((s, t));
            break;
        }
        for nd in Dir::ALL {
            if nd == d.opposite() || (crossing && nd != d) {
                continue;
            }
            let Some((ni, cross)) = enter(step(p, nd), nd) else {
                continue;
            };
            let nc = c
                + 1
                + if nd != d { BEND } else { 0 }
                + cross
                + if along(step(p, nd), nd) { ALONG } else { 0 };
            let ns = state(ni, nd);
            if nc < cost[ns] {
                cost[ns] = nc;
                prev[ns] = s;
                heap.push(Reverse((nc + h(pt(ni)), nc, ns)));
            }
        }
    }

    let (mut s, target) = goal?;
    let mut cells = vec![target];
    loop {
        cells.push(pt(s / 4));
        let p = prev[s];
        if p == usize::MAX - 1 {
            break;
        }
        s = p;
    }
    cells.push(r.from);
    cells.reverse();
    Some(Path::new(cells, End::Join))
}

/// A column where a routed jump runs right next to a parallel line (drawn
/// `||`) and a blank column could go in between: returns `x` such that the
/// new column goes right after column `x`. `paths[routed..]` are the jumps.
/// No symbol or label may straddle the gap, so it opens cleanly.
pub(crate) fn crowded_column(
    shapes: &[Shape],
    labels: &[Label],
    paths: &[Path],
    routed: usize,
) -> Option<i32> {
    let masks: Vec<_> = paths.iter().map(Path::masks).collect();
    let vertical = |m: Option<&u8>| m.is_some_and(|&m| m == UP | DOWN);
    let opens = |x: i32| {
        shapes.iter().all(|s| !(s.x <= x && x < s.right()))
            && labels.iter().all(|l| !(l.x <= x && x < l.right()))
    };
    for (i, mi) in masks.iter().enumerate().skip(routed) {
        for (&p, m) in mi {
            if !vertical(Some(m)) {
                continue;
            }
            for q in [(p.0 - 1, p.1), (p.0 + 1, p.1)] {
                let x = p.0.min(q.0);
                if masks
                    .iter()
                    .enumerate()
                    .any(|(j, mj)| j != i && vertical(mj.get(&q)))
                    && opens(x)
                {
                    return Some(x);
                }
            }
        }
    }
    None
}

/// Opens a blank column right after column `x`: everything to its right
/// moves one column right, and lines across the gap get one cell longer.
pub(crate) fn insert_column(
    x: i32,
    shapes: &mut [Shape],
    labels: &mut [Label],
    paths: &mut [Path],
    routes: &mut [Route],
    guards: &mut [Pt],
) {
    let mv = |p: &mut Pt| {
        if p.0 > x {
            p.0 += 1;
        }
    };
    for s in shapes.iter_mut().filter(|s| s.x > x) {
        s.x += 1;
    }
    for l in labels.iter_mut().filter(|l| l.x > x) {
        l.x += 1;
    }
    for p in paths.iter_mut() {
        p.points.iter_mut().for_each(mv);
    }
    for r in routes.iter_mut() {
        mv(&mut r.from);
        r.targets.iter_mut().for_each(|t| mv(&mut t.0));
    }
    guards.iter_mut().for_each(mv);
}
