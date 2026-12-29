# LightCone over the Estimator trait, on DE

This report scores LightCone at 1 km and 45°, with `LastMove` at 20 m. In this run, its predictors
read the train's position and velocity through the `Estimator` trait. The apps ran that LightCone
on 29 December 2026. The run repeats the settings of run `463046be`, from
[the report of 19 December 2026](2026-12-19-de-settings-on-gb.md), to show whether the measures
hold.

## Runs

### DE, 5,000 sessions

Evaluation `replay-v1`, country DE, polled sessions with at least 90% realtime, 5,000 sessions,
and pick seed 1. The run scores the test split at A5 resolution 8, salt `tune-test-1`, and 70
tune buckets. Scoring: horizon 5 min, last moment 30 s, ramp 1 min, last-moment score 0.25, floor
0.05, and warm-up 1 min. Bootstrap: 1,000 resamples under seed 1.

Run id: `e60e3f6d-754a-565e-a166-b7346633c87e`.

★ marks the predictor the apps ran on 29 December 2026: LightCone at 1 km and 45°, with
`LastMove` at 20 m.

| Run | Predictor | Float | Precision | Recall | False alarms / h | F0.5 | Lead p10 / median / p90 | Passes | Notifications | False alarms | Repeats | Misses |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `e60e3f6d` ★ | LightCone, 1 km, 45°, horizon 5 min, `LastMove` at 20 m | `f32` | 0.682 [0.669, 0.695] | 0.893 [0.882, 0.904] | 3.16 [2.88, 3.42] | 0.716 [0.703, 0.728] | 20 / 40 / 90 s | 17,198 | 22,516 | 4,145 | 1,180 | 7 |

## Skew

Skew is how far the passes the apps can see depart from ground truth. It describes the detectors
and the data, not the predictor, so it plays no part in the comparison or the choice.

| Run | Online pass radius | Seen | Unmatched | Offset p10 / median / p90 | Passes | Passes seen | Visits | Visits unmatched |
|---|---|---|---|---|---|---|---|---|
| `e60e3f6d` | 250 m | 1.000 [1.000, 1.000] | 0.000 [0.000, 0.000] | −10 / −10 / 0 s | 18,554 | 18,554 | 18,554 | 0 |

## Comparison

### Against run `463046be`

The two runs share every setting. They read different versions of the silver tables. Each of the
four tables the pick and the replay read has a new fingerprint since 19 December. Under
seed 1, the pick holds the same 4,999 sessions in both runs. The 5,000th is `3c9227c6` in
`463046be`, and `0f3624ef` in `e60e3f6d`.

Each of the 4,999 shared sessions has the same outcomes in both runs: the same classes, the same
notification instants, and the same pass instants. The one swapped session accounts for every
difference in the counts. `0f3624ef` holds one false alarm, and `3c9227c6` held none. The
notifications rise from 22,515 to 22,516, and the false alarms from 4,144 to 4,145.

| Measure | `463046be` | `e60e3f6d` |
|---|---|---|
| Precision | 0.682 [0.670, 0.695] | 0.682 [0.669, 0.695] |
| Recall | 0.893 [0.883, 0.904] | 0.893 [0.882, 0.904] |
| False alarms / h | 3.16 [2.89, 3.42] | 3.16 [2.88, 3.42] |
| F0.5 | 0.716 [0.704, 0.729] | 0.716 [0.703, 0.728] |
| Lead p10 / median / p90 | 20 / 40 / 90 s | 20 / 40 / 90 s |

The intervals overlap on every measure, and the point values agree to three places.

### Pairs of predictors

The group holds one predictor, so it has no pair to compare.

## Trade-offs

The run leaves no trade-off open. It measures one predictor, and its measures match those of
19 December. LightCone at 1 km and 45°, with `LastMove` at 20 m, keeps its F0.5 of 0.716 and its
3.16 false alarms an hour on DE. The recommendation is to keep it.

## Choice

Keep LightCone at 1 km and 45°, with `LastMove` at 20 m. Its measures hold once its predictors
read the train's position and velocity through the `Estimator` trait.
