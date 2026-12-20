# LightCone's DE settings on DE and GB

This report scores LightCone at 1 km and 45°, with `LastMove` at 20 m, on DE and GB under one set
of settings. The apps ran that LightCone on 19 December 2026. Its settings were tuned and tested on
DE's geography, so its DE runs are the baseline. No tuning has seen GB, so its GB runs show whether
the settings score as well there. CrowFlies at 1 km runs beside each LightCone run for interest,
and plays no part in that question.

## Runs

Every group shares these settings: evaluation `replay-v1`, pick seed 1, and the test split at A5
resolution 8, salt `tune-test-1`, and 70 tune buckets. Scoring: horizon 5 min, last moment 30 s,
ramp 1 min, last-moment score 0.25, floor 0.05, warm-up 1 min. Bootstrap: 1,000 resamples under
seed 1. Every run uses `f32`, a radius of 1 km, a predictor horizon of 5 min, and `LastMove` at
20 m. LightCone's half-width is 45°.

★ marks the predictor the apps ran on 19 December 2026: LightCone at 1 km and 45°, with
`LastMove` at 20 m.

### DE, 5,000 sessions

Country DE, polled sessions with at least 90% realtime, 5,000 sessions.

Run ids: `463046be-131d-5214-a1bb-ace7d3b1fe95`, `f49ae7a1-2904-509b-9a27-f8ee8fab23cd`.

| Run | Predictor | Precision | Recall | False alarms / h | F0.5 | Lead p10 / median / p90 | Passes | Notifications | False alarms | Repeats | Misses |
|---|---|---|---|---|---|---|---|---|---|---|---|
| `463046be` ★ | LightCone | 0.682 [0.670, 0.695] | 0.893 [0.883, 0.904] | 3.16 [2.89, 3.42] | 0.716 [0.704, 0.729] | 20 / 40 / 90 s | 17,198 | 22,515 | 4,144 | 1,180 | 7 |
| `f49ae7a1` | CrowFlies | 0.365 [0.359, 0.371] | 0.903 [0.893, 0.914] | 18.63 [17.89, 19.39] | 0.414 [0.408, 0.420] | 20 / 40 / 100 s | 17,198 | 42,601 | 24,449 | 954 | 0 |

### GB, 5,000 sessions

Country GB, predicted sessions, realtime at least 0%, 5,000 sessions.

Run ids: `ebc72607-ffb3-5c9a-814b-2694538f6844`, `233dd47b-35df-5e25-a759-e8d06d050a33`.

| Run | Predictor | Precision | Recall | False alarms / h | F0.5 | Lead p10 / median / p90 | Passes | Notifications | False alarms | Repeats | Misses |
|---|---|---|---|---|---|---|---|---|---|---|---|
| `ebc72607` ★ | LightCone | 0.604 [0.593, 0.616] | 0.793 [0.780, 0.805] | 5.46 [5.06, 5.92] | 0.635 [0.623, 0.646] | 20 / 40 / 100 s | 31,544 | 41,377 | 6,987 | 3,005 | 159 |
| `233dd47b` | CrowFlies | 0.349 [0.342, 0.356] | 0.825 [0.811, 0.838] | 32.01 [30.91, 33.10] | 0.395 [0.387, 0.402] | 20 / 40 / 110 s | 31,544 | 74,538 | 40,955 | 2,039 | 0 |

### GB, every session

Country GB, predicted sessions, realtime at least 0%, all 123,101 sessions, from 13 to 20 December
2026.

Run ids: `cceb8c98-bd20-5492-86e7-6b8905b6407f`, `e7c9a9be-f60f-5954-bef9-893b03f8b1e0`.

| Run | Predictor | Precision | Recall | False alarms / h | F0.5 | Lead p10 / median / p90 | Passes | Notifications | False alarms | Repeats | Misses |
|---|---|---|---|---|---|---|---|---|---|---|---|
| `cceb8c98` ★ | LightCone | 0.606 [0.604, 0.609] | 0.796 [0.793, 0.799] | 5.32 [5.24, 5.41] | 0.637 [0.634, 0.639] | 20 / 40 / 100 s | 778,373 | 1,022,281 | 168,966 | 79,193 | 4,251 |
| `e7c9a9be` | CrowFlies | 0.349 [0.347, 0.350] | 0.830 [0.827, 0.833] | 32.04 [31.83, 32.25] | 0.394 [0.393, 0.396] | 20 / 40 / 110 s | 778,373 | 1,852,890 | 1,017,525 | 56,992 | 0 |

## Skew

Skew is how far the passes the apps can see depart from ground truth. It describes the detectors
and the data, not the predictor, so it plays no part in the comparison or the choice.

| Runs | Online pass radius | Seen | Unmatched | Offset p10 / median / p90 | Passes | Passes seen | Visits | Visits unmatched |
|---|---|---|---|---|---|---|---|---|
| `463046be`, `f49ae7a1` | 250 m | 1.000 [1.000, 1.000] | 0.000 [0.000, 0.000] | −10 / −10 / 0 s | 18,554 | 18,554 | 18,554 | 0 |
| `ebc72607`, `233dd47b` | 250 m | 1.000 [1.000, 1.000] | 0.000 [0.000, 0.000] | −20 / −10 / 0 s | 34,366 | 34,366 | 34,367 | 1 |
| `cceb8c98`, `e7c9a9be` | 250 m | 1.000 [1.000, 1.000] | 0.000 [0.000, 0.000] | −20 / −10 / 0 s | 859,689 | 859,689 | 859,709 | 20 |

## Comparison

### LightCone's DE baseline against GB

LightCone's DE run `463046be` is the baseline. The GB runs share its settings, and differ in
country and in the sessions each country's data allows.

| Measure | DE baseline `463046be` | GB, 5,000 sessions `ebc72607` | GB, every session `cceb8c98` |
|---|---|---|---|
| Precision | 0.682 [0.670, 0.695] | 0.604 [0.593, 0.616] | 0.606 [0.604, 0.609] |
| Recall | 0.893 [0.883, 0.904] | 0.793 [0.780, 0.805] | 0.796 [0.793, 0.799] |
| False alarms / h | 3.16 [2.89, 3.42] | 5.46 [5.06, 5.92] | 5.32 [5.24, 5.41] |
| F0.5 | 0.716 [0.704, 0.729] | 0.635 [0.623, 0.646] | 0.637 [0.634, 0.639] |
| Lead p10 / median / p90 | 20 / 40 / 90 s | 20 / 40 / 100 s | 20 / 40 / 100 s |
| Passes missed | 7 of 17,198 | 159 of 31,544 | 4,251 of 778,373 |

Both GB runs differ from the baseline on every measure, and score lower on each. On GB's week,
F0.5 falls by 0.079, precision by 0.076, and recall by 0.097. False alarms per hour rise from 3.16
to 5.32. The baseline misses 0.04% of its passes, and GB's week 0.55%. The lead time's p10 and
median match, and its p90 is 10 s later on GB.

The intervals are unpaired, and treat sessions as independent.

### CrowFlies

CrowFlies runs for interest, beside each LightCone run.

- **DE, 5,000 sessions.** LightCone and CrowFlies differ on precision, false alarms per hour, and
  F0.5. LightCone scores 0.716 F0.5 against 0.414, and raises 3.16 false alarms an hour against
  18.63. Their recall intervals overlap, so the runs cannot tell the two apart on recall.
- **GB, 5,000 sessions, and GB, every session.** The predictors differ on every measure, in the
  same directions in both groups. On GB's week, LightCone scores 0.637 F0.5 against 0.394, and
  raises 5.32 false alarms an hour against 32.04. CrowFlies scores higher on recall, 0.830 against
  0.796.

CrowFlies also scores lower on GB than on DE: its F0.5 falls from 0.414 to 0.394, and its recall
from 0.903 to 0.830.

## Trade-offs

The runs leave open why LightCone's DE settings score lower on GB. GB's sessions are predicted from
the timetable, where DE's are polled with at least 90% realtime. GB's sessions also pass crossings
nearly twice as often: 24.5 passes per scored hour in GB's week, against 13.1 in DE. Each of these
differences can lower a predictor's scores, and none of the runs isolates one. CrowFlies' own fall
on GB shows that the drop is not LightCone's alone.

Against CrowFlies, LightCone ranks first by F0.5 in every group, and raises about a sixth of
CrowFlies' false alarms per hour. In GB it gives up 0.034 recall for that.

LightCone at 1 km and 45°, with `LastMove` at 20 m, is the recommendation for the apps. It ranks
first by F0.5 on both countries' data, though it scores lower on GB than on DE's baseline.

## Choice

After these runs, the apps keep LightCone at 1 km and 45°, with `LastMove` at 20 m, and a horizon
of 5 minutes. The user took the recommendation. LightCone ranks first by F0.5 on both DE's and
GB's data, though its DE settings score lower on GB.
