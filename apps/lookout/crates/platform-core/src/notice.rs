use std::collections::BTreeMap;

use crux_core::capability::Operation;
use domain::{CrossingCompactId, StateKind};
use geo_types::Point;
use predictor::{Crossings, Transition};
use serde::{Deserialize, Serialize};

use crate::Float;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NoticeKind {
    Alerted,
    Passed,
    Missed,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Notice {
    pub position: Point<Float>,
    pub kind: NoticeKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Notify(pub Vec<Notice>);

impl Operation for Notify {
    type Output = ();
}

pub(crate) fn noticed(
    transitions: &[Transition],
    crossings: &impl Crossings<Float>,
) -> Vec<Notice> {
    let kinds: BTreeMap<CrossingCompactId, NoticeKind> = transitions
        .iter()
        .filter_map(|transition| Some((transition.crossing_compact_id, kind_of(transition)?)))
        .collect();
    crossings
        .all()
        .filter_map(|crossing| {
            Some(Notice {
                position: crossing.position,
                kind: *kinds.get(&crossing.id)?,
            })
        })
        .collect()
}

fn kind_of(transition: &Transition) -> Option<NoticeKind> {
    match (transition.from, transition.to) {
        (_, StateKind::AlertedPass) => Some(NoticeKind::Alerted),
        (StateKind::AlertedPass, StateKind::ActualPass) => Some(NoticeKind::Passed),
        (StateKind::AlertedPass, StateKind::CandidatePass | StateKind::OutOfReach) => {
            Some(NoticeKind::Missed)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use chrono::{DateTime, Utc};
    use domain::CrossingCompact;

    use super::*;

    fn crossings() -> Vec<CrossingCompact<Float>> {
        vec![
            CrossingCompact::at(1, 51.04, 13.73).expect("on the globe"),
            CrossingCompact::at(2, 51.05, 13.74).expect("on the globe"),
        ]
    }

    fn moved(id: u32, from: StateKind, to: StateKind) -> Transition {
        Transition {
            crossing_compact_id: CrossingCompactId::new(id),
            at: DateTime::<Utc>::from_timestamp(1_785_098_609, 0).expect("an instant"),
            from,
            to,
        }
    }

    fn at_the_first(kind: NoticeKind) -> Vec<Notice> {
        vec![Notice {
            position: Point::new(13.73, 51.04),
            kind,
        }]
    }

    #[test]
    fn entering_the_alerted_state_from_any_other_is_noticed_as_alerted() {
        assert_eq!(
            [
                StateKind::OutOfReach,
                StateKind::CandidatePass,
                StateKind::ActualPass
            ]
            .map(|from| noticed(&[moved(1, from, StateKind::AlertedPass)], &crossings())),
            [
                at_the_first(NoticeKind::Alerted),
                at_the_first(NoticeKind::Alerted),
                at_the_first(NoticeKind::Alerted)
            ]
        );
    }

    #[test]
    fn an_alerted_crossing_being_passed_is_noticed_as_passed() {
        assert_eq!(
            noticed(
                &[moved(1, StateKind::AlertedPass, StateKind::ActualPass)],
                &crossings()
            ),
            at_the_first(NoticeKind::Passed)
        );
    }

    #[test]
    fn an_alerted_crossing_withdrawn_or_out_of_reach_is_noticed_as_missed() {
        assert_eq!(
            [StateKind::CandidatePass, StateKind::OutOfReach]
                .map(|to| noticed(&[moved(1, StateKind::AlertedPass, to)], &crossings())),
            [
                at_the_first(NoticeKind::Missed),
                at_the_first(NoticeKind::Missed)
            ]
        );
    }

    #[test]
    fn a_change_that_involves_no_alert_is_not_noticed() {
        assert_eq!(
            [
                (StateKind::OutOfReach, StateKind::CandidatePass),
                (StateKind::CandidatePass, StateKind::OutOfReach),
                (StateKind::ActualPass, StateKind::CandidatePass),
                (StateKind::ActualPass, StateKind::OutOfReach),
            ]
            .map(|(from, to)| noticed(&[moved(1, from, to)], &crossings())),
            [vec![], vec![], vec![], vec![]]
        );
    }

    #[test]
    fn a_crossing_alerted_and_passed_in_one_round_is_noticed_once_as_passed() {
        assert_eq!(
            noticed(
                &[
                    moved(1, StateKind::CandidatePass, StateKind::AlertedPass),
                    moved(1, StateKind::AlertedPass, StateKind::ActualPass),
                ],
                &crossings()
            ),
            at_the_first(NoticeKind::Passed)
        );
    }

    #[test]
    fn each_notice_lies_where_its_crossing_does() {
        assert_eq!(
            noticed(
                &[
                    moved(2, StateKind::CandidatePass, StateKind::AlertedPass),
                    moved(1, StateKind::AlertedPass, StateKind::OutOfReach),
                ],
                &crossings()
            ),
            vec![
                Notice {
                    position: Point::new(13.73, 51.04),
                    kind: NoticeKind::Missed,
                },
                Notice {
                    position: Point::new(13.74, 51.05),
                    kind: NoticeKind::Alerted,
                },
            ]
        );
    }
}
