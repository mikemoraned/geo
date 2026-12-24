# Current Slice: Improve Position/Velocity Accuracy and Liveness

Milestone: V1 MVP

### Target

Based on live usage of the App when travelling to Dundee from Edinburgh we now need to address a couple of known gaps:
1. Short-term position memory: when the page is loaded again after the user has gone to a different page it starts again from scratch. This is by design but means from a user's pov it loses where they are or have been. We should solve this by adding an ability for the page to remember N recent positions and for the App to request, via an action, for this memory to be loaded.
2. Better positional accuracy: we've always known that using raw GPS positions is not a good long-term plan, and we also don't need to just do that. It's becoming needed now that we have a more accurate LightCone Predictor as innaccuracy in the base of the LightCone means it can exclude real passes.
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

### What an estimate is

An estimate is where the train is, its speed and heading, and the instant those hold for. An
estimator derives it from the fixes so far, at whatever instant it is asked for, such as a tick's.
Everything in the core that reads a position or a velocity reads the estimate.

An estimate excludes the fix, which is the estimator's input. It excludes the speed and heading a
receiver reports, which play no part, as today. It carries no uncertainty: a filter's covariance
stays inside the filter. `LastMove` gives today's estimate: the latest fix, with the velocity of
the last move, holding still between fixes.

### Decisions

Decisions taken before starting, as each changes what gets built. The user confirmed them on
2026-12-01.

- **One estimator sits ahead of everything that reads a position or a velocity.** It takes fixes
  and ticks. The predictor, the pass detector, the trace, the request for lines, and the view each
  read its estimate. The alternative widens `VelocityEstimator` inside the predictor. It leaves the
  pass detector and the screen on the raw fix, so a tick moves only the predictions.
- **One model of GPS error, derived from our recorded sessions, serves everywhere.** The evaluation
  gives each simulated fix an error and an accuracy from it, and takes passes from the exact
  positions. The filter turns a fix's accuracy into `R` at the confidence level our sessions show.
  The model's form waits on
  [2026-12-01-kalman-filter-and-gps-error.md](2026-12-01-kalman-filter-and-gps-error.md). The
  alternative takes published values, and that research found none for a phone inside a carriage.
- **The filter takes each fix's `R` from the accuracy the fix reports.** The device's receiver
  reports HDOP instead, so the device derives an accuracy from it. The alternative gives every fix
  one `R`, from the model.
- **The replay ticks each second between samples**, as `/live` ticks, so an alert that fires
  between fixes counts. The LightCone baseline reruns under the same replay. The alternatives
  leave continuous update unmeasured, or re-derive train sessions at a sample a second, for ten
  times the work.
- **The filter's settings come from sweeps of F0.5 over the tune split**, as LightCone's did. The
  chosen settings then run once over the test split. The alternative tunes against the estimate's
  own error first, which needs a binary to report it.
- **The device ticks from its own timer, dated from the receiver's UTC**, so its panel
  extrapolates through a lost fix, as in a tunnel. The alternative builds and flashes the device
  with no ticks.
- **`/live` keeps the fixes it sends in localStorage**, as the recording page keeps its outbox.
  The core asks for the recent ones once it has crossings, since it refuses a fix before then.
  `/kiosk` answers with none, since its journeys are not this device's. sessionStorage loses the
  fixes to a new tab, and IndexedDB is asynchronous for no gain at this size.

#### Consequences elsewhere

- **`Predict` and `DetectPasses` observe estimates rather than fixes.** The Oracle, the rerun
  runner, the device's check of its carried crossings, and `evaluation`'s `velocities` change with
  them.
- **A run gains an estimator and an error model**, so `evaluation_run_v6` becomes `_v7`, and the
  committed runs migrate to it. `still_within_metres` moves from the predictor's settings to
  `LastMove`'s. `/choose-predictor`'s `runs.sql`, `evaluation-py`, and `architecture.md` name the
  dataset.
- **Ticks change what a replay records**, so `EVALUATION_VERSION` becomes `replay-v2`.

#### Rejected / deferred

- **Map-matching to the rail**, which the Straw Man calls overkill. If the filtered estimate still
  excludes real passes, it returns.
- **The receiver's speed and heading as measurements.** A phone often leaves them out. If `/live`'s
  fixes turn out to carry them, they return.
- **The accelerometer as an input.** `/live` does not read it.
- **Tuning against the estimate's own error.** If a sweep of whole runs is too slow, it returns.
- **Train sessions re-derived at a sample a second.** If fixes 10 s apart understate what the
  filter gains at `/live`'s rate, they return.

#### Open questions

- **Which crate**, once the research doc is read. It has to build and run on the M5.
- **The error model's form**, once our sessions are measured: independent, Gauss–Markov, or
  resampled, with or without gaps and outliers.
- **Constant velocity or constant acceleration.**
- **How the filter handles correlated error:** by inflating `R`, or with states of its own for the
  drift.
- **The confidence level of a phone's accuracy.** The Geolocation specification gives 68%, MDN
  still gives 95%, and Apple gives none. Measuring our sessions shows which holds.
- **The UERE the device assumes**, the error in each satellite's range, to turn HDOP into an
  accuracy.
- **How long the core extrapolates without a fix** before the position stops. The sweep chooses
  it.
- **How far back the core asks for recent fixes.** It needs at least the trace's two minutes, and
  as long as the filter takes to settle.
- **A second reading of the test split.** LightCone's choice read it once, and the filter's choice
  reads it again. [evaluation.md](evaluation.md#tuning-and-testing) counts a test set that informs
  a choice as a tune set.

### Tasks

#### Refactors / extensions

- [ ] Pin with a test in `app.rs` what the core does with a fix stamped before its latest tick.
- [ ] If the tracker refuses its round, make such a fix reach the tracker, the trace, and the
      screen.
- [ ] Rename `VelocityEstimator` to `Estimator`, giving an `Estimate` for an instant. `LastMove`
      implements it as today's estimate.
- [ ] Share one wiring of predictor, pass detector, and tracker between the core's `Tracking` and
      `replay_session`.
- [ ] Move the estimator out of `CrowFlies` into that wiring, ahead of the predictor and the pass
      detector.
- [ ] Give the predictor and the pass detector the estimate at each tick's instant, so they
      predict between fixes.
- [ ] Read the view's position, the trace, and the request for lines from the estimate, in
      `app.rs`.
- [ ] Rerun LightCone's chosen settings over the tune split, and check its summary against the
      committed run's.

#### An error model from our sessions

- [ ] Measure in a notebook with the user, over `session_sample_v3`: each fix's distance to the
      rail, its accuracy, and the gaps.
- [ ] Choose the model's form, and fit its settings to those measures, once the research doc is
      read.
- [ ] Write the model in `evaluation`, turning a train session's samples into a phone's fixes and
      accuracies, seeded per session.

#### The evaluation, varying the estimator

- [ ] Tick each second between samples in `replay_session`, and bump `EVALUATION_VERSION` to
      `replay-v2`.
- [ ] Add `--estimator` and the error model's settings to `evaluate`, recorded in
      `evaluation_run_v7`.
- [ ] Migrate the committed runs from `evaluation_run_v6` to `_v7` through the row types, in a
      binary committed and then removed.
- [ ] Read `evaluation_run_v7` in `/choose-predictor`'s `runs.sql` and in `evaluation-py`.
- [ ] Run LightCone's chosen settings over the tune split with `last_move`, with and without the
      error model: the baselines.

#### A Kalman estimator

- [ ] Choose the crate and the motion model with the user, as soon as the research doc is read.
- [ ] Build one `f32` filter step with the chosen crate for Xtensa, through
      `cargo build --release -p m5-core` in the device's directory.
- [ ] Write `Kalman` in `predictor`, implementing `Estimator`, and give `evaluate` its settings.
- [ ] Sweep its settings over the tune split by F0.5, against the baselines.
- [ ] Run each estimator's chosen settings once over the test split, and report the runs with
      `/choose-predictor`.
- [ ] Choose the apps' estimator, its settings, and the longest extrapolation, with the user.

#### The apps: continuous update and recent fixes

- [ ] Run the chosen estimator in the core's `Tracking`, at the chosen settings.
- [ ] Add an effect asking the shell for its fixes within a lookback, and an event answering it,
      to `app.rs`.
- [ ] Ask once there are crossings, and only of a shell that keeps fixes, as `Shell::draws_lines`
      decides for lines.
- [ ] Move the outbox's localStorage reads and writes out of `gated/record/app.js`, into a module
      `live.js` can share.
- [ ] Keep the latest fixes `live.js` sends in localStorage, and answer the core's request in
      `lookout-predictor.js`. `/kiosk` answers with none.
- [ ] Choose the lookback, once the sweep shows how long the filter takes to settle.

#### The device

- [ ] Derive each fix's accuracy from its HDOP in `predictor`'s `Parser`, at the chosen UERE.
- [ ] Tick the core each second from the board's timer, dated from the receiver's UTC, in
      `m5plus.rs`.
- [ ] Build for the device, and hand over a flash. Check the boot log, and a soak without a reboot.

#### Wrap-up

- [ ] Describe the estimate and the filter in `crates/predictor/README.md`, citing their sources.
      It replaces "The speed comes from the fixes, not the receiver".
- [ ] Describe the ticks and the recent fixes in `crates/platform-core/README.md` and
      `docs/web.md`.
- [ ] Describe the error model and the replay's ticks in `docs/evaluation.md`, and the device's
      ticks in `docs/device.md`.
- [ ] Fold what holds of `2026-12-01-kalman-filter-and-gps-error.md` into those docs, then delete
      it.
- [ ] Write the devblog post as `web/content/posts/<date>.md`, tagged `lookout` and `devblog`.
- [ ] Run `just test-no-docker`, `just clippy`, `just wasm`, and `just mutants-on-diff-no-docker`,
      and hand `just test` to the user.
