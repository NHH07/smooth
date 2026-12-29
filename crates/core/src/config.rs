//! Settings. One TOML file; anything missing or wrong falls back to its default.
use crate::color::Color;
use crate::feeds::Town;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

macro_rules! choice {
    ($(#[$m:meta])* $n:ident { $($v:ident),+ }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $n { #[default] $($v),+ }
        impl $n { pub const ALL: &'static [$n] = &[$($n::$v),+]; }
    };
}

choice!(Edge { Bottom, Top });
choice!(
    /// Which open apps the bar of a screen shows, when there is one on every screen. `MainAndOwn`: all of them on the
    /// main one, elsewhere those with a window there. `Own`: on each those with a window there; pins stay on the main one.
    AppsOn { Everywhere, MainAndOwn, Own }
);
choice!(
    /// The section of the bar an island belongs to.
    Align { Middle, Left, Right }
);
choice!(
    /// When the bar leaves by itself.
    Hide { Never, Covered, Always }
);
choice!(
    /// Which limit of an account stands for all of them.
    Number { Fullest, Session, Week }
);
choice!(
    /// What the numbers and rings of the AI limits stand for.
    Count { Left, Used }
);
choice!(
    /// How much of the AI limits the bar shows: only rings, one inside the other, or also words.
    Detail { Rings, Numbers, Names }
);
choice!(
    /// Which news of the agents in T3 Code the pill tells: none, only when one cannot go on alone, or also when one is done.
    Agents { Off, Needed, All }
);
choice!(
    /// Where an AI account is shown.
    Seat { Bar, Panel, Hidden }
);
choice!(
    /// What the disk island tells: the space that is left, or how busy the drive is.
    DiskShows { Free, Activity }
);
choice!(Glass { Live, Wallpaper, Solid });
choice!(Theme { Dark, Light, Auto });
choice!(MotionStyle { Springy, Calm });
choice!(MotionSpeed { Normal, Relaxed, Snappy });
choice!(Clock { Auto, H24, H12 });
choice!(Units { Celsius, Fahrenheit });
choice!(Size { Normal, Small, Large, Larger });
choice!(Engine { Google, DuckDuckGo, Bing, Brave });

impl Size {
    pub fn factor(self) -> f32 {
        match self {
            Size::Small => 0.88,
            Size::Normal => 1.0,
            Size::Large => 1.14,
            Size::Larger => 1.3,
        }
    }
}

impl Engine {
    pub fn url(self, q: &str) -> String {
        let base = match self {
            Engine::Google => "https://www.google.com/search?q=",
            Engine::DuckDuckGo => "https://duckduckgo.com/?q=",
            Engine::Bing => "https://www.bing.com/search?q=",
            Engine::Brave => "https://search.brave.com/search?q=",
        };
        format!("{base}{}", crate::search::encode(q))
    }
    pub fn name(self) -> &'static str {
        match self {
            Engine::Google => "Google",
            Engine::DuckDuckGo => "DuckDuckGo",
            Engine::Bing => "Bing",
            Engine::Brave => "Brave",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Island {
    /// What used to be one island called `status`: the weather, the quick settings and the date, each a block of its own.
    Weather,
    Quick,
    Clock,
    Pill,
    Apps,
    Memory,
    Cpu,
    Disk,
    Network,
    Ai,
    Github,
    ScreenTime,
    Wallpaper,
    Tray,
    ShowDesktop,
}

impl Island {
    pub const ALL: &'static [Island] = &[
        Island::Weather,
        Island::Quick,
        Island::Clock,
        Island::Pill,
        Island::Apps,
        Island::Memory,
        Island::Cpu,
        Island::Disk,
        Island::Network,
        Island::Ai,
        Island::Github,
        Island::ScreenTime,
        Island::Wallpaper,
        Island::Tray,
        Island::ShowDesktop,
    ];
    /// The pill, the apps and the quick settings are the bar itself; the rest can be switched off.
    pub fn fixed(self) -> bool {
        matches!(self, Island::Pill | Island::Apps | Island::Quick)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub look: Look,
    pub bar: Bar,
    pub home: Home,
    pub weather: WeatherCfg,
    pub search: SearchCfg,
    pub alerts: Alerts,
    pub games: Games,
    pub feeds: Feeds,
    pub ai: Ai,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    /// `auto`, or the code of one of the languages in `i18n`.
    pub language: String,
    pub name: String,
    pub size: Size,
    pub replace_taskbar: bool,
    pub win_key: bool,
    pub alt_tab: bool,
    pub media_keys: bool,
    /// Win+V opens our list of copied things.
    pub clips_key: bool,
    pub clock: Clock,
    pub week_starts_monday: bool,
    pub welcomed: bool,
    /// Ask GitHub for new versions.
    pub updates: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub theme: Theme,
    pub glass: Glass,
    /// 0.3 (clear) – 0.95 (nearly solid).
    pub tint: f32,
    /// `#rrggbb`; empty follows the wallpaper.
    pub accent: String,
    pub font: String,
    pub style: MotionStyle,
    pub speed: MotionSpeed,
    pub marquee: bool,
    pub album_colour: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub edge: Edge,
    pub order: Vec<Island>,
    /// Islands stay where they are when the pointer pulls at them, and so does Start.
    pub locked: bool,
    /// Islands in the left and right sections, ordered as in `order`.
    pub left: Vec<Island>,
    pub right: Vec<Island>,
    pub all_screens: bool,
    /// Only with a bar on every screen.
    pub apps_on: AppsOn,
    /// Always on: panels open over their section, and the glass of a section stays whole. Kept for old configs.
    pub floating_panels: bool,
    pub hide: Hide,
    /// Only while the bar never hides.
    pub reserve_space: bool,
    /// A thin line stays at the edge while the bar is hidden.
    pub line: bool,
    /// Size of the bar relative to the interface, in whole percent.
    pub scale_percent: u16,
    /// Reduce the bar on screens with a maximised window when it would stay visible.
    pub compact_maximized: bool,
    /// A bar made smaller by that is as large as ever while the pointer is on it.
    pub compact_grows: bool,
    /// App icon size in device-independent pixels.
    pub icon_size: f32,
    pub magnify: bool,
    /// Continuous magnification strength in `0.0..=1.0`.
    pub magnify_strength: f32,
    pub middle_click_closes: bool,
    pub labels: bool,
    pub disk: DiskShows,
    /// App ids. `None` until the first change: then the taskbar's own pins are used.
    pub pins: Option<Vec<String>>,
    pub hidden_apps: Vec<String>,
    pub icons: BTreeMap<String, String>,
    pub start_pins: Option<Vec<String>>,
    /// Persistent notification icon identities, in the order they were pinned.
    pub tray_pins: Vec<String>,
}

impl Bar {
    pub fn align(&self, i: Island) -> Align {
        match i {
            _ if self.left.contains(&i) => Align::Left,
            _ if self.right.contains(&i) => Align::Right,
            _ => Align::Middle,
        }
    }
    pub fn set_align(&mut self, i: Island, to: Align) {
        self.left.retain(|x| *x != i);
        self.right.retain(|x| *x != i);
        match to {
            Align::Middle => {}
            Align::Left => self.left.push(i),
            Align::Right => self.right.push(i),
        }
    }
    /// Show an island there, or take it off the bar.
    pub fn place(&mut self, i: Island, to: Option<Align>) {
        match to {
            None => self.order.retain(|x| *x != i),
            Some(to) => {
                if !self.order.contains(&i) {
                    self.order.push(i);
                }
                self.set_align(i, to);
            }
        }
    }
    /// The layout of this build, for a fresh install and for settings written before the bar had sections: one bar in the middle. It
    /// begins with the pill and the weather, then come the apps, whatever else is on, the limits, the programs in the background, the
    /// date and the quick settings. Islands that are not on the bar stay off it, and the ends of the screen are for the user to fill.
    pub fn arrange_default(&mut self) {
        use Island::*;
        let on = |i: Island| self.order.contains(&i);
        let named = [Pill, Weather, Apps, Ai, Tray, Clock, Quick, ShowDesktop];
        let others: Vec<Island> = self.order.iter().copied().filter(|i| !named.contains(i)).collect();
        let before = [Pill, Weather, Apps].into_iter().filter(|i| on(*i));
        let after = [Ai, Tray, Clock, Quick, ShowDesktop].into_iter().filter(|i| on(*i));
        let order = before.chain(others).chain(after).collect();
        (self.order, self.left, self.right) = (order, vec![], vec![]);
    }
    pub fn toggle_tray_pin(&mut self, key: &str) {
        if self.tray_pins.iter().any(|k| k == key) {
            self.tray_pins.retain(|k| k != key);
        } else {
            self.tray_pins.push(key.to_owned());
            if !self.order.contains(&Island::Tray) {
                let at = self.order.iter().position(|i| *i == Island::Clock).unwrap_or(0);
                self.order.insert(at, Island::Tray);
                self.set_align(Island::Tray, self.align(Island::Clock));
            }
        }
    }
}

impl Bar {
    pub const ICON_SIZE_MIN: f32 = 16.0;
    pub const ICON_SIZE_MAX: f32 = 32.0;
    pub const MIN_PERCENT: u16 = 70;
    pub const MAX_PERCENT: u16 = 150;
    pub const STEPS: f32 = (Self::MAX_PERCENT - Self::MIN_PERCENT) as f32;
    pub fn scale_position(&self) -> f32 {
        (self.scale_percent as f32 - Self::MIN_PERCENT as f32) / Self::STEPS
    }
    pub fn percent_at(value: f32) -> u16 {
        Self::MIN_PERCENT + (value.clamp(0., 1.) * Self::STEPS).round() as u16
    }
    /// Peak scale factor under the pointer (`1.15x` to `2.0x`).
    pub fn magnify_factor(&self) -> f32 {
        1.15 + 0.85 * self.magnify_strength.clamp(0.0, 1.0)
    }
    /// Cosine-bell wave half-width in logical pixels (`110` to `185` px).
    pub fn magnify_reach(&self) -> f32 {
        110.0 + 75.0 * self.magnify_strength.clamp(0.0, 1.0)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub media: bool,
    pub timer: bool,
    pub stash: bool,
    pub todo: bool,
    pub notifications: bool,
    pub calendar: bool,
    pub focus_minutes: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherCfg {
    pub town: Option<Town>,
    pub units: Units,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchCfg {
    pub engine: Engine,
    pub files: bool,
    pub recent: bool,
    /// Every app below the pins in Start; without it the search still finds them.
    pub all_apps: bool,
    /// Those in groups, one for each first letter.
    pub by_letter: bool,
    /// Apps kept out of the Start grid; search still finds them.
    pub hidden_apps: Vec<String>,
    /// How many tiles go in one row of Start.
    pub start_cols: u32,
    /// The Start panel's own box, in interface units; the screen is the limit.
    pub start_w: f32,
    pub start_h: f32,
    /// The picture inside one tile.
    pub start_icon: f32,
    /// Air between the tiles, in both directions.
    pub start_gap: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    pub do_not_disturb: bool,
    pub in_pill: bool,
    /// What the pill shows, Windows does not show a second time. The banners come back when we are gone.
    pub hide_banners: bool,
    /// The window Zalo shows for a message gives way to the pill, which only counts.
    pub zalo: bool,
    pub codes: bool,
    pub seconds: u32,
    pub agents: Agents,
    /// Screenshots wait in the pill for a moment, to be dragged somewhere.
    pub shots: bool,
    pub muted: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Games {
    pub step_aside: bool,
    pub exes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feeds {
    pub github: String,
    pub calendars: Vec<String>,
    pub clipboard: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ai {
    /// Read what T3 Code knows.
    pub t3: bool,
    /// Read what the Claude app and Claude Code tell.
    pub claude: bool,
    pub codex: bool,
    /// Ask the Claude Code on this computer. It starts that program for a moment, and costs nothing.
    pub ask: bool,
    /// Files and https addresses with numbers of one's own.
    pub sources: Vec<String>,
    pub number: Number,
    pub count: Count,
    pub detail: Detail,
    pub warn: bool,
    /// By account. For the others see `usage::seats`.
    pub accounts: BTreeMap<String, Seat>,
}

impl Default for General {
    fn default() -> Self {
        Self {
            language: crate::i18n::AUTO.into(),
            name: String::new(),
            size: Size::Normal,
            replace_taskbar: true,
            win_key: true,
            alt_tab: true,
            media_keys: true,
            clips_key: true,
            clock: Clock::Auto,
            week_starts_monday: true,
            welcomed: false,
            updates: true,
        }
    }
}
impl Default for Look {
    fn default() -> Self {
        Self {
            theme: Theme::Auto,
            glass: Glass::Live,
            tint: 0.62,
            accent: String::new(),
            font: String::new(),
            style: MotionStyle::Springy,
            speed: MotionSpeed::Normal,
            marquee: true,
            album_colour: true,
        }
    }
}
impl Default for Bar {
    fn default() -> Self {
        use Island::*;
        let mut bar = Self {
            edge: Edge::Bottom,
            order: vec![Disk, Memory, Cpu, Weather, Quick, Clock, Pill, Apps, Ai],
            locked: true,
            left: vec![],
            right: vec![],
            all_screens: true,
            apps_on: AppsOn::Everywhere,
            floating_panels: true,
            hide: Hide::Never,
            reserve_space: true,
            line: true,
            scale_percent: 100,
            compact_maximized: true,
            compact_grows: true,
            icon_size: 26.0,
            magnify: true,
            magnify_strength: 0.45,
            middle_click_closes: false,
            labels: true,
            disk: DiskShows::Free,
            pins: None,
            hidden_apps: vec![],
            icons: BTreeMap::new(),
            start_pins: None,
            tray_pins: vec![],
        };
        bar.arrange_default();
        bar
    }
}
impl Default for Home {
    fn default() -> Self {
        Self { media: true, timer: true, stash: true, todo: true, notifications: true, calendar: true, focus_minutes: 25 }
    }
}
impl Default for WeatherCfg {
    fn default() -> Self {
        Self { town: None, units: Units::Celsius }
    }
}
impl SearchCfg {
    pub const MIN_W: f32 = 640.0;
    pub const MIN_H: f32 = 480.0;
    /// A width typed or slid to, kept between the least that holds the grid and the screen.
    pub fn width_for(v: f32, room: f32) -> f32 {
        v.round().clamp(Self::MIN_W, room.max(Self::MIN_W))
    }
    pub fn height_for(v: f32, room: f32) -> f32 {
        v.round().clamp(Self::MIN_H, room.max(Self::MIN_H))
    }
}

impl Default for SearchCfg {
    fn default() -> Self {
        Self {
            engine: Engine::Google,
            files: true,
            recent: true,
            all_apps: true,
            by_letter: true,
            hidden_apps: vec![],
            start_cols: 6,
            start_w: 640.0,
            start_h: 640.0,
            start_icon: 40.0,
            start_gap: 0.0,
        }
    }
}
impl Default for Alerts {
    fn default() -> Self {
        Self { do_not_disturb: false, in_pill: true, hide_banners: true, zalo: true, codes: true, seconds: 6, agents: Agents::Off, shots: true, muted: vec![] }
    }
}
impl Default for Games {
    fn default() -> Self {
        Self { step_aside: true, exes: vec![] }
    }
}
impl Default for Feeds {
    fn default() -> Self {
        Self { github: String::new(), calendars: vec![], clipboard: true }
    }
}

impl Default for Ai {
    fn default() -> Self {
        Self { t3: true, claude: true, codex: true, ask: true, sources: vec![], number: Number::Fullest, count: Count::Left, detail: Detail::Rings, warn: true, accounts: BTreeMap::new() }
    }
}
impl Ai {
    /// What to show for a limit of which this share, 0–1, is used.
    pub fn shown(&self, used: f32) -> f32 {
        match self.count {
            Count::Left => 1.0 - used,
            Count::Used => used,
        }
    }
}
/// Settings written before the status island was taken apart name it in `order`, `left` and `right`. It becomes the three
/// blocks it was made of, in the order they were drawn. Done on the raw text, because an island this version does not know would
/// cost the whole list. Returns whether the bar already has sections: only when neither `left` nor `right` is in the file
/// is the layout of this build put in, and one that is empty on purpose is left alone.
fn migrate_islands(t: &mut toml::Table) -> bool {
    let Some(bar) = t.get_mut("bar").and_then(|b| b.as_table_mut()) else { return false };
    let sections = bar.contains_key("left") || bar.contains_key("right");
    for key in ["order", "left", "right"] {
        let Some(list) = bar.get_mut(key).and_then(|l| l.as_array_mut()) else { continue };
        let old = std::mem::take(list);
        for v in old {
            if v.as_str() == Some("status") {
                list.extend(["weather", "quick", "clock"].map(|n| toml::Value::String(n.into())));
            } else {
                list.push(v);
            }
        }
    }
    sections
}

impl Config {
    /// One bad value must not throw away the whole file, so each section is read on its own.
    pub fn parse(text: &str) -> Config {
        let Ok(mut t) = text.parse::<toml::Table>() else { return Config::default() };
        let sections = migrate_islands(&mut t);
        fn section<T: for<'a> Deserialize<'a> + Default + Serialize>(t: &toml::Table, k: &str) -> T {
            let Some(v) = t.get(k) else { return T::default() };
            if let Ok(x) = v.clone().try_into() {
                return x;
            }
            // Drop the keys that do not parse, keep the rest.
            let mut good = toml::Table::new();
            for (key, val) in v.as_table().into_iter().flatten() {
                let mut one = toml::Table::new();
                one.insert(key.clone(), val.clone());
                if toml::Value::Table(one).try_into::<T>().is_ok() {
                    good.insert(key.clone(), val.clone());
                }
            }
            toml::Value::Table(good).try_into().unwrap_or_default()
        }
        let mut c = Config {
            general: section(&t, "general"),
            look: section(&t, "look"),
            bar: section(&t, "bar"),
            home: section(&t, "home"),
            weather: section(&t, "weather"),
            search: section(&t, "search"),
            alerts: section(&t, "alerts"),
            games: section(&t, "games"),
            feeds: section(&t, "feeds"),
            ai: section(&t, "ai"),
        };
        c.repair();
        if !sections {
            c.bar.arrange_default();
        }
        c
    }
    /// Does anything need the notifications of other programs? If not, nobody reads them.
    pub fn reads_notifications(&self) -> bool {
        self.home.notifications || self.alerts.in_pill || self.alerts.codes
    }
    pub fn repair(&mut self) {
        self.bar.floating_panels = true;
        // A language this version does not have, from a newer one or a typo, follows the system.
        if crate::i18n::find(&self.general.language).is_none() {
            self.general.language = crate::i18n::AUTO.into();
        }
        let mut seen = std::collections::HashSet::new();
        self.bar.order.retain(|i| seen.insert(*i));
        seen.clear();
        self.bar.left.retain(|i| seen.insert(*i));
        self.bar.right.retain(|i| seen.insert(*i));
        for (must, at) in [(Island::Pill, self.bar.order.len() / 2), (Island::Quick, 0), (Island::Apps, usize::MAX)] {
            if !self.bar.order.contains(&must) {
                self.bar.order.insert(at.min(self.bar.order.len()), must);
            }
        }
        self.look.tint = if self.look.tint.is_finite() { self.look.tint.clamp(0.3, 0.95) } else { 0.62 };
        self.search.start_cols = self.search.start_cols.clamp(4, 12);
        self.search.start_w = if self.search.start_w.is_finite() { self.search.start_w.clamp(SearchCfg::MIN_W, 4096.0) } else { 640.0 };
        self.search.start_h = if self.search.start_h.is_finite() { self.search.start_h.clamp(SearchCfg::MIN_H, 4096.0) } else { 640.0 };
        self.search.start_icon = if self.search.start_icon.is_finite() { self.search.start_icon.clamp(30.0, 70.0) } else { 40.0 };
        self.search.start_gap = if self.search.start_gap.is_finite() { self.search.start_gap.clamp(0.0, 40.0) } else { 0.0 };
        self.bar.scale_percent = self.bar.scale_percent.clamp(Bar::MIN_PERCENT, Bar::MAX_PERCENT);
        self.bar.icon_size = if self.bar.icon_size.is_finite() { self.bar.icon_size.clamp(Bar::ICON_SIZE_MIN, Bar::ICON_SIZE_MAX).round() } else { 26.0 };
        self.bar.magnify_strength = if self.bar.magnify_strength.is_finite() { self.bar.magnify_strength.clamp(0.0, 1.0) } else { 0.45 };
        if !matches!(self.look.accent.as_str(), "" | "windows") && Color::parse(&self.look.accent).is_none() {
            self.look.accent.clear();
        }
        self.alerts.seconds = self.alerts.seconds.clamp(2, 60);
        self.home.focus_minutes = self.home.focus_minutes.clamp(1, 240);
    }
    pub fn load(path: &Path) -> Config {
        let Some(t) = crate::store::read(path) else { return Config::default() };
        if t.parse::<toml::Table>().is_err() {
            // A slip made by hand would otherwise be lost for good with the next change.
            let _ = std::fs::copy(path, path.with_extension("broken.toml"));
        }
        Config::parse(&t)
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::store::write_atomic(path, text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn middle_click_keeps_the_old_default_and_remembers_the_choice() {
        let mut c = Config::parse("[bar]\nmagnify = false");
        assert!(!c.bar.middle_click_closes);
        c.bar.middle_click_closes = true;
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert!(saved.bar.middle_click_closes);
        assert!(!saved.bar.magnify);
    }

    #[test]
    fn the_status_island_becomes_three_blocks_in_the_layout_of_this_build() {
        use Island::*;
        let old = "[bar]\norder = ['pill', 'apps', 'tray', 'status', 'ai']\ntray_pins = ['app:chat:1', 'guid:0000']\nedge = 'top'\nmagnify = false\n";
        let c = Config::parse(old);
        assert_eq!(c.bar.order, [Pill, Weather, Apps, Ai, Tray, Clock, Quick]);
        assert!(c.bar.order.iter().all(|i| c.bar.align(*i) == Align::Middle), "one bar");
        // Nothing else of the old settings is lost, and an island that was off stays off.
        assert_eq!((c.bar.edge, c.bar.magnify, c.bar.tray_pins.len()), (Edge::Top, false, 2));
        assert!(!c.bar.order.contains(&Disk) && !c.bar.order.contains(&Github));
        // Islands that were on go after the apps, in front of the limits.
        let c = Config::parse("[bar]\norder = ['wallpaper', 'cpu', 'status', 'pill', 'apps', 'ai', 'show-desktop']");
        assert_eq!(c.bar.order, [Pill, Weather, Apps, Wallpaper, Cpu, Ai, Clock, Quick, ShowDesktop]);
        // The result is what is saved, and read again it is the same and is not arranged once more.
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }
    #[test]
    fn status_inside_sections_is_taken_apart_too() {
        use Island::*;
        let c = Config::parse("[bar]\norder = ['status', 'pill', 'apps']\nleft = ['status']\nright = ['pill']\n");
        assert_eq!((c.bar.left.as_slice(), c.bar.right.as_slice()), ([Weather, Quick, Clock].as_slice(), [Pill].as_slice()));
        assert_eq!(c.bar.order, [Weather, Quick, Clock, Pill, Apps]);
    }
    #[test]
    fn sections_left_empty_on_purpose_are_not_arranged_again() {
        let c = Config::parse("[bar]\norder = ['pill', 'apps', 'quick']\nleft = []\nright = []\n");
        assert!(c.bar.left.is_empty() && c.bar.right.is_empty());
        assert_eq!(c.bar.align(Island::Pill), Align::Middle);
    }
    #[test]
    fn a_new_install_has_the_layout_of_this_build() {
        use Island::*;
        let c = Config::default();
        assert!(c.bar.left.is_empty() && c.bar.right.is_empty());
        assert_eq!(c.bar.order, [Pill, Weather, Apps, Disk, Memory, Cpu, Ai, Clock, Quick]);
        assert_eq!(Config::parse(""), c);
        let mut again = c.bar.clone();
        again.arrange_default();
        assert_eq!(again, c.bar);
    }
    #[test]
    fn the_tray_starts_next_to_the_clock() {
        let mut c = Config::parse("[bar]\nright = ['status']");
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.align(Island::Tray), Align::Right);
        // Moved away later, it stays there.
        c.bar.set_align(Island::Tray, Align::Left);
        c.bar.toggle_tray_pin("app:mail:1");
        assert_eq!(c.bar.align(Island::Tray), Align::Left);
    }
    #[test]
    fn an_island_is_in_one_section_only() {
        let mut c = Config::parse("[bar]\nleft = ['disk', 'disk', 'tray']\nright = ['tray', 'status']");
        assert_eq!((c.bar.left.clone(), c.bar.right.clone()), (vec![Island::Disk, Island::Tray], vec![Island::Weather, Island::Quick, Island::Clock]));
        c.bar.set_align(Island::Tray, Align::Right);
        assert_eq!((c.bar.align(Island::Tray), c.bar.align(Island::Pill)), (Align::Right, Align::Middle));
        c.bar.place(Island::Github, Some(Align::Left));
        c.bar.place(Island::Disk, None);
        assert!(c.bar.order.contains(&Island::Github) && !c.bar.order.contains(&Island::Disk));
        assert_eq!(c.bar.align(Island::Disk), Align::Left, "its section is remembered");
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert_eq!(saved, c);
    }
    #[test]
    fn start_size_typed_or_slid_stays_between_the_least_and_the_screen() {
        assert_eq!(SearchCfg::height_for(900.0, 1080.0), 900.0);
        assert_eq!(SearchCfg::height_for(5000.0, 1080.0), 1080.0, "never taller than the screen");
        assert_eq!(SearchCfg::height_for(10.0, 1080.0), SearchCfg::MIN_H);
        assert_eq!(SearchCfg::height_for(900.4, 300.0), SearchCfg::MIN_H, "a screen smaller than the least keeps the least");
        assert_eq!(SearchCfg::width_for(2000.0, 1280.0), 1280.0);
        let c = Config::parse("[search]\nstart_h = 100\nstart_w = 99999");
        assert_eq!((c.search.start_h, c.search.start_w), (SearchCfg::MIN_H, 4096.0));
    }
    #[test]
    fn round_trip() {
        let mut c = Config::default();
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.weather.town = Some(Town { name: "Łódź".into(), region: "PL".into(), lat: 51.7, lon: 19.4 });
        c.bar.pins = Some(vec!["a".into()]);
        assert!(Config::parse("[bar]\nfloating_panels = false").bar.floating_panels);
        assert!(!c.bar.order.contains(&Island::ShowDesktop));
        c.bar.order.push(Island::ShowDesktop);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }

    #[test]
    fn bar_size_has_whole_percent_steps_and_an_unscaled_default() {
        let mut c = Config::default();
        assert_eq!(c.bar.scale_percent, 100);
        for p in Bar::MIN_PERCENT..=Bar::MAX_PERCENT {
            c.bar.scale_percent = p;
            let v = c.bar.scale_position();
            assert_eq!(Bar::percent_at(v), p);
            assert_eq!(Bar::percent_at(v + 1. / Bar::STEPS), (p + 1).min(Bar::MAX_PERCENT));
            assert_eq!(Bar::percent_at(v - 1. / Bar::STEPS), (p - 1).max(Bar::MIN_PERCENT));
        }
        for (input, expected) in [(1, 70), (127, 127), (999, 150)] {
            c.bar.scale_percent = input;
            c.repair();
            assert_eq!(c.bar.scale_percent, expected);
        }
    }

    #[test]
    fn tray_pins_keep_their_order_and_their_place_on_the_bar() {
        let mut c = Config::parse("[bar]\norder = [\"status\", \"pill\", \"apps\"]");
        assert!(c.bar.tray_pins.is_empty() && !c.bar.order.contains(&Island::Tray));
        c.bar.toggle_tray_pin("app:chat:1");
        c.bar.toggle_tray_pin("guid:2222");
        assert_eq!(c.bar.tray_pins, ["app:chat:1", "guid:2222"]);
        assert!(c.bar.order.windows(2).any(|pair| pair == [Island::Tray, Island::Clock]));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.tray_pins, ["guid:2222"]);
        c.bar.order.retain(|i| *i != Island::Tray);
        c.bar.order.push(Island::Tray);
        c.bar.toggle_tray_pin("guid:2222");
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.order.last(), Some(&Island::Tray));
        assert_eq!(c.bar.order.iter().filter(|i| **i == Island::Tray).count(), 1);
    }
    #[test]
    fn languages_round_trip() {
        for lang in ["auto", "en", "pl", "ru"] {
            let c = Config::parse(&format!("[general]\nlanguage = \"{lang}\"\n"));
            assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
            assert_eq!(c.general.language, lang);
        }
        assert_eq!(Config::parse("[general]\nlanguage = \"unknown\"\n").general.language, "auto");
    }
    #[test]
    fn one_bad_value_costs_one_value() {
        let c = Config::parse("[look]\ntint = \"lots\"\nglass = \"solid\"\n[general]\nname = \"Ola\"\nsize = \"gigantic\"\n[bar]\norder = [\"cpu\", \"cpu\"]\n");
        assert_eq!((c.look.glass, c.look.tint, c.general.name.as_str(), c.general.size), (Glass::Solid, 0.62, "Ola", Size::Normal));
        for must in [Island::Pill, Island::Apps, Island::Quick] {
            assert_eq!(c.bar.order.iter().filter(|i| **i == must).count(), 1);
        }
        assert_eq!(Config::parse("not toml ["), Config::default());
    }
    #[test]
    fn claude_code_is_asked_unless_somebody_does_not_want_it() {
        assert!(Config::parse("[ai]\ncodex = false\n").ai.ask && !Config::parse("[ai]\nask = false\n").ai.ask);
    }
    #[test]
    fn limits_count_down_unless_told_otherwise() {
        let ai = |s: &str| Config::parse(s).ai;
        assert_eq!((ai("").shown(0.25), ai("[ai]\ncount = \"used\"\n").shown(0.25)), (0.75, 0.25));
    }
    #[test]
    fn a_broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("smooth-{}.toml", std::process::id()));
        std::fs::write(&p, "[look\ntint = 0.5").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        let copy = p.with_extension("broken.toml");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "[look\ntint = 0.5");
        let _ = (std::fs::remove_file(p), std::fs::remove_file(copy));
    }
    #[test]
    fn values_are_clamped() {
        let c = Config::parse("[look]\ntint = 9.0\naccent = \"red\"\n[alerts]\nseconds = 0\n");
        assert_eq!((c.look.tint, c.look.accent.as_str(), c.alerts.seconds), (0.95, "", 2));
        assert_eq!(Config::parse("[look]\naccent = \"windows\"\n").look.accent, "windows");
    }
}
