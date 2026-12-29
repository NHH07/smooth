//! Keeps the banners of Windows away while the pill tells the same. For every program Windows has a value that says whether it may show
//! one. Without the banner the notification still comes to the list that `notify` reads, and the next one already obeys.
use crate::util::{data_dir, reg_delete, reg_keys, reg_set_u32, reg_u32};
use smooth_core::banners::{Kept, Ledger};
use smooth_core::store;
use std::path::PathBuf;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;

const LIST: &str = r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings";
const BANNER: &str = "ShowBanner";

fn note() -> PathBuf {
    data_dir().join("banners.json")
}
fn path(id: &str) -> String {
    format!("{LIST}\\{id}")
}
fn kept(id: &str) -> Kept {
    let get = |name| reg_u32(HKEY_CURRENT_USER, &path(id), name);
    Kept { enabled: get("Enabled"), banner: get(BANNER), in_list: get("ShowInActionCenter") }
}

/// Switch them off for every program Windows knows, and for `more`. Safe to call again for new ones.
pub fn hide<'a>(more: impl IntoIterator<Item = &'a str>) {
    let mut ledger: Ledger = store::load(&note());
    let all = reg_keys(HKEY_CURRENT_USER, LIST).into_iter().chain(more.into_iter().map(String::from));
    let new: Vec<String> = all.filter(|id| ledger.add(id, kept(id))).collect();
    // Without a note there would be no way back.
    if new.is_empty() || store::save(&note(), &ledger).is_err() {
        return;
    }
    for id in new {
        let _ = reg_set_u32(HKEY_CURRENT_USER, &path(&id), BANNER, 0);
    }
}
/// Put everything back. Safe to call at any time, from any process.
pub fn restore() {
    if !note().exists() {
        return;
    }
    let mut ledger: Ledger = store::load(&note());
    let was = ledger.off.clone();
    for id in was.keys() {
        match ledger.back(id, kept(id)) {
            Some(Some(v)) if reg_set_u32(HKEY_CURRENT_USER, &path(id), BANNER, v).is_err() => {
                // The next one tries again.
                ledger.off.insert(id.clone(), Some(v));
            }
            Some(None) => reg_delete(HKEY_CURRENT_USER, &path(id), BANNER),
            _ => {}
        }
    }
    if ledger == Ledger::default() {
        let _ = std::fs::remove_file(note());
    } else if !was.is_empty() {
        let _ = store::save(&note(), &ledger);
    }
}
