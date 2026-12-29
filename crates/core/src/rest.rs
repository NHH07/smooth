//! When the pill stops showing what is playing. A page keeps its player for as long as it is open, so a video that was paused or has
//! gone silent would stay in the pill for hours, in front of everything else. The home panel keeps it, to go on from there.
use std::time::{Duration, Instant};

/// Long enough to pause for a word with someone and go on.
const PAUSED: Duration = Duration::from_secs(10);
/// Longer than the silence between two songs or a quiet passage.
const SILENT: Duration = Duration::from_secs(20);

#[derive(Debug, Default)]
pub struct Rest {
    app: String,
    /// It has been heard since it came. Some sound cannot be listened to, and must not count as silence.
    heard: bool,
    ends: Option<Instant>,
}
impl Rest {
    /// What the player says: its app and whether it plays, or `None` without one. `true` when `ends` has changed.
    pub fn player(&mut self, now: Option<(&str, bool)>, at: Instant) -> bool {
        let was = self.ends;
        match now {
            None => *self = Rest::default(),
            Some((app, playing)) => {
                if self.app != app {
                    *self = Rest { app: app.into(), ..Default::default() };
                }
                if !playing {
                    // Silence after it was heard has to start over once it plays again.
                    self.heard = false;
                    self.ends = self.ends.or(Some(at + PAUSED));
                } else if !self.heard {
                    self.ends = None;
                }
            }
        }
        was != self.ends
    }
    /// What can be heard while it plays. `true` when `ends` has changed.
    pub fn sound(&mut self, silent: bool, at: Instant) -> bool {
        let was = self.ends;
        if !silent {
            self.heard = true;
            self.ends = None;
        } else if self.heard {
            self.ends = self.ends.or(Some(at + SILENT));
        }
        was != self.ends
    }
    /// When it leaves the pill, if it does.
    pub fn ends(&self) -> Option<Instant> {
        self.ends
    }
    pub fn over(&self, at: Instant) -> bool {
        self.ends.is_some_and(|t| t <= at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const S: Duration = Duration::from_secs(1);

    #[test]
    fn a_paused_video_leaves_and_comes_back() {
        let t = Instant::now();
        let mut r = Rest::default();
        assert!(!r.player(Some(("chrome", true)), t));
        assert!(!r.over(t + S * 3600));
        assert!(r.player(Some(("chrome", false)), t));
        // Players repeat themselves, which must not keep it there.
        assert!(!r.player(Some(("chrome", false)), t + S * 8));
        assert!(!r.over(t + S * 9) && r.over(t + S * 10));
        assert!(r.player(Some(("chrome", true)), t + S * 60));
        assert!(!r.over(t + S * 3600));
    }
    #[test]
    fn silence_counts_only_after_sound() {
        let t = Instant::now();
        let mut r = Rest::default();
        r.player(Some(("chrome", true)), t);
        assert!(!r.sound(true, t), "perhaps it cannot be heard at all");
        assert!(!r.sound(false, t + S));
        assert!(r.sound(true, t + S * 2));
        // News about the song is not sound.
        assert!(!r.player(Some(("chrome", true)), t + S * 5));
        assert!(!r.over(t + S * 21) && r.over(t + S * 22));
        assert!(r.sound(false, t + S * 30) && !r.over(t + S * 3600));
    }
    #[test]
    fn another_player_starts_afresh() {
        let t = Instant::now();
        let mut r = Rest::default();
        r.player(Some(("chrome", false)), t);
        assert!(r.player(Some(("spotify", true)), t + S * 20) && !r.over(t + S * 20));
        r.player(Some(("spotify", false)), t + S * 21);
        assert!(r.player(None, t + S * 22) && r.ends().is_none());
    }
}
