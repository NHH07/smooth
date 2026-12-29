//! Hears of the small window Zalo shows for a message, and puts it away; see `smooth_core::zalo`. Hidden, not closed or moved: Zalo
//! shows it again for the next message, whether we are there or not.
use crate::util::{hwnd, process_path};
use crate::wins::{class, cloaked};
use crate::Post;
use smooth_core::zalo::{program, sign, Book, Program, Sign, Window};
use std::cell::RefCell;
use std::sync::mpsc::channel;
use std::time::Instant;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::*;

fn pid(h: HWND) -> u32 {
    let mut p = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut p)) };
    p
}
fn whose(h: HWND) -> Option<Program> {
    program(&process_path(pid(h))?)
}
/// The user is in Zalo right now, so nobody has to be told.
pub fn in_front() -> bool {
    whose(unsafe { GetForegroundWindow() }).is_some()
}

fn window(h: HWND, program: Program) -> Option<Window> {
    let of = |r: RECT| smooth_core::rect(r.left as f32, r.top as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32);
    unsafe {
        let mut r = RECT::default();
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        GetWindowRect(h, &mut r).ok()?;
        GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m).ok().ok()?;
        Some(Window {
            program,
            class: class(h),
            style: GetWindowLongPtrW(h, GWL_STYLE) as u32,
            ex_style: GetWindowLongPtrW(h, GWL_EXSTYLE) as u32,
            owned: GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid()),
            scale: GetDpiForWindow(h).max(96) as f32 / 96.0,
            r: of(r),
            screen: of(m.rcMonitor),
            work: of(m.rcWork),
        })
    }
}

thread_local! {
    static STATE: RefCell<Option<(Book, Post<()>)>> = const { RefCell::new(None) };
}
unsafe extern "system" fn shown(_: HWINEVENTHOOK, _: u32, h: HWND, object: i32, child: i32, _: u32, _: u32) {
    if object != OBJID_WINDOW.0 || child != 0 || unsafe { GetAncestor(h, GA_ROOT) } != h {
        return;
    }
    // Windows of every program come by here, so ask what is cheap first.
    if !unsafe { IsWindowVisible(h) }.as_bool() || cloaked(h) {
        return;
    }
    let Some(w) = whose(h).and_then(|p| window(h, p)) else { return };
    let (sign, now) = (sign(&w), Instant::now());
    STATE.with_borrow_mut(|s| {
        let Some((book, post)) = s else { return };
        if sign == Sign::Message {
            if !in_front() && book.message(h.0 as isize, now) && unsafe { ShowWindowAsync(h, SW_HIDE) }.as_bool() {
                post(());
            }
        } else if let Some(back) = book.saw(sign, now).map(hwnd) {
            if whose(back) == Some(Program::Chat) {
                let _ = unsafe { ShowWindowAsync(back, SW_SHOWNA) };
            }
        }
    });
}

/// Listens until it is dropped.
pub struct Watch(u32);
impl Drop for Watch {
    fn drop(&mut self) {
        let _ = unsafe { PostThreadMessageW(self.0, WM_QUIT, WPARAM(0), LPARAM(0)) };
    }
}
/// `post` is told of every message whose window was put away.
pub fn start(post: Post<()>) -> Option<Watch> {
    let (tx, rx) = channel();
    crate::util::thread("zalo", move || unsafe {
        let mut m = MSG::default();
        // From here on it has a queue, and can be told to end.
        let _ = PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE);
        STATE.set(Some((Book::default(), post)));
        let hook = SetWinEventHook(EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW, None, Some(shown), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
        let _ = tx.send(GetCurrentThreadId());
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            DispatchMessageW(&m);
        }
        let _ = UnhookWinEvent(hook);
    });
    rx.recv().ok().map(Watch)
}
