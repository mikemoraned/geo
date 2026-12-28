use std::num::NonZeroUsize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Showing {
    Live,
    Replay(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kiosk {
    journeys: NonZeroUsize,
    showing: Showing,
}

impl Kiosk {
    pub fn new(journeys: NonZeroUsize) -> Self {
        Self {
            journeys,
            showing: Showing::Live,
        }
    }

    pub fn showing(&self) -> Showing {
        self.showing
    }

    pub fn advance(&mut self) -> Showing {
        self.showing = match self.showing {
            Showing::Live => Showing::Replay(0),
            Showing::Replay(journey) => {
                if journey + 1 == self.journeys.get() {
                    Showing::Live
                } else {
                    Showing::Replay(journey + 1)
                }
            }
        };
        self.showing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: NonZeroUsize = NonZeroUsize::new(1).unwrap();
    const THREE: NonZeroUsize = NonZeroUsize::new(3).unwrap();

    #[test]
    fn a_kiosk_starts_on_live_data() {
        assert_eq!(Kiosk::new(THREE).showing(), Showing::Live);
    }

    #[test]
    fn advancing_plays_each_replay_in_turn_then_returns_to_live_data() {
        let mut kiosk = Kiosk::new(THREE);

        let shown: Vec<Showing> = (0..5).map(|_| kiosk.advance()).collect();

        assert_eq!(
            shown,
            [
                Showing::Replay(0),
                Showing::Replay(1),
                Showing::Replay(2),
                Showing::Live,
                Showing::Replay(0),
            ]
        );
    }

    #[test]
    fn with_one_replay_a_kiosk_alternates_between_it_and_live_data() {
        let mut kiosk = Kiosk::new(ONE);

        let shown: Vec<Showing> = (0..3).map(|_| kiosk.advance()).collect();

        assert_eq!(
            shown,
            [Showing::Replay(0), Showing::Live, Showing::Replay(0)]
        );
    }

    #[test]
    fn advance_and_showing_agree() {
        let mut kiosk = Kiosk::new(THREE);

        let advanced = kiosk.advance();

        assert_eq!(kiosk.showing(), advanced);
    }
}
