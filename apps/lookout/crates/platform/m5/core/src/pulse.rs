use std::ops::Range;
use std::time::{Duration, Instant};

use platform_core::notice::{Notice, NoticeKind};

const SPAN: Duration = Duration::from_millis(800);
const BAND_ROWS: u16 = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pulse {
    kind: NoticeKind,
    started: Instant,
    panel_rows: u16,
}

impl Pulse {
    pub fn new(kind: NoticeKind, started: Instant, panel_rows: u16) -> Self {
        Self {
            kind,
            started,
            panel_rows,
        }
    }

    pub fn noticed(notices: &[Notice], started: Instant, panel_rows: u16) -> Option<Self> {
        notices
            .iter()
            .map(|notice| notice.kind)
            .max_by_key(|&kind| precedence(kind))
            .map(|kind| Self::new(kind, started, panel_rows))
    }

    pub fn kind(&self) -> NoticeKind {
        self.kind
    }

    pub fn rows(&self, now: Instant) -> Option<Range<u16>> {
        let elapsed = now.duration_since(self.started);
        if elapsed >= SPAN {
            return None;
        }

        let panel = i64::from(self.panel_rows);
        let band = i64::from(BAND_ROWS);
        let moved = (panel + band) * elapsed.as_millis() as i64 / SPAN.as_millis() as i64;
        let top = match self.kind {
            NoticeKind::Alerted => panel - moved,
            NoticeKind::Passed | NoticeKind::Missed => moved - band,
        };
        let on_panel = |row: i64| row.clamp(0, panel) as u16;

        Some(on_panel(top)..on_panel(top + band))
    }
}

fn precedence(kind: NoticeKind) -> u8 {
    match kind {
        NoticeKind::Passed => 0,
        NoticeKind::Alerted => 1,
        NoticeKind::Missed => 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PANEL_ROWS: u16 = 240;

    fn rows(kind: NoticeKind, millis: u64) -> Option<Range<u16>> {
        let start = Instant::now();
        Pulse::new(kind, start, PANEL_ROWS).rows(start + Duration::from_millis(millis))
    }

    #[test]
    fn an_alert_sweeps_up_from_below_the_panel() {
        assert_eq!(rows(NoticeKind::Alerted, 0), Some(240..240));
        assert_eq!(rows(NoticeKind::Alerted, 100), Some(207..231));
        assert_eq!(rows(NoticeKind::Alerted, 400), Some(108..132));
        assert_eq!(rows(NoticeKind::Alerted, 790), Some(0..4));
    }

    #[test]
    fn a_pass_sweeps_down_from_above_the_panel() {
        assert_eq!(rows(NoticeKind::Passed, 0), Some(0..0));
        assert_eq!(rows(NoticeKind::Passed, 100), Some(9..33));
        assert_eq!(rows(NoticeKind::Passed, 400), Some(108..132));
        assert_eq!(rows(NoticeKind::Passed, 790), Some(236..240));
    }

    #[test]
    fn a_miss_sweeps_down_as_a_pass_does() {
        assert_eq!(rows(NoticeKind::Missed, 100), Some(9..33));
    }

    #[test]
    fn a_pulse_ends_after_eight_tenths_of_a_second() {
        assert_eq!(rows(NoticeKind::Alerted, 800), None);
        assert_eq!(rows(NoticeKind::Passed, 5_000), None);
    }

    fn notice(kind: NoticeKind) -> Notice {
        Notice {
            position: geo_types::Point::new(13.73, 51.04),
            kind,
        }
    }

    fn pulsed(kinds: &[NoticeKind]) -> Option<NoticeKind> {
        let notices: Vec<Notice> = kinds.iter().map(|&kind| notice(kind)).collect();
        Pulse::noticed(&notices, Instant::now(), PANEL_ROWS).map(|pulse| pulse.kind())
    }

    #[test]
    fn no_notices_start_no_pulse() {
        assert_eq!(pulsed(&[]), None);
    }

    #[test]
    fn a_miss_outranks_an_alert_and_an_alert_outranks_a_pass() {
        use NoticeKind::{Alerted, Missed, Passed};

        assert_eq!(pulsed(&[Passed]), Some(Passed));
        assert_eq!(pulsed(&[Passed, Alerted]), Some(Alerted));
        assert_eq!(pulsed(&[Alerted, Missed, Passed]), Some(Missed));
    }

    #[test]
    fn a_pulse_keeps_its_kind() {
        let pulse = Pulse::new(NoticeKind::Missed, Instant::now(), PANEL_ROWS);

        assert_eq!(pulse.kind(), NoticeKind::Missed);
    }
}
