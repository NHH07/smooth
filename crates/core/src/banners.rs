//! Which banners of Windows give way to the pill, and how they come back.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// What Windows remembers about the notifications of a program. What is missing is as it is by default: on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Kept {
    pub enabled: Option<u32>,
    pub banner: Option<u32>,
    pub in_list: Option<u32>,
}
/// It is on the disk before anything is changed, so that whatever happens to us, the next one can put everything back.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ledger {
    /// The programs whose banners were switched off by us, and what was there before.
    pub off: BTreeMap<String, Option<u32>>,
    /// Those the user switched on again in the settings of Windows. They keep their banners.
    pub theirs: BTreeSet<String>,
}

/// What Windows itself has to say about safety, alarms and the like keeps its banner.
fn spared(id: &str) -> bool {
    let id = id.trim().to_lowercase();
    id.is_empty()
        || id.contains('\\')
        || id.starts_with("windows.")
        || ["sechealth", "securitycenter", "defender", "windowsalarms", "immersivecontrolpanel", "windowsupdate"].iter().any(|p| id.contains(p))
}

impl Ledger {
    /// Whether the banner of a program should be switched off now; if so, it is written down here. Not when the user has switched it
    /// off already, nor when the notification would then be seen nowhere, nor again after the user has switched it back on.
    pub fn add(&mut self, id: &str, now: Kept) -> bool {
        if spared(id) || self.off.contains_key(id) || self.theirs.contains(id) || [now.enabled, now.banner, now.in_list].contains(&Some(0)) {
            return false;
        }
        self.off.insert(id.into(), now.banner);
        true
    }
    /// What to write back for a program, `None` inside for nothing at all; `None` when the user has changed it since, which is
    /// remembered.
    pub fn back(&mut self, id: &str, now: Kept) -> Option<Option<u32>> {
        let was = self.off.remove(id)?;
        if now.banner == Some(0) {
            return Some(was);
        }
        self.theirs.insert(id.into());
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn banners_come_back_as_they_were() {
        let mut l = Ledger::default();
        let on = Kept::default();
        let off = Kept { banner: Some(0), ..on };
        assert!(l.add("App.One", on) && l.add("App.Two", Kept { banner: Some(1), ..on }));
        assert!(!l.add("App.One", on), "switched on again by the user, so it stays on");
        let saved: Ledger = serde_json::from_str(&serde_json::to_string(&l).unwrap()).unwrap();
        assert_eq!(saved, l);
        assert_eq!((l.back("App.One", off), l.back("App.Two", off)), (Some(None), Some(Some(1))));
        assert_eq!(l, Ledger::default());
        assert_eq!(l.back("App.Three", off), None, "only what is ours");
        // What the user switched on in the meantime stays on, also the next time.
        assert!(l.add("App.One", on));
        assert_eq!(l.back("App.One", Kept { banner: Some(1), ..on }), None);
        assert!(!l.add("App.One", on));
    }
    #[test]
    fn some_are_never_touched() {
        let mut l = Ledger::default();
        for id in ["", "Windows.SystemToast.BackupReminder", "Microsoft.SecHealthUI_8wekyb3d8bbwe!SecHealthUI", "Microsoft.WindowsAlarms_8wekyb3d8bbwe!App", r"..\Other"] {
            assert!(!l.add(id, Kept::default()), "{id}");
        }
        for now in [Kept { enabled: Some(0), ..Default::default() }, Kept { banner: Some(0), ..Default::default() }, Kept { in_list: Some(0), ..Default::default() }] {
            assert!(!l.add("App", now), "{now:?}");
        }
        assert_eq!(l, Ledger::default());
    }
}
