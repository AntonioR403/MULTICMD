//! How the terminals of one workspace share the space: a tree of splits whose dividers
//! the user can drag.

use eframe::egui::{self, Color32, CursorIcon, Id, Pos2, Rect, Sense, Stroke, Vec2};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Layout {
    Columns,
    Rows,
    Grid,
    /// the user dragged a divider or split a terminal by hand
    Custom,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Dir {
    Left,
    Right,
    Up,
    Down,
}

pub enum Node {
    Leaf(u32),
    Split { vert: bool, ratio: f32, a: Box<Node>, b: Box<Node> },
}

impl Node {
    /// Equal-sized items one after another (side by side when `vert`, stacked otherwise).
    pub fn chain(vert: bool, items: Vec<Node>) -> Node {
        let mut it = items.into_iter().rev();
        let mut acc = it.next().expect("at least one item");
        let mut count = 1.0f32;
        for item in it {
            count += 1.0;
            acc = Node::Split { vert, ratio: 1.0 / count, a: Box::new(item), b: Box::new(acc) };
        }
        acc
    }

    pub fn build(kind: Layout, ids: &[u32]) -> Node {
        let leaves = |s: &[u32]| s.iter().map(|i| Node::Leaf(*i)).collect::<Vec<_>>();
        match kind {
            Layout::Columns | Layout::Custom => Node::chain(true, leaves(ids)),
            Layout::Rows => Node::chain(false, leaves(ids)),
            Layout::Grid => {
                let cols = (ids.len() as f32).sqrt().ceil() as usize;
                let rows: Vec<Node> = ids.chunks(cols.max(1)).map(|c| Node::chain(true, leaves(c))).collect();
                Node::chain(false, rows)
            }
        }
    }

    /// Splits the terminal `target` in two, putting `new` next to it.
    pub fn split_leaf(&mut self, target: u32, new: u32, vert: bool) -> bool {
        match self {
            Node::Leaf(id) => {
                if *id == target {
                    let t = *id;
                    *self = Node::Split { vert, ratio: 0.5, a: Box::new(Node::Leaf(t)), b: Box::new(Node::Leaf(new)) };
                    true
                } else {
                    false
                }
            }
            Node::Split { a, b, .. } => a.split_leaf(target, new, vert) || b.split_leaf(target, new, vert),
        }
    }

    pub fn remove(self, id: u32) -> Option<Node> {
        match self {
            Node::Leaf(x) => {
                if x == id {
                    None
                } else {
                    Some(Node::Leaf(x))
                }
            }
            Node::Split { vert, ratio, a, b } => match (a.remove(id), b.remove(id)) {
                (Some(a), Some(b)) => Some(Node::Split { vert, ratio, a: Box::new(a), b: Box::new(b) }),
                (Some(x), None) | (None, Some(x)) => Some(x),
                (None, None) => None,
            },
        }
    }

    /// Works out every terminal's rectangle and lets the user drag the dividers.
    /// Returns true when a divider was moved.
    pub fn place(&mut self, ui: &egui::Ui, r: Rect, accent: Color32, out: &mut Vec<(u32, Rect)>, counter: &mut u32) -> bool {
        match self {
            Node::Leaf(id) => {
                out.push((*id, r));
                false
            }
            Node::Split { vert, ratio, a, b } => {
                *counter += 1;
                let id = Id::new(("divider", *counter));
                let total = if *vert { r.width() } else { r.height() };
                let cut = total * *ratio;
                let (ra, rb, handle) = if *vert {
                    let x = r.min.x + cut;
                    (
                        Rect::from_min_max(r.min, Pos2::new(x, r.max.y)),
                        Rect::from_min_max(Pos2::new(x, r.min.y), r.max),
                        Rect::from_center_size(Pos2::new(x, r.center().y), Vec2::new(12.0, r.height())),
                    )
                } else {
                    let y = r.min.y + cut;
                    (
                        Rect::from_min_max(r.min, Pos2::new(r.max.x, y)),
                        Rect::from_min_max(Pos2::new(r.min.x, y), r.max),
                        Rect::from_center_size(Pos2::new(r.center().x, y), Vec2::new(r.width(), 12.0)),
                    )
                };
                let resp = ui.interact(handle, id, Sense::drag());
                let mut changed = false;
                if resp.hovered() || resp.dragged() {
                    ui.ctx().set_cursor_icon(if *vert { CursorIcon::ResizeHorizontal } else { CursorIcon::ResizeVertical });
                    let (c, len) = (handle.center(), if *vert { r.height() * 0.18 } else { r.width() * 0.18 });
                    let d = if *vert { Vec2::new(0.0, len.clamp(16.0, 60.0)) } else { Vec2::new(len.clamp(16.0, 60.0), 0.0) };
                    ui.painter().line_segment([c - d / 2.0, c + d / 2.0], Stroke::new(3.0, accent));
                }
                if resp.dragged() {
                    let delta = if *vert { resp.drag_delta().x } else { resp.drag_delta().y };
                    if total > 1.0 {
                        *ratio = (*ratio + delta / total).clamp(0.1, 0.9);
                        changed = true;
                    }
                }
                let c1 = a.place(ui, ra, accent, out, counter);
                let c2 = b.place(ui, rb, accent, out, counter);
                changed || c1 || c2
            }
        }
    }
}

/// The terminal to move to when going `dir` from `current`, judged by where they sit on screen.
pub fn neighbour(rects: &[(u32, Rect)], current: u32, dir: Dir) -> Option<u32> {
    let cur = rects.iter().find(|(i, _)| *i == current)?.1;
    let c = cur.center();
    let mut best: Option<(f32, u32)> = None;
    for (id, r) in rects {
        if *id == current {
            continue;
        }
        let o = r.center();
        let (along, across) = match dir {
            Dir::Left => (c.x - o.x, (c.y - o.y).abs()),
            Dir::Right => (o.x - c.x, (c.y - o.y).abs()),
            Dir::Up => (c.y - o.y, (c.x - o.x).abs()),
            Dir::Down => (o.y - c.y, (c.x - o.x).abs()),
        };
        if along > 4.0 {
            let score = along + across * 2.0;
            if best.is_none_or(|(s, _)| score < s) {
                best = Some((score, *id));
            }
        }
    }
    best.map(|(_, id)| id)
}

// ------------------------------------------------------------------ drag and drop

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Zone {
    Left,
    Right,
    Top,
    Bottom,
    Center,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Target {
    /// the whole area: the dropped item takes a full side of it
    Root,
    Leaf(u32),
}

#[derive(Clone, Copy, Debug)]
pub struct DropSpot {
    pub target: Target,
    pub zone: Zone,
    /// the part of the screen the dropped item would occupy
    pub preview: Rect,
}

fn side(zone: Zone) -> (bool, bool) {
    // (side by side, goes first)
    match zone {
        Zone::Left => (true, true),
        Zone::Right => (true, false),
        Zone::Top => (false, true),
        Zone::Bottom | Zone::Center => (false, false),
    }
}

/// Where would something dropped at `p` go? Like snapping windows: near the edge of the area it
/// takes that whole side, over a terminal it takes the nearest half (or swaps, in the middle).
pub fn drop_target(rects: &[(u32, Rect)], area: Rect, p: Pos2, exclude: Option<u32>, allow_center: bool) -> Option<DropSpot> {
    if !area.contains(p) {
        return None;
    }
    let band = 36.0;
    let (w, h) = (area.width(), area.height());
    let root = |zone: Zone, preview: Rect| Some(DropSpot { target: Target::Root, zone, preview });
    if p.x - area.min.x < band {
        return root(Zone::Left, Rect::from_min_size(area.min, Vec2::new(w * 0.3, h)));
    }
    if area.max.x - p.x < band {
        return root(Zone::Right, Rect::from_min_size(Pos2::new(area.max.x - w * 0.3, area.min.y), Vec2::new(w * 0.3, h)));
    }
    if p.y - area.min.y < band {
        return root(Zone::Top, Rect::from_min_size(area.min, Vec2::new(w, h * 0.3)));
    }
    if area.max.y - p.y < band {
        return root(Zone::Bottom, Rect::from_min_size(Pos2::new(area.min.x, area.max.y - h * 0.3), Vec2::new(w, h * 0.3)));
    }
    let (id, r) = rects.iter().find(|(_, r)| r.contains(p))?;
    if Some(*id) == exclude {
        return None;
    }
    let (x, y) = ((p.x - r.min.x) / r.width().max(1.0), (p.y - r.min.y) / r.height().max(1.0));
    let (dl, dr, dt, db) = (x, 1.0 - x, y, 1.0 - y);
    let m = dl.min(dr).min(dt).min(db);
    // moving a terminal over another one can swap them; a page dropped anywhere takes the nearest side
    let zone = if allow_center && m > 0.3 {
        Zone::Center
    } else if m == dl {
        Zone::Left
    } else if m == dr {
        Zone::Right
    } else if m == dt {
        Zone::Top
    } else {
        Zone::Bottom
    };
    let preview = match zone {
        Zone::Left => Rect::from_min_max(r.min, Pos2::new(r.center().x, r.max.y)),
        Zone::Right => Rect::from_min_max(Pos2::new(r.center().x, r.min.y), r.max),
        Zone::Top => Rect::from_min_max(r.min, Pos2::new(r.max.x, r.center().y)),
        Zone::Bottom => Rect::from_min_max(Pos2::new(r.min.x, r.center().y), r.max),
        Zone::Center => *r,
    };
    Some(DropSpot { target: Target::Leaf(*id), zone, preview })
}

impl Node {
    fn split_leaf_at(&mut self, target: u32, new: u32, vert: bool, before: bool) -> bool {
        match self {
            Node::Leaf(id) => {
                if *id != target {
                    return false;
                }
                let t = *id;
                let (a, b) = if before { (new, t) } else { (t, new) };
                *self = Node::Split { vert, ratio: 0.5, a: Box::new(Node::Leaf(a)), b: Box::new(Node::Leaf(b)) };
                true
            }
            Node::Split { a, b, .. } => a.split_leaf_at(target, new, vert, before) || b.split_leaf_at(target, new, vert, before),
        }
    }

    fn swap_leaves(&mut self, x: u32, y: u32) {
        match self {
            Node::Leaf(id) => {
                if *id == x {
                    *id = y;
                } else if *id == y {
                    *id = x;
                }
            }
            Node::Split { a, b, .. } => {
                a.swap_leaves(x, y);
                b.swap_leaves(x, y);
            }
        }
    }

    pub fn contains(&self, id: u32) -> bool {
        match self {
            Node::Leaf(i) => *i == id,
            Node::Split { a, b, .. } => a.contains(id) || b.contains(id),
        }
    }
}

/// Puts `moved` where it was dropped. If it already was in the tree it is moved, not copied.
pub fn apply_drop(tree: Node, moved: u32, d: &DropSpot) -> Node {
    let (vert, before) = side(d.zone);
    let mut tree = tree;
    if d.zone == Zone::Center {
        if let Target::Leaf(t) = d.target {
            tree.swap_leaves(moved, t);
        }
        return tree;
    }
    let base = if tree.contains(moved) { tree.remove(moved) } else { Some(tree) };
    let Some(mut base) = base else { return Node::Leaf(moved) };
    match d.target {
        Target::Root => {
            if before {
                Node::Split { vert, ratio: 0.3, a: Box::new(Node::Leaf(moved)), b: Box::new(base) }
            } else {
                Node::Split { vert, ratio: 0.7, a: Box::new(base), b: Box::new(Node::Leaf(moved)) }
            }
        }
        Target::Leaf(t) => {
            if base.split_leaf_at(t, moved, vert, before) {
                base
            } else {
                Node::Split { vert: true, ratio: 0.7, a: Box::new(base), b: Box::new(Node::Leaf(moved)) }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn order(tree: &mut Node) -> Vec<u32> {
        let ctx = egui::Context::default();
        let mut found = vec![];
        let mut full = ctx.run_ui(Default::default(), |ui| {
            let mut out = vec![];
            let mut c = 0;
            tree.place(ui, Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 600.0)), Color32::WHITE, &mut out, &mut c);
            found = out;
        });
        full.textures_delta.clear();
        found.sort_by(|a, b| a.1.min.x.partial_cmp(&b.1.min.x).unwrap().then(a.1.min.y.partial_cmp(&b.1.min.y).unwrap()));
        found.into_iter().map(|(i, _)| i).collect()
    }

    #[test]
    fn dropping_moves_a_terminal_next_to_another() {
        let mut t = Node::build(Layout::Columns, &[1, 2, 3]);
        let d = DropSpot { target: Target::Leaf(3), zone: Zone::Right, preview: Rect::ZERO };
        let mut t2 = apply_drop(std::mem::replace(&mut t, Node::Leaf(0)), 1, &d);
        assert_eq!(order(&mut t2), vec![2, 3, 1]);
        // onto the left of the first one: 1 goes first again
        let d = DropSpot { target: Target::Leaf(2), zone: Zone::Left, preview: Rect::ZERO };
        let mut t3 = apply_drop(t2, 1, &d);
        assert_eq!(order(&mut t3), vec![1, 2, 3]);
    }

    #[test]
    fn one_left_two_right() {
        // three terminals: put the first alone on the left and stack the other two on the right
        let t = Node::build(Layout::Columns, &[1, 2, 3]);
        let d = DropSpot { target: Target::Leaf(3), zone: Zone::Top, preview: Rect::ZERO };
        let mut t = apply_drop(t, 2, &d);
        let mut out = vec![];
        let ctx = egui::Context::default();
        let mut full = ctx.run_ui(Default::default(), |ui| {
            let mut c = 0;
            t.place(ui, Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 600.0)), Color32::WHITE, &mut out, &mut c);
        });
        full.textures_delta.clear();
        let r = |id: u32| out.iter().find(|(i, _)| *i == id).unwrap().1;
        assert!(r(1).max.x <= r(2).min.x + 1.0, "1 should be left of 2");
        assert!(r(1).max.x <= r(3).min.x + 1.0, "1 should be left of 3");
        assert!(r(2).max.y <= r(3).min.y + 1.0, "2 should be above 3");
        assert!((r(2).min.x - r(3).min.x).abs() < 1.0, "2 and 3 share the right column");
    }

    #[test]
    fn swapping_and_edges() {
        let t = Node::build(Layout::Columns, &[1, 2]);
        let d = DropSpot { target: Target::Leaf(2), zone: Zone::Center, preview: Rect::ZERO };
        let mut t = apply_drop(t, 1, &d);
        assert_eq!(order(&mut t), vec![2, 1]);
        // a new item (not in the tree yet) dropped on the right edge of the whole area
        let d = DropSpot { target: Target::Root, zone: Zone::Right, preview: Rect::ZERO };
        let mut t = apply_drop(t, 9, &d);
        assert_eq!(order(&mut t), vec![2, 1, 9]);
    }

    #[test]
    fn drop_zones_follow_the_pointer() {
        let area = Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 600.0));
        let rects = vec![(1, Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::new(500.0, 600.0))), (2, Rect::from_min_size(Pos2::new(500.0, 0.0), Vec2::new(500.0, 600.0)))];
        let z = |x: f32, y: f32| drop_target(&rects, area, Pos2::new(x, y), Some(1), true).map(|d| (d.target, d.zone));
        assert_eq!(z(10.0, 300.0), Some((Target::Root, Zone::Left)));
        assert_eq!(z(990.0, 300.0), Some((Target::Root, Zone::Right)));
        assert_eq!(z(750.0, 300.0), Some((Target::Leaf(2), Zone::Center)));
        assert_eq!(z(560.0, 300.0), Some((Target::Leaf(2), Zone::Left)));
        assert_eq!(z(750.0, 120.0), Some((Target::Leaf(2), Zone::Top)));
        assert_eq!(z(250.0, 300.0), None); // over itself
        assert_eq!(z(1500.0, 300.0), None);
    }

    use super::*;

    #[test]
    fn grid_has_every_terminal_once() {
        for n in 1..=6u32 {
            let ids: Vec<u32> = (1..=n).collect();
            let mut tree = Node::build(Layout::Grid, &ids);
            let ctx = egui::Context::default();
            let mut found = vec![];
            let mut full = ctx.run_ui(Default::default(), |ui| {
                let mut out = vec![];
                let mut c = 0;
                tree.place(ui, Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 600.0)), Color32::WHITE, &mut out, &mut c);
                found = out;
            });
            full.textures_delta.clear();
            let mut got: Vec<u32> = found.iter().map(|(i, _)| *i).collect();
            got.sort();
            assert_eq!(got, ids, "n={n}");
            // rectangles do not overlap
            for (i, (_, a)) in found.iter().enumerate() {
                for (_, b) in found.iter().skip(i + 1) {
                    assert!(a.intersect(*b).area() < 1.0, "overlap with n={n}");
                }
            }
        }
    }

    #[test]
    fn split_and_remove() {
        let mut t = Node::build(Layout::Columns, &[1, 2]);
        assert!(t.split_leaf(2, 3, false));
        let t = t.remove(1).unwrap();
        assert!(matches!(t, Node::Split { vert: false, .. }));
        let t = t.remove(2).unwrap();
        assert!(matches!(t, Node::Leaf(3)));
        assert!(t.remove(3).is_none());
    }

    #[test]
    fn moving_up_and_down_in_a_grid() {
        let r = |x: f32, y: f32| Rect::from_min_size(Pos2::new(x, y), Vec2::new(100.0, 100.0));
        let rects = vec![(1, r(0.0, 0.0)), (2, r(100.0, 0.0)), (3, r(0.0, 100.0)), (4, r(100.0, 100.0))];
        assert_eq!(neighbour(&rects, 1, Dir::Down), Some(3));
        assert_eq!(neighbour(&rects, 4, Dir::Up), Some(2));
        assert_eq!(neighbour(&rects, 1, Dir::Right), Some(2));
        assert_eq!(neighbour(&rects, 3, Dir::Left), None);
        assert_eq!(neighbour(&rects, 2, Dir::Up), None);
    }
}
