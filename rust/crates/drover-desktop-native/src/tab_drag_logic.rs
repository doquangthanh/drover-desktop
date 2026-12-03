//! Pure geometry of a tab drag (no window): where a dropped tab lands, which drops do nothing, what to draw.
//! `tab_drag.rs` feeds it the painted bounds and runs the RPC.

use serde_json::{Value, json};

/// Pointer must move this far (px) from the press before a chip press becomes a drag.
pub const START_DISTANCE: f32 = 4.;
/// Right / bottom share of a group's body that splits instead of moving into the group.
pub const EDGE: f32 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self { Rect { x, y, w, h } }
    pub fn contains(&self, p: (f32, f32)) -> bool { p.0 >= self.x && p.0 < self.x + self.w && p.1 >= self.y && p.1 < self.y + self.h }
    fn right(&self) -> f32 { self.x + self.w }
    fn bottom(&self) -> f32 { self.y + self.h }
}

/// A group as painted: its whole box, its tab bar and its chips in order.
pub struct GroupGeom { pub id: String, pub body: Rect, pub bar: Rect, pub chips: Vec<(String, Rect)> }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Side { Right, Down }

#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    /// Between the tabs of a group's bar; `index` counts the group's tabs without the dragged one.
    Bar { group: String, index: usize },
    /// A right / bottom edge of a group: a new group after it.
    Edge { group: String, side: Side },
    /// The rest of a group's body: into the group, at the end.
    Center { group: String },
}

pub fn moved_enough(start: (f32, f32), pos: (f32, f32)) -> bool {
    (pos.0 - start.0).hypot(pos.1 - start.1) > START_DISTANCE
}

/// The tabs of a bar other than the dragged one.
fn others<'a>(g: &'a GroupGeom, item: &str) -> Vec<&'a (String, Rect)> { g.chips.iter().filter(|(id, _)| id != item).collect() }

pub fn drop_target(pos: (f32, f32), groups: &[GroupGeom], item: &str) -> Option<Target> {
    let g = groups.iter().find(|g| g.body.contains(pos))?;
    if g.bar.contains(pos) {
        let index = others(g, item).iter().filter(|(_, r)| r.x + r.w / 2. < pos.0).count();
        return Some(Target::Bar { group: g.id.clone(), index });
    }
    let (fx, fy) = ((pos.0 - g.body.x) / g.body.w, (pos.1 - g.bar.bottom()) / (g.body.bottom() - g.bar.bottom()).max(1.));
    let (dx, dy) = (fx - (1. - EDGE), fy - (1. - EDGE)); // how far into each edge strip (negative = outside)
    let side = match (dx >= 0., dy >= 0.) {
        (true, true) => Some(if dx >= dy { Side::Right } else { Side::Down }),
        (true, false) => Some(Side::Right),
        (false, true) => Some(Side::Down),
        _ => None,
    };
    Some(match side {
        Some(side) => Target::Edge { group: g.id.clone(), side },
        None => Target::Center { group: g.id.clone() },
    })
}

/// True when dropping would change nothing. `from_index` / `from_len`: the tab's place in its own group.
pub fn is_noop(t: &Target, from_group: &str, from_index: usize, from_len: usize) -> bool {
    match t {
        Target::Bar { group, index } => group == from_group && *index == from_index,
        Target::Center { group } => group == from_group,
        Target::Edge { group, .. } => group == from_group && from_len == 1, // a lone tab cannot split from itself
    }
}

/// The daemon call for a drop.
pub fn rpc_for(t: &Target, space: &str, item: &str) -> (&'static str, Value) {
    match t {
        Target::Bar { group, index } => ("layout.move", json!({"space": space, "item": item, "group": group, "index": index})),
        Target::Center { group } => ("layout.move", json!({"space": space, "item": item, "group": group, "index": usize::MAX >> 1})),
        Target::Edge { group, side } => ("layout.split", json!({"space": space, "item": item, "group": group, "direction": if *side == Side::Right { "right" } else { "down" }})),
    }
}

/// What to tint while hovering a target: half the group for an edge, the body under the bar for the centre,
/// a 2 px line between chips for the bar.
pub fn preview_rect(t: &Target, groups: &[GroupGeom], item: &str) -> Option<Rect> {
    let g = groups.iter().find(|g| match t { Target::Bar { group, .. } | Target::Edge { group, .. } | Target::Center { group } => *group == g.id })?;
    let under = Rect::new(g.body.x, g.bar.bottom(), g.body.w, g.body.bottom() - g.bar.bottom());
    Some(match t {
        Target::Center { .. } => under,
        Target::Edge { side: Side::Right, .. } => Rect::new(g.body.x + g.body.w / 2., g.body.y, g.body.w / 2., g.body.h),
        Target::Edge { side: Side::Down, .. } => Rect::new(g.body.x, under.y + under.h / 2., g.body.w, under.h / 2.),
        Target::Bar { index, .. } => {
            let o = others(g, item);
            let x = match (o.get(*index), o.last()) {
                (Some((_, r)), _) => r.x - 2.,
                (None, Some((_, r))) => r.right() + 1.,
                _ => g.bar.x + 4.,
            };
            Rect::new(x, g.bar.y + 4., 2., g.bar.h - 8.)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chip(id: &str, x: f32) -> (String, Rect) { (id.into(), Rect::new(x, 4., 80., 28.)) }
    /// A 400x300 group at (ox, 0): bar 36 high with chips a (x+6) and b (x+90), body below.
    fn group(id: &str, ox: f32, chips: &[(&str, f32)]) -> GroupGeom {
        GroupGeom { id: id.into(), body: Rect::new(ox, 0., 400., 300.), bar: Rect::new(ox, 0., 400., 36.),
                    chips: chips.iter().map(|(i, x)| chip(i, ox + x)).collect() }
    }
    fn two() -> Vec<GroupGeom> { vec![group("g1", 0., &[("a", 6.), ("b", 90.)]), group("g2", 400., &[("c", 6.)])] }

    #[test]
    fn tab_drag_start_needs_more_than_four_pixels() {
        assert!(!moved_enough((10., 10.), (12., 12.)));
        assert!(moved_enough((10., 10.), (10., 15.)));
    }

    #[test]
    fn tab_drag_zones_edges_and_centre() {
        let g = two();
        assert_eq!(drop_target((100., 150.), &g, "c"), Some(Target::Center { group: "g1".into() }));
        assert_eq!(drop_target((380., 150.), &g, "c"), Some(Target::Edge { group: "g1".into(), side: Side::Right }));
        assert_eq!(drop_target((200., 290.), &g, "c"), Some(Target::Edge { group: "g1".into(), side: Side::Down }));
        // the corner takes the edge the pointer is deeper in
        assert_eq!(drop_target((399., 250.), &g, "c"), Some(Target::Edge { group: "g1".into(), side: Side::Right }));
        assert_eq!(drop_target((300., 299.), &g, "c"), Some(Target::Edge { group: "g1".into(), side: Side::Down }));
        assert_eq!(drop_target((500., 150.), &g, "a"), Some(Target::Center { group: "g2".into() }));
    }

    #[test]
    fn tab_drag_outside_every_group_is_none() {
        assert_eq!(drop_target((900., 10.), &two(), "a"), None);
        assert_eq!(drop_target((10., 400.), &two(), "a"), None);
    }

    #[test]
    fn tab_drag_bar_index_skips_the_dragged_tab() {
        let g = two();
        let at = |x| drop_target((x, 10.), &g, "a");
        assert_eq!(at(2.), Some(Target::Bar { group: "g1".into(), index: 0 }));
        assert_eq!(at(300.), Some(Target::Bar { group: "g1".into(), index: 1 })); // only b is left of it
        assert_eq!(drop_target((300., 10.), &g, "c"), Some(Target::Bar { group: "g1".into(), index: 2 }));
        assert_eq!(drop_target((600., 10.), &g, "c"), Some(Target::Bar { group: "g2".into(), index: 0 })); // alone in its bar
    }

    #[test]
    fn tab_drag_nested_groups_pick_the_one_under_the_pointer() {
        // g1 left, g2 top right, g3 bottom right
        let mut g = vec![group("g1", 0., &[("a", 6.)])];
        g.push(GroupGeom { id: "g2".into(), body: Rect::new(400., 0., 400., 150.), bar: Rect::new(400., 0., 400., 36.), chips: vec![chip("b", 406.)] });
        g.push(GroupGeom { id: "g3".into(), body: Rect::new(400., 150., 400., 150.), bar: Rect::new(400., 150., 400., 36.), chips: vec![] });
        assert_eq!(drop_target((600., 100.), &g, "a"), Some(Target::Center { group: "g2".into() }));
        assert_eq!(drop_target((600., 170.), &g, "a"), Some(Target::Bar { group: "g3".into(), index: 0 }));
        assert_eq!(drop_target((600., 290.), &g, "a"), Some(Target::Edge { group: "g3".into(), side: Side::Down }));
    }

    #[test]
    fn tab_drag_noop_cases() {
        let (own, other) = ("g1", "g2");
        assert!(is_noop(&Target::Center { group: own.into() }, own, 0, 1));
        assert!(is_noop(&Target::Bar { group: own.into(), index: 1 }, own, 1, 3)); // dropped where it was
        assert!(!is_noop(&Target::Bar { group: own.into(), index: 2 }, own, 1, 3));
        assert!(!is_noop(&Target::Bar { group: other.into(), index: 1 }, own, 1, 3));
        assert!(is_noop(&Target::Edge { group: own.into(), side: Side::Right }, own, 0, 1)); // lone tab
        assert!(!is_noop(&Target::Edge { group: own.into(), side: Side::Right }, own, 0, 2));
        assert!(!is_noop(&Target::Edge { group: other.into(), side: Side::Down }, own, 0, 1));
    }

    #[test]
    fn tab_drag_rpc_params() {
        let (m, p) = rpc_for(&Target::Bar { group: "g2".into(), index: 1 }, "s1", "t1");
        assert_eq!((m, p["index"].as_u64(), p["group"].as_str()), ("layout.move", Some(1), Some("g2")));
        let (m, p) = rpc_for(&Target::Edge { group: "g2".into(), side: Side::Down }, "s1", "t1");
        assert_eq!((m, p["direction"].as_str()), ("layout.split", Some("down")));
        let (m, p) = rpc_for(&Target::Center { group: "g2".into() }, "s1", "t1");
        assert!(m == "layout.move" && p["index"].as_u64().unwrap() > 1000); // clamped by the daemon to the end
    }

    #[test]
    fn tab_drag_preview_rects() {
        let g = two();
        let r = |t| preview_rect(&t, &g, "a").unwrap();
        assert_eq!(r(Target::Edge { group: "g1".into(), side: Side::Right }), Rect::new(200., 0., 200., 300.));
        assert_eq!(r(Target::Center { group: "g1".into() }), Rect::new(0., 36., 400., 264.));
        assert_eq!(r(Target::Edge { group: "g1".into(), side: Side::Down }), Rect::new(0., 168., 400., 132.));
        // between "a" (dragged, skipped) and the end: after b
        assert_eq!(r(Target::Bar { group: "g1".into(), index: 1 }).x, 90. + 80. + 1.);
        assert_eq!(r(Target::Bar { group: "g1".into(), index: 0 }).x, 88.);
        assert_eq!(preview_rect(&Target::Center { group: "nope".into() }, &g, "a"), None);
    }
}
