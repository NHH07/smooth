//! Where the islands of one screen go.
use crate::state::State;
use crate::ui::Ctx;
use crate::views::bar;
use smooth_compose::painter::Shared;
use smooth_core::config::{Align, Edge, Island};
use smooth_core::layout::{dock_bounds, dock_rest, dock_transform, fit_apps, plates, rows, DockWave, Item, Placed, Plate};
use smooth_core::{rect, Rect};

pub const GAP: f32 = 8.0;
pub const MARGIN: f32 = 8.0;
/// The strip kept free for the bar.
pub const STRIP: f32 = bar::PILL_H + MARGIN * 2.0 - 4.0;

/// The thin line of a hidden bar, and what is between it and the edge.
const LINE: f32 = 3.0;
const LINE_GAP: f32 = 2.0;
const LINE_MIN: f32 = 120.0;
const LINE_MAX: f32 = 480.0;
/// How far the largest icon rises, for each time its size is added to it.
const LIFT: f32 = 5.0;

const COMPACT: f32 = 0.8;
const TIGHT_MARGIN: f32 = 4.;
fn base_scale(st: &State) -> f32 {
    st.cfg.bar.scale_percent as f32 / 100.
}
pub fn bar_scale(st: &State, monitor: isize) -> f32 {
    base_scale(st) * if st.compact.contains(&monitor) { COMPACT } else { 1. }
}
pub fn bar_margin(st: &State, monitor: isize) -> f32 {
    base_scale(st) * if st.compact.contains(&monitor) { TIGHT_MARGIN } else { MARGIN }
}
fn strip(st: &State, compact: bool) -> f32 {
    base_scale(st) * if compact { bar::PILL_H * COMPACT + TIGHT_MARGIN * 2. - 2. } else { STRIP }
}
/// Reserve the final height before Windows maximises a window. Maximising and
/// restoring change the visuals without asking Windows to resize a second time.
pub fn reservation(st: &State) -> f32 {
    strip(st, st.cfg.bar.compact_maximized)
}

/// Places in units of the interface, on a screen of `w`×`h` such units. Fills in `ctx.apps`.
pub fn islands(st: &State, sh: &Shared, ctx: &mut Ctx) -> Vec<(Island, Rect)> {
    arranged(st, sh, ctx).into_iter().map(|(i, _, r)| (i, r)).collect()
}

/// The same, with the section each island stands in. Islands of one section touch, and share one plate of glass.
pub fn arranged(st: &State, sh: &Shared, ctx: &mut Ctx) -> Vec<(Island, Align, Rect)> {
    let k = bar_scale(st, ctx.monitor);
    // Measure content at native resolution. Only the bar changes its size, panels keep theirs.
    let mut full = Ctx { w: ctx.w / k, h: ctx.h / k, ..*ctx };
    let items = row_layout(st, sh, &mut full, bar_margin(st, ctx.monitor) / k, MARGIN / k);
    ctx.apps = full.apps;
    items.into_iter().map(|(i, a, r)| (i, a, rect(r.x * k, r.y * k, r.w * k, r.h * k))).collect()
}

/// The row as if the bar had its natural size. `margin`: what is between the bar and the edge it is at; `side`: what is left free
/// on both sides of it.
fn row_layout(st: &State, sh: &Shared, ctx: &mut Ctx, margin: f32, side: f32) -> Vec<(Island, Align, Rect)> {
    let order = &st.cfg.bar.order;
    let mid = order.iter().position(|i| *i == Island::Pill).unwrap_or(0);
    let mut items: Vec<_> = order.iter().map(|i| Item { kind: *i, w: if *i == Island::Apps { 0.0 } else { bar::size(st, sh, *ctx, *i).0 } }).collect();
    // Keep the user's position in the order even when all favourite apps are closed.
    items.retain(|i| !matches!(i.kind, Island::Tray | Island::Weather) || i.w > 0.0);
    // The apps take what the others leave.
    let n = st.tasks_on(ctx.monitor).len();
    loop {
        let others: f32 = items.iter().filter(|i| i.kind != Island::Apps).map(|i| i.w).sum();
        let sections = [Align::Left, Align::Middle, Align::Right].iter().filter(|k| items.iter().any(|i| st.cfg.bar.align(i.kind) == **k)).count();
        let (least, room) = (10.0 + bar::SLOT, ctx.w - side * 2.0 - others - GAP * sections.saturating_sub(1) as f32 - bar::apps_rule(st, *ctx));
        ctx.apps = fit_apps(n, bar::SLOT, least, room);
        if ctx.apps >= n.min(4) && room >= least {
            break;
        }
        // Too tight: apps matter more than the widgets, and those furthest from the pill go first.
        let far = |i: &Item<Island>| order.iter().position(|o| *o == i.kind).unwrap_or(mid).abs_diff(mid);
        let Some(out) = items.iter().filter(|i| !i.kind.fixed()).max_by_key(|i| far(i)).map(|i| i.kind) else { break };
        items.retain(|i| i.kind != out);
    }
    for i in items.iter_mut().filter(|i| i.kind == Island::Apps) {
        i.w = bar::size(st, sh, *ctx, Island::Apps).0;
    }
    let of = |k: Align| items.iter().filter(|i| st.cfg.bar.align(i.kind) == k).copied().collect::<Vec<_>>();
    let (left, mut middle, mut right) = (of(Align::Left), of(Align::Middle), of(Align::Right));
    // At the end of the row, the button for the desktop goes to the corner, where Windows has its own, if there is a section there.
    if !right.is_empty() {
        right.extend(middle.pop_if(|i| i.kind == Island::ShowDesktop));
    }
    let sections = [(Align::Left, &left), (Align::Middle, &middle), (Align::Right, &right)];
    let placed = rows(&left, &middle, &right, ctx.w, GAP, 0.0, side);
    let section = |i: Island| sections.iter().find(|s| s.1.iter().any(|x| x.kind == i)).map_or(Align::Middle, |s| s.0);
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    let line = if bottom { ctx.h - margin - bar::PILL_H / 2.0 } else { margin + bar::PILL_H / 2.0 };
    let place = |p: Placed<Island>| {
        let rest = if p.kind == Island::Pill { bar::PILL_H } else { bar::H };
        let h = if p.kind == Island::Pill { bar::pill_height(st) } else { bar::H };
        // Notifications grow away from the edge.
        (p.kind, section(p.kind), rect(p.x, if bottom { line + rest / 2.0 - h } else { line - rest / 2.0 }, p.w, h))
    };
    placed.into_iter().map(place).collect()
}

/// How high the bar is at rest.
pub fn bar_height(st: &State, monitor: isize) -> f32 {
    bar::PILL_H * bar_scale(st, monitor)
}
/// The middle of the bar, from the top of the screen.
pub fn bar_line(st: &State, ctx: Ctx) -> f32 {
    let deep = bar_margin(st, ctx.monitor) + bar_height(st, ctx.monitor) / 2.0;
    if st.cfg.bar.edge == Edge::Bottom {
        ctx.h - deep
    } else {
        deep
    }
}

/// The plates of glass under the islands, and where each one lies. All are as high as the pill at rest and sit on the middle of the bar; a
/// notification that makes the pill taller makes its plate taller, away from the edge. `placed`: what `arranged` says. Only islands
/// that `shown` allows count, because a bar that has only its pill out has a plate for the pill alone.
pub fn plate_rects(st: &State, ctx: Ctx, placed: &[(Island, Align, Rect)], shown: impl Fn(Island) -> bool) -> Vec<(Plate<Island>, Rect)> {
    let all = plates(placed.iter().filter(|p| shown(p.0)).map(|(i, a, r)| (*i, *a, r.x, r.w)));
    let line = bar_line(st, ctx);
    let half = bar_height(st, ctx.monitor) / 2.0;
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    all.into_iter()
        .map(|p| {
            let (mut top, mut end) = (line - half, line + half);
            for (_, _, r) in placed.iter().filter(|(i, _, r)| r.w > 0.0 && p.on.iter().any(|o| o.0 == *i)) {
                (top, end) = (top.min(r.y), end.max(r.bottom()));
            }
            // The edge side stays where it is, whatever grows.
            let (top, end) = if bottom { (top, line + half) } else { (line - half, end) };
            let r = rect(p.x, top, p.w, end - top);
            (p, r)
        })
        .collect()
}

/// What stays of the bar while it is hidden: one line in the middle of the edge, as far as the apps reach.
pub fn thin_line(st: &State, ctx: Ctx, apps: f32) -> Rect {
    let w = (apps - bar::PILL_H).clamp(LINE_MIN, LINE_MAX);
    let y = if st.cfg.bar.edge == Edge::Bottom { ctx.h - LINE_GAP - LINE } else { LINE_GAP };
    rect((ctx.w - w) / 2.0, y, w, LINE)
}

/// Where a panel goes sideways: over its section when it belongs to an island, so that a plate of glass and what opens from it
/// are one thing. A plate that reaches the edge of the screen is the one the panel's edge is lined up with; a small one has it in the
/// middle; on a wide one it is over the island itself, within the ends of the plate.
pub fn anchor_x(ctx: Ctx, from: Rect, plate: Option<Rect>, w: f32) -> f32 {
    let x = match plate {
        Some(p) if p.x <= MARGIN + 1.0 => p.x,
        Some(p) if p.right() >= ctx.w - MARGIN - 1.0 => p.right() - w,
        Some(p) if p.w > w => (from.cx() - w / 2.0).clamp(p.x, p.right() - w),
        Some(p) => p.cx() - w / 2.0,
        None => from.cx() - w / 2.0,
    };
    x.clamp(MARGIN, (ctx.w - w - MARGIN).max(MARGIN))
}

/// How the icons of the apps grow around the pointer, in units of their page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wave {
    /// The middle of the first and of the last of them.
    pub min_c: f32,
    pub max_c: f32,
    /// Where the row gets wider: -1 to the left, 1 to the right, 0 to both sides.
    pub side: f32,
    pub dock: DockWave,
}
impl Wave {
    /// The place at rest of what shows at `x`.
    pub fn rest(&self, x: f32) -> f32 {
        dock_rest(self.min_c, self.max_c, x, self.side, self.dock)
    }
    /// How far something that rests at `c` is moved, while the pointer is over the place `at`.
    pub fn shift(&self, c: f32, at: f32) -> f32 {
        let (ew, _) = dock_bounds(self.min_c, self.max_c, at, 1.0, self.dock);
        dock_transform(c, self.min_c, self.max_c, at, 1.0, self.dock).1 + self.side * ew / 2.0
    }
    /// How much wider the row gets at most, to the left and to the right.
    pub fn spread(&self) -> (f32, f32) {
        let (ew, _) = dock_bounds(self.min_c, self.max_c, (self.min_c + self.max_c) / 2.0, 1.0, self.dock);
        (ew * (1.0 - self.side) / 2.0, ew * (1.0 + self.side) / 2.0)
    }
}
/// The wave for icons between `ends`, on the plate number `on` of `plates`, in a bar of size `factor`. The plate stays on the screen
/// and off its neighbours; without room the icons grow over each other a little.
pub fn wave(st: &State, ctx: Ctx, ends: (f32, f32), plates: &[Rect], on: usize, factor: f32) -> Wave {
    let p = plates[on];
    let left = plates.iter().filter(|r| r.w > 0.0 && r.right() <= p.x).map(|r| r.right() + GAP).fold(MARGIN, f32::max);
    let right = plates.iter().filter(|r| r.w > 0.0 && r.x >= p.right()).map(|r| r.x - GAP).fold(ctx.w - MARGIN, f32::min);
    let (left, right) = ((p.x - left).max(0.0) / factor, (right - p.right()).max(0.0) / factor);
    // At the end of the bar it grows inwards.
    let side = match (p.x <= MARGIN + 1.0, p.right() >= ctx.w - MARGIN - 2.0) {
        (true, false) => 1.0,
        (false, true) => -1.0,
        _ => 0.0,
    };
    let room = if side == 0.0 { left.min(right) } else { left.max(right) / 2.0 };
    let (reach, extra) = (st.cfg.bar.magnify_reach(), st.cfg.bar.magnify_factor() - 1.0);
    let lift = if st.cfg.bar.edge == Edge::Bottom { -LIFT } else { LIFT };
    Wave { min_c: ends.0, max_c: ends.1, side, dock: DockWave { reach, extra, push: (0.36 * reach).min(room / extra), lift } }
}
/// How far the icon under the pointer reaches beyond its island, in a bar of natural size.
pub fn magnify_rise(st: &State) -> f32 {
    let b = &st.cfg.bar;
    let extra = if b.magnify { b.magnify_factor() - 1.0 } else { 0.0 };
    ((b.icon_size + LIFT) * extra - (bar::H - b.icon_size) / 2.0).max(0.0)
}

/// Keep the whole row clear, even when a notification makes the pill taller.
pub fn popover(st: &State, ctx: Ctx, from: Rect, plate: Option<Rect>, size: (f32, f32)) -> Rect {
    let gap = if st.cfg.bar.magnify { (magnify_rise(st) * bar_scale(st, ctx.monitor) + 6.0).max(16.0) } else { 10.0 };
    let inset = bar_margin(st, ctx.monitor) + bar::pill_height(st) * bar_scale(st, ctx.monitor) + gap;
    let w = size.0.min((ctx.w - 2.0 * MARGIN).max(1.0));
    let h = size.1.min((ctx.h - inset - MARGIN).max(1.0));
    let x = anchor_x(ctx, from, plate, w);
    let y = if st.cfg.bar.edge == Edge::Bottom { ctx.h - inset - h } else { inset };
    rect(x, y, w, h)
}

/// A panel of size `s` that floats next to `from`, away from the edge.
pub fn above(st: &State, ctx: Ctx, from: Rect, plate: Option<Rect>, s: (f32, f32), gap: f32) -> Rect {
    let x = anchor_x(ctx, from, plate, s.0);
    let inset = bar_margin(st, ctx.monitor) + bar_height(st, ctx.monitor) - 3.0;
    let y = if st.cfg.bar.edge == Edge::Bottom { from.y.min(ctx.h - inset) - gap - s.1 } else { from.bottom().max(inset) + gap };
    rect(x, y.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
/// A menu at a point: beside the pointer, or next to the bar, never off the screen.
pub fn at(st: &State, ctx: Ctx, x: f32, y: f32, s: (f32, f32)) -> Rect {
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    let strip = strip(st, st.compact.contains(&ctx.monitor));
    if if bottom { y > ctx.h - strip } else { y < strip } {
        return above(st, ctx, rect(x, if bottom { ctx.h - strip } else { strip }, 0.0, 0.0), None, s, 4.0);
    }
    let top = if y + s.1 > ctx.h - MARGIN { y - s.1 } else { y };
    rect(x.clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN)), top.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
pub fn middle(ctx: Ctx, s: (f32, f32)) -> Rect {
    rect(((ctx.w - s.0) / 2.0).round(), ((ctx.h - s.1) / 2.0 - 12.0).max(MARGIN).round(), s.0, s.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_compose::Gfx;
    fn screen(w: f32, h: f32) -> (Ctx, State) {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        (Ctx { apps: 0, monitor: 0, w, h }, State::new(Default::default(), look))
    }
    /// Islands at both ends of the screen too, as a user may put them.
    fn sections(st: &mut State) {
        let bar = &mut st.cfg.bar;
        bar.left = vec![Island::Pill, Island::Weather];
        bar.right = bar.order.iter().copied().filter(|i| !matches!(i, Island::Pill | Island::Weather | Island::Apps)).collect();
    }
    fn shared() -> Shared {
        Gfx::fonts().unwrap()
    }
    #[test]
    fn tray_only_takes_space_for_visible_pins() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let original = islands(&st, &sh, &mut ctx);
        st.cfg.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(islands(&st, &sh, &mut ctx), original);
        let mut icon = smooth_platform::tray::Icon::default();
        icon.pin_key = "app:chat:1".into();
        icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
        st.tray.push(icon);
        let shown = islands(&st, &sh, &mut ctx);
        assert!(shown.iter().any(|(i, r)| *i == Island::Tray && r.w > 0.0));
        st.tray[0].hidden = true;
        assert_eq!(islands(&st, &sh, &mut ctx), original);
        st.tray[0].hidden = false;
        assert_eq!(islands(&st, &sh, &mut ctx), shown);
        for i in 2..=30 {
            let mut other = st.tray[0].clone();
            other.pin_key = format!("app:chat:{i}");
            st.cfg.bar.toggle_tray_pin(&other.pin_key);
            st.tray.push(other);
        }
        let width = bar::size(&st, &sh, ctx, Island::Tray).0;
        assert!(width > 42.0 && width <= ctx.w * 0.2);
    }

    #[test]
    fn the_bar_stays_on_the_screen() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            let (mut ctx, st) = screen(w, h);
            let v = arranged(&st, &sh, &mut ctx);
            assert!(v.iter().any(|i| i.0 == Island::Pill));
            for (i, _, r) in &v {
                assert!(r.x >= 0.0 && r.right() <= w && r.y >= 0.0 && r.bottom() <= h, "{i:?} {r:?} on {w}x{h}");
            }
            // Nothing lies on anything else, and the islands of one section touch.
            let mut by_x = v.clone();
            by_x.sort_by(|a, b| a.2.x.total_cmp(&b.2.x));
            for p in by_x.windows(2) {
                let (a, b) = (p[0].2, p[1].2);
                let same = p[0].1 == p[1].1;
                assert!(if same { (a.right() - b.x).abs() < 0.01 } else { a.right() + GAP <= b.x + 0.01 }, "{p:?} on {w}");
            }
        }
    }
    #[test]
    fn plates_follow_the_sections_and_keep_one_height() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0)] {
            for edge in [Edge::Bottom, Edge::Top] {
                let (mut ctx, mut st) = screen(w, h);
                st.cfg.bar.edge = edge;
                let one = arranged(&st, &sh, &mut ctx);
                let one = plate_rects(&st, ctx, &one, |_| true);
                assert_eq!(one.iter().map(|p| p.0.align).collect::<Vec<_>>(), [Align::Middle], "one bar, unless the user makes sections");
                assert!((one[0].1.cx() - w / 2.0).abs() <= 1.0);
                sections(&mut st);
                let v = arranged(&st, &sh, &mut ctx);
                let all = plate_rects(&st, ctx, &v, |_| true);
                assert_eq!(all.iter().map(|p| p.0.align).collect::<Vec<_>>(), [Align::Left, Align::Middle, Align::Right]);
                for (p, r) in &all {
                    assert_eq!(r.h, bar::PILL_H, "{:?}", p.align);
                    assert_eq!(r.cy(), bar_line(&st, ctx));
                    let members: Vec<_> = v.iter().filter(|m| p.on.iter().any(|o| o.0 == m.0) && m.2.w > 0.0).collect();
                    assert_eq!((members[0].2.x, members.last().unwrap().2.right()), (r.x, r.right()), "the plate reaches from the first island to the last");
                }
                assert_eq!(all[0].1.x, MARGIN);
                assert!((all[2].1.right() - (w - MARGIN)).abs() <= 1.0);
                // With only the pill out there is a plate for the pill and nothing else.
                let only = plate_rects(&st, ctx, &v, |i| i == Island::Pill);
                assert_eq!(only.len(), 1);
                assert_eq!(only[0].1.w, v.iter().find(|m| m.0 == Island::Pill).unwrap().2.w);
            }
        }
    }
    #[test]
    fn a_notification_makes_its_plate_taller_away_from_the_edge() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        sections(&mut st);
        let mut v = arranged(&st, &sh, &mut ctx);
        let rest = plate_rects(&st, ctx, &v, |_| true);
        // The pill with a notification in it, as `arranged` makes it: the same bottom, 16 units higher.
        let pill = v.iter_mut().find(|i| i.0 == Island::Pill).unwrap();
        pill.2 = rect(pill.2.x, pill.2.y - 16.0, pill.2.w, pill.2.h + 16.0);
        let up = plate_rects(&st, ctx, &v, |_| true);
        assert_eq!((up[0].1.bottom(), up[0].1.h > rest[0].1.h), (rest[0].1.bottom(), true));
        assert_eq!(up[1].1, rest[1].1, "the other plates stay as they were");
    }
    #[test]
    fn a_hidden_bar_leaves_one_line_in_the_middle() {
        for edge in [Edge::Bottom, Edge::Top] {
            let (ctx, mut st) = screen(1920.0, 1080.0);
            st.cfg.bar.edge = edge;
            for (apps, w) in [(0.0, LINE_MIN), (346.0, 346.0 - bar::PILL_H), (1700.0, LINE_MAX)] {
                let r = thin_line(&st, ctx, apps);
                assert_eq!((r.cx(), r.w, r.h), (960.0, w, LINE));
                assert!(r.y >= 0.0 && r.bottom() <= ctx.h);
                assert_eq!(edge == Edge::Bottom, r.y > 540.0);
            }
        }
    }
    #[test]
    fn icons_grow_without_pushing_the_bar_off_the_screen() {
        let sh = shared();
        for (w, align) in [(1920.0, Align::Middle), (1366.0, Align::Middle), (1920.0, Align::Left), (1920.0, Align::Right), (800.0, Align::Middle)] {
            for strength in [0.0, 0.45, 1.0] {
                let (mut ctx, mut st) = screen(w, 900.0);
                st.cfg.bar.magnify_strength = strength;
                st.cfg.bar.place(Island::Apps, Some(align));
                let v = arranged(&st, &sh, &mut ctx);
                let plates: Vec<Rect> = plate_rects(&st, ctx, &v, |_| true).into_iter().map(|p| p.1).collect();
                let apps = v.iter().find(|i| i.0 == Island::Apps).unwrap().2;
                let on = plates.iter().position(|p| p.contains(apps.cx(), apps.cy())).unwrap();
                let wave = wave(&st, ctx, (26.0, 26.0 + 42.0 * 9.0), &plates, on, 1.0);
                let (left, right) = wave.spread();
                let grown = rect(plates[on].x - left, 0.0, plates[on].w + left + right, 10.0);
                assert!(grown.x >= MARGIN - 0.1 && grown.right() <= w - MARGIN + 0.1, "{align:?} on {w}: {grown:?}");
                for (n, p) in plates.iter().enumerate().filter(|p| p.0 != on) {
                    assert!(if n < on { p.right() + GAP <= grown.x + 0.1 } else { grown.right() + GAP <= p.x + 0.1 }, "{align:?} on {w}");
                }
                // What is pointed at stays under the pointer.
                for x in [30.0, 200.0, 390.0] {
                    let at = wave.rest(x);
                    assert!((at + wave.shift(at, at) - x).abs() < 0.05);
                }
            }
        }
    }
    #[test]
    fn panels_line_up_with_the_plate_they_come_from() {
        let (ctx, _) = screen(1920.0, 1080.0);
        let from = rect(1800.0, 1000.0, 60.0, 40.0);
        let left = rect(MARGIN, 1000.0, 300.0, 46.0);
        let right = rect(1500.0, 1000.0, 412.0, 46.0);
        let middle = rect(700.0, 1000.0, 520.0, 46.0);
        assert_eq!(anchor_x(ctx, from, Some(left), 400.0), MARGIN, "flush left: its left edges meet");
        assert_eq!(anchor_x(ctx, from, Some(right), 400.0), 1912.0 - 400.0, "flush right: its right edges meet");
        assert_eq!(anchor_x(ctx, from, Some(middle), 600.0), 960.0 - 300.0, "a small one: in the middle of it");
        let wide = rect(300.0, 1000.0, 1320.0, 46.0);
        assert_eq!(anchor_x(ctx, rect(880.0, 1000.0, 40.0, 40.0), Some(wide), 400.0), 900.0 - 200.0, "a wide one: over the island");
        assert_eq!(anchor_x(ctx, rect(1570.0, 1000.0, 50.0, 40.0), Some(wide), 400.0), 1620.0 - 400.0, "but not past its end");
        assert_eq!(anchor_x(ctx, from, None, 400.0), 1912.0 - 400.0, "no plate: over the island itself, but on the screen");
        assert_eq!(anchor_x(ctx, rect(960.0, 1000.0, 40.0, 40.0), None, 400.0), 980.0 - 200.0, "no plate: over the island itself");
        assert_eq!(anchor_x(ctx, from, Some(left), 3000.0), MARGIN, "never off the screen");
    }
    #[test]
    fn the_button_for_the_desktop_goes_to_the_corner() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1536.4, 864.0);
        // Last of the only bar it stays with it.
        st.cfg.bar.place(Island::ShowDesktop, Some(Align::Middle));
        let one = arranged(&st, &sh, &mut ctx);
        assert!(one.iter().all(|i| i.1 == Align::Middle));
        st.cfg.bar.place(Island::ShowDesktop, None);
        sections(&mut st);
        let before = arranged(&st, &sh, &mut ctx);
        st.cfg.bar.place(Island::ShowDesktop, Some(Align::Right));
        let after = arranged(&st, &sh, &mut ctx);
        let (i, a, r) = *after.iter().max_by(|a, b| a.2.x.total_cmp(&b.2.x)).unwrap();
        assert_eq!((i, a, r.w, r.h), (Island::ShowDesktop, Align::Right, bar::H, bar::H));
        assert!((ctx.w - MARGIN - 1.0..=ctx.w - MARGIN).contains(&r.right()));
        // In the middle and last of it, it still goes to the corner, but it does not make the others of the middle leave.
        st.cfg.bar.place(Island::ShowDesktop, Some(Align::Middle));
        let moved = arranged(&st, &sh, &mut ctx);
        let desk = moved.iter().find(|x| x.0 == Island::ShowDesktop).unwrap();
        assert_eq!(desk.1, Align::Right);
        assert!((ctx.w - MARGIN - 1.0..=ctx.w - MARGIN).contains(&desk.2.right()));
        // Without room it is one of the row all the same.
        let w = before.last().unwrap().2.right() - before[0].2.x + 2.0 * MARGIN + 2.0 * GAP + bar::H;
        let v = islands(&st, &sh, &mut screen(w, 864.0).0);
        assert!(v.iter().any(|i| i.0 == Island::ShowDesktop));
    }
    #[test]
    fn islands_go_to_the_ends() {
        let sh = shared();
        for (w, h) in [(2560.0, 1440.0), (1920.0, 1080.0), (1080.0, 1920.0)] {
            let (mut ctx, mut st) = screen(w, h);
            sections(&mut st);
            st.cfg.bar.set_align(Island::Disk, Align::Left);
            let v = islands(&st, &sh, &mut ctx);
            let quick = v.iter().find(|i| i.0 == Island::Quick).unwrap().1;
            assert!((w - MARGIN - 1.0..=w - MARGIN).contains(&quick.right()), "{v:?}");
            assert_eq!(v[0].1.x, MARGIN);
            assert!(st.cfg.bar.left.contains(&Island::Pill) && st.cfg.bar.align(Island::Disk) == Align::Left);
        }
    }
    #[test]
    fn a_full_bar_gives_up_widgets_before_apps() {
        let sh = shared();
        let mut st = screen(0.0, 0.0).1;
        // One that may stand apart from the row has a test of its own.
        st.cfg.bar.order = Island::ALL.iter().copied().filter(|i| *i != Island::ShowDesktop).collect();
        for w in [1920.0, 1366.0, 1080.0, 800.0] {
            let mut ctx = screen(w, 900.0).0;
            let v = islands(&st, &sh, &mut ctx);
            for must in [Island::Pill, Island::Quick, Island::Apps] {
                assert!(v.iter().any(|i| i.0 == must), "{must:?} on {w}");
            }
            let (first, last) = (v.iter().map(|i| i.1.x).fold(f32::MAX, f32::min), v.iter().map(|i| i.1.right()).fold(0.0, f32::max));
            assert!(first >= MARGIN - 0.01 && last <= w - MARGIN + 0.01, "{first} {last} on {w}");
        }
    }
    #[test]
    fn changing_the_bar_size_leaves_open_panels_at_their_normal_size() {
        let sh = shared();
        let (mut ctx, mut st) = screen(2560., 1440.);
        st.cfg.bar.compact_maximized = false;
        sections(&mut st);
        for edge in [Edge::Top, Edge::Bottom] {
            st.cfg.bar.edge = edge;
            for value in 70..=150 {
                st.cfg.bar.scale_percent = value;
                let factor = value as f32 / 100.;
                assert!((reservation(&st) - STRIP * factor).abs() < 0.01);
                let row = arranged(&st, &sh, &mut ctx);
                let apps = row.iter().find(|x| x.0 == Island::Apps).unwrap().2;
                assert!((apps.h - bar::H * factor).abs() < 0.01);
                // The plates are as high as the bar, and reach the margins on both sides whatever its size.
                let plates = plate_rects(&st, ctx, &row, |_| true);
                assert!(plates.iter().all(|p| (p.1.h - bar::PILL_H * factor).abs() < 0.01 && p.1.y >= 0.0 && p.1.bottom() <= ctx.h));
                assert!((plates[0].1.x - MARGIN).abs() < 0.01 && (plates[2].1.right() - (ctx.w - MARGIN)).abs() <= 2.0);
                let panel = popover(&st, ctx, apps, None, (384., 440.));
                assert_eq!((panel.w, panel.h), (384., 440.));
            }
        }
    }
    #[test]
    fn maximising_affects_one_bar_but_never_the_panels_or_work_area() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920., 1080.);
        st.cfg.bar.compact_maximized = false;
        assert_eq!(reservation(&st), STRIP);
        st.cfg.bar.compact_maximized = true;
        let reserved = reservation(&st);
        assert!(reserved < STRIP);
        for edge in [Edge::Top, Edge::Bottom] {
            st.cfg.bar.edge = edge;
            st.compact.clear();
            let original = islands(&st, &sh, &mut ctx);
            st.compact.push(ctx.monitor);
            assert_eq!(reservation(&st), reserved);
            assert_eq!(bar_scale(&st, ctx.monitor + 1), 1.);
            let row = islands(&st, &sh, &mut ctx);
            let app = |items: &[(Island, Rect)]| items.iter().find(|i| i.0 == Island::Apps).unwrap().1;
            assert!((app(&row).w - app(&original).w * COMPACT).abs() < 0.01);
            assert!((app(&row).h - bar::H * COMPACT).abs() < 0.01);
        }
    }
    #[test]
    fn compact_size_is_relative_to_the_chosen_percentage() {
        let sh = shared();
        let (mut ctx, mut st) = screen(2560., 1440.);
        st.cfg.bar.compact_maximized = true;
        let height = reservation(&st);
        for percent in 70..=150 {
            st.cfg.bar.scale_percent = percent;
            let k = percent as f32 / 100.;
            st.compact.clear();
            let reserved = reservation(&st);
            assert!((reserved - height * k).abs() < 0.01);
            st.compact.push(ctx.monitor);
            assert_eq!(reservation(&st), reserved);
            assert_eq!(bar_scale(&st, ctx.monitor + 1), k);
            assert_eq!(bar_margin(&st, ctx.monitor), TIGHT_MARGIN * k);
            let row = islands(&st, &sh, &mut ctx);
            let apps = row.iter().find(|i| i.0 == Island::Apps).unwrap().1;
            assert!((apps.h - bar::H * k * COMPACT).abs() < 0.01);
        }
    }
    #[test]
    fn popovers_clear_the_bar_on_both_edges() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (800.0, 600.0), (540.0, 960.0)] {
            let (mut ctx, mut st) = screen(w, h);
            for edge in [Edge::Bottom, Edge::Top] {
                st.cfg.bar.edge = edge;
                let row = islands(&st, &sh, &mut ctx);
                for (_, from) in &row {
                    for size in [(640.0, 740.0), (800.0, 478.0), (384.0, 500.0)] {
                        let r = popover(&st, ctx, *from, None, size);
                        assert!(r.x >= MARGIN && r.right() <= w - MARGIN && r.y >= MARGIN && r.bottom() <= h - MARGIN, "{r:?} on {w}x{h}");
                        for (_, island) in &row {
                            match edge {
                                Edge::Bottom => assert!(r.bottom() + 10.0 <= island.y),
                                Edge::Top => assert!(r.y >= island.bottom() + 10.0),
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn start_and_search_share_an_anchor() {
        let (ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.magnify = false;
        let button = rect(902.0, 1033.0, 36.0, 32.0);
        for size in [(640.0, 615.0), (800.0, 478.0)] {
            let r = popover(&st, ctx, button, None, size);
            assert_eq!((r.w, r.h), size);
            assert_eq!(r.cx(), button.cx());
            assert_eq!(r.bottom(), ctx.h - MARGIN - bar::PILL_H - 10.0);
        }
    }
    #[test]
    fn panels_and_menus_stay_on_the_screen() {
        let (ctx, st) = screen(1366.0, 768.0);
        for x in [0.0, 700.0, 1366.0] {
            let r = above(&st, ctx, rect(x, 720.0, 40.0, 40.0), None, (400.0, 600.0), 10.0);
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.y >= MARGIN && r.bottom() < 720.0);
            let r = at(&st, ctx, x, 767.0, (200.0, 300.0));
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.bottom() <= ctx.h);
        }
    }
}
