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
