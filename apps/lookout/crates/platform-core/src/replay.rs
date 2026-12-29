use bytemuck::PodCastError;
use chrono::{DateTime, TimeDelta, Utc};
use domain::{CoordinateError, Sample};

const MAGIC: [u8; 4] = *b"RPLY";
const VERSION: u32 = 2;
const HEADER_LEN: usize = 12;
const LENGTH_LEN: usize = 4;
const START_LEN: usize = 8;
const COLUMNS: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum FormatError {
    #[error("{0} bytes is too short to hold a header")]
    NoHeader(usize),
    #[error("does not start with RPLY")]
    NotAReplaySet,
    #[error("version {found}, which this reader does not know")]
    UnsupportedVersion { found: u32 },
    #[error("claims {journeys} journeys, which need more than the {got} bytes there are")]
    Truncated { journeys: u32, got: usize },
    #[error("claims {samples} samples, which need {needed} bytes, but there are {got}")]
    WrongLength {
        samples: usize,
        needed: usize,
        got: usize,
    },
    #[error("journey {journey} starts {ms} ms from the epoch, which is not a time")]
    NoSuchStart { journey: usize, ms: i64 },
    #[error("journey {journey} holds no samples")]
    EmptyJourney { journey: usize },
    #[error("journey {journey} goes back in time at sample {sample}")]
    BackInTime { journey: usize, sample: usize },
    #[error("holds {latitude},{longitude}, which is not on the globe")]
    OffTheGlobe { latitude: f32, longitude: f32 },
    #[error("not aligned for 4-byte columns")]
    Misaligned,
}

#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum PackError {
    #[error("{0} is too many to count in 32 bits")]
    TooMany(usize),
    #[error(transparent)]
    Format(#[from] FormatError),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fix {
    pub since_start_ms: u32,
    pub latitude: f32,
    pub longitude: f32,
    pub speed_mps: Option<f32>,
    pub heading_degrees: Option<f32>,
    pub accuracy_metres: Option<f32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Recorded<J> {
    pub start: DateTime<Utc>,
    pub fixes: J,
}

impl Fix {
    pub fn sample(&self, start: DateTime<Utc>) -> Result<Sample<f64>, CoordinateError> {
        let t = start + TimeDelta::milliseconds(i64::from(self.since_start_ms));
        Ok(
            Sample::at(t, f64::from(self.latitude), f64::from(self.longitude))?
                .with_speed_mps(self.speed_mps.map(f64::from))
                .with_heading_degrees(self.heading_degrees.map(f64::from))
                .with_accuracy_metres(self.accuracy_metres.map(f64::from)),
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Replays<'a> {
    lengths: &'a [u32],
    starts: &'a [u8],
    columns: Columns<'a>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Journey<'a> {
    start: DateTime<Utc>,
    columns: Columns<'a>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Columns<'a> {
    since_start_ms: &'a [u32],
    latitudes: &'a [f32],
    longitudes: &'a [f32],
    speeds_mps: &'a [f32],
    headings_degrees: &'a [f32],
    accuracies_metres: &'a [f32],
}

impl<'a> Replays<'a> {
    pub fn new(packed: &'a [u8]) -> Result<Self, FormatError> {
        check(packed)?;

        let starts_at = starts_at(packed);
        let table_end = table_end(packed);
        let column_len = (packed.len() - table_end) / COLUMNS;
        let column = |index: usize| &packed[table_end + index * column_len..][..column_len];

        Ok(Self {
            lengths: words(&packed[HEADER_LEN..starts_at])?,
            starts: &packed[starts_at..table_end],
            columns: Columns {
                since_start_ms: words(column(0))?,
                latitudes: floats(column(1))?,
                longitudes: floats(column(2))?,
                speeds_mps: floats(column(3))?,
                headings_degrees: floats(column(4))?,
                accuracies_metres: floats(column(5))?,
            },
        })
    }

    pub fn len(&self) -> usize {
        self.lengths.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lengths.is_empty()
    }

    pub fn journey(&self, index: usize) -> Option<Journey<'a>> {
        let len = *self.lengths.get(index)? as usize;
        let start = self.lengths[..index]
            .iter()
            .map(|&len| len as usize)
            .sum::<usize>();
        #[expect(
            clippy::unwrap_used,
            reason = "the check refuses a journey whose start is not a time"
        )]
        let started =
            DateTime::from_timestamp_millis(long(self.starts, index * START_LEN)).unwrap();
        Some(Journey {
            start: started,
            columns: self.columns.slice(start, len),
        })
    }

    pub fn iter(&self) -> impl Iterator<Item = Journey<'a>> + '_ {
        (0..self.len()).filter_map(|index| self.journey(index))
    }
}

impl Journey<'_> {
    pub fn start(&self) -> DateTime<Utc> {
        self.start
    }

    pub fn len(&self) -> usize {
        self.columns.since_start_ms.len()
    }

    pub fn is_empty(&self) -> bool {
        self.columns.since_start_ms.is_empty()
    }

    pub fn get(&self, index: usize) -> Option<Fix> {
        let columns = &self.columns;
        Some(Fix {
            since_start_ms: *columns.since_start_ms.get(index)?,
            latitude: columns.latitudes[index],
            longitude: columns.longitudes[index],
            speed_mps: reading(columns.speeds_mps[index]),
            heading_degrees: reading(columns.headings_degrees[index]),
            accuracy_metres: reading(columns.accuracies_metres[index]),
        })
    }

    pub fn iter(&self) -> impl Iterator<Item = Fix> + '_ {
        (0..self.len()).filter_map(|index| self.get(index))
    }
}

impl<'a> Columns<'a> {
    fn slice(&self, start: usize, len: usize) -> Self {
        Self {
            since_start_ms: &self.since_start_ms[start..][..len],
            latitudes: &self.latitudes[start..][..len],
            longitudes: &self.longitudes[start..][..len],
            speeds_mps: &self.speeds_mps[start..][..len],
            headings_degrees: &self.headings_degrees[start..][..len],
            accuracies_metres: &self.accuracies_metres[start..][..len],
        }
    }
}

pub fn pack<J: AsRef<[Fix]>>(journeys: &[Recorded<J>]) -> Result<Vec<u8>, PackError> {
    let fixes = || {
        journeys
            .iter()
            .flat_map(|journey| journey.fixes.as_ref().iter())
    };
    let mut packed = Vec::new();
    packed.extend_from_slice(&MAGIC);
    packed.extend_from_slice(&VERSION.to_le_bytes());
    packed.extend_from_slice(&counted(journeys.len())?.to_le_bytes());
    for journey in journeys {
        packed.extend_from_slice(&counted(journey.fixes.as_ref().len())?.to_le_bytes());
    }
    for journey in journeys {
        packed.extend_from_slice(&journey.start.timestamp_millis().to_le_bytes());
    }
    packed.extend(fixes().flat_map(|fix| fix.since_start_ms.to_le_bytes()));
    packed.extend(fixes().flat_map(|fix| fix.latitude.to_le_bytes()));
    packed.extend(fixes().flat_map(|fix| fix.longitude.to_le_bytes()));
    packed.extend(fixes().flat_map(|fix| missing_as_nan(fix.speed_mps).to_le_bytes()));
    packed.extend(fixes().flat_map(|fix| missing_as_nan(fix.heading_degrees).to_le_bytes()));
    packed.extend(fixes().flat_map(|fix| missing_as_nan(fix.accuracy_metres).to_le_bytes()));

    check(&packed)?;
    Ok(packed)
}

pub const fn check(packed: &[u8]) -> Result<(), FormatError> {
    if packed.len() < HEADER_LEN {
        return Err(FormatError::NoHeader(packed.len()));
    }

    let mut index = 0;
    while index < MAGIC.len() {
        if packed[index] != MAGIC[index] {
            return Err(FormatError::NotAReplaySet);
        }
        index += 1;
    }

    let version = word(packed, 4);
    if version != VERSION {
        return Err(FormatError::UnsupportedVersion { found: version });
    }

    let journeys = word(packed, 8);
    let table_end = match (journeys as usize).checked_mul(LENGTH_LEN + START_LEN) {
        Some(table_len) => HEADER_LEN.saturating_add(table_len),
        None => usize::MAX,
    };
    if packed.len() < table_end {
        return Err(FormatError::Truncated {
            journeys,
            got: packed.len(),
        });
    }

    let mut samples: usize = 0;
    let mut journey = 0;
    while journey < journeys as usize {
        let len = word(packed, HEADER_LEN + journey * LENGTH_LEN) as usize;
        if len == 0 {
            return Err(FormatError::EmptyJourney { journey });
        }
        let ms = long(packed, starts_at(packed) + journey * START_LEN);
        if DateTime::from_timestamp_millis(ms).is_none() {
            return Err(FormatError::NoSuchStart { journey, ms });
        }
        samples = samples.saturating_add(len);
        journey += 1;
    }

    let needed = table_end.saturating_add(samples.saturating_mul(4 * COLUMNS));
    if packed.len() != needed {
        return Err(FormatError::WrongLength {
            samples,
            needed,
            got: packed.len(),
        });
    }

    let column_len = samples * 4;
    let mut at = table_end;
    let mut journey = 0;
    while journey < journeys as usize {
        let len = word(packed, HEADER_LEN + journey * LENGTH_LEN) as usize;
        let mut sample = 0;
        while sample < len {
            if sample > 0 && word(packed, at) < word(packed, at - 4) {
                return Err(FormatError::BackInTime { journey, sample });
            }
            let latitude = float(packed, at + column_len);
            let longitude = float(packed, at + 2 * column_len);
            if !(latitude >= -90.0 && latitude <= 90.0 && longitude >= -180.0 && longitude <= 180.0)
            {
                return Err(FormatError::OffTheGlobe {
                    latitude,
                    longitude,
                });
            }
            sample += 1;
            at += 4;
        }
        journey += 1;
    }
    Ok(())
}

const fn starts_at(packed: &[u8]) -> usize {
    HEADER_LEN + word(packed, 8) as usize * LENGTH_LEN
}

const fn table_end(packed: &[u8]) -> usize {
    starts_at(packed) + word(packed, 8) as usize * START_LEN
}

const fn word(packed: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([packed[at], packed[at + 1], packed[at + 2], packed[at + 3]])
}

const fn long(packed: &[u8], at: usize) -> i64 {
    i64::from_le_bytes([
        packed[at],
        packed[at + 1],
        packed[at + 2],
        packed[at + 3],
        packed[at + 4],
        packed[at + 5],
        packed[at + 6],
        packed[at + 7],
    ])
}

const fn float(packed: &[u8], at: usize) -> f32 {
    f32::from_le_bytes([packed[at], packed[at + 1], packed[at + 2], packed[at + 3]])
}

fn counted(count: usize) -> Result<u32, PackError> {
    u32::try_from(count).map_err(|_| PackError::TooMany(count))
}

fn missing_as_nan(reading: Option<f32>) -> f32 {
    reading.unwrap_or(f32::NAN)
}

fn reading(value: f32) -> Option<f32> {
    (!value.is_nan()).then_some(value)
}

fn floats(column: &[u8]) -> Result<&[f32], FormatError> {
    bytemuck::try_cast_slice(column).map_err(misalignment)
}

fn words(column: &[u8]) -> Result<&[u32], FormatError> {
    bytemuck::try_cast_slice(column).map_err(misalignment)
}

fn misalignment(_: PodCastError) -> FormatError {
    FormatError::Misaligned
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pointset::Aligned;

    static FOUR_FIXES: &Aligned<[u8; 120]> =
        &Aligned(*include_bytes!("../tests/four-fixes.replays"));

    #[test]
    fn a_file_from_the_packer_reads_back() {
        let replays = Replays::new(&FOUR_FIXES.0).unwrap();

        assert_eq!(replays.len(), 1);
        let journey = replays.journey(0).unwrap();
        assert_eq!(
            journey.start(),
            DateTime::<Utc>::from_timestamp_millis(1_784_730_539_276).unwrap()
        );
        let fixes: Vec<Fix> = journey.iter().collect();
        assert_eq!(
            fixes,
            [
                Fix {
                    since_start_ms: 0,
                    latitude: 49.47948,
                    longitude: 8.468973,
                    speed_mps: None,
                    heading_degrees: None,
                    accuracy_metres: Some(84.8),
                },
                Fix {
                    since_start_ms: 10_266,
                    latitude: 49.47952,
                    longitude: 8.469109,
                    speed_mps: None,
                    heading_degrees: None,
                    accuracy_metres: Some(41.6),
                },
                Fix {
                    since_start_ms: 22_174,
                    latitude: 49.479496,
                    longitude: 8.469023,
                    speed_mps: None,
                    heading_degrees: None,
                    accuracy_metres: Some(65.7),
                },
                Fix {
                    since_start_ms: 31_558,
                    latitude: 49.47939,
                    longitude: 8.469162,
                    speed_mps: Some(0.0),
                    heading_degrees: None,
                    accuracy_metres: Some(26.4),
                },
            ]
        );
    }

    #[test]
    fn a_fix_is_a_sample_at_its_offset_from_the_start() {
        let start = DateTime::<Utc>::from_timestamp_millis(1_785_098_609_000).unwrap();
        let fix = Fix {
            since_start_ms: 10_266,
            latitude: 49.5,
            longitude: 8.25,
            speed_mps: Some(12.5),
            heading_degrees: None,
            accuracy_metres: Some(41.5),
        };

        let sample = fix.sample(start).unwrap();

        assert_eq!(
            sample.t,
            DateTime::<Utc>::from_timestamp_millis(1_785_098_619_266).unwrap()
        );
        assert_eq!((sample.latitude(), sample.longitude()), (49.5, 8.25));
        assert_eq!(sample.gps.speed_mps, Some(12.5));
        assert_eq!(sample.gps.heading_degrees, None);
        assert_eq!(sample.gps.accuracy_metres, Some(41.5));
    }

    const MANNHEIM: (f32, f32) = (49.47952, 8.469109);
    const NEXT_TO_MANNHEIM: (f32, f32) = (49.47948, 8.468973);
    const EDINBURGH: (f32, f32) = (55.952, -3.189);

    const STARTED_MS: i64 = 1_785_098_609_000;
    const LATER_MS: i64 = 1_785_185_009_000;

    fn recorded<J>(fixes: J) -> Recorded<J> {
        Recorded {
            start: DateTime::from_timestamp_millis(STARTED_MS).unwrap(),
            fixes,
        }
    }

    fn fix(since_start_ms: u32, (latitude, longitude): (f32, f32)) -> Fix {
        Fix {
            since_start_ms,
            latitude,
            longitude,
            speed_mps: None,
            heading_degrees: None,
            accuracy_metres: None,
        }
    }

    fn aligned(bytes: &[u8]) -> Vec<u32> {
        bytes
            .chunks(4)
            .map(|word| {
                let mut whole = [0u8; 4];
                whole[..word.len()].copy_from_slice(word);
                u32::from_le_bytes(whole)
            })
            .collect()
    }

    fn read(words: &[u32], len: usize) -> Result<Replays<'_>, FormatError> {
        Replays::new(&bytemuck::cast_slice(words)[..len])
    }

    fn two_journeys() -> Vec<Recorded<Vec<Fix>>> {
        vec![
            recorded(vec![
                Fix {
                    speed_mps: Some(1.5),
                    heading_degrees: Some(270.0),
                    accuracy_metres: Some(4.0),
                    ..fix(0, MANNHEIM)
                },
                fix(59_000, NEXT_TO_MANNHEIM),
            ]),
            Recorded {
                start: DateTime::from_timestamp_millis(LATER_MS).unwrap(),
                fixes: vec![fix(0, EDINBURGH)],
            },
        ]
    }

    #[test]
    fn packed_journeys_read_back_as_they_went_in() {
        let journeys = two_journeys();
        let bytes = pack(&journeys).unwrap();
        let words = aligned(&bytes);

        let replays = read(&words, bytes.len()).unwrap();

        let read_back: Vec<Recorded<Vec<Fix>>> = replays
            .iter()
            .map(|journey| Recorded {
                start: journey.start(),
                fixes: journey.iter().collect(),
            })
            .collect();
        assert_eq!(read_back, journeys);
    }

    #[test]
    fn a_reading_that_is_present_survives_and_one_that_is_missing_stays_missing() {
        let bytes = pack(&two_journeys()).unwrap();
        let words = aligned(&bytes);
        let replays = read(&words, bytes.len()).unwrap();

        let first = replays.journey(0).unwrap();

        assert_eq!(first.get(0).unwrap().speed_mps, Some(1.5));
        assert_eq!(first.get(1).unwrap().speed_mps, None);
    }

    #[test]
    fn a_journey_past_the_last_is_none() {
        let bytes = pack(&two_journeys()).unwrap();
        let words = aligned(&bytes);
        let replays = read(&words, bytes.len()).unwrap();

        assert_eq!(replays.len(), 2);
        assert_eq!(replays.journey(2), None);
        assert_eq!(replays.journey(1).unwrap().get(1), None);
    }

    #[test]
    fn the_layout_is_a_header_tables_of_lengths_and_starts_then_one_column_per_reading() {
        let bytes = pack(&[recorded([fix(7, MANNHEIM)])]).unwrap();

        let header_one_length_and_one_start = 24;
        let one_sample_in_six_columns = 24;
        assert_eq!(
            bytes.len(),
            header_one_length_and_one_start + one_sample_in_six_columns
        );
        assert_eq!(&bytes[..4], b"RPLY");
        assert_eq!(&bytes[4..8], &2u32.to_le_bytes());
        assert_eq!(&bytes[8..12], &1u32.to_le_bytes());
        assert_eq!(&bytes[12..16], &1u32.to_le_bytes());
        assert_eq!(&bytes[16..24], &1_785_098_609_000i64.to_le_bytes());
        assert_eq!(&bytes[24..28], &7u32.to_le_bytes());
        assert_eq!(&bytes[28..32], &MANNHEIM.0.to_le_bytes());
        assert_eq!(&bytes[32..36], &MANNHEIM.1.to_le_bytes());
        assert!(f32::from_le_bytes(bytes[36..40].try_into().unwrap()).is_nan());
    }

    #[test]
    fn a_start_that_is_not_a_time_is_refused() {
        let mut bytes = pack(&[recorded([fix(0, MANNHEIM)])]).unwrap();
        bytes[16..24].copy_from_slice(&i64::MAX.to_le_bytes());
        let words = aligned(&bytes);

        assert_eq!(
            read(&words, bytes.len()),
            Err(FormatError::NoSuchStart {
                journey: 0,
                ms: i64::MAX
            })
        );
    }

    #[test]
    fn no_journeys_pack_and_read_back_as_none() {
        let bytes = pack::<[Fix; 0]>(&[]).unwrap();
        let words = aligned(&bytes);

        assert!(read(&words, bytes.len()).unwrap().is_empty());
    }

    #[test]
    fn a_journey_without_samples_is_refused() {
        assert_eq!(
            pack::<[Fix; 0]>(&[recorded([])]),
            Err(PackError::Format(FormatError::EmptyJourney { journey: 0 }))
        );
    }

    #[test]
    fn a_journey_that_goes_back_in_time_is_refused() {
        assert_eq!(
            pack(&[
                recorded(vec![fix(0, EDINBURGH)]),
                recorded(vec![fix(5, MANNHEIM), fix(4, MANNHEIM)])
            ]),
            Err(PackError::Format(FormatError::BackInTime {
                journey: 1,
                sample: 1
            }))
        );
    }

    #[test]
    fn a_later_journey_may_start_before_an_earlier_one_ended() {
        assert!(
            pack(&[
                recorded(vec![fix(0, MANNHEIM), fix(9, MANNHEIM)]),
                recorded(vec![fix(0, EDINBURGH)])
            ])
            .is_ok()
        );
    }

    #[test]
    fn a_coordinate_off_the_globe_is_refused() {
        assert!(matches!(
            pack(&[recorded([fix(0, (91.0, 13.5))])]),
            Err(PackError::Format(FormatError::OffTheGlobe { .. }))
        ));
    }

    #[test]
    fn a_missing_coordinate_is_refused() {
        assert!(matches!(
            pack(&[recorded([fix(0, (f32::NAN, 13.5))])]),
            Err(PackError::Format(FormatError::OffTheGlobe { .. }))
        ));
    }

    #[test]
    fn something_that_is_not_a_replay_set_is_refused() {
        let mut bytes = pack::<[Fix; 0]>(&[]).unwrap();
        bytes[..4].copy_from_slice(b"XING");
        let words = aligned(&bytes);

        assert_eq!(read(&words, bytes.len()), Err(FormatError::NotAReplaySet));
    }

    #[test]
    fn a_version_this_reader_does_not_know_is_refused() {
        let mut bytes = pack::<[Fix; 0]>(&[]).unwrap();
        bytes[4..8].copy_from_slice(&1u32.to_le_bytes());
        let words = aligned(&bytes);

        assert_eq!(
            read(&words, bytes.len()),
            Err(FormatError::UnsupportedVersion { found: 1 })
        );
    }

    #[test]
    fn a_buffer_too_short_for_a_header_is_refused() {
        let words = aligned(b"RPLY");

        assert_eq!(read(&words, 4), Err(FormatError::NoHeader(4)));
    }

    #[test]
    fn a_buffer_too_short_for_its_table_of_lengths_is_refused() {
        let mut bytes = pack::<[Fix; 0]>(&[]).unwrap();
        bytes[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
        let words = aligned(&bytes);

        assert_eq!(
            read(&words, bytes.len()),
            Err(FormatError::Truncated {
                journeys: u32::MAX,
                got: 12
            })
        );
    }

    #[test]
    fn a_buffer_that_does_not_hold_the_samples_it_claims_is_refused() {
        let bytes = pack(&[recorded([fix(0, MANNHEIM)])]).unwrap();
        let words = aligned(&bytes);

        assert_eq!(
            read(&words, bytes.len() - 4),
            Err(FormatError::WrongLength {
                samples: 1,
                needed: 48,
                got: 44
            })
        );
    }

    const ONE_BYTE_OF_PADDING: usize = 1;

    #[test]
    fn a_misaligned_buffer_is_refused_rather_than_faulting() {
        let bytes = pack(&[recorded([fix(0, MANNHEIM)])]).unwrap();
        let mut shifted = vec![0u8; ONE_BYTE_OF_PADDING];
        shifted.extend_from_slice(&bytes);
        let words = aligned(&shifted);
        let misaligned =
            &bytemuck::cast_slice::<u32, u8>(&words)[ONE_BYTE_OF_PADDING..][..bytes.len()];

        assert_eq!(Replays::new(misaligned), Err(FormatError::Misaligned));
    }
}
