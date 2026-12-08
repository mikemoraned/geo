# A Kalman filter for the fix, and a model of GPS error

*Research of 2026-12-01, with nothing built. It is for whoever works on the slice "Improve
Position/Velocity Accuracy and Liveness" in [current-slice.md](current-slice.md). It explains the
parts of a Kalman filter that the slice uses, and compares three Rust crates that implement one. It
also compares models of the error in a GPS fix. The evidence is each crate's documentation on
docs.rs, and the sources each section links. What the slice adopts moves to the predictor's
[README](../crates/predictor/README.md) and to [evaluation.md](evaluation.md), and the rest goes
stale.*

## What the slice asks of a filter

A fix is a position a receiver reports, with the instant it holds for. The core takes the latest
fix as the train's position. It takes the velocity from the train's last move beyond a radius of
stillness. The slice replaces both with a filter's estimate, and the filter works under four
conditions:

- **Fixes arrive irregularly.** They arrive seconds apart on `/live`, every 10 s in a recording,
  and not at all in a tunnel.
- **The estimate moves between fixes.** A tick asks for the estimate at the tick's instant, so the
  position advances while no fix arrives.
- **Each fix brings its own error.** A phone reports an accuracy with each fix. The device's
  receiver reports HDOP instead.
- **One build runs everywhere.** The core runs in `f32` on the M5's ESP32, in a browser as
  WebAssembly, and on the host in an evaluation.

## A Kalman filter, in the parts the slice uses

### Where to learn it

- [*How a Kalman filter works, in pictures*](https://www.bzarg.com/p/how-a-kalman-filter-works-in-pictures/)
  builds the filter up from overlapping bell curves.
- MathWorks'
  [*Understanding Kalman Filters*](https://www.mathworks.com/videos/series/understanding-kalman-filters.html)
  is a series of seven short videos. The first estimates a car's position from GPS.
- Steve Brunton's
  [*Control Bootcamp*](https://www.youtube.com/playlist?list=PLMrJAkhIeNNR20Mz-VpzgfQs5zrYi085m)
  lectures derive the filter as an optimal observer, and work an example in MATLAB.
- [*Kalman and Bayesian Filters in Python*](https://github.com/rlabbe/Kalman-and-Bayesian-Filters-in-Python)
  is a free book of notebooks. Its chapters "Kalman Filter Math" and "Designing Kalman Filters"
  cover each choice below.
- [kalmanfilter.net](https://kalmanfilter.net/kalmanmulti.html) states the equations, with worked
  [examples](https://kalmanfilter.net/multiExamples.html) that include a vehicle's position.
- [Welch and Bishop](https://techreports.cs.unc.edu/papers/95-041.pdf) is the short reference.

### Belief, prediction, and update

A Kalman filter holds a belief about a state. The belief is a mean `x`, and a covariance `P` that
says how uncertain each part of `x` is, and how the parts vary together. The filter alternates two
steps:

- **Predict.** A motion model `F` moves `x` forward by the time since the last step, `dt`. `P`
  grows by `Q`, which says how far the motion can depart from the model within `dt`.
- **Update.** A fix `z` arrives with `R`, the covariance of its error. The gain `K` weighs the
  prediction against the fix by their covariances. `x` moves towards the fix by `K` times their
  difference, and `P` shrinks.

A small `R` beside `Q` makes the filter follow each fix closely. A large one makes it trust its
motion model, and smooth the fixes.

### A constant-velocity model

The state is where the train is and how fast it moves, in metres on a plane. It holds east `e`,
north `n`, and their rates `ve` and `vn`. The velocity holds between steps, and the position
advances by it. A fix measures the position alone:

```
x = [e, n, ve, vn]

F(dt) = | 1  0  dt  0 |        H = | 1  0  0  0 |
        | 0  1  0  dt |            | 0  1  0  0 |
        | 0  0  1   0 |
        | 0  0  0   1 |
```

`Q` follows the discrete white-noise acceleration model. An unknown acceleration of variance `σa²`
acts through each step, constant within it. For each axis:

```
Q_axis(dt) = σa² · | dt⁴/4  dt³/2 |
                   | dt³/2  dt²   |
```

FilterPy's [`Q_discrete_white_noise`](https://filterpy.readthedocs.io/en/latest/common/common.html)
builds the same matrix. `σa` is the motion model's one setting. A train changes speed slowly, and a
curve turns its velocity, so `σa` sets how quickly the estimate follows either.

The speed is the length of `(ve, vn)`, and the heading is its bearing from north.

A constant-acceleration model adds the acceleration to the state. kalmanfilter.net's vehicle
example uses one, and its `Q` lets it follow turns, where the acceleration changes. A
constant-velocity model has two fewer states, and leaves a change of speed to `Q`.

### Irregular fixes, and ticks

`F` and `Q` depend on `dt`, so each step builds them from the time since the last. A fix after a
long gap meets a wide prediction, and the filter weighs it heavily.

A tick predicts without an update. The estimate at the tick's instant is the last fix's belief,
moved forward by the time since. The belief itself stays at the last fix's instant, so a tick
leaves the filter unchanged. A fix stamped before the latest tick, as a browser's often is, still
updates the filter in order.

`P` grows with each second of prediction. After long enough without a fix, the estimate says
little, and the core stops moving it. How long is a setting.

### From a fix's accuracy to `R`

The slice takes `R` from the accuracy that each fix reports. An accuracy is a radius about the
reported position, at some confidence. If each axis's error is normal with deviation `σ`, the
distance from the truth follows a
[Rayleigh distribution](https://en.wikipedia.org/wiki/Rayleigh_distribution). A radius that holds
the truth with probability `p` is then `σ · √(−2 ln(1 − p))`:

| Radius | Holds the truth | In units of `σ` |
| --- | --- | --- |
| Root mean square | 63% | 1.41 |
| 68% | 68% | 1.51 |
| 95% | 95% | 2.45 |

Each source states its confidence differently:

- **The [Geolocation specification](https://www.w3.org/TR/geolocation/)** gives the accuracy at
  the 68% confidence level. MDN still gives 95%, as older drafts of the specification did.
- **Apple** states no confidence for `horizontalAccuracy`. An answer on
  [Apple's developer forums](https://developer.apple.com/forums/thread/699996) reads it as a root
  mean square radius, which holds the truth 63% to 68% of the time.
- **The device's receiver** reports HDOP rather than a radius. The horizontal error is about HDOP
  times the error in each satellite's range, the UERE
  ([Navipedia](https://gssc.esa.int/navipedia/index.php/Positioning_Error)).

`R` is then `σ²` on each axis, with `σ` the accuracy divided by its units of `σ`. A root mean
square radius and a 68% radius differ by 7%. A 95% radius is 1.6 times a 68% one. Our own sessions
can show which confidence a phone's accuracy holds.

### Correlated error

The filter assumes each fix's error is independent of the one before. GPS error is not independent:
it drifts, so an error persists across fixes. In vehicles, the correlation lasts up to four minutes
([*Improving Localization Accuracy: Successive Measurements Error Modeling*](https://www.mdpi.com/1424-8220/15/7/15540)).

Fed correlated error, the filter believes it has averaged more than it has. It takes a slow drift
for motion, and its `P` understates the error. Two remedies exist:

- **A larger `R` than the error's own.** Each fix then counts for less. A sweep over the
  accuracy's scale tunes how much less.
- **The error in the state.** Two more states, one per axis, carry the drift as a Gauss–Markov
  process. The filter then tells the drift from the motion, at the cost of a correlation time to
  set.

### `f32`, and keeping `P` valid

`P` is symmetric and positive definite. Rounding in `f32` can break either property, and a broken
`P` can make the filter diverge. Two kinds of update guard against it:

- **The Joseph form** updates `P` as `(I − KH) P (I − KH)ᵀ + K R Kᵀ`, which stays symmetric
  ([adskalman](https://docs.rs/adskalman/0.18.0/adskalman/)).
- **Square-root and UD forms** carry a factor of `P` in place of `P`, and rebuild `P` as a product
  that stays positive definite. [minikalman](https://docs.rs/minikalman/0.9.1/minikalman/) directs
  a filter whose `P` loses definiteness, as in `f32` or fixed point, to them.

### Working in metres

The filter's plane is in metres, and fixes are in degrees. geo's `Haversine` gives the bearing and
distance from a reference point to each fix, which place the fix on an azimuthal equidistant plane.
Its [`Destination`](https://docs.rs/geo/0.32.0/geo/algorithm/line_measures/trait.Destination.html)
turns a point on that plane back into degrees. The browser's picture uses the same projection. The
plane's distortion grows with distance from the reference, so the reference follows the train.

[map_3d](https://docs.rs/map_3d/) and [nav-types](https://docs.rs/nav-types/) convert instead to a
local east-north-up frame on the WGS84 ellipsoid, at the cost of another crate.

### What the slice leaves out

- **Smoothing.** A Rauch–Tung–Striebel smoother improves past estimates with later fixes. The apps
  want the present estimate, so they have no use for one. It can clean ground truth offline.
- **Non-linear filters.** The extended and unscented Kalman filters take a non-linear model, such
  as one in degrees, or one along a curved track. A constant-velocity model on a plane is linear.
- **Other sensors.** The receiver's own speed, and the phone's accelerometer, can each enter as a
  measurement. The core ignores the receiver's speed today, since a phone often leaves it out.
- **Map-matching.** Placing each fix on the rail turns the problem into one dimension, along the
  track.
  [Newson and Krumm](https://www.microsoft.com/en-us/research/publication/hidden-markov-map-matching-noise-sparseness/)
  match fixes to roads with a hidden Markov model. It needs the rail as a graph, which the core
  lacks.

## Three crates

All three implement the linear filter and accept `f32`. They differ in how a caller changes `F`,
`Q`, and `R` between steps, and in what they bring to the M5. They also differ in how widely they
are used. The figures come from crates.io, lib.rs, GitHub, and RustSec on 2026-12-01.

### What each offers

| | adskalman 0.18.0 | kfilter 0.5.1 | minikalman 0.9.1 |
| --- | --- | --- | --- |
| Licence | MIT or Apache-2.0 | MIT | MIT or Apache-2.0 |
| Matrices | nalgebra 0.35 | nalgebra 0.34 | its own fixed buffers |
| Without `std` | with `default-features = false` | by default | by default |
| `F` and `Q` each step | a trait the caller implements | a custom `System` | buffers the caller overwrites |
| `R` each fix | a trait the caller implements | a custom `Measurement` | a buffer the caller overwrites |
| Keeping `P` valid | Joseph form, by default | none documented | square-root and UD forms |
| Smoothers | Rauch–Tung–Striebel, with `std` | none documented | Rauch–Tung–Striebel, and fixed-lag |
| Non-linear filters | none | extended and unscented | extended and unscented |

### Who maintains each, and who uses it

| | adskalman | kfilter | minikalman |
| --- | --- | --- | --- |
| Repository | [strawlab/adskalman-rs](https://github.com/strawlab/adskalman-rs) | [dw-labs-org/kfilter](https://github.com/dw-labs-org/kfilter) | [sunsided/minikalman-rs](https://github.com/sunsided/minikalman-rs) |
| Maintainer | Andrew Straw, in the strawlab organisation | domw95, in the dw-labs-org organisation | Markus Mayer, on a personal account |
| People with commits | 2, one with 112 of 113 | 2, one with 89 of 90 | 2, one with 434 of 435 |
| First release | May 2020 | July 2024 | June 2023 |
| Releases in the last 12 months | 1, in August 2026 | 2, in May 2026 | 5, from April to November 2026 |
| Downloads, all time | 274,398 | 25,128 | 56,010 |
| Downloads, last 90 days | 37,934 | 10,202 | 10,089 |
| Crates that depend on it | 2: kalman_filters, as an option, and typed-kalman, in tests | none | 2: marg-orientation and miniident |
| GitHub stars | 91 | 28 | 21 |
| Automated dependency updates | Dependabot | none | Dependabot |
| Publishing | by its CI alone, through crates.io's trusted publishing | with its owner's token | with its owner's token |
| CI workflows | 2: build and test, and release | 3: pull requests, pushes, and release | 10, among them an STM32 build, WebAssembly, and Kani proofs |
| Security policy | none | none | none |
| RustSec advisories | none | none | none |

All three are, in effect, one person's work. None has a security policy in its repository, and
RustSec lists no advisory against any of them.

nalgebra, which adskalman and kfilter build on, is used at another scale. The dimforge
organisation maintains it, 2,232 crates depend on it, and it has 106 million downloads. It patches
older releases as well as the newest: 0.33.3 and 0.34.2 came out in March 2026. RustSec lists one
advisory against it, RUSTSEC-2021-0070, on deserialising a `VecStorage`, patched in 0.27.1.

### adskalman

- **For:** the longest record and the widest use of the three. It has released since 2020, with
  about five times the downloads of the next.
- **For:** its nalgebra is the version the host's lock already holds, through `statrs`, so the
  host builds no second copy. Each of its last three releases moved it to a newer nalgebra.
- **For:** the caller implements the motion and fix models as traits, so `F`, `Q`, and `R` follow
  each step's `dt` and each fix's accuracy.
- **For:** its update uses the Joseph form by default.
- **For:** only its CI can publish it, through trusted publishing.
- **Against:** one maintainer, who has released about once a year since 2024. The commits of 0.18.0
  credit an AI coding agent in their messages.
- **Against:** its default features turn on `std` and `log`, and each update then logs at trace
  level many times. `default-features = false` turns both off.
- **Against:** its batch functions assume one `dt` for every step, so a caller with irregular fixes
  drives `step` itself.
- **Against:** it has no square-root form, and no non-linear filter.

### kfilter

- **For:** it builds without `std` by default, and adds the extended and unscented filters.
- **Against:** no crate on crates.io depends on it, and no automated update runs on it.
- **Against:** it depends on nalgebra 0.34, so the host builds two versions of nalgebra. lib.rs
  marks that version obsolete.
- **Against:** its docs show no Joseph form or other guard on `P`, and every example is `f64`. An
  open issue from October 2026 proposes another fix for numerical stability and symmetry.
- **Against:** its built-in linear model fixes `F` and `Q` when built. A `dt` for each step needs a
  custom `System`.
- **Against:** its traits changed incompatibly in August 2025.

### minikalman

- **For:** it needs no nalgebra and no heap: every matrix sits in a fixed buffer.
- **For:** its square-root and UD forms keep `P` valid in `f32`.
- **For:** the most thorough CI of the three. Its workflows build it for an STM32 and for
  WebAssembly, and run Kani proofs.
- **For:** it has a constant-velocity helper, both smoothers, and the extended and unscented
  filters.
- **Against:** one maintainer, on a personal account. Its releases paused for 22 months before
  April 2026.
- **Against:** four releases in under four weeks, and nine incompatible ones in all, show an API
  still moving.
- **Against:** its buffers are types that macros generate, which its docs warn can confuse an IDE.

### On the M5

The board is an ESP32 at 160 MHz, with a single-precision FPU, 8 MB of flash, and 2 MB of PSRAM
([device.md](device.md)). Four facts bear on the choice:

- **`std` is available.** The device builds on ESP-IDF with the standard library, so a crate's
  `std` feature is no obstacle.
- **nalgebra on Xtensa is untested here.** This research found no report of nalgebra on an ESP32,
  for or against. A device build of the chosen crate settles it. minikalman avoids the question.
- **`f32` puts `P` at risk.** The Joseph form keeps `P` symmetric, and the square-root and UD forms
  keep it positive definite.
- **Frames stay small.** A four-state filter's largest matrix holds 16 numbers, 64 bytes in `f32`.
  A function commits its whole frame on entry
  ([device.md](device.md#stacks-and-how-overflow-presents)), and 64 bytes fits any of them.

### nalgebra by hand

A constant-velocity filter is a few lines of nalgebra over 4×4 matrices. The repo's Rust rules
prefer a published crate to a hand-written version of a known algorithm, so this route stays a
fallback.

## Models of the error in a fix

### Terms

- **Error:** how far a fix lies from where the receiver was. Live, it is unknown. In a simulation,
  it is chosen.
- **Accuracy:** the receiver's own estimate of its error, as a radius, as
  [From a fix's accuracy to `R`](#from-a-fixs-accuracy-to-r) sets out.
- **Multipath:** a signal reflected off a surface before it reaches the antenna. In dense cities it
  puts a phone's fixes 50 m or more from the truth
  ([Uber](https://www.uber.com/blog/rethinking-gps/)).
- **HDOP:** how far the satellites' geometry scales the error in each range into horizontal error
  ([Dilution of precision](https://en.wikipedia.org/wiki/Dilution_of_precision)).
- **Correlation time `τ`:** how long an error persists. Two errors `τ` apart correlate at 1/e,
  about 0.37.
- **Gauss–Markov process:** a random process whose next value depends on its present value alone,
  with normal steps. The first-order form is the
  [Ornstein–Uhlenbeck process](https://en.wikipedia.org/wiki/Ornstein%E2%80%93Uhlenbeck_process).
  Sampled at intervals, it is an AR(1) series
  ([Gauss–Markov process](https://en.wikipedia.org/wiki/Gauss%E2%80%93Markov_process)).
- **Gap:** a stretch without fixes, from a tunnel, a cutting, or a suspended page.
- **Outlier:** a fix far from those around it, such as one placed by a reflected signal.

### Three forms

**Independent per fix.** Each fix's error is drawn afresh, normal with deviation `σ` on each axis.

- **For:** one setting, and the filter's own assumption.
- **Against:** a phone's error persists across fixes. Averaging removes more of an independent
  error, so this form flatters the filter.

**Gauss–Markov per axis.** Each axis's error follows this series, with `w(k)` drawn standard
normal:

```
e(k) = φ · e(k−1) + σ · √(1 − φ²) · w(k),    φ = exp(−Δt / τ)
```

The error's deviation stays `σ` at any interval `Δt`.

- **For:** the usual model of slowly changing GPS error. Independent error and a fixed bias are its
  limits, as `τ` goes to zero and to infinity.
- **Against:** a second setting, `τ`, to measure.

**Resampled real error.** Error series measured on recorded sessions are added to train sessions.

- **For:** real structure, with no form to choose.
- **Against:** only the error across the track can be measured, from few sessions. A series has to
  be stitched together to cover a long train session.

### Three additions to any form

- **Gaps.** Fixes drop out, so that the intervals between fixes match those recorded.
- **Outliers.** A share of fixes takes a large error.
- **A reported accuracy.** Each fix carries an accuracy, related to its error as a phone's is. The
  filter reads it, so a simulation without it tests a different filter from the one the apps run.

### Measuring our sessions

The recorded sessions in `session_sample_v3` hold a phone's fixes, one every 10 s, each with its
accuracy. Their true positions are unknown, but each fix was taken on a train. Its distance to the
nearest rail line is therefore its error across the track. The sessions give four measures:

- **`σ`.** If the error is alike in every direction, its spread across the track estimates `σ` on
  each axis.
- **`τ`.** The correlation between errors 10 s, 20 s, and further apart estimates `τ`.
- **Gaps.** The intervals between fixes longer than 10 s give the gaps.
- **The accuracy's confidence.** Grouped by accuracy, each group's spread across the track gives
  its `σ`. The ratio of accuracy to `σ` places the accuracy in the Rayleigh table. A ratio steady
  across groups shows that the accuracy follows the error.

Two caveats apply. The error along the track is invisible. Where the nearest line is a parallel
track, the distance understates the error.

For scale, gps.gov gives a phone under open sky as typically within 4.9 m
([GPS Accuracy](https://archive.gps.gov/systems/gps/performance/accuracy/)). This research found no
measure of a phone's error inside a train carriage, so our sessions are the only one.

## What stays open

- **The crate**, which has to build and run on the M5.
- **The error model's form**, once our sessions are measured.
- **Constant velocity or constant acceleration.**
- **Correlated error:** whether a larger `R` suffices, or the drift needs states of its own.
- **HDOP:** what range error the device assumes, to turn HDOP into an accuracy.
