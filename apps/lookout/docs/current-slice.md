# Current Slice: (minimally) Improve Position/Velocity Liveness, including Kiosk updates

Milestone: V1 MVP

### Target

This is a cut-down version of the "Improve Position/Velocity Accuracy and Liveness" slice, which we should still do. However this focusses on the minimum that allows the real App and Kiosk to update as time tick passed, even without an updated GPS sample.

### Straw Man

#### Minimal Estimator

We should extract the first stages of the "Improve Position/Velocity Accuracy and Liveness" slice i.e. the needed refactoring so that everything that needs a position, direction, or velocity uses a single source hidden behind an expandable implementation.

Then we can implement a very simple Estimator that just propagates forward based on current position, direction and speed.

No need for Kalman at this point and instead whenever we get a new GPS Sample, we just take that directly as ground truth on position, without any further interpretation or merging. We also don't need to implement a measurement framework, and, for now, we'll just assume it is better.

#### Updated and simplified Kiosk

Now that we have a live update on each tick, we can simplify Kiosk's, on all platforms, to replay at real speed i.e. one second per second.


### What an estimate is

An estimate is the train's position, speed, and heading at a time `t`. An estimator computes it
from the fixes so far, for any time it is asked about, such as a tick's. Everything in the core
that reads a position or a velocity reads the estimate. Passes, the trace, and the receiver's
satellites and HDOP still read the fix.

Two estimators exist at the end. `LastMove` is today's: the latest fix, the velocity of the last
move, and no movement between fixes. `DeadReckoning` takes `LastMove`'s velocity and moves the
latest fix along it for the time since that fix. At a fix's own instant the two agree.

### Decisions

Decisions taken before starting, as each changes what gets built. Confirmed 2026-12-29.

- **This slice takes the refactor from "Improve Position/Velocity Accuracy and Liveness".** That
  slice's refactor group, its decision on one `Estimator` trait, and its re-render on each tick
  move here. It then builds on what this slice leaves.
- **One `Estimator` trait replaces `VelocityEstimator`.** It has `observe(sample)` and
  `estimate_at(t)`, which returns an `Estimate`: the instant it holds for, a position, and a
  velocity once the train has moved. A single fix gives a position without a velocity, and
  CrowFlies still measures distances from it. A trait that answers for any `t` admits a Kalman,
  curve-following, or map-matching estimator unchanged.
- **An arrival counts from the instant of the estimate, and the horizon from the clock.**
  `LastMove` dates its estimate at the latest fix, so a tick leaves its arrivals where they were,
  and a crossing can come within the horizon. Counting the arrival from the tick would push it
  back each second, since `LastMove` never moves the train.
- **`DeadReckoning` is a second estimator, and `LastMove` stays as it is.** `LastMove` keeps "no
  movement between fixes", the baseline a later filter is measured against. Extending `LastMove`
  to extrapolate would lose that baseline.
- **`DeadReckoning` propagates for as long as no fix arrives.** Each tick moves the estimate on,
  with no staleness limit. A fix replaces the estimate outright, with no merging. A limit would
  stop a train lost in a tunnel from running on, and waits for the slice that measures one.
- **Passes come from fixes.** `OnlineDetector` keeps reading `Event::Sampled` alone, so a pass
  needs a real position within its radius. An estimate can claim a pass the train never made,
  and would change the evaluation's skew measure.
- **The evaluation keeps `LastMove`, and no measure moves.** A replay feeds fixes alone, so a
  run predicts only at fixes, where both estimators agree. The slice measures nothing new, and
  takes `DeadReckoning` to be better between fixes.
- **The board dates a tick from the latest fix.** A tick carries the latest fix's instant plus the
  `Instant` elapsed since the board saw that fix. The board has neither NTP nor an RTC, and
  setting a system clock from RMC still leaves the kiosk needing replay time. Nothing ticks
  before the first fix.
- **Both kiosks replay at one second per second, and the sped-up speed goes.** The carried
  journeys run 51 to 171 minutes each, about 8 hours a cycle, with fixes about 10 s apart. The web
  keeps its previous and next buttons, and the board's button stays the way to move on.

#### Consequences elsewhere

- **"find what corrupts a stack frame on the device" loses its quick reproduction.** A sped-up
  replay sent the core 2 to 8 fixes a second. At real speed a replay sends about one every
  10 s, with a tick each second.
- **"simplify M5 frameworks + share Kiosk code across platforms" shares less.** Both kiosks then
  pick a fix by its recorded offset, and neither scales a journey to a fixed span.

#### Rejected / deferred

- **A staleness limit.** Comes back with the Kalman slice, whose open question measures one.
- **`DeadReckoning` in the evaluation, with ticks between fixes.** The Kalman slice's phase 4 adds
  ticks to `replay_session`, and measures both estimators then.
- **A sped-up kiosk.** Comes back if a demo needs a journey in minutes.

### Tasks

#### Refactors / extensions

- [x] Run `just outdated` and `just audit`. Upgrade whatever the slice touches first, in its own
  commit.
- [x] Rename `predictor::velocity` to `predictor::estimate`, and `Velocity` to `Estimate`, adding
  its `position`.
- [x] Replace `VelocityEstimator` with `Estimator { observe, estimate_at }`. Port `LastMove`.
- [x] Make `CrowFlies` and `LightCone` read the position from the estimate, not the fix.
- [x] Re-predict on `Event::Elapsed` from `estimate_at(now)`. Pin that fixes alone predict as
  before.
- [x] Rename `evaluation::velocities` to `estimates`, and evaluation-py's `velocities` with it,
  adding the position. Update `test_velocity.py`, `light_cone_post.py`, and `explore9.py`.
- [ ] Rerun the last LightCone evaluation, and check its measures are unchanged.

#### `DeadReckoning`, in the apps

- [ ] Add `DeadReckoning` to `predictor::estimate`, moving the latest fix through geo's
  `Haversine.destination`.
- [ ] Test it at a fix's instant, at ticks after it, with no velocity yet, and as a new fix lands.
- [ ] Test that `LightCone` over `DeadReckoning` and over `LastMove` predicts alike at each fix.
- [ ] Run `DeadReckoning` in place of `LastMove` in `platform-core`'s `Tracking`.
- [ ] Add `Model::position()`, reading the estimate, and move `speed_mps()` onto the estimate.
  `fix()` stays for the trace and the receiver's quality.
- [ ] Read `position()` in the web view's `here`, the board's latitude and longitude, and
  `watched`.
- [ ] Test in `platform-core` that a tick moves the position and shortens a crossing's distance.

#### Ticks on the board

- [ ] Add the latest fix's instant to `m5_core`'s `ViewModel`.
- [ ] Send `Event::Tick` each second from the `m5plus` loop, dated as the decision sets out.
- [ ] Ask the user to flash the board, and confirm the position and distances move between fixes.

#### Kiosks at real speed

- [ ] Remove the `sped` speed from `kiosk.js`, the `#real-time` switch from `kiosk.html`, and the
  sped wording from `introduce`.
- [ ] Give `m5_core`'s `Kiosk` each journey's fix offsets in place of its count, and remove
  `JOURNEY_SPAN`.
- [ ] Make `Kiosk::due` send the latest fix whose offset has elapsed, and end a journey at its
  last.
- [ ] Read each journey's offsets in `carried::kiosk`, and move the kiosk tests to offsets.
- [ ] Ask the user to flash the board, and confirm a replay keeps its recorded spacing and ticks
  between fixes.

#### Wrap-up

- [ ] Rewrite the kiosk section of `docs/web.md` for one speed.
- [ ] Rewrite the kiosk section of `crates/platform/m5/README.md` for real speed and ticks.
- [ ] Describe `Estimator` and both estimators in `crates/predictor/README.md`, under "The speed
  comes from the fixes".
- [ ] Rewrite "What the events mean" in `crates/platform-core/README.md`: a tick moves the
  position, and the board ticks.
- [x] Rename `velocities` to `estimates` in `crates/evaluation-py/README.md`.
- [ ] Run `just clippy` and `just test`.
