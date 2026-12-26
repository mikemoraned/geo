# Current Slice: Improve Position/Velocity Accuracy and Liveness

Milestone: V1 MVP

### Target

Based on my experience of live usage of the App when travelling to Dundee from Edinburgh we now need to address some known gaps:
1. Short-term position memory: when the page is loaded again after the user has gone to a different page it starts again from scratch. This is so far by design, for simplicity reasons, but means from a user's pov it loses where they are or have been. We should solve this by adding an ability for the page to locally remember N recent positions and for the App to request, via an action, for this memory to be loaded.
2. Better positional accuracy: we've always known that using raw GPS positions is not a good long-term plan, and we also don't need to just do that. It's becoming needed now that we have a more accurate LightCone Predictor as inaccuracy in the base of the LightCone means it can exclude real passes.
3. Continuous position update: we know we are likely moving even if we haven't received a recent GPS sample. We should update display of position, and related predictions, based on this.

We also need to add a blog post describing this to geo.houseofmoran.io as part of the Lookout devblog.

### Straw Man

#### Short-term position memory

This can be combo of:
* a small store of GPS Samples, kept in the browser as state that outlives a page refresh. We can perhaps re-use some of the machinery we already use for recording live samples.
* a new action that the App can make of it's Shell to request "Recent Samples" where it controls the lookback time windor. So, for example, if we are only needing the past M minutes for "Better positional accuracy" then we need only request that time window. The Shell can then provide that back an an Event.

#### Better positional accuracy / Continuous position update

If we were wanting to take advantage of *everything* we know then we could start doing map-matching to traces, to derive the train segment we are on. However, that's probably still overkill.

We can do something simpler, which involves applying a Kalman filter to recent traces e.g. something like:
1. On GPS sample, use Kalman filter to integrate this + recent samples, to derive prediction of current position and velocity
2. On clock-tick, update predicted position and related predictions of crossings

Before we apply any of these improvements in the App and Shell we need to:
1. Refactor the App so that we ensure any usage of a position and velocity is behind a trait which encapsulates deriving it, so we can slot in different methods
2. Extend our offline evaluation framework to:
  1. Have a model of GPS error, perhaps based on what we've seen for real + external research on typical GPS error
  2. Apply that model as error on top of the motis-derived sessions so that we can slot-in different position/velocity predictors to prove that our Kalman-filter based method is an improvement. This would take everything else as a fixed variable (e.g. LightCone as Pass Predictor) and we vary the position/velocity method.

When we are slotting in the different models of GPS error, we should think of this as being an "error overlay" which sits on top of the sessions. The error overlay should be thought as providing two things for each sample in a session:
* availability: whether or not a sample is dropped
* error: what error is applied to that sample, specified as an offset

Whilst the model can be stochastic in distribution, the derived overlay should be a fixed function of (model, session-id, t delta) i.e. the derived availability/error should be a function of the kind of model, it's parameters, the name of the session, and the time from start of session. This will allow us to dynamically apply it to any given session in a repeatable way.

### What an estimate is

An estimate is the train's position, speed, and heading at a given future time t. An estimator computes it
from the fixes so far, for any time it is asked about, such as a tick's. Everything in the core that
reads a position or a velocity reads the estimate.

The fix is the estimator's input, not part of the estimate. The receiver's own speed and heading
play no part, as today. An estimate carries no uncertainty: a filter keeps its covariance to itself.
`LastMove` gives today's estimate: the latest fix, with the velocity of the last move, and no
movement between fixes.

Whilst an estimator of future position should initially be quite simple, the traits and modelling we apply here should be extensible. So, for example, we should be able to accommodate, without much change:
* a more advanced estimator doing curvature estimation based on recent movement, which predicts future position at some time t based on continuing the curve
* a map-matching based estimator which clamps to most likely track we are on and extrapolates from there

### How we develop this

We should do this "Demonstrable Behaviour"-first (see <docs/2026-10-18-demonstrable-behaviour.md>) with an eye
towards understandability from the start, and also with some thought on how we will present this is at FOSDEM.
So, we need to start with an approach of a notebook driven by examples, initially one, where we simultaneously explore what we need and accrue this into fast rust code exposed as modules. We can have multiple notebooks, but each should build on each other and move gradually from exploration focus towards live documentation of real behaviour, with embedded visualisations.

This will also allow me to write the blog-post explaining this alongside developing it.

### Decisions

The user confirmed these on 2026-12-01. Each changes what gets built.

- **One estimator feeds everything that reads a position or a velocity.** It takes fixes and ticks.
  The predictor, the pass detector, the trace, the request for lines, and the view all read its
  estimate. Rejected: widening `VelocityEstimator` inside the predictor. That leaves the pass
  detector and the screen on the raw fix, so a tick moves only the predictions.
- **One GPS error model, fitted to our recorded sessions, serves everywhere.** The evaluation uses
  it to give each simulated fix an error and an accuracy, and takes passes from the exact positions.
  The filter turns a fix's accuracy into `R` at the confidence level our sessions show. The model's
  form waits on
  [2026-12-01-kalman-filter-and-gps-error.md](2026-12-01-kalman-filter-and-gps-error.md).
  Rejected: published values. That research found none for a phone inside a carriage.
- **The filter sets each fix's `R` from the fix's reported accuracy.** The device's receiver
  reports HDOP instead, so the device derives an accuracy from it. Rejected: one `R` for every fix,
  from the model.
- **The replay ticks each second between samples**, as `/live` does, so an alert between fixes
  counts. The LightCone baseline reruns under the same replay. Rejected: leaving continuous update
  unmeasured, or re-deriving train sessions at one sample a second, for ten times the work.
- **Sweeps of F0.5 over the tune split choose the filter's settings**, as they chose LightCone's.
  The chosen settings then run once over the test split. Rejected: tuning first against the
  estimate's own error, which needs a binary to report it.
- **The device ticks from its own timer, timestamped from the receiver's UTC**, so its panel
  extrapolates through a lost fix, such as in a tunnel. Rejected: a device build without ticks.
- **`/live` keeps the fixes it sends in localStorage**, as the recording page keeps its outbox. The
  core asks for the recent fixes once it has crossings, because it refuses a fix before then.
  `/kiosk` answers with none, because its journeys are not this device's. Rejected: sessionStorage,
  which a new tab cannot read, and IndexedDB, which is asynchronous for no gain at this size.

#### Consequences elsewhere

- **`Predict` and `DetectPasses` observe estimates, not fixes.** The Oracle, the rerun runner, the
  device's check of its carried crossings, and `evaluation`'s `velocities` change to match.
- **A run records its estimator and error model**, so `evaluation_run_v6` becomes `_v7`, and the
  committed runs migrate. `still_within_metres` moves from the predictor's settings to
  `LastMove`'s. `/choose-predictor`'s `runs.sql`, `evaluation-py`, and `architecture.md` name the
  dataset, so each changes with it.
- **Ticks change what a replay records**, so `EVALUATION_VERSION` becomes `replay-v2`.

#### Rejected / deferred

- **Map-matching to the rail**, which the Straw Man calls overkill. It returns if the filtered
  estimate still excludes real passes.
- **The receiver's speed and heading as measurements.** Phones often omit them. They return if
  `/live`'s fixes carry them.
- **The accelerometer as an input.** `/live` does not read it.
- **Tuning against the estimate's own error.** It returns if a sweep of whole runs is too slow.
- **Train sessions re-derived at one sample a second.** They return if fixes 10 s apart understate
  the filter's gain at `/live`'s rate.

#### Open questions

- **Which crate.** It has to build and run on the M5. The research doc informs the choice.
- **The error model's form:** independent, Gauss–Markov, or resampled, with or without gaps and
  outliers. Measuring our sessions informs the choice.
- **Constant velocity or constant acceleration.**
- **How the filter handles correlated error:** by inflating `R`, or with extra states for the drift.
- **The confidence level of a phone's accuracy.** The Geolocation specification says 68%, MDN still
  says 95%, and Apple says nothing. Our sessions show which holds.
- **The UERE the device assumes** to turn HDOP into an accuracy. The UERE is the error in each
  satellite's range.
- **How long the core extrapolates without a fix** before the position stops. The sweep chooses it.
- **How far back the core asks for recent fixes.** At least the trace's two minutes, and at least as
  long as the filter takes to settle.
- **A second reading of the test split.** LightCone's choice read it once, and the filter's choice
  reads it again. [evaluation.md](evaluation.md#tuning-and-testing) treats a test set that informs
  a choice as a tune set.

### Tasks

#### Refactors / extensions

- [ ] Pin with a test in `app.rs` what the core does with a fix timestamped before its latest tick.
- [ ] If the tracker refuses its round, make such a fix reach the tracker, the trace, and the
      screen.
- [ ] Rename `VelocityEstimator` to `Estimator`, which gives an `Estimate` for a given time.
      `LastMove` implements it as today's estimate.
- [ ] Share one wiring of predictor, pass detector, and tracker between the core's `Tracking` and
      `replay_session`.
- [ ] Move the estimator out of `CrowFlies` into that wiring, ahead of the predictor and the pass
      detector.
- [ ] Give the predictor and the pass detector the estimate at each tick, so they predict between
      fixes.
- [ ] In `app.rs`, read the view's position, the trace, and the request for lines from the
      estimate.
- [ ] Rerun LightCone's chosen settings over the tune split, and compare its summary with the
      committed run's.

#### An error model from our sessions

- [ ] With the user, measure in a notebook over `session_sample_v3`: each fix's distance to the
      rail, its accuracy, and the gaps.
- [ ] Once the research doc is read, choose the model's form, and fit its settings to those
      measurements.
- [ ] Write the model in `evaluation`. It turns a train session's samples into a phone's fixes and
      accuracies, seeded per session.

#### The evaluation, varying the estimator

- [ ] Tick each second between samples in `replay_session`, and bump `EVALUATION_VERSION` to
      `replay-v2`.
- [ ] Add `--estimator` and the error model's settings to `evaluate`, and record them in
      `evaluation_run_v7`.
- [ ] Migrate the committed runs from `evaluation_run_v6` to `_v7` through the row types, with a
      binary that is committed and then removed.
- [ ] Read `evaluation_run_v7` in `/choose-predictor`'s `runs.sql` and in `evaluation-py`.
- [ ] For the baselines, run LightCone's chosen settings over the tune split with `last_move`, with
      and without the error model.

#### A Kalman estimator

- [ ] Once the research doc is read, choose the crate and the motion model with the user.
- [ ] Build one `f32` filter step with the chosen crate for Xtensa, with
      `cargo build --release -p m5-core` in the device's directory.
- [ ] Write `Kalman` in `predictor`, implementing `Estimator`, and give `evaluate` its settings.
- [ ] Sweep its settings over the tune split by F0.5, against the baselines.
- [ ] Run each estimator's chosen settings once over the test split, and report the runs with
      `/choose-predictor`.
- [ ] With the user, choose the apps' estimator, its settings, and the longest extrapolation.

#### The apps: continuous update and recent fixes

- [ ] Run the chosen estimator, at its chosen settings, in the core's `Tracking`.
- [ ] In `app.rs`, add an effect that asks the shell for its fixes within a lookback, and an event
      that answers it.
- [ ] Ask once there are crossings, and only of a shell that keeps fixes, as `Shell::draws_lines`
      decides for lines.
- [ ] Move the outbox's localStorage reads and writes out of `gated/record/app.js`, into a module
      that `live.js` can share.
- [ ] Keep the latest fixes `live.js` sends in localStorage, and answer the core's request in
      `lookout-predictor.js`. `/kiosk` answers with none.
- [ ] Once the sweep shows how long the filter takes to settle, choose the lookback.

#### The device

- [ ] Derive each fix's accuracy from its HDOP in `predictor`'s `Parser`, at the chosen UERE.
- [ ] Tick the core each second from the board's timer, timestamped from the receiver's UTC, in
      `m5plus.rs`.
- [ ] Build for the device, and hand the flash to the user. Check the boot log, and a soak without
      a reboot.

#### Wrap-up

- [ ] Describe the estimate and the filter in `crates/predictor/README.md`, citing their sources.
      This replaces "The speed comes from the fixes, not the receiver".
- [ ] Describe the ticks and the recent fixes in `crates/platform-core/README.md` and
      `docs/web.md`.
- [ ] Describe the error model and the replay's ticks in `docs/evaluation.md`, and the device's
      ticks in `docs/device.md`.
- [ ] Fold what holds of `2026-12-01-kalman-filter-and-gps-error.md` into those docs, then delete
      it.
- [ ] Write the devblog post as `web/content/posts/<date>.md`, tagged `lookout` and `devblog`.
- [ ] Run `just test-no-docker`, `just clippy`, `just wasm`, and `just mutants-on-diff-no-docker`,
      and hand `just test` to the user.
