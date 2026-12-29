use chrono::{DateTime, Utc};
use domain::{Precision, Sample};
use predictor::{Estimate, Estimator};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EstimateAt<P: Precision> {
    pub t: DateTime<Utc>,
    pub estimate: Option<Estimate<P>>,
}

pub fn estimates<P: Precision, E: Estimator<P>>(
    samples: impl IntoIterator<Item = Sample<P>>,
    mut estimator: E,
) -> Vec<EstimateAt<P>> {
    samples
        .into_iter()
        .map(|sample| {
            estimator.observe(sample);
            EstimateAt {
                t: sample.t,
                estimate: estimator.estimate_at(sample.t),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use chrono::TimeDelta;
    use domain::Radius;
    use predictor::LastMove;

    use super::*;

    fn instant() -> DateTime<Utc> {
        DateTime::from_timestamp_millis(1_785_098_609_000).expect("an instant")
    }

    fn fix_at(latitude: f64, after: i64) -> Sample<f64> {
        Sample::at(instant() + TimeDelta::seconds(after), latitude, 0.0).expect("on the globe")
    }

    fn estimated(samples: &[Sample<f64>]) -> Vec<EstimateAt<f64>> {
        estimates(
            samples.iter().copied(),
            LastMove::new(Radius::new(20.0).expect("a radius")),
        )
    }

    fn speeds_and_headings(estimated: &[EstimateAt<f64>]) -> Vec<Option<(f64, f64)>> {
        estimated
            .iter()
            .map(|at| {
                at.estimate
                    .and_then(|estimate| estimate.velocity)
                    .map(|velocity| {
                        (
                            (velocity.speed_mps * 100.0).round() / 100.0,
                            (velocity.heading_degrees * 10.0).round() / 10.0,
                        )
                    })
            })
            .collect()
    }

    #[test]
    fn no_samples_give_no_estimates() {
        assert_eq!(estimated(&[]), vec![]);
    }

    #[test]
    fn each_sample_gives_the_estimate_made_once_it_is_observed() {
        let samples = [fix_at(50.0, 0), fix_at(50.01, 10), fix_at(50.01, 20)];

        let estimated = estimated(&samples);

        assert_eq!(
            estimated.iter().map(|at| at.t).collect::<Vec<_>>(),
            vec![
                instant(),
                instant() + TimeDelta::seconds(10),
                instant() + TimeDelta::seconds(20)
            ]
        );
        assert_eq!(
            estimated
                .iter()
                .map(|at| at.estimate.map(|estimate| estimate.position.y()))
                .collect::<Vec<_>>(),
            vec![Some(50.0), Some(50.01), Some(50.01)]
        );
        assert_eq!(
            speeds_and_headings(&estimated),
            vec![None, Some((111.2, 0.0)), Some((55.6, 0.0))]
        );
    }
}
