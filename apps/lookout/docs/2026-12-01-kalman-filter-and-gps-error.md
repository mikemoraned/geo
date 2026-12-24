# A Kalman filter for the fixes, and a model of GPS error

*Research of 2026-12-01, with nothing built. It supports the slice "Improve Position/Velocity
Accuracy and Liveness" in [current-slice.md](current-slice.md). It assumes a reader who knows a
Kalman filter in outline: a state with a covariance, a predict step, and an update step. It sets
out the filter the slice needs, compares three Rust crates that implement one, and compares models
of GPS error for the evaluation. The evidence is each crate's documentation on docs.rs, and the
sources each section links. What the slice adopts moves to the predictor's
[README](../crates/predictor/README.md) and to [evaluation.md](evaluation.md), and the rest goes
stale.*

## The plan in one paragraph

Today the core takes the train's position from the latest fix, and its velocity from its last
move. The slice replaces both with the estimate of a Kalman filter. The filter tracks position and
velocity in metres, and assumes constant velocity between steps. Each fix's reported accuracy sets
how much the filter trusts that fix. Between fixes, a tick runs the predict step alone, so the
estimate keeps moving. To show that the filter helps, the evaluation adds simulated GPS error to
its exact train positions. A model fitted to our recorded sessions supplies that error.

## What the slice needs from a filter

A fix is a position that a receiver reports, with a timestamp. The filter has to work under four
conditions:

- **Fixes arrive irregularly.** On `/live` they arrive seconds apart. A recording holds one every
  10 s, and a tunnel holds none.
- **The estimate moves between fixes.** A tick asks for the estimate at the tick's time, so the
  position advances while no fix arrives.
- **Each fix has its own error.** A phone reports an accuracy with each fix. The device's receiver
  reports HDOP instead.
- **One build runs everywhere.** The core computes in `f32`. It runs on the device's ESP32, in a
  browser as WebAssembly, and on the host in the evaluation.

## The filter

### Notation

| Symbol | Meaning |
| --- | --- |
| `x` | The state: the filter's mean estimate of position and velocity. |
| `P` | The covariance of `x`: how uncertain each part is, and how the parts vary together. |
| `F(dt)` | The motion model, which moves `x` forward by `dt` seconds. |
| `Q(dt)` | The process noise: how far the true motion can depart from `F` within `dt`. |
| `H` | The parts of the state that a fix measures. |
| `R` | The covariance of a fix's error. |

The predict step moves `x` by `F`, and grows `P` by `Q`. The update step moves `x` towards the fix
by the gain `K`, and shrinks `P`. When `R` is small beside `P`, the filter follows each fix closely.
When `R` is large, the filter trusts its motion model, and smooths the fixes.

### A constant-velocity model

The state holds the train's position east `e` and north `n` of a reference point, in metres, and
their rates of change `ve` and `vn`. Between steps the velocity stays constant, and the position
advances by it. A fix measures the position alone:

```
x = [e, n, ve, vn]

F(dt) = | 1  0  dt  0 |        H = | 1  0  0  0 |
        | 0  1  0  dt |            | 0  1  0  0 |
        | 0  0  1   0 |
        | 0  0  0   1 |
```

`Q` follows the discrete white-noise acceleration model. It treats any change of velocity within a
step as an unknown acceleration, constant through the step, with variance `σa²`. For each axis:

```
Q_axis(dt) = σa² · | dt⁴/4  dt³/2 |
                   | dt³/2  dt²   |
```

[FilterPy](https://filterpy.readthedocs.io/en/latest/common/common.html)'s
`Q_discrete_white_noise` builds the same matrix. `σa` is the model's one setting. It sets how
quickly the estimate follows a change of speed, or the turn of a curve.

The speed is the length of `(ve, vn)`, and the heading is its bearing from north.

A constant-acceleration model adds an acceleration on each axis to the state, for six states in
all. [kalmanfilter.net](https://kalmanfilter.net/multiExamples.html)'s vehicle example uses one. It
models a change of speed directly. The constant-velocity model leaves a change of speed to `Q`, and
has two fewer states.

### Irregular fixes, and ticks

`F` and `Q` depend on `dt`, so the filter builds them at each step from the time since the previous
step. After a long gap the prediction is wide, so the filter weighs the next fix heavily.

A tick asks for the estimate at the tick's time, and leaves the filter unchanged. The estimate is
the last fix's state, moved forward by the predict step to the tick's time. The filter itself stays
at the last fix. A fix stamped before the latest tick, as a browser's often is, therefore still
updates the filter in timestamp order.

`P` grows with each second of prediction. After long enough without a fix, the estimate says
little, and the core stops moving it. How long is a setting.

### From a fix's accuracy to `R`

A phone reports a fix's accuracy as a radius in metres around the fix. The radius has a confidence
level: the probability that the circle contains the true position. `R` needs `σ`, the standard
deviation of the error on each axis.

Suppose the error on each axis is independent and normal, with deviation `σ`. The distance `d`
from the true position then follows a
[Rayleigh distribution](https://en.wikipedia.org/wiki/Rayleigh_distribution), with
`Pr(d ≤ kσ) = 1 − exp(−k²/2)`. An accuracy at confidence level `p` is therefore `kσ`, with
`k = √(−2 ln(1 − p))`:

| Radius | Confidence level | `k` |
| --- | --- | --- |
| Root mean square | 63% | 1.41 |
| 68% | 68% | 1.51 |
| 95% | 95% | 2.45 |

The filter then takes `σ = accuracy / k`, and `R = diag(σ², σ²)`.

The sources disagree on the confidence level:

- **The [Geolocation specification](https://www.w3.org/TR/geolocation/)** gives 68%. MDN still
  gives 95%, as older drafts of the specification did.
- **Apple** states none for `horizontalAccuracy`. An answer on
  [Apple's developer forums](https://developer.apple.com/forums/thread/699996) reads it as a root
  mean square radius.
- **The device's receiver** reports HDOP, the horizontal dilution of precision, rather than a
  radius. HDOP measures how much the satellites' geometry magnifies the error in each satellite's
  range, the UERE. HDOP times the UERE estimates the root mean square horizontal error
  ([Navipedia](https://gssc.esa.int/navipedia/index.php/Positioning_Error)). An accuracy derived
  this way is a root mean square radius, with `k` of 1.41.

A root mean square radius and a 68% radius differ by 7%. A 95% radius is 1.6 times a 68% one, so
the choice between 68% and 95% matters most. Our recorded sessions can show which holds, as
[Measuring our sessions](#measuring-our-sessions) sets out.

### Correlated error

The filter assumes each fix's error is independent of the previous fix's. GPS error drifts instead,
so consecutive fixes share much of their error. In vehicles, the correlation lasts up to four
minutes
([*Improving Localization Accuracy: Successive Measurements Error Modeling*](https://www.mdpi.com/1424-8220/15/7/15540)).

The filter averages correlated fixes as though they were independent. `P` then shrinks faster than the
true error does, and the filter mistakes a slow drift for motion. Two remedies exist:

- **Inflate `R`.** Each fix then counts for less. A sweep over a scale factor on the accuracy finds
  how much less.
- **Model the drift in the state.** Two more states, one per axis, carry the drift as a
  Gauss–Markov process, which [Three forms of error model](#three-forms-of-error-model) defines. The
  filter then separates drift from motion, at the cost of a correlation time to set.

### Keeping `P` valid in `f32`

`P` has to stay symmetric and positive definite. In `f32`, rounding can break either property, and
the filter can then diverge. Two forms of update guard against it:

- **The Joseph form** computes `P` as `(I − KH) P (I − KH)ᵀ + K R Kᵀ`, which stays symmetric
  ([adskalman](https://docs.rs/adskalman/0.18.0/adskalman/)).
- **Square-root and UD forms** carry a factor of `P` in place of `P`. Rebuilt from its factor, `P`
  stays positive definite. [minikalman](https://docs.rs/minikalman/0.9.1/minikalman/) recommends
  them for `f32` and fixed point.

### Working in metres

The filter works in metres on a plane, and fixes arrive in degrees. The
[geo](https://docs.rs/geo/0.32.0/geo/) crate's `Haversine` gives the bearing and distance from a
reference point to a fix, which place the fix on the plane. That plane is an azimuthal equidistant
projection. geo's
[`Destination`](https://docs.rs/geo/0.32.0/geo/algorithm/line_measures/trait.Destination.html)
turns a point on the plane back into degrees. The browser's picture uses the same projection.
Distortion grows with distance from the reference point, so the reference point follows the train.

[map_3d](https://docs.rs/map_3d/) and [nav-types](https://docs.rs/nav-types/) convert instead to a
local east-north-up frame on the WGS84 ellipsoid, at the cost of another crate.

### What the slice leaves out

- **Smoothing.** A Rauch–Tung–Striebel smoother revises past estimates with later fixes. The apps
  want the present estimate alone. Offline, a smoother can clean up ground truth.
- **Non-linear filters.** The extended and unscented Kalman filters take a non-linear model, such
  as one in degrees, or one along a curved track. A constant-velocity model on a plane is linear.
- **Other sensors.** The receiver's own speed, and the phone's accelerometer, can each feed the
  filter. The core ignores the receiver's speed today, since phones often omit it.
- **Map-matching.** Placing each fix on the rail reduces the problem to one dimension, along the
  track.
  [Newson and Krumm](https://www.microsoft.com/en-us/research/publication/hidden-markov-map-matching-noise-sparseness/)
  match fixes to roads with a hidden Markov model. That needs the rail as a graph, which the core
  lacks.

## Three crates

All three crates implement the linear Kalman filter, and accept `f32`. They differ in three ways:
how a caller changes `F`, `Q`, and `R` at each step, how they keep `P` valid, and what they bring
to the device. The figures come from crates.io, lib.rs, GitHub, and RustSec on 2026-12-01.

| | [adskalman](https://github.com/strawlab/adskalman-rs) 0.18.0 | [kfilter](https://github.com/dw-labs-org/kfilter) 0.5.1 | [minikalman](https://github.com/sunsided/minikalman-rs) 0.9.1 |
| --- | --- | --- | --- |
| Matrices | nalgebra 0.35, as the host already uses | nalgebra 0.34, a second copy on the host | fixed buffers of its own, with no heap |
| Without `std` | with `default-features = false` | by default | by default |
| `F`, `Q`, and `R` at each step | traits the caller implements | a custom `System` and `Measurement` | buffers the caller overwrites |
| Keeps `P` valid by | the Joseph form, by default | nothing documented | square-root and UD forms |
| Also offers | a Rauch–Tung–Striebel smoother, with `std` | extended and unscented filters | both smoothers, extended and unscented filters, and a constant-velocity helper |
| Maintainer | Andrew Straw, in the strawlab organisation | domw95, in the dw-labs-org organisation | Markus Mayer, on a personal account |
| First release | May 2020 | July 2024 | June 2023 |
| Releases in the last 12 months | 1, in August 2026 | 2, in May 2026 | 5, from April to November 2026 |
| Downloads, all time and last 90 days | 274,398 and 37,934 | 25,128 and 10,202 | 56,010 and 10,089 |
| Crates that depend on it | 2 | none | 2 |
| Published by | its CI alone, through crates.io's trusted publishing | its owner's token | its owner's token |
| CI | build and test, and release | pull requests, pushes, and release | 10 workflows, among them an STM32 build, WebAssembly, and Kani proofs |

Three things hold of all three. Each is, in effect, one person's work: one author made all but one
of its commits. None has a security policy, and RustSec lists no advisory against any of them.
Each takes the MIT licence, and adskalman and minikalman offer Apache-2.0 as well.

[nalgebra](https://nalgebra.rs/), which adskalman and kfilter build on, is used at another scale.
The dimforge organisation maintains it, 2,232 crates depend on it, and it has 106 million
downloads. It patches older releases as well as the newest: 0.33.3 and 0.34.2 came out in March
2026. RustSec lists one advisory against it, RUSTSEC-2021-0070, patched in 0.27.1.

### How they compare

kfilter trails the other two. minikalman has kfilter's features: it builds without `std`, and
offers the extended and unscented filters. adskalman is far more widely used. kfilter's docs show no guard on `P`, and
every example uses `f64`. No crate depends on it, and its traits changed incompatibly in August
2025.

adskalman has the longest record and the widest use, with five times the all-time downloads of the
next crate.

- **For:** its nalgebra is the version the host's lock already holds, through `statrs`. Each of its
  last three releases moved it to a newer nalgebra.
- **For:** its traits let `F` and `Q` follow each step's `dt`, and `R` each fix's accuracy.
- **For:** its update uses the Joseph form by default.
- **For:** only its CI can publish it.
- **Against:** its one maintainer has released about once a year since 2024. The commits of 0.18.0
  credit an AI coding agent in their messages.
- **Against:** its default features turn on `std` and `log`, and each update then logs many times
  at trace level. `default-features = false` turns both off.
- **Against:** its batch functions assume one `dt` for every step, so a caller with irregular fixes
  calls `step` itself.
- **Against:** it has no square-root form, and no non-linear filter.

minikalman is built for embedded targets.

- **For:** it needs no nalgebra and no heap, since every matrix sits in a fixed buffer.
- **For:** its square-root and UD forms keep `P` valid in `f32`.
- **For:** it has the most thorough CI of the three.
- **Against:** its one maintainer works on a personal account. Its releases paused for 22 months
  before April 2026.
- **Against:** nine incompatible releases, four of them in under four weeks, show an API still
  moving.
- **Against:** macros generate its buffer types, which its docs warn can confuse an IDE.

### On the device

The device is an M5 board with an ESP32 at 160 MHz, a single-precision FPU, 8 MB of flash, and
2 MB of PSRAM ([device.md](device.md)). Four facts bear on the choice:

- **`std` is available.** The device builds on ESP-IDF with the standard library, so a crate's
  `std` feature is no obstacle.
- **nalgebra on the ESP32's Xtensa cores is untested.** This research found no report of nalgebra
  on an ESP32, for or against. A device build of the chosen crate settles it. minikalman avoids the
  question.
- **`f32` puts `P` at risk.** The Joseph form keeps `P` symmetric, and the square-root and UD forms
  keep it positive definite.
- **Stack frames stay small.** A four-state filter's largest matrix holds 16 numbers, 64 bytes in
  `f32`. A function commits its whole frame on entry
  ([device.md](device.md#stacks-and-how-overflow-presents)), and 64 bytes fits in any task's stack.

### Writing it by hand

A constant-velocity filter is a few lines of nalgebra over 4×4 matrices. The repo's Rust rules
prefer a published crate to a hand-written version of a known algorithm, so this route stays a
fallback.

## A model of GPS error

### Why the evaluation needs one

The evaluation replays train sessions derived from the timetable, and their positions are exact. A
phone's fixes carry error. To compare estimators, the evaluation adds simulated error to the exact
positions. The passes it scores against still come from the exact positions.

### Terms

- **Error:** the distance from a fix to where the receiver was. Live, it is unknown. In a
  simulation, the model chooses it.
- **Accuracy:** the receiver's own estimate of its error, as a radius, which
  [From a fix's accuracy to `R`](#from-a-fixs-accuracy-to-r) sets out.
- **Multipath:** a signal reflected off a surface before it reaches the antenna. In dense cities it
  puts a phone's fixes 50 m or more from the truth ([Uber](https://www.uber.com/blog/rethinking-gps/)).
- **Correlation time `τ`:** how long an error persists. Two errors `τ` apart correlate at 1/e,
  about 0.37.
- **Gap:** a stretch without fixes, from a tunnel, a cutting, or a suspended page.
- **Outlier:** a fix far from those around it, such as one that multipath places.

### Three forms of error model

**Independent.** Each fix's error is drawn afresh, normal with deviation `σ` on each axis.

- **For:** one setting, and the filter's own assumption.
- **Against:** a phone's error persists across fixes. Averaging removes independent error faster
  than drift, so this form flatters the filter.

**Gauss–Markov.** Each axis's error keeps a fraction `φ` of the previous fix's error, and adds fresh
normal noise:

```
e(k) = φ · e(k−1) + σ · √(1 − φ²) · w(k),    φ = exp(−Δt / τ)
```

`w(k)` is standard normal, and `Δt` is the time between fixes. The error's deviation stays `σ` at
any `Δt`. This series is a first-order
[Gauss–Markov process](https://en.wikipedia.org/wiki/Gauss%E2%80%93Markov_process) sampled at
intervals, also called an AR(1) series.

- **For:** the usual model of slowly drifting GPS error. Independent error is its limit as `τ` goes
  to zero, and a fixed bias is its limit as `τ` goes to infinity.
- **Against:** a second setting, `τ`, to measure.

**Resampled real error.** The evaluation adds error series measured on our recorded sessions to the
train sessions.

- **For:** real structure, with no form to choose.
- **Against:** only the error across the track can be measured, from few sessions. A long train
  session needs several series stitched together.

### Three additions to any form

- **Gaps.** Fixes drop out, so that the intervals between fixes match those recorded.
- **Outliers.** A share of fixes takes a large error.
- **A reported accuracy.** Each fix carries an accuracy, related to its error as a phone's is. The
  filter reads the accuracy, so a simulation without one tests a different filter from the apps'.

### Measuring our sessions

The recorded sessions in `session_sample_v3` hold a phone's fixes, one every 10 s, each with its
accuracy. Their true positions are unknown. Each fix was taken on a train, though, so its distance
to the nearest rail line is its error across the track. Signed by the side of the line the fix
falls on, that distance gives four measures:

- **`σ`.** If the error is alike in every direction, the root mean square of the cross-track error
  estimates `σ` on each axis.
- **`τ`.** The correlation between cross-track errors 10 s, 20 s, and further apart estimates `τ`.
- **Gaps.** The intervals between fixes longer than 10 s give the gaps.
- **The accuracy's confidence level.** Grouped by accuracy, each group's cross-track error gives its
  own `σ`. The ratio of accuracy to `σ` is `k`, which places the accuracy in the table in
  [From a fix's accuracy to `R`](#from-a-fixs-accuracy-to-r). A ratio steady across groups shows
  that the accuracy follows the error.

Two caveats apply. The error along the track is invisible. Where the nearest line is a parallel
track, the distance understates the error.

For scale, gps.gov gives a phone under open sky as typically within 4.9 m
([GPS Accuracy](https://archive.gps.gov/systems/gps/performance/accuracy/)). This research found no
measurement of a phone's error inside a train carriage, so our sessions are the only measurement.

## What stays open

- **The crate**, which has to build and run on the device.
- **The error model's form**, once our sessions are measured.
- **Constant velocity or constant acceleration.**
- **Correlated error:** whether inflating `R` suffices, or the drift needs states of its own.
- **The confidence level of a phone's accuracy**, once our sessions are measured.
- **The UERE the device assumes**, to turn HDOP into an accuracy.

## Further reading

- [*Kalman and Bayesian Filters in Python*](https://github.com/rlabbe/Kalman-and-Bayesian-Filters-in-Python)
  is a free book of notebooks. Its chapters "Kalman Filter Math" and "Designing Kalman Filters"
  cover each choice in this doc.
- [kalmanfilter.net](https://kalmanfilter.net/kalmanmulti.html) states the equations, with worked
  [examples](https://kalmanfilter.net/multiExamples.html) that include a vehicle's position.
- [Welch and Bishop](https://techreports.cs.unc.edu/papers/95-041.pdf) is the short reference.
- [*How a Kalman filter works, in pictures*](https://www.bzarg.com/p/how-a-kalman-filter-works-in-pictures/)
  builds the filter up from overlapping bell curves.
- MathWorks'
  [*Understanding Kalman Filters*](https://www.mathworks.com/videos/series/understanding-kalman-filters.html)
  is a series of seven short videos. The first estimates a car's position from GPS.
- Steve Brunton's
  [*Control Bootcamp*](https://www.youtube.com/playlist?list=PLMrJAkhIeNNR20Mz-VpzgfQs5zrYi085m)
  derives the filter as an optimal observer.
