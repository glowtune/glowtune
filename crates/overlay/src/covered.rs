//! Which screens a full-screen game or video covers, without flicker.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

type Screen = (i32, i32);

/// How long a screen must stay clear before anything shows on it again.
const CLEAR_FOR: Duration = Duration::from_millis(1500);

/// What is known about one screen.
#[derive(Default)]
struct Cover {
    /// The full-screen window seen in front there.
    window: Option<isize>,
    /// When it last covered the screen.
    last: Option<Instant>,
}

impl Cover {
    /// `front` = the full-screen window in front on this screen, if any;
    /// `fills` = does this one still fill the screen, behind the focus?
    fn look(&mut self, front: Option<isize>, fills: impl Fn(isize) -> bool, now: Instant) -> bool {
        if front.is_some() {
            self.window = front;
        } else if !self.window.is_some_and(fills) {
            self.window = None;
        }
        if self.window.is_some() {
            self.last = Some(now);
        }
        self.last
            .is_some_and(|t| now.saturating_duration_since(t) < CLEAR_FOR)
    }
}

pub(crate) fn look(screen: Screen) -> bool {
    static COVERS: Mutex<Option<HashMap<Screen, Cover>>> = Mutex::new(None);
    let front = crate::win::fullscreen_front()
        .filter(|(_, on)| *on == screen)
        .map(|(window, _)| window);
    let Ok(mut covers) = COVERS.lock() else {
        return front.is_some();
    };
    covers
        .get_or_insert_default()
        .entry(screen)
        .or_default()
        .look(
            front,
            |w| crate::win::still_fills(w, screen),
            Instant::now(),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAME: isize = 7;

    #[test]
    fn a_game_covers_at_once_and_clears_after_a_moment() {
        let (mut c, t) = (Cover::default(), Instant::now());
        let ms = |n| t + Duration::from_millis(n);
        let gone = |_| false;
        assert!(!c.look(None, gone, t));
        assert!(c.look(Some(GAME), gone, ms(400)));
        // Its launch windows come and go: no flicker.
        assert!(c.look(None, gone, ms(800)));
        assert!(c.look(Some(GAME + 1), gone, ms(1200)));
        assert!(c.look(None, gone, ms(2600)));
        // Really gone.
        assert!(!c.look(None, gone, ms(2700)));
        assert!(!c.look(None, gone, ms(9000)));
    }

    #[test]
    fn focus_on_another_screen_keeps_it_covered() {
        let (mut c, t) = (Cover::default(), Instant::now());
        let secs = |n| t + Duration::from_secs(n);
        assert!(c.look(Some(GAME), |_| false, t));
        // Minutes on the other screen, with the game still showing here.
        assert!(c.look(None, |w| w == GAME, secs(60)));
        assert!(c.look(None, |w| w == GAME, secs(300)));
        // Minimized, or another window opened over it.
        assert!(c.look(None, |_| false, secs(301)));
        assert!(!c.look(None, |_| false, secs(302)));
        // It isn't remembered after that.
        assert!(!c.look(None, |w| w == GAME, secs(303)));
    }
}
