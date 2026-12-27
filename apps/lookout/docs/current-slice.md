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

### Learning the maths

The [research doc](2026-12-01-kalman-filter-and-gps-error.md) states each concept as the slice uses
it. Each row points to a video that explains one concept, and a text that works through it. Take
the rows in order, since each builds on those above it.

| Concept | Watch | Read | Needed for |
| --- | --- | --- | --- |
| The filter: predict, update, and the gain `K` | [*Understanding Kalman Filters*](https://www.youtube.com/playlist?list=PLn8PRpmsu08pzi6EMiYnR-076Mh-q3tWr), parts 1–4, by MATLAB | [*How a Kalman filter works, in pictures*](https://www.bzarg.com/p/how-a-kalman-filter-works-in-pictures/), on Bzarg | Every decision |
| A normal error, and its deviation `σ` | [*The Normal Distribution, Clearly Explained!!!*](https://www.youtube.com/watch?v=rzFX5NWojp0), by StatQuest | Roger Labbe's [*Kalman and Bayesian Filters in Python*](https://github.com/rlabbe/Kalman-and-Bayesian-Filters-in-Python), [chapter 3](https://github.com/rlabbe/Kalman-and-Bayesian-Filters-in-Python/blob/master/03-Gaussians.ipynb) | The overlay's `σ` |
| Covariance: the filter's `P`, and each fix's `R` | [*What is a Covariance Matrix?*](https://www.youtube.com/watch?v=mYAsKbwqGv0) and [*Explaining the State Covariance Matrix*](https://www.youtube.com/watch?v=rYmIPb_AJ6U), by Michel van Biezen | Labbe, [chapter 5](https://github.com/rlabbe/Kalman-and-Bayesian-Filters-in-Python/blob/master/05-Multivariate-Gaussians.ipynb) | The filter, and `R` from a fix's accuracy |
| The constant-velocity model: `x`, `F`, and `H` | [*The Multi-Dimension Model 1*](https://www.youtube.com/watch?v=-cD7WkbAIL0) and [*State Matrix of Moving Object in 2-D*](https://www.youtube.com/watch?v=uX5E8ZOI5Ms), by Michel van Biezen | Labbe, [chapter 6](https://github.com/rlabbe/Kalman-and-Bayesian-Filters-in-Python/blob/master/06-Multivariate-Kalman-Filters.ipynb) and [chapter 8](https://github.com/rlabbe/Kalman-and-Bayesian-Filters-in-Python/blob/master/08-Designing-Kalman-Filters.ipynb) | The filter |
| Process noise `Q` and `σa`, and how `P` grows between fixes | [*Predicted Process Covariance*](https://www.youtube.com/watch?v=H7x4yZbgNOk), by Michel van Biezen | [*Kalman Filter in one dimension with process noise*](https://kalmanfilter.net/kalman1d_pn.html), then Labbe, [chapter 7](https://github.com/rlabbe/Kalman-and-Bayesian-Filters-in-Python/blob/master/07-Kalman-Filter-Math.ipynb), *Piecewise White Noise Model* | `σa`, and the staleness limit |
| From a fix's accuracy to `σ`: the Rayleigh distribution and `k` | [*Probability Distribution of the Envelope of a Gaussian Signal: Rayleigh Distribution*](https://www.youtube.com/watch?v=FszH49J4BYI), by Beyond Equations with Emanuele | Frank van Diggelen's [*GPS accuracy: Lies, damn lies and statistics*](https://www.gpsworld.com/gps-accuracy-lies-damn-lies-and-statistics/) | `k` |
| Cross-track error | None | The *Cross-track distance* section of Movable Type's [latitude and longitude page](https://www.movable-type.co.uk/scripts/latlong.html) | Phase 1's measures of `σ` and `k` |
| The plane: an azimuthal equidistant projection | [*Map Projections Part 3: Azimuthal Projections*](https://www.youtube.com/watch?v=94Jm_8ue_yk), by UF Geomatics | ArcGIS Pro's [*Azimuthal equidistant*](https://doc.esri.com/en/arcgis-pro/latest/help/mapping/properties/azimuthal-equidistant.html) | The plane's reference point |
| HDOP and the UERE | [*Dilution of Precision: Why Satellite Geometry Destroys Accuracy*](https://www.youtube.com/watch?v=CwDIiPXLTs4), by GIS Resources | Navipedia's [*Positioning Error*](https://gssc.esa.int/navipedia/index.php/Positioning_Error) | Phase 5's accuracy from HDOP |
| Drifting error: AR(1) and Gauss–Markov | [*What are Autoregressive (AR) Models*](https://www.youtube.com/watch?v=Mc6sBAUdDP4), by Aric LaBarr | Wikipedia's [*Gauss–Markov process*](https://en.wikipedia.org/wiki/Gauss%E2%80%93Markov_process) | The `R` scale, and the deferred Gauss–Markov model |
| The Joseph form | None | Labbe, [chapter 7](https://github.com/rlabbe/Kalman-and-Bayesian-Filters-in-Python/blob/master/07-Kalman-Filter-Math.ipynb), its section on the posterior covariance | adskalman's update in `f32` |

Three sources name things differently from the slice:

- Michel van Biezen's airplane example adds an acceleration as a control input. The slice's model
  has none, and leaves each change of speed to `Q`.
- Navipedia calls the UERE `σ0`, the precision of each range measurement.
- Wikipedia's time constant `1/β` is the research doc's correlation time `τ`.

### Decisions

Decisions taken before starting, as each changes what gets built. Confirmed 2026-12-27.

- **One `Estimator` trait replaces `VelocityEstimator`.** It has `observe(sample)` and
  `estimate_at(t)`, which returns an `Estimate`: position, speed, and heading. `LastMove`
  implements it and keeps today's behaviour, so the refactor changes no measure. A trait that
  answers for any `t` admits the curve-following and map-matching estimators unchanged.
- **The Kalman estimator uses adskalman, with `default-features = false`.** It has the widest use
  of the three crates, a Joseph-form update, and the nalgebra the host already holds. A
  hand-written filter is easier to read, and minikalman suits `f32` better. Both stay fallbacks.
- **The filter is the research doc's constant-velocity model, and nothing more.** Four states
  (`e, n, ve, vn`) in metres, one setting `σa`, and `R` from each fix's accuracy. A tick predicts
  from the last fix without storing the result. Constant acceleration, smoothing, and drift states
  wait.
- **The first error model is independent error plus gaps.** Each fix gets a normal offset of
  deviation `σ` on each axis, and is dropped with probability `p`. It carries an accuracy of
  `k·σ`, so the filter reads what a phone gives it. Gauss–Markov error is more realistic, but
  costs a second setting.
- **The overlay is a pure function of model, settings, session id, and time since the session's
  start.** A hash of those seeds each fix's draw, so any session gets the same error on every run,
  in Rust and in a notebook.
- **The evaluation varies the estimator alone.** LightCone at 45° and the other settings stay as
  chosen. Passes still come from the exact positions.
- **The notebooks start from the Forth Bridge, with the recorded Edinburgh–Dundee session.** It
  has real phone error over a test area the crossings already use. The Ahr valley, with Motis
  sessions under the overlay, is the second example.
- **Each phase's notebook builds on the last.** Phase 1 explores in Python with filterpy. Later
  phases swap in the Rust code through evaluation-py, and the last reads only what gold holds.

#### Rejected / deferred

- **Gauss–Markov error.** Comes back if the filter gains much less on the Dundee session than
  under the overlay, since independent error flatters the filter.
- **Map-matching, curvature, and a smoother.** Each fits behind `Estimator` later.
- **The receiver's speed as a filter input.** Phones often omit it, as today.

#### Open questions

- **The confidence level of a phone's accuracy, so `k`.** Phase 1 measures it from cross-track
  error. It sets `R`, and the overlay's reported accuracy.
- **`σa`, the `R` scale, and the staleness limit.** Phase 1 sweeps them, and phase 4 settles them.
- **Where the plane's reference point sits.** The first fix is simplest. Phase 1 measures the
  distortion over the Dundee session, which decides whether it follows the train.
- **Whether `OnlineDetector` reads the estimate or the fix.** Reading the estimate changes the
  skew measure as well as the alerts.
- **How often a replay ticks between fixes.** Each tick re-predicts every crossing in reach, so
  the cadence sets a run's cost.
- **Whether nalgebra builds and runs on the ESP32.** A device build settles it.
- **The shape of phase 5.** The shell's memory, the ticks on `/live`, and the blog post wait on
  what phases 1 to 4 find.

### Tasks

#### Refactors / extensions

- [ ] Run `just outdated` and `just audit`. Upgrade whatever the slice touches first, in its own
  commit.
- [ ] Rename `predictor::velocity` to `predictor::estimate`, and `Velocity` to `Estimate`, adding
  its `position`.
- [ ] Replace `VelocityEstimator` with `Estimator { observe, estimate_at }`. Port `LastMove`.
- [ ] Make `CrowFlies` and `LightCone` read the position from the estimate, not the sample.
- [ ] Re-predict on `Event::Elapsed` from `estimate_at(now)`. Pin that `LastMove` predicts as
  before.
- [ ] Make `platform-core`'s `fix()` and `speed_mps()` read the estimate.
- [ ] Rename `evaluation::velocities` to `estimates`, and evaluation-py's `velocities` with it,
  adding the position.
- [ ] Rerun the last LightCone evaluation, and check its measures are unchanged.

#### Phase 1: explore in Python, on the Forth Bridge

- [ ] Find the Edinburgh–Dundee session in silver `session_sample_v3`. Note its id, fix intervals,
  and accuracies.
- [ ] Add the Forth Bridge area to `notebooks/evaluation/test_cases.geojson`.
- [ ] Start `notebooks/estimation/estimate1.py`: draw the session's fixes, with accuracy circles,
  over Overture rail.
- [ ] Measure each fix's cross-track error to the rail. Estimate `σ`, and `k` per accuracy group.
- [ ] Run a filterpy constant-velocity filter over the fixes. Draw its estimate beside the fixes.
- [ ] Draw the estimate at ticks between fixes, and where it stops at the staleness limit.
- [ ] Sweep `σa` and an `R` scale against the estimate's cross-track error.
- [ ] Draw LightCone's cone at one pass under `LastMove` and under the filter.

#### Phase 2: the error overlay, on the Ahr valley

- [ ] Add `evaluation::overlay`, with `Independent { sigma_metres, drop_share }`, giving each fix
  its availability and offset.
- [ ] Test that the overlay repeats for one session, differs across sessions, and has deviation
  `σ`.
- [ ] Expose the overlay through evaluation-py.
- [ ] Start `estimate2.py`: an Ahr valley Motis session under the overlay, with `σ` from phase 1.
- [ ] Draw the exact positions, the overlaid fixes, and filterpy's estimate, with its error over
  time.

#### Phase 3: the filter in Rust

- [ ] Add adskalman to `predictor`. Ask the user for a device build, and build the WebAssembly
  core.
- [ ] Add a `Kalman` estimator: the model, `R` from accuracy, the plane, and the staleness limit.
- [ ] Test it on a straight run without noise, a tick between fixes, a long gap, and `f32`.
- [ ] Let evaluation-py's `estimates` take `Kalman` and its `σa`.
- [ ] Start `estimate3.py`: swap filterpy for Rust's estimates on both examples, and check they
  agree.

#### Phase 4: evaluate

- [ ] Add `--estimator`, `--sigma-a`, `--error-sigma-metres`, and `--drop-share` to `evaluate`,
  recorded in the run's settings.
- [ ] Apply the overlay to each session's samples in `replay`, keeping the exact passes.
- [ ] Feed ticks between fixes in `replay_session`, at the cadence the open question settles.
- [ ] Run LightCone with `LastMove` and `Kalman`, each with and without the overlay, on the tune
  split.
- [ ] Report the runs with `/choose-predictor`, and choose the estimator and `σa`.
- [ ] Start `estimate_post.py`: draw the chosen runs from gold alone, on both examples.

#### Phase 5: the apps (outline, decomposed once phase 4 lands)

- [ ] Re-render the position and predictions on each `Event::Tick` in `platform-core`.
- [ ] Derive the device's accuracy from HDOP and a UERE.
- [ ] Keep recent samples in the browser, and add the Recent Samples action and event.
- [ ] Write the devblog post in `web/content`, from `estimate_post.py`'s figures.

#### Wrap-up

- [ ] Add a `just` recipe for each estimation notebook in `notebooks/Justfile`.
- [ ] Fold `2026-12-01-kalman-filter-and-gps-error.md` into the predictor README and
  `evaluation.md`, then delete it.
- [ ] Run `just clippy` and `just test`.
