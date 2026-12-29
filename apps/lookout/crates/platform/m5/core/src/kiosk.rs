use std::num::NonZeroUsize;
use std::time::{Duration, Instant};

const JOURNEY_SPAN: Duration = Duration::from_secs(120);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Showing {
    Live,
    Replay(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cue {
    Reset,
    Replay(Replayed),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Replayed {
    pub journey: usize,
    pub sample: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Live,
    Replay {
        journey: usize,
        started: Instant,
        sent: Option<usize>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kiosk {
    samples: Vec<NonZeroUsize>,
    state: State,
    reset_due: bool,
}

impl Kiosk {
    pub fn new(samples: Vec<NonZeroUsize>) -> Option<Self> {
        if samples.is_empty() {
            None
        } else {
            Some(Self {
                samples,
                state: State::Live,
                reset_due: false,
            })
        }
    }

    pub fn showing(&self) -> Showing {
        match self.state {
            State::Live => Showing::Live,
            State::Replay { journey, .. } => Showing::Replay(journey),
        }
    }

    pub fn label(&self) -> Option<String> {
        match self.showing() {
            Showing::Live => None,
            Showing::Replay(journey) => {
                Some(format!("replay {}/{}", journey + 1, self.samples.len()))
            }
        }
    }

    pub fn advance(&mut self, now: Instant) -> Showing {
        self.state = match self.state {
            State::Live => start(0, now),
            State::Replay { journey, .. } => {
                if journey + 1 == self.samples.len() {
                    State::Live
                } else {
                    start(journey + 1, now)
                }
            }
        };
        self.reset_due = true;
        self.showing()
    }

    pub fn due(&mut self, now: Instant) -> Option<Cue> {
        if self.journey_over(now) {
            self.advance(now);
        }
        if self.reset_due {
            self.reset_due = false;
            return Some(Cue::Reset);
        }

        let State::Replay {
            journey,
            started,
            sent,
        } = &mut self.state
        else {
            return None;
        };
        let sample = sample_at(now.duration_since(*started), self.samples[*journey]);
        if *sent == Some(sample) {
            return None;
        }
        *sent = Some(sample);

        Some(Cue::Replay(Replayed {
            journey: *journey,
            sample,
        }))
    }

    fn journey_over(&self, now: Instant) -> bool {
        match self.state {
            State::Live => false,
            State::Replay { started, .. } => now.duration_since(started) >= JOURNEY_SPAN,
        }
    }
}

fn sample_at(elapsed: Duration, samples: NonZeroUsize) -> usize {
    (elapsed.as_millis() * samples.get() as u128 / JOURNEY_SPAN.as_millis()) as usize
}

fn start(journey: usize, now: Instant) -> State {
    State::Replay {
        journey,
        started: now,
        sent: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kiosk(samples: &[usize]) -> Kiosk {
        Kiosk::new(
            samples
                .iter()
                .map(|&count| NonZeroUsize::new(count).unwrap())
                .collect(),
        )
        .unwrap()
    }

    fn secs(seconds: u64) -> Duration {
        Duration::from_secs(seconds)
    }

    fn replayed(journey: usize, sample: usize) -> Option<Cue> {
        Some(Cue::Replay(Replayed { journey, sample }))
    }

    fn pressed(kiosk: &mut Kiosk, at: Instant) {
        kiosk.advance(at);
        assert_eq!(kiosk.due(at), Some(Cue::Reset));
    }

    #[test]
    fn with_no_journeys_there_is_no_kiosk() {
        assert_eq!(Kiosk::new(Vec::new()), None);
    }

    #[test]
    fn a_kiosk_starts_on_live_data() {
        assert_eq!(kiosk(&[4, 4, 4]).showing(), Showing::Live);
    }

    #[test]
    fn advancing_plays_each_replay_in_turn_then_returns_to_live_data() {
        let mut kiosk = kiosk(&[4, 4, 4]);
        let now = Instant::now();

        let shown: Vec<Showing> = (0..5).map(|_| kiosk.advance(now)).collect();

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
        let mut kiosk = kiosk(&[4]);
        let now = Instant::now();

        let shown: Vec<Showing> = (0..3).map(|_| kiosk.advance(now)).collect();

        assert_eq!(
            shown,
            [Showing::Replay(0), Showing::Live, Showing::Replay(0)]
        );
    }

    #[test]
    fn advance_and_showing_agree() {
        let mut kiosk = kiosk(&[4, 4, 4]);

        let advanced = kiosk.advance(Instant::now());

        assert_eq!(kiosk.showing(), advanced);
    }

    #[test]
    fn live_data_has_no_label() {
        assert_eq!(kiosk(&[4, 4, 4]).label(), None);
    }

    #[test]
    fn a_replay_is_labelled_with_its_place_among_the_journeys() {
        let mut kiosk = kiosk(&[4, 4, 4]);
        let now = Instant::now();

        kiosk.advance(now);
        assert_eq!(kiosk.label().as_deref(), Some("replay 1/3"));
        kiosk.advance(now);
        kiosk.advance(now);
        assert_eq!(kiosk.label().as_deref(), Some("replay 3/3"));
    }

    #[test]
    fn live_data_has_nothing_due_until_a_press() {
        let mut kiosk = kiosk(&[4]);

        assert_eq!(kiosk.due(Instant::now()), None);
    }

    #[test]
    fn a_journey_resets_before_its_first_sample() {
        let mut kiosk = kiosk(&[4]);
        let start = Instant::now();
        kiosk.advance(start);

        assert_eq!(kiosk.due(start), Some(Cue::Reset));
        assert_eq!(kiosk.due(start), replayed(0, 0));
    }

    #[test]
    fn returning_to_live_data_resets_once() {
        let mut kiosk = kiosk(&[4]);
        let start = Instant::now();
        pressed(&mut kiosk, start);

        kiosk.advance(start + secs(10));

        assert_eq!(kiosk.due(start + secs(10)), Some(Cue::Reset));
        assert_eq!(kiosk.due(start + secs(11)), None);
    }

    #[test]
    fn a_journey_of_four_samples_moves_on_every_thirty_seconds() {
        let mut kiosk = kiosk(&[4]);
        let start = Instant::now();
        pressed(&mut kiosk, start);

        let due: Vec<Option<Cue>> = [0, 29, 30, 60, 90, 119]
            .into_iter()
            .map(|seconds| kiosk.due(start + secs(seconds)))
            .collect();

        assert_eq!(
            due,
            [
                replayed(0, 0),
                None,
                replayed(0, 1),
                replayed(0, 2),
                replayed(0, 3),
                None,
            ]
        );
    }

    #[test]
    fn a_sample_is_due_once() {
        let mut kiosk = kiosk(&[4]);
        let start = Instant::now();
        pressed(&mut kiosk, start);
        kiosk.due(start + secs(30));

        assert_eq!(kiosk.due(start + secs(31)), None);
    }

    #[test]
    fn a_late_look_skips_to_the_latest_sample_due() {
        let mut kiosk = kiosk(&[4]);
        let start = Instant::now();
        pressed(&mut kiosk, start);
        kiosk.due(start);

        assert_eq!(kiosk.due(start + secs(95)), replayed(0, 3));
    }

    #[test]
    fn after_two_minutes_the_next_journey_resets_then_starts() {
        let mut kiosk = kiosk(&[4, 2]);
        let start = Instant::now();
        pressed(&mut kiosk, start);

        assert_eq!(kiosk.due(start + secs(120)), Some(Cue::Reset));
        assert_eq!(kiosk.showing(), Showing::Replay(1));
        assert_eq!(kiosk.due(start + secs(120)), replayed(1, 0));
        assert_eq!(kiosk.due(start + secs(179)), None);
        assert_eq!(kiosk.due(start + secs(180)), replayed(1, 1));
    }

    #[test]
    fn after_the_last_journey_live_data_returns_with_a_reset() {
        let mut kiosk = kiosk(&[4, 2]);
        let start = Instant::now();
        pressed(&mut kiosk, start);
        kiosk.due(start + secs(120));
        kiosk.due(start + secs(120));

        assert_eq!(kiosk.due(start + secs(240)), Some(Cue::Reset));
        assert_eq!(kiosk.showing(), Showing::Live);
        assert_eq!(kiosk.due(start + secs(241)), None);
    }

    #[test]
    fn a_press_starts_the_next_journey_at_its_first_sample() {
        let mut kiosk = kiosk(&[4, 2]);
        let start = Instant::now();
        pressed(&mut kiosk, start);
        kiosk.due(start + secs(50));

        pressed(&mut kiosk, start + secs(50));

        assert_eq!(kiosk.due(start + secs(50)), replayed(1, 0));
        assert_eq!(kiosk.due(start + secs(110)), replayed(1, 1));
    }
}
