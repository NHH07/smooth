//! Where the islands go: side by side, a row in the middle of the screen and one at each end.

use crate::config::Align;
use crate::{rect, Rect};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Item<K> {
    pub kind: K,
    pub w: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed<K> {
    pub kind: K,
    pub x: f32,
    pub w: f32,
}

/// A row of islands, centred as a whole.
pub fn row<K: Copy>(items: &[Item<K>], width: f32, gap: f32) -> Vec<Placed<K>> {
    let total = items.iter().map(|i| i.w + gap).sum::<f32>() - gap;
    let mut x = ((width - total) / 2.0).round();
    let mut out = Vec::with_capacity(items.len());
    for i in items {
        out.push(Placed { kind: i.kind, x, w: i.w });
        x += i.w + gap;
    }
    out
}

/// The width of islands side by side, `inner` apart.
pub fn span<K>(v: &[Item<K>], inner: f32) -> f32 {
    v.iter().map(|i| i.w).sum::<f32>() + inner * v.len().saturating_sub(1) as f32
}

/// Lays out the left, middle and right sections. The islands of one section are `inner` apart (none, when they share a plate
/// of glass), the sections `gap`. The middle is centred unless the others need the room.
pub fn rows<K: Copy>(left: &[Item<K>], middle: &[Item<K>], right: &[Item<K>], width: f32, gap: f32, inner: f32, margin: f32) -> Vec<Placed<K>> {
    let from = margin + span(left, inner) + if left.is_empty() { 0.0 } else { gap };
    let to = (width - margin - span(right, inner)).floor();
    let mut out = Vec::with_capacity(left.len() + middle.len() + right.len());
    let mut put = |v: &[Item<K>], mut x: f32| {
        for i in v {
            out.push(Placed { kind: i.kind, x, w: i.w });
            x += i.w + inner;
        }
    };
    put(left, margin);
    let own = span(middle, inner);
    let last = if right.is_empty() { to } else { to - gap } - own;
    let centre = ((width - own) / 2.0).round();
    // With nothing on either side it stays centred, even when it is too wide.
    let x = if right.is_empty() { centre } else { centre.min(last) };
    put(middle, if left.is_empty() { x } else { x.max(from) });
    put(right, to);
    out
}

/// A plate of glass under the islands of one section, and what is on it.
#[derive(Clone, Debug, PartialEq)]
pub struct Plate<K> {
    pub align: Align,
    pub x: f32,
    pub w: f32,
    /// Left to right: each island, and whether a thin line stands in front of it. It does for all but the first one that has width.
    pub on: Vec<(K, bool)>,
}

/// The plates of a bar, from `(island, section, x, width)` of those that are there. A section is one plate, from the first
/// island that has width to the end of the last; those without width are on it but take no room. No width at all, no plate.
pub fn plates<K: Copy>(placed: impl IntoIterator<Item = (K, Align, f32, f32)>) -> Vec<Plate<K>> {
    let mut all: Vec<_> = placed.into_iter().collect();
    all.sort_by(|a, b| a.2.total_cmp(&b.2));
    let mut out = vec![];
    for align in [Align::Left, Align::Middle, Align::Right] {
        let mine: Vec<_> = all.iter().filter(|p| p.1 == align).collect();
        let Some(first) = mine.iter().find(|p| p.3 > 0.0) else { continue };
        let end = mine.iter().filter(|p| p.3 > 0.0).map(|p| p.2 + p.3).fold(f32::MIN, f32::max);
        let mut led = false;
        let on = mine
            .iter()
            .map(|p| {
                let line = p.3 > 0.0 && std::mem::replace(&mut led, true);
                (p.0, line)
            })
            .collect();
        out.push(Plate { align, x: first.2, w: end - first.2, on });
    }
    out
}
/// What islands cover from left to right, given each as `(left, right)`. Those no further than `join` apart count as
/// one, those without width not at all.
pub fn covered(islands: impl IntoIterator<Item = (f32, f32)>, join: f32) -> Vec<(f32, f32)> {
    let mut all: Vec<_> = islands.into_iter().filter(|i| i.1 > i.0).collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    all.dedup_by(|next, last| {
        let near = next.0 - last.1 <= join;
        if near {
            last.1 = last.1.max(next.1);
        }
        near
    });
    all
}

/// Which row something dropped at `x` joins. An end that is empty begins at the corner and reaches a seventh of the way, so that it
/// can be hit without aiming, but not into the row in the middle, which may be long. One that has islands reaches as far as they do.
pub fn align_at(x: f32, width: f32, left_end: Option<f32>, right_start: Option<f32>, middle: Option<(f32, f32)>) -> Align {
    let corner = (width / 7.0).max(64.0);
    let (from, to) = middle.unwrap_or((width, 0.0));
    if x < left_end.unwrap_or(corner.min(from)) {
        Align::Left
    } else if x > right_start.unwrap_or((width - corner).max(to)) {
        Align::Right
    } else {
        Align::Middle
    }
}

/// One island of a row takes a different width and those it would touch make room for it. `hold` says which
/// point of it stays where it was: 0 is the left edge, 1 the right one. Who no longer fits is left out.
pub fn grow<K: Copy + PartialEq>(row: &[Placed<K>], who: K, w: f32, hold: f32, width: f32, gap: f32, margin: f32) -> Vec<Placed<K>> {
    let Some(at) = row.iter().position(|p| p.kind == who) else { return row.to_vec() };
    let (old, last) = (row[at], (width - margin - w).max(margin));
    let new = Placed { x: (old.x + (old.w - w) * hold).round().clamp(margin, last), w, ..old };
    let mut out = vec![new];
    let mut x = new.x;
    for p in row[..at].iter().rev() {
        x = (x - gap - p.w).min(p.x);
        if x < margin {
            break;
        }
        out.insert(0, Placed { x, ..*p });
    }
    let mut x = new.x + new.w + gap;
    for p in &row[at + 1..] {
        x = x.max(p.x);
        if x + p.w > width - margin {
            break;
        }
        out.push(Placed { x, ..*p });
        x += p.w + gap;
    }
    out
}

/// How many apps fit. With overflow one slot goes to the "more" button.
pub fn fit_apps(count: usize, slot: f32, pad: f32, room: f32) -> usize {
    let slots = ((room - pad) / slot).floor().max(1.0) as usize;
    if count <= slots {
        count
    } else {
        slots.saturating_sub(1)
    }
}

/// Where a dragged thing belongs, given the centres of all things in order (its own included).
/// A neighbour gives way only once the pointer passes its centre.
pub fn drop_index(centres: &[f32], from: usize, x: f32) -> usize {
    let mut i = from;
    while i + 1 < centres.len() && x > centres[i + 1] {
        i += 1;
    }
    while i > 0 && x < centres[i - 1] {
        i -= 1;
    }
    i
}

pub fn move_item<T>(v: &mut Vec<T>, from: usize, to: usize) {
    if from != to && from < v.len() && to < v.len() {
        let x = v.remove(from);
        v.insert(to, x);
    }
}

/// Where a window of that size goes when it is dropped at a point: around it, but never over the
/// edges of `work`, and no larger than that.
pub fn land(size: (f32, f32), at: (f32, f32), work: Rect) -> Rect {
    let (w, h) = (size.0.min(work.w), size.1.min(work.h));
    let within = |v: f32, a: f32, b: f32| v.clamp(a, b.max(a)).round();
    rect(within(at.0 - w / 2.0, work.x, work.right() - w), within(at.1 - h / 2.0, work.y, work.bottom() - h), w, h)
}

/// Parameters of Apple-style macOS Dock cosine-bell fisheye magnification.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DockWave {
    /// Half-width (radius) of the cosine bell wave.
    pub reach: f32,
    /// Extra scale at the peak (`max_scale - 1.0`).
    pub extra: f32,
    /// Horizontal push amplitude per side (`~0.36 * reach`, or capped by available margin).
    pub push: f32,
    /// Vertical lift at the peak (negative for bottom bar, positive for top bar).
    pub lift: f32,
}

/// Smooth Apple cosine bell `0.5 * (1 + cos(pi * u))` for `u` in `[-1, 1]`.
pub fn dock_bell(u: f32) -> f32 {
    let u = u.clamp(-1.0, 1.0);
    0.5 * (1.0 + (std::f32::consts::PI * u).cos())
}

/// Exact antiderivative of `2 * dock_bell(u)` from `0` to `u`: `u + sin(pi * u) / pi`.
pub fn dock_integral(u: f32) -> f32 {
    let u = u.clamp(-1.0, 1.0);
    u + (std::f32::consts::PI * u).sin() / std::f32::consts::PI
}

/// Total dock width expansion `ew` and midpoint shift `mid` for an icon strip `[min_c, max_c]`.
pub fn dock_bounds(min_c: f32, max_c: f32, pointer_x: f32, k: f32, w: DockWave) -> (f32, f32) {
    if w.reach <= 0.0 || k <= 0.0 || w.extra <= 0.0 {
        return (0.0, 0.0);
    }
    let dl = k * w.extra * w.push * dock_integral((min_c - pointer_x) / w.reach);
    let dr = k * w.extra * w.push * dock_integral((max_c - pointer_x) / w.reach);
    (dr - dl, 0.5 * (dl + dr))
}

/// `(scale, dx, dy)` for a single icon centered at `c` within `[min_c, max_c]`.
pub fn dock_transform(c: f32, min_c: f32, max_c: f32, pointer_x: f32, k: f32, w: DockWave) -> (f32, f32, f32) {
    if w.reach <= 0.0 || k <= 0.0 || w.extra <= 0.0 {
        return (1.0, 0.0, 0.0);
    }
    let (_, mid) = dock_bounds(min_c, max_c, pointer_x, k, w);
    let u = (c - pointer_x) / w.reach;
    let bell = dock_bell(u);
    let scale = 1.0 + k * w.extra * bell;
    let dx = k * w.extra * w.push * dock_integral(u) - mid;
    let dy = k * w.extra * w.lift * bell;
    (scale, dx, dy)
}

/// Which place of the row at rest shows under the pointer at `x`, when the wave is right there: what is pointed at is the largest.
/// `side`: -1, 0 or 1 when the row grows to the left, to both sides or to the right.
pub fn dock_rest(min_c: f32, max_c: f32, x: f32, side: f32, w: DockWave) -> f32 {
    // Where that place shows. It never goes back as the place goes on, so halving finds it.
    let shown = |at: f32| {
        let (ew, mid) = dock_bounds(min_c, max_c, at, 1.0, w);
        at - mid + side * ew * 0.5
    };
    let far = 2.0 * w.extra.max(0.0) * w.push.max(0.0) + 1.0;
    let (mut lo, mut hi) = (x - far, x + far);
    for _ in 0..24 {
        let at = (lo + hi) * 0.5;
        if shown(at) < x {
            lo = at;
        } else {
            hi = at;
        }
    }
    (lo + hi) * 0.5
}

/// Tight bounding box `(x, y, w, h)` covering `boxes`, clamped to `0..w` and `0..h`.
/// Empty input yields `(0, 0, 1, 1)` so an input window stays tiny and never spans the screen.
pub fn input_bounds(boxes: &[(i32, i32, i32, i32, i32)], w: i32, h: i32) -> (i32, i32, i32, i32) {
    let (mw, mh) = (w.max(0), h.max(0));
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for &(l, t, r, b, _) in boxes {
        let (l, t, r, b) = (l.clamp(0, mw), t.clamp(0, mh), r.clamp(0, mw), b.clamp(0, mh));
        if r > l && b > t {
            min_x = min_x.min(l);
            min_y = min_y.min(t);
            max_x = max_x.max(r);
            max_y = max_y.max(b);
        }
    }
    if min_x < max_x && min_y < max_y {
        (min_x, min_y, max_x - min_x, max_y - min_y)
    } else {
        (0, 0, 1, 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_dropped_window_stays_on_its_screen() {
        let work = rect(-1920.0, 360.0, 1920.0, 1040.0);
        assert_eq!(land((800.0, 600.0), (-960.0, 880.0), work), rect(-1360.0, 580.0, 800.0, 600.0));
        assert_eq!(land((800.0, 600.0), (-1919.0, 361.0), work), rect(-1920.0, 360.0, 800.0, 600.0));
        assert_eq!(land((800.0, 600.0), (-1.0, 1399.0), work), rect(-800.0, 800.0, 800.0, 600.0));
        assert_eq!(land((2560.0, 1400.0), (-5.0, 900.0), work), work);
    }
    fn it(k: char, w: f32) -> Item<char> {
        Item { kind: k, w }
    }
    fn even(p: &[Placed<char>]) -> bool {
        p.windows(2).all(|w| (w[1].x - w[0].x - w[0].w - 8.0).abs() < 1e-3)
    }
    #[test]
    fn the_row_is_centred_whatever_is_in_it() {
        for items in [vec![it('p', 230.0)], vec![it('s', 232.0), it('p', 230.0), it('a', 346.0), it('i', 96.0)], vec![it('p', 200.0), it('a', 300.0)]] {
            let p = row(&items, 1920.0, 8.0);
            let last = p.last().unwrap();
            assert!(even(&p) && p.len() == items.len(), "{p:?}");
            assert!((p[0].x - (1920.0 - last.x - last.w)).abs() <= 1.0, "{p:?}");
        }
    }
    #[test]
    fn neighbours_step_back_from_the_one_that_grows() {
        let r = row(&[it('s', 200.0), it('p', 200.0), it('a', 300.0)], 1200.0, 8.0);
        let p = grow(&r, 'p', 400.0, 0.5, 1200.0, 8.0, 8.0);
        assert!(even(&p) && p.len() == 3);
        assert_eq!(p[1].x + 200.0, r[1].x + 100.0, "it stays over the same place");
        // The one at the end grows outwards and nobody has to move.
        let p = grow(&r, 's', 300.0, 1.0, 1200.0, 8.0, 8.0);
        assert_eq!((p[0].x + p[0].w, p[1], p[2]), (r[0].x + r[0].w, r[1], r[2]));
    }
    #[test]
    fn what_grows_stays_on_the_screen() {
        let r = row(&[it('w', 100.0), it('s', 200.0), it('p', 200.0), it('a', 300.0)], 1000.0, 8.0);
        let p = grow(&r, 's', 400.0, 1.0, 1000.0, 8.0, 8.0);
        assert_eq!(p[0], Placed { kind: 's', x: 8.0, w: 400.0 });
        assert!(even(&p) && p.last().unwrap().x + p.last().unwrap().w <= 992.0);
        assert_eq!(p.iter().map(|p| p.kind).collect::<String>(), "spa", "the outermost gives way");
    }
    #[test]
    fn side_sections_stay_at_the_edges() {
        let (l, m, r) = ([it('d', 100.0)], [it('p', 200.0), it('a', 300.0)], [it('t', 60.0), it('s', 140.0)]);
        let p = rows(&l, &m, &r, 1920.0, 8.0, 8.0, 8.0);
        assert_eq!(p.iter().map(|p| p.kind).collect::<String>(), "dpats");
        assert_eq!((p[0].x, p[4].x + p[4].w), (8.0, 1912.0));
        assert_eq!(p[1].x - 0.0, 1920.0 - (p[2].x + p[2].w), "the middle stays centred");
        // The middle moves when there is too little room.
        let p = rows(&l, &m, &r, 850.0, 8.0, 8.0, 8.0);
        assert!(p.windows(2).all(|w| w[0].x + w[0].w + 8.0 <= w[1].x), "{p:?}");
        assert_eq!(rows(&[], &m, &[], 1920.0, 8.0, 8.0, 8.0), row(&m, 1920.0, 8.0));
    }
    #[test]
    fn islands_that_share_a_plate_touch() {
        let (l, m, r) = ([it('d', 100.0), it('w', 60.0)], [it('a', 300.0)], [it('t', 60.0), it('c', 100.0), it('s', 140.0)]);
        let p = rows(&l, &m, &r, 1920.0, 8.0, 0.0, 8.0);
        assert_eq!(p.iter().map(|p| p.kind).collect::<String>(), "dwatcs");
        assert_eq!((p[0].x, p[1].x), (8.0, 108.0));
        assert_eq!((p[3].x + p[3].w, p[4].x + p[4].w, p[5].x + p[5].w), (p[4].x, p[5].x, 1912.0));
        assert_eq!(p[2].x, 810.0, "the middle stays centred");
        // The sections keep a gap between them when there is too little room.
        let p = rows(&l, &m, &r, 900.0, 8.0, 0.0, 8.0);
        assert_eq!((p[1].x + p[1].w + 8.0 <= p[2].x, p[2].x + p[2].w + 8.0 <= p[3].x), (true, true), "{p:?}");
        assert_eq!(p[2].x + p[2].w + 8.0, p[3].x, "the middle moved over as far as it had to");
        assert_eq!(span(&m, 0.0), 300.0);
        assert_eq!(span(&r, 0.0), 300.0);
        assert_eq!(span(&r, 8.0), 316.0);
        assert_eq!(span::<char>(&[], 8.0), 0.0);
    }
    #[test]
    fn a_plate_goes_under_a_section_and_lines_stand_between_islands() {
        use Align::*;
        let p = plates([('d', Left, 8.0, 100.0), ('w', Left, 108.0, 0.0), ('x', Left, 108.0, 60.0), ('a', Middle, 800.0, 300.0), ('s', Right, 1800.0, 112.0), ('t', Right, 1700.0, 100.0)]);
        assert_eq!(p.len(), 3);
        assert_eq!((p[0].align, p[0].x, p[0].w), (Left, 8.0, 160.0));
        assert_eq!(p[0].on, [('d', false), ('w', false), ('x', true)], "an island without width has no line, and does not take the first place");
        assert_eq!(p[1].on, [('a', false)]);
        assert_eq!((p[2].x, p[2].w, p[2].on.clone()), (1700.0, 212.0, vec![('t', false), ('s', true)]));
        // Where nothing has width there is no plate.
        assert!(plates([('w', Left, 8.0, 0.0)]).is_empty());
        assert!(plates::<char>([]).is_empty());
    }
    #[test]
    fn a_panel_only_moves_islands_it_overlaps() {
        let p = rows(&[it('d', 100.0)], &[it('p', 200.0)], &[it('s', 140.0)], 1920.0, 8.0, 8.0, 8.0);
        assert_eq!(grow(&p, 's', 400.0, 1.0, 1920.0, 8.0, 8.0)[..2], p[..2]);
        let g = grow(&p, 'd', 1000.0, 0.0, 1920.0, 8.0, 8.0);
        assert_eq!((g[0].x, g[1].x, g[2]), (8.0, 1016.0, p[2]));
    }
    #[test]
    fn the_room_between_sections_is_not_covered() {
        let p = rows(&[it('d', 100.0)], &[it('p', 200.0), it('e', 0.0), it('a', 300.0)], &[it('s', 140.0)], 1920.0, 8.0, 0.0, 8.0);
        let c = covered(p.iter().map(|p| (p.x, p.x + p.w)), 16.0);
        assert_eq!(c, [(8.0, 108.0), (p[1].x, p[3].x + 300.0), (1772.0, 1912.0)]);
        assert_eq!(covered([(10.0, 10.0)], 16.0), []);
    }
    #[test]
    fn dropping_near_an_end_selects_that_side() {
        // An empty end is a seventh of the screen wide, and never less than the corner.
        assert_eq!(align_at(30.0, 1920.0, None, None, None), Align::Left);
        assert_eq!(align_at(270.0, 1920.0, None, None, None), Align::Left);
        assert_eq!(align_at(300.0, 1920.0, None, None, None), Align::Middle);
        assert_eq!(align_at(100.0, 1920.0, Some(40.0), None, None), Align::Middle, "one that has islands reaches as far as they do");
        assert_eq!(align_at(100.0, 1920.0, Some(240.0), None, None), Align::Left);
        assert_eq!(align_at(1700.0, 1920.0, None, Some(1650.0), None), Align::Right);
        assert_eq!(align_at(1700.0, 1920.0, None, None, None), Align::Right);
        assert_eq!(align_at(70.0, 300.0, None, None, None), Align::Middle);
        assert_eq!(align_at(60.0, 300.0, None, None, None), Align::Left, "never less than the corner");
        // A long row in the middle can be sorted up to its ends.
        let long = Some((100.0, 1820.0));
        assert_eq!([110.0, 1810.0].map(|x| align_at(x, 1920.0, None, None, long)), [Align::Middle; 2]);
        assert_eq!([90.0, 1830.0].map(|x| align_at(x, 1920.0, None, None, long)), [Align::Left, Align::Right]);
    }
    #[test]
    fn overflow_keeps_room_for_more() {
        assert_eq!(fit_apps(5, 40.0, 10.0, 210.0), 5);
        assert_eq!(fit_apps(6, 40.0, 10.0, 210.0), 4);
        assert_eq!(fit_apps(3, 40.0, 10.0, 0.0), 0);
    }
    #[test]
    fn neighbours_wait_for_the_pointer() {
        let c = [20.0, 60.0, 100.0, 140.0];
        assert_eq!(drop_index(&c, 1, 95.0), 1);
        assert_eq!(drop_index(&c, 1, 101.0), 2);
        assert_eq!(drop_index(&c, 1, 500.0), 3);
        assert_eq!(drop_index(&c, 3, 19.0), 0);
        let mut v = vec![1, 2, 3, 4];
        move_item(&mut v, 0, 2);
        assert_eq!(v, [2, 3, 1, 4]);
    }
    #[test]
    fn input_bounds_tightly_wraps_active_regions() {
        assert_eq!(input_bounds(&[], 1920, 1080), (0, 0, 1, 1));
        assert_eq!(input_bounds(&[(500, 500, 500, 520, 0), (-50, -50, -10, -10, 0)], 1920, 1080), (0, 0, 1, 1));
        let bar_and_panel = [(400, 1020, 1520, 1080, 20), (760, 420, 1160, 1020, 24)];
        let b = input_bounds(&bar_and_panel, 1920, 1080);
        assert_eq!(b, (400, 420, 1120, 660));
        assert!(b.2 < 1920 && b.3 < 1080);
        assert_eq!(input_bounds(&[(-40, 1030, 2000, 1120, 18)], 1920, 1080), (0, 1030, 1920, 50));
    }
    #[test]
    fn apple_dock_wave_never_overlaps_and_frames_edges_exactly() {
        let slot = 42.0;
        let icon = 26.0;
        let centers: Vec<f32> = (0..12).map(|i| 26.0 + i as f32 * slot).collect();
        let (min_c, max_c) = (*centers.first().unwrap(), *centers.last().unwrap());
        let wave = DockWave { reach: 150.0, extra: 0.85, push: 0.36 * 150.0, lift: -4.0 };
        for step in 0..=40 {
            let px = min_c + (max_c - min_c) * (step as f32 / 40.0);
            let (ew, _) = dock_bounds(min_c, max_c, px, 1.0, wave);
            let t0 = dock_transform(min_c, min_c, max_c, px, 1.0, wave);
            let tn = dock_transform(max_c, min_c, max_c, px, 1.0, wave);
            assert!((t0.1 + ew * 0.5).abs() < 1e-3, "left edge mismatch at px={px}");
            assert!((tn.1 - ew * 0.5).abs() < 1e-3, "right edge mismatch at px={px}");
            for pair in centers.windows(2) {
                let (sa, dxa, _) = dock_transform(pair[0], min_c, max_c, px, 1.0, wave);
                let (sb, dxb, _) = dock_transform(pair[1], min_c, max_c, px, 1.0, wave);
                let right_a = pair[0] + dxa + icon * 0.5 * sa;
                let left_b = pair[1] + dxb - icon * 0.5 * sb;
                assert!(right_a < left_b, "overlap at px={px}: {right_a} >= {left_b}");
            }
        }
        assert_eq!(dock_bounds(min_c, max_c, centers[5], 0.0, wave), (0.0, 0.0));
        assert_eq!(dock_transform(centers[5], min_c, max_c, centers[5], 0.0, wave), (1.0, 0.0, 0.0));
    }
    #[test]
    fn what_the_pointer_shows_is_the_largest_and_stays_under_it() {
        let centers: Vec<f32> = (0..12).map(|i| 26.0 + i as f32 * 42.0).collect();
        let (min_c, max_c) = (centers[0], centers[11]);
        let wave = DockWave { reach: 150.0, extra: 0.85, push: 54.0, lift: -4.0 };
        for side in [-1.0, 0.0, 1.0] {
            let mut last = f32::MIN;
            for x in -120..640 {
                let x = x as f32;
                let at = dock_rest(min_c, max_c, x, side, wave);
                assert!(at > last, "it goes on with the pointer");
                last = at;
                let (ew, _) = dock_bounds(min_c, max_c, at, 1.0, wave);
                let (_, dx, _) = dock_transform(at, min_c, max_c, at, 1.0, wave);
                assert!((at + dx + side * ew * 0.5 - x).abs() < 0.01, "{side} {x}");
            }
        }
        let still = DockWave { extra: 0.0, ..wave };
        assert!((dock_rest(min_c, max_c, 100.0, 0.0, still) - 100.0).abs() < 0.01);
    }
}
