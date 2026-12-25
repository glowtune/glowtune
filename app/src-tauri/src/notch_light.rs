//! When the notch lights the top of the screen for your AI agents and
//! reminders (the drawing is in the overlay crate, `win/light.rs`).
//!
//! ```text
//!  one starts working ─► blue, spreading out + a wave
//!  one needs you      ─► amber + a wave, stays until answered (2 min at most)
//!  one is done        ─► green + a wave, gone in 3 s (unless one needs you)
//!  a reminder is up  ─► its own color + a wave, over any of those, until it's
//!                       answered (2 min at most); then back to the agents
//! ```
//!
//! The notch's thread asks [`Lights::step`] on every look. While the notch is
//! away (a full-screen app, the scene, game mode, hidden) there is no light;
//! an ask that came meanwhile lights up once the notch is back.

use std::time::{Duration, Instant};

use overlay::{LightCue, LightTone};

/// Not another wave for new work this soon after the last (a quick chat).
const WORK_WAVES: Duration = Duration::from_secs(20);
/// ...and none at all this soon after any wave.
const ANY_WAVES: Duration = Duration::from_secs(3);
/// The green light's own time: "nothing to do" doesn't cut it short.
const DONE_KEEP: Duration = Duration::from_secs(3);
/// Answered in the terminal, an ask can look open until the next step.
const ASK_KEEP: Duration = Duration::from_secs(120);
/// How long a brief bell shines.
const BRIEF_KEEP: Duration = Duration::from_secs(8);

/// The reminder on the notch right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bell {
    /// Its id and when it went off: snoozed, the same one is news again.
    pub key: (u64, u64),
    pub color: [u8; 3],
    /// Nothing on the notch to answer (the break began): shines a moment,
    /// then goes by itself.
    pub brief: bool,
}

#[derive(Default)]
pub struct Lights {
    /// What the agents were doing at the last look (None: nothing).
    seen: Option<LightTone>,
    lit: Option<(LightTone, Instant)>,
    /// This ask has had its wave.
    announced: bool,
    /// The reminder that's lit, and the last one that had its wave.
    bell: Option<(u64, u64)>,
    rang: Option<(u64, u64)>,
    last_wave: Option<Instant>,
}

impl Lights {
    /// `steady`: Ask if any agent waits for you, else Work if any works.
    /// `done`: one finished since the last look. `bell`: the reminder that's up.
    /// `Some` = tell the overlay.
    pub fn step(
        &mut self,
        steady: Option<LightTone>,
        done: bool,
        bell: Option<Bell>,
        visible: bool,
        waves: bool,
        now: Instant,
    ) -> Option<Option<LightCue>> {
        if steady != Some(LightTone::Ask) {
            self.announced = false;
        }
        if !visible {
            // A moment nobody could see is gone; a reminder waits.
            if let Some(b) = bell.filter(|b| b.brief) {
                self.rang = Some(b.key);
            }
            // Work that starts now is old news later; an ask isn't.
            self.seen = steady.filter(|t| *t != LightTone::Ask);
            self.bell = None;
            return self.lit.take().map(|_| None);
        }
        // A brief one that has had its time counts as answered.
        let bell = bell.filter(|b| {
            !b.brief
                || self.rang != Some(b.key)
                || (self.bell == Some(b.key)
                    && self.lit.is_some_and(|(_, at)| now - at < BRIEF_KEEP))
        });
        if let Some(bell) = bell {
            if self.bell == Some(bell.key) {
                if self.lit.is_some_and(|(_, at)| now - at > ASK_KEEP) {
                    self.lit = None;
                    return Some(None);
                }
                return None;
            }
            self.bell = Some(bell.key);
            let fresh = self.rang.replace(bell.key) != Some(bell.key);
            // It's the point of a reminder: its wave waits for no other.
            let wave = waves && fresh;
            if wave {
                self.last_wave = Some(now);
            }
            let tone = LightTone::Bell(bell.color);
            self.lit = Some((tone, now));
            return Some(Some(LightCue { tone, fresh, wave }));
        }
        if self.bell.take().is_some() {
            // Answered. Agents still at work are old news; an ask isn't.
            self.seen = steady.filter(|t| *t != LightTone::Ask);
            let lit = self.lit.take().is_some();
            if !done && steady != Some(LightTone::Ask) {
                return lit.then_some(None);
            }
        }
        if done && steady != Some(LightTone::Ask) {
            self.seen = steady;
            return Some(Some(self.cue(LightTone::Done, true, waves, now)));
        }
        if steady == self.seen {
            let (tone, since) = self.lit?;
            if tone == LightTone::Ask && now.duration_since(since) > ASK_KEEP {
                self.lit = None;
                return Some(None);
            }
            return None;
        }
        let before = std::mem::replace(&mut self.seen, steady);
        match steady {
            Some(LightTone::Ask) => {
                let fresh = !std::mem::replace(&mut self.announced, true);
                Some(Some(self.cue(LightTone::Ask, fresh, waves, now)))
            }
            Some(tone) => {
                // Back to work after an answer: the light only changes colour.
                let fresh = before != Some(LightTone::Ask);
                let quiet = self.last_wave.is_some_and(|t| now - t < WORK_WAVES);
                Some(Some(self.cue(tone, fresh, waves && !quiet, now)))
            }
            None => {
                let (tone, since) = self.lit?;
                if tone == LightTone::Done && now.duration_since(since) < DONE_KEEP {
                    return None;
                }
                self.lit = None;
                Some(None)
            }
        }
    }

    fn cue(&mut self, tone: LightTone, fresh: bool, waves: bool, now: Instant) -> LightCue {
        let wave = waves && fresh && self.last_wave.is_none_or(|t| now - t >= ANY_WAVES);
        if wave {
            self.last_wave = Some(now);
        }
        self.lit = Some((tone, now));
        LightCue { tone, fresh, wave }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use LightTone::{Ask, Done, Work};

    const RED: Bell = Bell {
        key: (7, 1000),
        color: [255, 0, 0],
        brief: false,
    };

    fn cue(tone: LightTone, fresh: bool, wave: bool) -> Option<Option<LightCue>> {
        Some(Some(LightCue { tone, fresh, wave }))
    }

    #[test]
    fn a_turn_of_work_lights_up_waits_and_ends_green() {
        let (mut l, t) = (Lights::default(), Instant::now());
        let at = |s| t + Duration::from_secs(s);
        assert_eq!(l.step(None, false, None, true, true, at(0)), None);
        assert_eq!(
            l.step(Some(Work), false, None, true, true, at(1)),
            cue(Work, true, true)
        );
        assert_eq!(l.step(Some(Work), false, None, true, true, at(2)), None);
        assert_eq!(
            l.step(Some(Ask), false, None, true, true, at(9)),
            cue(Ask, true, true)
        );
        // Answered: blue again, without a second wave.
        assert_eq!(
            l.step(Some(Work), false, None, true, true, at(15)),
            cue(Work, false, false)
        );
        assert_eq!(
            l.step(None, true, None, true, true, at(30)),
            cue(Done, true, true)
        );
        // The green light ends by itself.
        assert_eq!(l.step(None, false, None, true, true, at(31)), None);
    }

    #[test]
    fn waves_keep_their_distance_and_can_be_off() {
        let (mut l, t) = (Lights::default(), Instant::now());
        let at = |s| t + Duration::from_secs(s);
        l.step(Some(Work), false, None, true, true, at(0));
        assert_eq!(
            l.step(None, true, None, true, true, at(2)),
            cue(Done, true, false)
        );
        // New work inside 20 s of the last wave: the line only.
        assert_eq!(
            l.step(Some(Work), false, None, true, true, at(12)),
            cue(Work, true, false)
        );
        assert_eq!(
            l.step(Some(Ask), false, None, true, false, at(60)),
            cue(Ask, true, false)
        );
    }

    #[test]
    fn an_ask_waits_for_the_notch_to_come_back() {
        let (mut l, t) = (Lights::default(), Instant::now());
        let at = |s| t + Duration::from_secs(s);
        l.step(Some(Work), false, None, true, true, at(0));
        assert_eq!(
            l.step(Some(Work), false, None, false, true, at(1)),
            Some(None)
        );
        assert_eq!(l.step(Some(Ask), false, None, false, true, at(5)), None);
        assert_eq!(
            l.step(Some(Ask), false, None, true, true, at(9)),
            cue(Ask, true, true)
        );
        // Away and back with the same ask: there again, but no news.
        assert_eq!(
            l.step(Some(Ask), false, None, false, true, at(10)),
            Some(None)
        );
        assert_eq!(
            l.step(Some(Ask), false, None, true, true, at(20)),
            cue(Ask, false, false)
        );
        // Work that went on meanwhile says nothing.
        l.step(Some(Work), false, None, false, true, at(30));
        assert_eq!(l.step(Some(Work), false, None, true, true, at(40)), None);
    }

    #[test]
    fn a_reminder_goes_first_and_hands_back() {
        let (mut l, t) = (Lights::default(), Instant::now());
        let at = |s| t + Duration::from_secs(s);
        let red = LightTone::Bell(RED.color);
        l.step(Some(Work), false, None, true, true, at(0));
        // Right after an agent's wave, and still with its own.
        assert_eq!(
            l.step(Some(Work), false, Some(RED), true, true, at(1)),
            cue(red, true, true)
        );
        assert_eq!(l.step(None, true, Some(RED), true, true, at(2)), None);
        // An agent asks meanwhile: its turn comes once this is answered.
        assert_eq!(l.step(Some(Ask), false, Some(RED), true, true, at(3)), None);
        assert_eq!(
            l.step(Some(Ask), false, None, true, true, at(9)),
            cue(Ask, true, true)
        );
        // The next one in the same color is news, and an ask that has had its
        // wave comes back without another.
        let next = Bell {
            key: (8, 2000),
            ..RED
        };
        assert_eq!(
            l.step(Some(Ask), false, Some(next), true, true, at(20)),
            cue(red, true, true)
        );
        assert_eq!(
            l.step(Some(Ask), false, None, true, true, at(30)),
            cue(Ask, false, false)
        );
        // Snoozed, it's news again; answered with agents at work: just dark.
        let later = Bell {
            key: (8, 9000),
            ..RED
        };
        assert_eq!(
            l.step(Some(Work), false, Some(later), true, false, at(40)),
            cue(red, true, false)
        );
        assert_eq!(
            l.step(Some(Work), false, None, true, true, at(50)),
            Some(None)
        );
        assert_eq!(l.step(Some(Work), false, None, true, true, at(51)), None);
    }

    #[test]
    fn a_brief_one_goes_by_itself_and_agents_shine_on() {
        let t = Instant::now();
        let at = |s| t + Duration::from_secs(s);
        let red = LightTone::Bell(RED.color);
        let brief = Some(Bell { brief: true, ..RED });
        let mut l = Lights::default();
        assert_eq!(
            l.step(None, false, brief, true, true, at(0)),
            cue(red, true, true)
        );
        assert_eq!(l.step(None, false, brief, true, true, at(5)), None);
        assert_eq!(l.step(None, false, brief, true, true, at(8)), Some(None));
        assert_eq!(l.step(None, false, brief, true, true, at(9)), None);
        // The break goes on; agents have the light again.
        assert_eq!(
            l.step(Some(Work), false, brief, true, true, at(30)),
            cue(Work, true, true)
        );
        // In a game when it came: not caught up on later.
        let mut l = Lights::default();
        assert_eq!(l.step(None, false, brief, false, true, at(0)), None);
        assert_eq!(l.step(None, false, brief, true, true, at(60)), None);
    }

    #[test]
    fn a_reminder_waits_for_the_notch_and_doesnt_glow_forever() {
        let (mut l, t) = (Lights::default(), Instant::now());
        let at = |s| t + Duration::from_secs(s);
        let red = LightTone::Bell(RED.color);
        assert_eq!(l.step(None, false, Some(RED), false, true, at(0)), None);
        assert_eq!(
            l.step(None, false, Some(RED), true, true, at(5)),
            cue(red, true, true)
        );
        // Away and back: there again, but no news.
        assert_eq!(
            l.step(None, false, Some(RED), false, true, at(6)),
            Some(None)
        );
        assert_eq!(
            l.step(None, false, Some(RED), true, true, at(9)),
            cue(red, false, false)
        );
        assert_eq!(
            l.step(None, false, Some(RED), true, true, at(130)),
            Some(None)
        );
        assert_eq!(l.step(None, false, Some(RED), true, true, at(131)), None);
        // Answered long after: nothing to put out, and "done" still shows.
        assert_eq!(
            l.step(None, true, None, true, true, at(300)),
            cue(Done, true, true)
        );
    }

    #[test]
    fn an_ask_outranks_done_and_doesnt_glow_forever() {
        let (mut l, t) = (Lights::default(), Instant::now());
        let at = |s| t + Duration::from_secs(s);
        l.step(Some(Ask), false, None, true, true, at(0));
        assert_eq!(l.step(Some(Ask), true, None, true, true, at(10)), None);
        assert_eq!(
            l.step(Some(Ask), false, None, true, true, at(121)),
            Some(None)
        );
        assert_eq!(l.step(Some(Ask), false, None, true, true, at(122)), None);
    }
}
