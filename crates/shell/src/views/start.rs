//! Start and search are one panel: typing turns the first into the second.
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};

const PAD: f32 = 18.0;
pub const ROWS: usize = 7;
const ROW: f32 = 50.0;
/// The card next to the results: its picture, names and button, and a line for everything else that can be done.
const CARD: f32 = 198.0;
const LINE: f32 = 34.0;

/// The heading above the pinned apps, and the one above a letter.
const HEAD: f32 = 30.0;
const LETTER: f32 = 28.0;
/// Glass around the picture of an app on the pointer.
const HELD: f32 = 12.0;

/// What is pinned in Start: the user's choice, or else the taskbar's pins. An app on the pointer is already where it would go.
pub fn pinned(st: &State) -> Vec<String> {
    let mut pins = match &st.cfg.bar.start_pins {
        Some(p) => p.clone(),
        None => st.pins().to_vec(),
    };
    if let Some((id, Some(to))) = &st.start_drag {
        pins.retain(|p| p != id);
        pins.insert((*to).min(pins.len()), id.clone());
    }
    pins
}
/// How high a row of tiles is, with the air under it.
fn row_h(st: &State) -> f32 {
    tile_h(st) + gap(st)
}
/// The apps below the pins, in the groups they are shown in. Without headings all of them are one.
fn groups(st: &State) -> Vec<(Option<char>, Vec<&smooth_platform::apps::App>)> {
    let apps = listed(st);
    if apps.is_empty() {
        return vec![];
    }
    if !st.cfg.search.by_letter {
        return vec![(None, apps)];
    }
    smooth_core::search::by_letter(apps.iter().map(|a| a.name.as_str())).into_iter().map(|(c, v)| (Some(c), v.into_iter().map(|n| apps[n]).collect())).collect()
}
/// The apps listed below the pins.
fn listed(st: &State) -> Vec<&smooth_platform::apps::App> {
    if !st.cfg.search.all_apps {
        return vec![];
    }
    // The ones hidden from the grid are still one search away.
    st.apps.iter().filter(|a| !st.cfg.search.hidden_apps.iter().any(|h| h == &a.id)).collect()
}
fn searching(st: &State) -> bool {
    !st.draft(Field::Search).trim().is_empty()
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let c = &st.cfg.search;
    if searching(st) {
        let list = (st.results.len().min(ROWS) as f32 * ROW).max(CARD + 3.0 * LINE);
        // Enough for any of them, so that it stays as it is while going through the list.
        let list = st.results.iter().take(ROWS).map(|h| CARD + h.more.len() as f32 * LINE).fold(list, f32::max);
        return (c.start_w.max(800.0).min(ctx.w - 24.0), PAD + 48.0 + 12.0 + list + 12.0 + 20.0 + PAD);
    }
    // The box is the user's: width and height stand on their own, up to the whole screen.
    (c.start_w.min(ctx.w), c.start_h.min(ctx.h))
}
fn cols(st: &State) -> usize {
    st.cfg.search.start_cols.max(1) as usize
}
fn icon(st: &State) -> f32 {
    st.cfg.search.start_icon
}
fn gap(st: &State) -> f32 {
    st.cfg.search.start_gap
}
/// The whole cell under one tile: the picture, its name and the air between.
fn tile_h(st: &State) -> f32 {
    icon(st) * 2.0 + 12.0
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let top = a.cut_top(48.0);
    ui.field(top, Field::Search, tr("Search apps, files and the web"), Some(g::SEARCH), 15.0);
    a.cut_top(12.0);
    if searching(st) {
        return results(ui, a);
    }
    let mut foot = a.cut_bottom(40.0);
    a.cut_bottom(10.0);
    let all: f32 = groups(st).iter().map(|(c, v)| if c.is_some() { LETTER } else { 0.0 } + v.len().div_ceil(cols(st)) as f32 * row_h(st)).sum();
    let list = HEAD
        + pinned(st).len().div_ceil(cols(st)).max(1) as f32 * row_h(st)
        + if recent(st) > 0 { 34.0 + recent(st).div_ceil(2) as f32 * 48.0 } else { 0.0 }
        + if all > 0.0 { 34.0 + all } else { 0.0 };
    ui.out.body = Some((a, list));

    let me = foot.cut_left(260.0);
    let pic = rect(me.x, me.cy() - 15.0, 30.0, 30.0);
    let name = if st.user.is_empty() { &st.cfg.general.name } else { &st.user };
    // The account's own picture when Windows has one; a lettered badge when it does not.
    match st.face.as_ref().and_then(|p| st.icon(&format!("{}{}", crate::icons::FACE, p))) {
        Some(b) => ui.p.image(&b, pic, 15.0, 1.0),
        None => {
            ui.p.fill(pic, 15.0, c.accent);
            let initial: String = name.chars().next().unwrap_or('S').to_uppercase().collect();
            ui.center(&initial, pic, 13.5, 600, c.on_accent);
        }
    }
    ui.text(name, rect(pic.right() + 10.0, me.y, me.w - 40.0, me.h), 13.0, 600, c.text);
    ui.spot(me.inset(-4.0, 1.0), tr("Account settings"), 16.0, Act::Url("ms-settings:yourinfo".into()));
    for (gl, l, act) in [
        // Behind a menu, so that no single click turns the computer off.
        (g::POWER, tr("Power"), Act::Open(What::Menu(Menu::Power))),
        (g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
        (g::SETTINGS, tr("Windows settings"), Act::Url("ms-settings:".into())),
    ] {
        let b = foot.cut_right(40.0);
        ui.icon_button(b.center(36.0, 36.0), gl, l, act).tip = Some(l.into());
    }
}
fn recent(st: &State) -> usize {
    if st.cfg.search.recent {
        st.recent.len().min(6)
    } else {
        0
    }
}

fn tile(ui: &mut Ui, r: Rect, id: &str, pin: bool) {
    let name = ui.st.app_name(id);
    let q = r.inset(4.0, 3.0);
    if pin && ui.st.start_drag.as_ref().is_some_and(|d| d.0 == id) {
        // It hangs on the pointer. Here is its place.
        ui.p.fill(q, 16.0, ui.c.track);
        return;
    }
    let s = ui.spot(q, &name, 16.0, Act::Launch(id.into()));
    s.alt = Act::Open(What::Menu(Menu::StartApp(id.into())));
    // To another place among the pinned ones, or from the list to them.
    s.drag = Some(id.to_string());
    let key = ui.st.cfg.bar.icons.get(id).map_or(id, |s| s.as_str());
    let s = icon(ui.st);
    ui.picture(&IconRef::App(key.into()), rect(q.cx() - s / 2.0, q.y + ((q.h - 28.0 - s) / 2.0).max(4.0), s, s));
    ui.center(&name, rect(q.x + 5.0, q.bottom() - 28.0, q.w - 10.0, 20.0), 12.0, 400, ui.c.text);
}
/// Which place among the pinned apps a point of the list is on, the free one after the last included. `w` is how wide the list is.
pub fn pin_at(st: &State, w: f32, x: f32, y: f32) -> Option<usize> {
    let (c, g) = (cols(st), gap(st));
    // How many there are when the one on the pointer comes to them.
    let mut n = pinned(st).len();
    if let Some((id, _)) = &st.start_drag {
        n += !pinned(st).contains(id) as usize;
    }
    let rows = n.div_ceil(c).max(1);
    // The heading belongs to the first row.
    if !(0.0..w).contains(&x) || !(0.0..HEAD + rows as f32 * row_h(st)).contains(&y) {
        return None;
    }
    let col = (x * c as f32 / (w + g)).floor() as usize;
    let row = ((y - HEAD).max(0.0) / row_h(st)).floor() as usize;
    Some((row.min(rows - 1) * c + col.min(c - 1)).min(n.saturating_sub(1)))
}
/// An app on the pointer.
pub fn held_size(st: &State) -> (f32, f32) {
    let s = icon(st) + 2.0 * HELD;
    (s, s)
}
pub fn held(ui: &mut Ui, id: &str) {
    let key = ui.st.cfg.bar.icons.get(id).map_or(id, |s| s.as_str());
    let s = icon(ui.st);
    ui.picture(&IconRef::App(key.into()), ui.p.area().center(s, s));
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    ui.text(tr("Pinned"), a.cut_top(HEAD).inset(6.0, 0.0), 13.0, 600, c.dim);
    let pins = pinned(st);
    if pins.is_empty() {
        ui.text(tr("Drag an app here to pin it"), a.cut_top(row_h(st)).inset(6.0, 0.0), 13.0, 400, c.faint);
    }
    for row in pins.chunks(cols(st)) {
        for (id, r) in row.iter().zip(a.cut_top(row_h(st)).columns(cols(st), gap(st))) {
            tile(ui, r, id, true);
        }
    }
    if recent(st) > 0 {
        ui.text(tr("Recent"), a.cut_top(34.0).inset(6.0, 0.0), 13.0, 600, c.dim);
        for row in st.recent[..recent(st)].chunks(2) {
            for ((name, path), mut r) in row.iter().zip(a.cut_top(48.0).columns(2, 6.0)) {
                r = r.inset(2.0, 2.0);
                ui.spot(r, name, 12.0, Act::Url(path.clone())).alt = Act::Open(What::Menu(Menu::File(path.clone())));
                r.cut_left(8.0);
                ui.picture(&IconRef::File(path.clone()), r.cut_left(28.0).center(26.0, 26.0));
                r.cut_left(10.0);
                ui.text(name, r, 12.5, 400, c.text);
            }
        }
    }
    // The list takes a moment after the start.
    let groups = groups(st);
    if !groups.is_empty() {
        ui.text(tr("All apps"), a.cut_top(34.0).inset(6.0, 0.0), 13.0, 600, c.dim);
    }
    for (letter, apps) in groups {
        if let Some(l) = letter {
            let mut r = a.cut_top(LETTER).inset(6.0, 0.0);
            ui.text(&l.to_string(), r.cut_left(20.0), 13.0, 600, c.accent);
            ui.rule(rect(r.x, r.cy(), r.w, 1.0));
        }
        for row in apps.chunks(cols(st)) {
            for (app, r) in row.iter().zip(a.cut_top(row_h(st)).columns(cols(st), gap(st))) {
                tile(ui, r, &app.id, false);
            }
        }
    }
}

fn results(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let mut foot = a.cut_bottom(20.0);
    for (key, what) in [("Enter", tr("Open")), ("Ctrl + Enter", tr("As administrator")), ("↑ ↓", tr("Choose")), ("Esc", tr("Close"))] {
        let w = ui.p.measure(key, 11.0, 600) + 12.0;
        let k = foot.cut_left(w);
        ui.p.fill(k, 6.0, c.track);
        ui.center(key, k, 11.0, 600, c.dim);
        foot.cut_left(7.0);
        let w = ui.p.measure(what, 11.5, 400) + 18.0;
        ui.text(what, foot.cut_left(w), 11.5, 400, c.faint);
    }
    a.cut_bottom(12.0);
    let mut side = a.cut_right(a.w * 0.4);
    a.cut_right(14.0);
    if st.results.is_empty() {
        ui.empty(a, g::SEARCH, tr("Nothing found"), st.draft(Field::Search));
        return;
    }
    for (i, h) in st.results.iter().take(ROWS).enumerate() {
        let r = a.cut_top(ROW);
        let q = r.inset(0.0, 1.5);
        if i == st.selected {
            ui.out.ring = Some((q, 13.0));
        }
        let s = ui.spot(q, &format!("{}. {}", h.title, h.kind), 13.0, Act::Result(i));
        s.role = Role::Radio(i == st.selected);
        s.alt = match (&h.act, &h.icon) {
            (Act::Launch(id), _) => Act::Open(What::Menu(Menu::StartApp(id.clone()))),
            (_, IconRef::File(p)) => Act::Open(What::Menu(Menu::File(p.clone()))),
            _ => Act::None,
        };
        let mut r = q.inset(10.0, 0.0);
        ui.picture(&h.icon, r.cut_left(30.0).center(28.0, 28.0));
        r.cut_left(12.0);
        let w = ui.p.measure(h.kind, 11.5, 400) + 4.0;
        ui.right(h.kind, r.cut_right(w), 11.5, 400, c.faint);
        r.cut_right(8.0);
        if h.sub.is_empty() {
            ui.text(&h.title, r, 13.5, 600, c.text);
        } else {
            ui.text(&h.title, rect(r.x, r.y + 5.0, r.w, 20.0), 13.5, 600, c.text);
            ui.text(&h.sub, rect(r.x, r.y + 24.0, r.w, 17.0), 11.5, 400, c.dim);
        }
    }
    let Some(h) = st.results.get(st.selected) else { return };
    ui.card(side);
    side = side.inset(14.0, 16.0);
    let file = matches!(h.icon, IconRef::File(_));
    let pic = side.cut_top(if file { 76.0 } else { 62.0 });
    match &h.icon {
        IconRef::File(p) => ui.picture(&IconRef::File(format!("preview:{p}")), pic.center(110.0, 72.0)),
        i => ui.picture(i, pic.center(58.0, 58.0)),
    }
    side.cut_top(10.0);
    ui.center(&h.title, side.cut_top(24.0), 16.0, 600, c.text);
    ui.center(if h.sub.is_empty() { h.kind } else { &h.sub }, side.cut_top(20.0), 12.0, 400, c.dim);
    side.cut_top(12.0);
    ui.button(side.cut_top(36.0), None, tr("Open"), Kind::Primary, Act::Result(st.selected));
    for (gl, l, act) in &h.more {
        if side.h < LINE {
            break;
        }
        side.cut_top(2.0);
        let mut r = side.cut_top(32.0);
        let bad = *gl == g::DELETE;
        ui.spot(r, l, 10.0, act.clone());
        r.cut_left(10.0);
        ui.p.icon(*gl, r.cut_left(18.0), 14.0, if bad { c.bad } else { c.dim });
        r.cut_left(10.0);
        ui.text(l, r, 13.0, 400, if bad { c.bad } else { c.text });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn state() -> State {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.cfg.bar.start_pins = Some(["a", "b", "c", "d", "e", "f"].map(String::from).to_vec());
        let app = |name: &str| smooth_platform::apps::App { id: name.into(), name: name.into(), ..Default::default() };
        st.apps = ["7-Zip", "a", "Audacity", "Zalo"].map(app).to_vec().into();
        st
    }
    fn drag(st: &mut State, id: &str, to: Option<usize>) {
        st.start_drag = Some((id.into(), to));
    }
    #[test]
    fn an_app_from_the_list_finds_a_place_among_the_pinned_ones() {
        let mut st = state();
        let (w, row) = (604.0, row_h(&st));
        drag(&mut st, "Zalo", None);
        assert_eq!(pinned(&st).len(), 6, "nothing changes before it is there");
        assert_eq!(pin_at(&st, w, 150.0, HEAD + 5.0), Some(1));
        assert_eq!(pin_at(&st, w, 150.0, 4.0), Some(1), "the heading belongs to the first row");
        // Six fill a row, so the seventh begins the next one, and there is nothing beyond it.
        assert_eq!(pin_at(&st, w, 10.0, HEAD + row + 5.0), Some(6));
        assert_eq!(pin_at(&st, w, 500.0, HEAD + row + 5.0), Some(6));
        assert_eq!(pin_at(&st, w, 10.0, HEAD + 2.0 * row + 1.0), None);
        assert_eq!((pin_at(&st, w, -1.0, 40.0), pin_at(&st, w, w, 40.0), pin_at(&st, w, 10.0, -1.0)), (None, None, None));
        drag(&mut st, "Zalo", Some(1));
        assert_eq!(pinned(&st), ["a", "Zalo", "b", "c", "d", "e", "f"]);
        assert_eq!(pin_at(&st, w, 10.0, HEAD + row + 5.0), Some(6), "the same places when it is one of them");
        st.start_drag = None;
        assert_eq!(pinned(&st).len(), 6);
    }
    #[test]
    fn a_pinned_app_only_changes_its_place() {
        let mut st = state();
        drag(&mut st, "a", Some(5));
        assert_eq!(pinned(&st), ["b", "c", "d", "e", "f", "a"]);
        assert_eq!(pin_at(&st, 604.0, 10.0, HEAD + row_h(&st) + 5.0), None, "no second row for it");
        drag(&mut st, "a", None);
        assert_eq!(pinned(&st), ["a", "b", "c", "d", "e", "f"], "let go elsewhere it stays");
        st.cfg.bar.start_pins = Some(vec![]);
        drag(&mut st, "Zalo", None);
        assert_eq!(pin_at(&st, 604.0, 300.0, 60.0), Some(0));
    }
    #[test]
    fn the_list_is_in_groups_only_when_asked() {
        let mut st = state();
        assert_eq!(groups(&st).iter().map(|g| (g.0, g.1.len())).collect::<Vec<_>>(), [(Some('#'), 1), (Some('A'), 2), (Some('Z'), 1)]);
        st.cfg.search.by_letter = false;
        assert_eq!(groups(&st).iter().map(|g| (g.0, g.1.len())).collect::<Vec<_>>(), [(None, 4)]);
        st.cfg.search.all_apps = false;
        assert!(groups(&st).is_empty());
    }
}
