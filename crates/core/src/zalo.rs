//! Zalo tells Windows nothing about a message: it draws a small window of its own in the corner. What that window looks like, and when
//! it may give way to the pill. It is known by its size and its place alone. What is written in it is never read.
use crate::Rect;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Program {
    Chat,
    /// Runs all the time, so that it runs says nothing about a call.
    Call,
}
/// Which program of Zalo this file is.
pub fn program(path: &str) -> Option<Program> {
    let low = path.replace('/', "\\").to_lowercase();
    if !low.contains("\\programs\\zalo\\") {
        return None;
    }
    match low.rsplit('\\').next()? {
        "zalo.exe" => Some(Program::Chat),
        "zalocall.exe" => Some(Program::Call),
        _ => None,
    }
}

/// A window that was just shown, in pixels.
#[derive(Clone, Debug)]
pub struct Window {
    pub program: Program,
    pub class: String,
    pub style: u32,
    pub ex_style: u32,
    pub owned: bool,
    pub scale: f32,
    pub r: Rect,
    pub screen: Rect,
    /// The screen without what is docked to its edges.
    pub work: Rect,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    /// The small one that tells of a message.
    Message,
    /// Somebody may be calling.
    Call,
    /// Another window of the chat. A call could begin in one.
    Other,
    Nothing,
}

const CLASS: &str = "Chrome_WidgetWin_1";
const SIZE: (f32, f32) = (352.0, 82.0);
const STYLE: u32 = 0x0402_0000;
const EX_STYLE: u32 = 0x0020_0008;
const VISIBLE: u32 = 0x1000_0000;
const TOPMOST: u32 = 0x8;
const CLICK_THROUGH: u32 = 0x20;

pub fn sign(w: &Window) -> Sign {
    let (r, k) = (w.r, w.scale);
    let near = |a: f32, b: f32, by: f32| (a - b).abs() <= by;
    let corner = [w.work, w.screen].iter().any(|a| near(a.right(), r.right(), 16.0 * k) && near(a.bottom(), r.bottom(), 16.0 * k));
    let small = near(r.w, SIZE.0 * k, 2.0) && near(r.h, SIZE.1 * k, 2.0);
    if w.program == Program::Chat && w.class == CLASS && !w.owned && w.style & !VISIBLE == STYLE && w.ex_style == EX_STYLE && small && corner {
        return Sign::Message;
    }
    let seen = r.right() > w.screen.x && r.x < w.screen.right() && r.bottom() > w.screen.y && r.y < w.screen.bottom();
    if !seen || w.ex_style & CLICK_THROUGH != 0 {
        return Sign::Nothing;
    }
    match w.program {
        Program::Call if r.w >= 40.0 * k && r.h >= 40.0 * k => Sign::Call,
        Program::Chat if r.w >= 200.0 * k && r.h >= 60.0 * k => {
            if w.ex_style & TOPMOST != 0 {
                Sign::Call
            } else {
                Sign::Other
            }
        }
        _ => Sign::Nothing,
    }
}

/// How long Zalo itself leaves its window there, about.
const SHOWN: Duration = Duration::from_secs(9);
/// Shown again as soon as this, Zalo insists.
const INSISTS: Duration = Duration::from_millis(250);
const AFTER_CALL: Duration = Duration::from_secs(30);
const AFTER_OTHER: Duration = Duration::from_secs(10);

/// What was hidden, and what speaks against hiding the next one: nobody should miss a call.
#[derive(Default)]
pub struct Book {
    held: Option<(isize, Instant)>,
    call: Option<Instant>,
    other: Option<Instant>,
    leave: Option<Instant>,
}
impl Book {
    /// The window for messages was shown: may it be hidden?
    pub fn message(&mut self, win: isize, now: Instant) -> bool {
        let since = |t: Option<Instant>, d: Duration| t.is_some_and(|t| now.saturating_duration_since(t) < d);
        if since(self.call, AFTER_CALL) || since(self.other, AFTER_OTHER) || since(self.leave, SHOWN) {
            return false;
        }
        if self.held.is_some_and(|(w, t)| w == win && since(Some(t), INSISTS)) {
            (self.held, self.leave) = (None, Some(now));
            return false;
        }
        self.held = Some((win, now));
        true
    }
    /// Another window of Zalo was shown. Returns the hidden one when it has to come back.
    pub fn saw(&mut self, sign: Sign, now: Instant) -> Option<isize> {
        match sign {
            Sign::Call => {
                self.call = Some(now);
                self.held.take().filter(|(_, t)| now.saturating_duration_since(*t) < SHOWN).map(|h| h.0)
            }
            Sign::Other => {
                self.other = Some(now);
                None
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rect;

    fn popup() -> Window {
        let screen = rect(0.0, 0.0, 2560.0, 1440.0);
        Window { program: Program::Chat, class: CLASS.into(), style: STYLE | VISIBLE, ex_style: EX_STYLE, owned: false, scale: 1.0, r: rect(2203.0, 1353.0, 352.0, 82.0), screen, work: screen }
    }
    #[test]
    fn programs_are_known_by_where_they_are() {
        assert_eq!(program(r"C:\Users\a\AppData\Local\Programs\Zalo\Zalo-26.12.10\Zalo.exe"), Some(Program::Chat));
        assert_eq!(program(r"C:\Users\a\AppData\Local\Programs\Zalo\Zalo-26.12.10\plugins\capture\ZaloCall.exe"), Some(Program::Call));
        assert_eq!([program(r"C:\Temp\Zalo.exe"), program(r"C:\x\Programs\Zalo\other.exe"), program("")], [None, None, None]);
    }
    #[test]
    fn only_the_small_window_in_the_corner_is_a_message() {
        assert_eq!(sign(&popup()), Sign::Message);
        let screen = rect(-1920.0, 0.0, 1920.0, 1200.0);
        let left = Window { r: rect(-1.0 - 528.0, 1200.0 - 48.0 - 123.0, 528.0, 123.0), screen, work: rect(-1920.0, 0.0, 1920.0, 1152.0), scale: 1.5, ..popup() };
        assert_eq!(sign(&left), Sign::Message, "another screen, at 150 %, above the taskbar");
        assert_eq!(sign(&Window { r: rect(100.0, 100.0, 352.0, 82.0), ..popup() }), Sign::Call, "elsewhere it may be anything");
        assert_eq!(sign(&Window { r: rect(2160.0, 1140.0, 400.0, 300.0), ..popup() }), Sign::Call);
        assert_eq!(sign(&Window { r: rect(200.0, 100.0, 1091.0, 1084.0), ex_style: 0x0028_0100, ..popup() }), Sign::Other);
        assert_eq!(sign(&Window { program: Program::Call, r: rect(200.0, 100.0, 300.0, 400.0), ..popup() }), Sign::Call);
        assert_eq!(sign(&Window { r: rect(-9000.0, 0.0, 800.0, 600.0), ..popup() }), Sign::Nothing, "off the screen");
        assert_eq!(sign(&Window { r: rect(200.0, 100.0, 20.0, 20.0), ..popup() }), Sign::Nothing);
    }
    #[test]
    fn messages_give_way_but_never_during_a_call() {
        let (t, s) = (Instant::now(), Duration::from_secs);
        let mut b = Book::default();
        assert!(b.message(1, t) && b.message(1, t + s(2)), "one message after the other");
        assert_eq!(b.saw(Sign::Call, t + s(3)), Some(1), "what was hidden may have been the call");
        assert_eq!(b.saw(Sign::Call, t + s(4)), None);
        assert!(!b.message(1, t + s(20)));
        assert!(b.message(1, t + s(40)));
        assert_eq!(b.saw(Sign::Call, t + s(60)), None, "too late, Zalo would have taken it away itself");
        let mut b = Book::default();
        assert_eq!(b.saw(Sign::Other, t), None);
        assert!(!b.message(1, t + s(5)) && b.message(1, t + s(11)));
    }
    #[test]
    fn a_window_that_comes_back_at_once_is_left_alone() {
        let (t, ms) = (Instant::now(), Duration::from_millis);
        let mut b = Book::default();
        assert!(b.message(1, t));
        assert!(!b.message(1, t + ms(100)) && !b.message(1, t + ms(5000)));
        assert!(b.message(1, t + ms(9200)));
    }
}
