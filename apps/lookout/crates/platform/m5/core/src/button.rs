use std::time::{Duration, Instant};

const SETTLE: Duration = Duration::from_millis(20);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Contact {
    Held,
    Released,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Press;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Button {
    settled: Contact,
    changing: Option<(Contact, Instant)>,
}

impl Default for Button {
    fn default() -> Self {
        Self::new()
    }
}

impl Button {
    pub fn new() -> Self {
        Self {
            settled: Contact::Released,
            changing: None,
        }
    }

    pub fn read(&mut self, contact: Contact, now: Instant) -> Option<Press> {
        if contact == self.settled {
            self.changing = None;
            return None;
        }

        match self.changing {
            Some((changing, since)) if changing == contact => {
                if now.duration_since(since) < SETTLE {
                    return None;
                }
                self.settled = contact;
                self.changing = None;
                (contact == Contact::Held).then_some(Press)
            }
            _ => {
                self.changing = Some((contact, now));
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOOP_TURN: Duration = Duration::from_millis(10);
    const UNDER_SETTLE: Duration = Duration::from_millis(19);

    fn presses(readings: &[(Contact, Duration)]) -> usize {
        let start = Instant::now();
        let mut button = Button::new();
        readings
            .iter()
            .filter(|(contact, at)| button.read(*contact, start + *at).is_some())
            .count()
    }

    fn every_turn(contacts: &[Contact]) -> Vec<(Contact, Duration)> {
        contacts
            .iter()
            .enumerate()
            .map(|(turn, &contact)| (contact, LOOP_TURN * turn as u32))
            .collect()
    }

    use Contact::{Held, Released};

    #[test]
    fn a_contact_held_until_it_settles_is_one_press() {
        assert_eq!(presses(&every_turn(&[Released, Held, Held, Held])), 1);
    }

    #[test]
    fn a_press_is_counted_once_however_long_it_is_held() {
        assert_eq!(presses(&every_turn(&[Held; 50])), 1);
    }

    #[test]
    fn a_contact_held_for_less_than_the_settling_time_is_no_press() {
        assert_eq!(
            presses(&[
                (Held, Duration::ZERO),
                (Held, UNDER_SETTLE),
                (Released, Duration::from_millis(30)),
            ]),
            0
        );
    }

    #[test]
    fn a_contact_held_for_exactly_the_settling_time_is_a_press() {
        assert_eq!(
            presses(&[(Held, Duration::ZERO), (Held, Duration::from_millis(20))]),
            1
        );
    }

    #[test]
    fn a_contact_that_bounces_counts_from_where_it_last_changed() {
        assert_eq!(
            presses(&[
                (Held, Duration::ZERO),
                (Released, Duration::from_millis(5)),
                (Held, Duration::from_millis(10)),
                (Held, Duration::from_millis(25)),
            ]),
            0
        );
        assert_eq!(
            presses(&[
                (Held, Duration::ZERO),
                (Released, Duration::from_millis(5)),
                (Held, Duration::from_millis(10)),
                (Held, Duration::from_millis(30)),
            ]),
            1
        );
    }

    #[test]
    fn a_release_is_no_press() {
        let start = Instant::now();
        let mut button = Button::new();
        button.read(Held, start);
        button.read(Held, start + SETTLE);

        assert_eq!(button.read(Released, start + 2 * SETTLE), None);
        assert_eq!(button.read(Released, start + 3 * SETTLE), None);
    }

    #[test]
    fn pressing_again_after_a_release_is_another_press() {
        let pressed_twice = [
            Held, Held, Held, Released, Released, Released, Held, Held, Held,
        ];

        assert_eq!(presses(&every_turn(&pressed_twice)), 2);
    }

    #[test]
    fn a_release_too_brief_to_settle_does_not_split_one_press_in_two() {
        let blipped = [Held, Held, Held, Released, Held, Held, Held];

        assert_eq!(presses(&every_turn(&blipped)), 1);
    }

    #[test]
    fn readings_further_apart_than_the_settling_time_still_settle() {
        assert_eq!(
            presses(&[(Held, Duration::ZERO), (Held, Duration::from_millis(260)),]),
            1
        );
    }
}
