# Next Slices

# Milestone: V1 MVP

## Target

This has a working but minimal prediction framework that has measurable predictability based on
observed data from motis. It runs on Web and on the M5Plus. It can give notifications visually on
Web/M5Plus (in a way suitable to platform capabilities).

It is ok if the predictor is a simple variation on a Crow Flies predictor that takes into account
your speed and distance from crossings. Where possible we shall bias towards precision over recall 
i.e. it is better to miss some crossings than notify on ones that aren't reached.

It need only support UK and Germany.

There should be some minimal display of map context to contextualise where you are when used live e.g.
the nearby trainlines and maybe the water bodies. This can be very minimal however e.g. showing the
train line is probably enough.

## Slice: Blog posts describing `V1 alpha1` aiming towards Fosdem submission

### Target

We need to backfill blog posts on geo.houseofmoran.io which cover development so far up to `V1 alpha1` which is where we are now. This "devblog" will then be updated as we make further progress past `alpha1` on the way to `V1 MVP`.

We are also working towards a deadline (30th Nov) of submitting this as a 35 min or 10 min lightning talk for Fosdem 2027 on this for the "Geospatial devroom":
```
The Geospatial devroom will be back at FOSDEM 2027 for a full day of talks
and discussion.

We're looking for contributions from developers, researchers, practitioners,
hobbyists and anyone else working with free and open source geospatial
technology. If you're building something interesting, solving a difficult
problem, experimenting with new approaches or have lessons to share from a
real-world deployment, we'd like to hear from you.

Submit a talk proposal for the Geospatial devroom, taking place on Sunday,
31 January 2027 in Brussels, Belgium. Please also help spread the word by
sharing this Call for Participation within your geospatial and open source
communities.

## Suggested topics

The Geospatial devroom welcomes all things geo-related. Possible areas
include:

* Free and open source GIS software and tools
* Geodata visualisation and cartography
* Web mapping frameworks and libraries
* Spatial databases and data processing
* Mobile and field data collection
* OpenStreetMap and collaborative mapping
* Open geodata, standards and interoperability
* Machine learning and AI for geospatial applications
* Remote sensing and Earth observation
* Climate, environmental and sustainability applications
* Transport, mobility and urban planning
* Geospatial infrastructure, APIs and services
* Real-world deployments, case studies and lessons learned

This list isn't exhaustive.

## Important dates

- Monday, 30 November 2026: Submission deadline (midnight Brussels time)
- Monday, 7 December 2026: Notification of selected talks
- Sunday, 31 January 2027: Geospatial devroom at FOSDEM

## Submissions

To submit a proposal, visit https://fosdem.org/submit and select "Geospatial"
as the track.

We're planning 35-minute talks, including time for questions. We'll also have
some 10-minute lightning talk slots available. Please indicate your preferred
format when submitting.

## Code of conduct

Please review the FOSDEM code of conduct:

https://fosdem.org/2027/practical/conduct/

Cheers!
```

### Straw Man

All of the blog posts will be human-written with grammar/fact-checking support from Claude. Some have already been written:
* Main hub blog post: web/content/posts/2026-11-21.md, <https://geo.houseofmoran.io/posts/2026-11-21/>
* Running on real devices: web/content/posts/2026-11-22.md, <https://geo.houseofmoran.io/posts/2026-11-22/>

We additionally need at least another two:
* How Water Crossings were derived
* How Evaluation was done and why

For these we may need to put together / extend notebooks for the sake of capturing images for use in the blog. These can be captured simply e.g simple screenshot of bits of a notebook are sufficient. 

We may not need all of the above to be ready for the Fosdem submission, but we should at least have a <https://lookout.houseofmoran.io> site up with plausible.io support (so there is something stable to point at in the subsmission). This site should link to the <https://geo.houseofmoran.io/posts/2026-11-21/> page as the "About".

### Decisions

Decisions taken before starting, as each changes what gets built. Confirmed 2026-11-28, the
page templates and the release version 2026-11-30, and the evaluation posts 2026-12-01.

- **The site moves to `lookout.houseofmoran.io`, origin included.** The domain is a certificate
  on the existing `lookout-hom` fly app, and `LOOKOUT_ORIGIN` names it. A passkey works only on
  the origin it was registered on, so each recording device registers again. Keeping the
  `lookout-hom.fly.dev` origin would spare that, but would leave recording on a different host
  from the one the proposal names.
- **Every page loads Plausible**: index, live, kiosk, signin, and record. All of them report to
  one Plausible site named for the new domain, as the blog reports to its own. The snippet is the
  site-specific one from Plausible's installation settings.
- **The index alone loads Plausible first, and templates then carry it to every page.** One page
  proves the snippet counts visits on the new domain, without pasting it into five hand-written
  files.
- **The pages become Askama templates, served through `askama_web` on the existing axum server.**
  A base template holds the shared head, the Plausible snippet, and the footer, and each page
  extends it. Askama compiles templates into the binary, so a broken one fails the build. cot.rs
  uses Askama too, so the templates carry over if the server later moves to it.
- **The server renders the footer's version from the build's git hash.** A page shows its version
  without a second request, and `version.js` goes.
- **Every page links to the 2026-11-21 post as its About.** The index carries the link in its
  text, and every page's footer carries it beside the version.
- **The site and the proposal come before the posts.** The submission deadline is midnight
  Brussels time on 30 November 2026. The proposal needs a stable link more than it needs the
  new posts.
- **The workspace carries one version, `1.0.0-alpha.1`, and every member inherits it.**
  `[workspace.package]` in `Cargo.toml` sets it, and each member's manifest says
  `version.workspace = true`. The version names the whole system, so no crate keeps a version of its
  own. SemVer spells V1 alpha1 as `1.0.0-alpha.1`.
- **Each page's footer shows the version and the git hash, as `1.0.0-alpha.1 (54a4cbaa)`.** The
  server reads the version from `CARGO_PKG_VERSION` at build time, beside `GIT_HASH`. `/version`
  keeps answering with the hash alone.
- **The version moves by hand, in one edit to `Cargo.toml`.** No crate is published, so a release
  tool would only rewrite one line.
- **The posts name the version as the site does, written by hand.** Each post states the version
  it was written at, so a later release leaves it unchanged.
- **The evaluation post splits in two.** The first derives the simplest predictor, CrowFlies, and
  the evaluation that measures it, against the oracle. The second adds LightCone, and shows why it
  scores higher. One post covering both would bury the method under the comparison.
- **The LightCone post compares like with like.** Each example shows one session past one crossing
  under both predictors, at the settings the apps run, from their runs in gold: CrowFlies at 1 km,
  `545e271e`, and LightCone at 1 km and 45°, `882111f4`.
- **The posts' notebooks only read the runs in gold.** They illustrate what was done, and replay,
  score, or derive nothing. The posts' numbers then equal those in `docs/evaluations/`. A figure
  that needs data no run holds is raised as a gap, not computed in the notebook.
- **A movie shows the Motis capture's trains moving across Germany, on 18 and 19 October.** Those
  are the two days the evaluation's sessions come from. A lonboard `TripsLayer` in the CrowFlies
  notebook draws each train as a dot with a ten-minute trail, and the user records the screen. A
  marimo timer drives it, since lonboard's own `animate` control is an ipywidget that marimo cannot
  show: every 0.1 seconds it steps the layer 288 seconds, so a day plays in 30 seconds. Each train
  keeps one position a minute, 2.4 million over the two days. Rendering frames to a file with
  matplotlib and ffmpeg is the alternative, kept for if the movie needs regenerating.
- **The LightCone notebook draws the split's A5 cells with `pya5`, and reads each cell's set
  through `evaluation.Splitter`.** Confirmed 2026-12-06. `pya5` 1.0.0 wraps the `a5` 1.0.0 crate
  the runs use, so the cells match the runs' own. The splitter assigns each cell its set under the
  salt, resolution, and tune buckets the runs recorded. No dataset lists the cells, and storing
  them would add a run for a figure the binding already draws exactly. Exposing the cells and their
  outlines from `evaluation-py` is the alternative, if `pya5` and the crate's pin ever part.
- **The LightCone notebook draws the cone from the heading `evaluation.velocities` gives.**
  Confirmed 2026-12-06. No run stores the heading, and `velocities` runs LightCone's own `LastMove`
  over the session's stored samples, at the 20 m the runs used, so each cone is the one the run
  filtered by. Storing each alert's heading would add a column to a run for one figure.
- **The posts' session maps draw named test cases.** Confirmed 2026-12-06. A test case is a
  bounding box in `notebooks/evaluation/test_cases.geojson`, and each notebook frames its maps on
  that box and offers the sessions that pass its crossings. The first is the Ahr valley stretch the
  CrowFlies post draws. A session chosen by start time failed to carry over: 14 sessions start at
  16:20 on 18 October, and the LightCone notebook's filters left the CrowFlies example out. The
  water crossings file stays separate, since its Rust test needs `expected_crossings` on every
  feature. The LightCone post's examples are test cases found this way, not the findings of
  `notebooks/evaluation/explore8.py`. Both notebooks offer the same pool in the same order: the
  oracle's sessions through the test case, by crossings passed, then by start time. A bounding box
  alone left them on different trains, since the LightCone notebook also offered tune sessions
  outside the oracle's 1,000. For the Ahr valley, both default to 18 October at 06:04.
- **The view draws the cone.** The browser's picture shows the heading and half-width LightCone
  filters by, so a reader of the second post sees the filter at work on `/live` and `/kiosk`.

#### Rejected / deferred

- **A separate host for recording.** Rejected with the fly.dev origin. It returns if registering
  the passkeys again turns out to cost more than a split host.
- **cot.rs.** Deferred. Adopting it rewrites the server and the passkey gate, and no cot.rs passkey
  support turned up. It returns as a slice of its own.
- **MiniJinja.** Rejected. It renders templates at runtime, so a mistake surfaces only when a page
  is served. It returns if editing a page without a rebuild comes to matter.
- **Showing the version as `V1 alpha1`.** Rejected. Reformatting SemVer for display takes code
  of its own, and the footer would then show a string found nowhere in the source.
- **A version on the device.** Deferred. `m5plus` is a workspace of its own, so it cannot inherit
  the version, and its panel shows none. It returns when the panel shows a version.
- **A release tool, such as `cargo-release`.** Rejected with publishing. It returns if a crate is
  published.
- **The cone on the device's panel.** Deferred. The panel shows text, not a picture. It returns if
  the panel draws one.

#### Open questions

- **What each post's pictures come from.** The water crossings notebooks are in
  `notebooks/water_crossings/`, and the evaluation ones in `notebooks/evaluation/`. The outline of
  each post decides which cells it captures, and whether a notebook needs extending first.
- **How far trains turn within the horizon.** The LightCone post needs it only if it explains the
  sweep's range of 15° to 90°. No dataset holds it: the `evaluation_cone_angles` binary measures
  it, and stores nothing. It needs a run through the usual tools, or a decision to read it through
  the evaluation binding.

### The CrowFlies notebook

`notebooks/evaluation/crow_flies_post.py` tells the first evaluation post's story in order: what we
measure against, how a notification is scored, what CrowFlies scores against the oracle, and where
it goes wrong. Each step is a cell with a small result beside it, and each figure is a candidate
for the post. Every cell reads the store: the sessions in silver, and the runs of
`docs/evaluations/2026-11-10-crow-flies-radius.md` in gold, which include the oracle.

The movie of two days of trains has a notebook of its own,
`notebooks/evaluation/two_days_of_trains.py`: every train on 18 and 19 October, one position a
minute, as a `TripsLayer` with a ten-minute trail and a marimo timer as its player.

1. **The sessions.** Train sessions from the Motis capture, by day: their count, and how many
   reach 90% realtime. *Figure: the realtime share as a histogram, with the 90% filter marked.*
2. **One session.** A session through the chosen test case, from the oracle's sessions, ordered by
   crossings passed, then by start time: its route, its samples, and the crossings it passes.
   *Figure: a map of the route, its samples, and its passes, framed on the test case.*
3. **The score of a notification.** The stored outcomes of one CrowFlies run, each score against
   its lead. They trace the hit window, the ramp, the floor, and the last-moment credit. *Figure:
   score against lead,* beside the rule as a table.
4. **The oracle and CrowFlies on one session.** The session's outcomes under each, rebuilt from
   the runs' stored outcomes with `outcomes_of`. The LightCone post's two runs are selectable
   beside them. *Figure: a map of each alert as an arrow from where the train was to its crossing,
   coloured by outcome, one predictor at a time.*
5. **The measures.** Precision, recall, false alarms per hour, and F0.5, with intervals, for the
   oracle and for CrowFlies at each radius. *Table.*
6. **The radius sweep.** *Figure: precision against recall for each radius, with the oracle at
   (1, 1) and curves of equal F0.5,* and *false alarms per hour against radius.*
7. **The intervals.** 1, 2, and 3 km over 1,000 sessions and over all 34,521. *Figure: precision,
   recall, and F0.5 with their intervals, narrowing as sessions grow.*
8. **The lead.** *Figure: the lead of credited notifications as a histogram, CrowFlies against
   the oracle's fixed 5 minutes.*
9. **Where CrowFlies goes wrong.** The false alarms by crossing. *Figure: a map of false alarms
   per crossing,* which sets up the second post.

### The LightCone notebook

`notebooks/evaluation/light_cone_post.py` tells the second evaluation post's story in the order of
its outline: what LightCone is, why fitting its half-width needs a split, how the split works by
place, and what LightCone scores on the test split. Each step is a cell with a small result beside
it, and each figure is a candidate for the post. Every cell reads the store: the sessions in silver,
and the runs of `docs/evaluations/2026-11-16-light-cone.md` and `2026-11-16-test-split.md` in gold.
Maps draw with matplotlib over OpenStreetMap Germany's tiles, as the CrowFlies notebook's do.

1. **What LightCone is.** CrowFlies' 1 km radius, kept only for a crossing within the half-width
   of the train's heading. *Figure: one session's alerts under CrowFlies and under LightCone, as
   arrows from the train to each crossing, with LightCone's cone drawn at each alert.*
2. **Where LightCone gains and loses.** The tune runs `545e271e` and `882111f4`, session by
   session: the CrowFlies false alarms LightCone drops, and the passes it misses that CrowFlies
   credits. *Table: each session's false alarms and misses under both,* to choose the examples
   from.
3. **A setting to fit.** The half-width sweep, 15° to 90°, on the tune split. *Figure: precision,
   recall, and F0.5 against half-width, with CrowFlies at 1 km as a line,* and *false alarms per
   hour against half-width.*
4. **Why a split.** The chosen settings scored on each split: `545e271e` and `882111f4` on tune,
   `7ff72ea5` and `92e6ba69` on test. *Table: each predictor's F0.5 on tune and on test,* which
   shows the settings hold on track they were not chosen on.
5. **The split by place.** A5 cells at resolution 8 over Germany, each in the tune set or the test
   set. *Figure: a map of the cells coloured by set, with the crossings each holds,* and *a table of
   the counts each run's checks compared,* from `evaluation_split_v1`.
6. **Where this gets us.** LightCone against CrowFlies on the test split. *Table: precision,
   recall, false alarms per hour, and F0.5, with intervals,* and *a map of false alarms per crossing
   under each,* with the 71 passes LightCone misses marked.

### Tasks

#### The FOSDEM proposal

- [x] Draft the Geospatial devroom proposal, its title, abstract, and preferred format, linking to the blog at <https://geo.houseofmoran.io/posts/2026-11-21/>
- [x] Submit the proposal at <https://fosdem.org/submit> before midnight Brussels time on
  30 November 2026 — yours to do

#### The posts

- [x] Finish the points of interest post, `web/content/posts/2026-11-28.md`, cutting the text it
  repeats from 2026-11-22, and clear its `draft` flag
- [-] Outline the evaluation post, and choose which `notebooks/evaluation/` cells it captures
  - Split into the CrowFlies post and the LightCone post below
- [-] Capture the evaluation pictures into `web/static/images/lookout/`
  - Split into the CrowFlies post and the LightCone post below
- [-] Replace the `...` in the 2026-11-21 catch-up list with each post as it is published
  - The catch-up list is gone. Each Lookout post lists the others through `related_tags`.

#### The CrowFlies post

Focus on: deriving and evaluating the simplest possible predictor: CrowFlies. This should cover: "evaluation first development" (getting the motis data we could replay as sessions, establishing a measurement framework (scoring, precision/recall/f0.5, bootstrap), comparing CrowFlies against an oracle)

- [x] Build `notebooks/evaluation/crow_flies_post.py` with the user in a live session, cell by
  cell, as [The CrowFlies notebook](#the-crowflies-notebook) sets out
  - Built overnight without review at each cell, at the user's request, then reviewed and reworked
    with the user cell by cell.
- [x] Choose the figures the post uses, and capture them into `web/static/images/lookout/`
- [x] Record the two days of trains from the notebook's `TripsLayer`, and add the movie to
  `web/static/images/lookout/` — yours to do
- [x] Draft the post in `web/content/posts/`: evaluation first, the Motis sessions as ground truth,
  scoring, the measures and the bootstrap, and CrowFlies against the oracle
  - The post leaves out the bootstrap, at the user's choice.
- [x] Link the slices and docs behind it at the post's end, as the 2026-11-22 post does
- [x] Cut each text cell in `notebooks/evaluation/crow_flies_post.py` to a heading and a line
  saying what the figure below draws
- [x] Move the two days of trains out of `notebooks/evaluation/crow_flies_post.py` into
  `notebooks/evaluation/two_days_of_trains.py`

#### The LightCone post

Focus on: adding LightCone as a predictor that appears to do better than CrowFlies; we should do like-for-like examples which show why. As part of this, we should also update the View so that can visualise the LightCone.

- [ ] Add the cone to the browser's `ViewModel` in `crates/platform/web/core/src/view.rs`: the
  heading LightCone last took, and its half-width
- [ ] Draw the cone as a wedge in `crates/server/static/lookout-predictor.js`, on `/live` and
  `/kiosk`
- [ ] Describe the cone in the picture in `docs/web.md`
- [-] Choose like-for-like examples from `notebooks/evaluation/explore8.py`: passes where LightCone
  drops a CrowFlies false alarm, and passes where it misses one CrowFlies credits
  - Superseded by test cases in `notebooks/evaluation/test_cases.geojson`.
- [ ] Build `notebooks/evaluation/light_cone_post.py` with the user in a live session, reading the
  runs of `docs/evaluations/2026-11-16-light-cone.md` from gold: each example mapped under both
  predictors with the cone drawn, and the half-width sweep as precision, recall, and false alarms
  per hour
  - [The LightCone notebook](#the-lightcone-notebook) sets out its steps, following the post's
    outline. It also reads the test-split runs.
- [ ] Capture the notebook's figures, and the kiosk replaying one example with the cone, into
  `web/static/images/lookout/`
- [ ] Draft the post in `web/content/posts/`, and link the slices and docs behind it at its end

#### lookout.houseofmoran.io

- [x] Point a `lookout.houseofmoran.io` CNAME at `lookout-hom.fly.dev`, and issue its
  certificate with `fly certs add`
- [x] Set `LOOKOUT_ORIGIN` in `fly.toml` to `https://lookout.houseofmoran.io`, and name the
  domain in the `deploy` recipe's comment — only after the certificate is issued
- [x] Create a `lookout.houseofmoran.io` site in Plausible
- [x] Load Plausible's site-specific snippet in `crates/server/static/index.html` alone, and
  remove the placeholder script from the other four pages
- [x] Link the 2026-11-21 post as About in the text of `crates/server/static/index.html`, and in
  every page's footer
- [x] State in `docs/web.md` that every page reports to Plausible and links to the About post
- [x] Deploy with `just deploy`, check that Plausible counts a visit to the index, and register
  each recording device's passkey on the new origin

#### Page templates

Only after the index's visit counts in Plausible.

- [x] Add `askama` and `askama_web`, with its axum feature, to `crates/server`
- [x] Move the five pages into `crates/server/templates/`, each extending a `base.html` that holds
  the shared head, the Plausible snippet, and the footer
  - The footer is `footer.html`, which each page includes, since the kiosk's sits inside its panel
- [x] Serve each page from an axum handler, keeping `/record` behind `require_signin` and each
  page's `Cache-Control`
- [x] Render the footer's version from the build's git hash in `base.html`, and delete
  `static/version.js`
  - Rendered in `footer.html`, and `/version` stays for anything that asks for the hash alone
- [x] Test over HTTP that every page carries the Plausible snippet, the About link, and the
  version
- [x] Describe the templates and the server-rendered version in `docs/web.md`

#### The release version

- [x] Set `version = "1.0.0-alpha.1"` under `[workspace.package]` in `Cargo.toml`, and replace
  `version = "0.1.0"` with `version.workspace = true` in each member's manifest
- [x] Render the footer in `crates/server/templates/footer.html` as
  `version: 1.0.0-alpha.1 (<git hash>)`, from `CARGO_PKG_VERSION` and `GIT_HASH`
- [x] Extend `crates/server/tests/server/pages.rs` to check every page shows `1.0.0-alpha.1`
  beside the hash
- [x] State in `docs/web.md` that the footer shows the workspace version, and in the server README
  where it comes from
- [x] Deploy with `just deploy`, and check the footer on `https://lookout.houseofmoran.io`
- [x] Replace `V1 alpha1` with `1.0.0-alpha.1` in `web/content/posts/2026-11-21.md`,
  `2026-11-22.md`, and `2026-11-28.md`

#### The blog's sitemap

Zola writes `web/public/sitemap.xml` from the posts alone, dated by publication. These tasks make it
date edits, cover the files posts link to, and drop the duplicate of every post.

- [x] Give each post a social preview from its `header_image_url`
- [x] Set `updated` in a post's front matter when its content changes, so its `<lastmod>` follows
  the edit — a habit for each edit, starting with `2026-12-05.md`
- [x] Add a custom `web/templates/sitemap.xml` that dates the home page and `/posts/` by the newest
  post
- [x] Give every page a `<link rel="canonical">` from the `social` macro, and point `/posts/`'s at
  the home page, or leave `/posts/` out of the sitemap
- [x] List the exported notebooks under `web/static/notebooks/` and the PDFs under
  `web/static/slides/` in the sitemap
- [x] Name each post's header image in the sitemap with `<image:image>`

#### The blog in search

Google shows a page by what its head says: its title, description, language, and kind. The home
page says only "Geo projects of Mike Moran", and each post calls itself a website.

- [x] Set `lang="en"` on the `<html>` tag in `web/templates/base.html`
- [x] Give the home page a title and description that name what the site covers, in
  `web/templates/base.html`
- [x] Mark each post as an article: set `og:type` to `article` in `web/templates/page.html`, and add
  a `BlogPosting` JSON-LD block with the post's headline, author, dates, and header image
- [x] Write a `description` in the front matter of each post most worth finding, starting with
  `2026-11-21.md` and `2026-12-05.md`, in place of the summary's first 200 characters

#### Wrap-up

- [ ] Build the blog with `zola build` in `web/`, and follow each new post's links
- [x] Open each page of `https://lookout.houseofmoran.io`, and check that Plausible counts the visit

## Slice: Improve Position/Velocity Accuracy and Liveness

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

## Slice: share Claude instructions through `claude-dev`, and `prose-gate` as its own repo
  
  ### Target
  
  Two new repos, each brought over from [geo](https://github.com/mikemoraned/geo) with its history:
  
  - [claude-dev](https://github.com/mikemoraned/claude-dev): the rules and skills that hold in any
    project.
  - [prose-gate](https://github.com/mikemoraned/prose-gate): the prose Stop hook, installed with
    `cargo install`.
  
  geo, [bobby](https://github.com/mikemoraned/bobby) and
  [fosdem](https://github.com/mikemoraned/fosdem) each commit a copy of claude-dev at
  `.claude/shared/`, kept in step with `git subtree`. Every clone and worktree works as checked out.
  Claude improves a shared file by editing the project's copy and pushing it to claude-dev; other
  projects get it on their next pull. Project-specific guidance stays in the project's own
  `.claude/`.
  
  At the end:
  
  - No project keeps its own copy of what moved.
  - geo, bobby and fosdem all run `prose-gate`.
  - bobby's slice docs use milestones, and fosdem's plans move from `todos/` into slice docs.
  - bobby's and fosdem's code follows every shared rule.
  
  Claude Code comes first; other agents are secondary.
  
  ### Straw Man
  
  1. Create new `claude-dev` and `prose-gate` repos in my personal https://github.com/mikemoraned/
     account
  2. Extract (copy, including history) tools/prose-gate from https://github.com/mikemoraned/geo into
     https://github.com/mikemoraned/prose-gate as a top-level project of its own, and set it up to
     be installed globally via `cargo install`
  3. Update https://github.com/mikemoraned/geo to use it that way
  4. Extract (copy, including history) .claude etc as discussed here into
     https://github.com/mikemoraned/claude-dev and then switch around .claude/shared in geo to be
     based on https://github.com/mikemoraned/claude-dev via `git subtree`
  5. Update `bobby` to use these also via subtree. This will also involve doing a pass across bobby
     where all rules are applied to the existing codebase.
  6. Also bring this in to https://github.com/mikemoraned/fosdem which will require more substantive
     changes to migrate to this setup.
  
  ### Decisions
  
  Confirmed on 23 December 2026.
  
  - **Projects take claude-dev through `git subtree`, as committed files**, so every clone and
    worktree has them with no setup.
  - **`prose-gate` is installed once per machine with `cargo install`.**
  - **bobby moves to milestones**, so geo's slice skills and rule are shared unchanged.
  - **The shared Rust rule is geo's**, so an infallible `unwrap()` carries
    `#[expect(clippy::unwrap_used, reason = "...")]` in bobby and fosdem too.
  - **fosdem keeps its TODO history**: each year's `todos/TODO_<year>*.md` files become a
    completed-slices doc for that year.
  
  ### How a project uses claude-dev
  
  - Claude Code finds the shared files through committed links inside the repo:
    `.claude/rules/shared` points to `.claude/shared/rules/`, and each skill gets a link in
    `.claude/skills/`.
  - claude-dev carries two skills for syncing itself, so every project gets them with it:
    - `/claude-dev-pull` brings in claude-dev's changes, and links any new shared skill into
      `.claude/skills/`.
    - `/claude-dev-push` sends the project's changes to claude-dev, then pulls straight away. A trial
      on 23 December 2026 showed that skipping that pull causes a false conflict later.
  - Both run only when invoked. A project's first `git subtree add` is done by hand, since the skills
    arrive with it.
  - Changes to shared files get commits of their own, since a push copies each commit message into
    claude-dev.
  - claude-dev holds only a README, `rules/` and `skills/`, since every project copies all of it.
  
  ### Open questions
  
  - Which files move. Starting points has a proposal.
  - How projects get the `technical-writing` plugin, which geo's settings don't declare today.
  - Whether a rule with `paths:` loads through an in-repo link.
  
  ### Starting points
  
  - **prose-gate's history:** in geo, `git subtree split --prefix=tools/prose-gate -b main`, then push
    that branch to the new repo.
  - **claude-dev's history:** run `git filter-repo` on a copy of geo to keep the shared files and move
    them to `rules/` and `skills/`.
  - **From geo:** `rust.md` (minus its lookout-specific parts), `slices.md`, `does-it-bring-joy.md`,
    the three slice skills, the softaworks writing skill, and the general notes on tests, docs,
    Python and working practice. The lookout rules, `choose-predictor`, `testing-limits.md` and
    `settings.json` stay.
  - **bobby:** its Rust and slice files are older versions of geo's. `next-slices.md` has 8 slices and
    no milestones.
  - **fosdem:** no `.claude/`, `CLAUDE.md` or slice docs yet. Plans live in six `todos/` files,
    covering 2024 to 2027.

## Slice: SedonaDB 0.5.0 and the arrow generation

### Target

SedonaDB 0.5.0 moves arrow and parquet to 58.3, datafusion to 54.1, and object_store to 0.13.
Every crate the store shares a `RecordBatch` with moves with them. The move fixes no known bug:
0.5.0 still has the panic in
[2026-10-03-sedona-nested-column-panic.md](2026-10-03-sedona-nested-column-panic.md). It keeps the
pins current, and gets the arrow generation off 57 before more code depends on it.

### Decisions

- **parquet and arrow lock at 58.4.2 or later**, so the move keeps RUSTSEC-2026-0595 cleared. The
  advisory holds for 58.3, and for the 58.4.0 in SedonaDB's own lock.
- **arrow 58 moves the geo crates with it.** geoparquet, geoarrow-schema, and geoarrow-array go
  to 0.8, pyo3-arrow to 0.17, and serde_arrow to 0.14 with its `arrow-58` feature. None of them
  builds against arrow 58 alone, so they share one commit. The workspace comment in `Cargo.toml`
  is wrong that geoparquet 0.8 moved to arrow 59: 0.8 builds on 58.
- **geo moves to 0.33, the version `sedona-geo` resolves at 0.5.0.** `crates/domain` and
  `crates/predictor` pin `geo` themselves, at 0.32. Until they move too, the lock fails. The
  device build depends on both, so the move needs a device build.

#### Open questions

- **0.5.0, or 0.6.0 once it is released.** SedonaDB
  [#1430](https://github.com/apache/sedona-db/pull/1430) fixes the panic, but only on main, which
  is 0.6.0 in development. `branch-0.5.0` carries no fix. With 0.6.0, bronze's Overture `segment`
  files could be read through SedonaDB, and the workaround removed. 0.6.0 also moves arrow and
  parquet to 59.3, datafusion to 55.2, and pyo3 to 0.30, so the geo crates would need releases
  that build on arrow 59. Arrow 59 is also what pyo3-arrow 0.19 needs, the first pyo3-arrow on
  pyo3 0.29, so only 0.6.0 clears the pyo3 advisories. The answer changes every version the
  decisions name.

## Slice: Rationalise Medallion Types

### Target

Make every reader of the store see each column as the type its row type declares.

Silver's files say what its two geometry columns hold. The column named `geometry` holds the
geography, in lat/lon, and `geometry_projected` holds the geometry, in a country's metres. The code
measures the first on the round Earth and the second on a plane, but a file declares both as planar.
[2026-11-02-geography-and-geometry-columns.md](2026-11-02-geography-and-geometry-columns.md) holds
the assessment.

DuckDB reads each dataset through a view that medallion generates from the dataset's row type. The
view converts what DuckDB's Parquet reader drops, such as a duration, which it reads as an integer
of milliseconds. [2026-11-15-duckdb-types.md](2026-11-15-duckdb-types.md) holds the assessment and
the alternatives.

### Tasks

- [ ] Check each reader of the lat/lon column against a file with spherical edges. SedonaDB treats
      such a column as a separate type, with its own set of functions.
- [ ] If the readers allow it, declare the lat/lon column's edges as spherical. Compare every
      derived dataset before and after.
- [ ] Rename the columns to `geography` and `geometry`, as new versions of the six datasets that
      hold them.
- [ ] Measure a dictionary over the WKB, then GeoArrow-native encoding once SedonaDB reads it.
- [ ] Answer the DuckDB doc's open questions: a CRS on `GEOMETRY`, partition pruning through a
      view, and where the views live.
- [ ] Generate a DuckDB view per dataset from its row type, converting each duration with
      `to_milliseconds`, and each geometry as the first answer allows.
- [ ] Read the views in `/choose-predictor`'s `runs.sql`, in place of its own conversions.

## Slice: Demonstrable Behaviour

### Target

Some of the algorithms / processing we are doing here is getting quite complex, and I am likely to not remember / understand after some time, particularly if I go away and work on something else. So, we should produce a small "book", expressed in notebooks, and some associated blogposts on how this works, following the principles of [our research](2026-10-18-demonstrable-behaviour.md).

Some of the key areas to cover:
* deriving water crossings
* [session crossings and matching](../crates/session_crossings/README.md)
* [predictor](../crates/predictor/README.md)
* evaluation
  * The measure: a notification earns credit by its lead time to the next pass of its crossing,
    with a ramp past N rather than a step. Repeats, false alarms, and misses score 0.
  * The tracker's states, and how a prediction's confidence maps to them.
  * The online and offline pass detectors, and the skew between them: seen, unmatched, and offset.
  * The oracle, which checks the skeleton by scoring perfectly except where passes of a crossing
    fall close together.
  * Intervals from a bootstrap over sessions.
  * The tune/test split by A5 cell:
    * Why a cell rather than a line: `route_name` names a train.
    * Why A5 rather than H3, and how a salt and buckets assign each cell a split.
    * The resolution chosen, and why no resolution steadies the heading angle's p99 between the
      splits.
    * The invariants of the split, and the three plausible errors that only an invariant caught.
  * Scoring each unit by its crossing's cell:
    * A run replays each session whole. Cutting sessions at a cell's edge starts some mid-approach,
      so more passes fall under N after a start, and CrowFlies' precision drops from 0.328 to
      0.299.
    * Each notification, pass, repeat, false alarm, and miss takes the split of its crossing's
      cell. A run without a split scores every unit.
    * False alarms per hour divide by the hours in the split's cells. Each step between two
      samples counts towards the split of its first sample's cell.
    * The skew counts only passes and visits whose crossing lies in the split's cells, so every
      measure a run reports covers one split.
  * Tuning reads only windows that lie wholly in tune cells.
  * LightCone, the predictor the apps run:
    * CrowFlies with a cone around the heading on top, which only lowers a confidence, so it
      alerts on a subset of what CrowFlies alerts on.
    * The heading and speed from the train's last move beyond a radius of stillness, so a
      receiver wandering at rest gives neither.
    * How far trains turn within N, measured over windows, bounds the sweep of the cone's angle.
      The extremes differ between the splits, since a few places hold most reversals.
  * F0.5: why the measure weighs precision above recall, and how β ranks the runs.
  * Choosing settings: a sweep over the tune split, then each predictor's chosen settings run once
    over the test split, and the apps' predictor chosen from those runs alone.
  * How a run is stored:
    * A crossing's transitions within one stay in reach become one episode, holding its path of
      states and the gaps between them.
    * Outcomes drop what other columns give, and sessions sort in route order, so similar rows
      share a page.
    * A migration refuses a run whose new rows do not rebuild its old ones exactly.

### Starting points

- **The evaluation's exploration notebooks.** `notebooks/evaluation/explore1.py` to `explore9.py`
  each answered one question while the evaluation was built, and several explain a step as they go.
  `explore8.py`, for example, sets out what each of a run's choices guards against. Fold them into
  one or more notebooks that demonstrate the evaluation's behaviours or steps, then remove them,
  with their answers in the removing commit. `explore3.py`, `explore4.py`, `explore8.py`, and
  `explore9.py` read gold datasets that runs no longer write, `evaluation_transition_v1`,
  `evaluation_outcome_v2`, and `evaluation_session_v2` among them. Each needs moving to the
  datasets that replace them before it runs.

# Milestone: V2

## Target

- Runs on Web/M5Plus + also: Android/iOS App + also: CoreS3 M5 device with GNSS base.
- Has a predictor that takes into account reachability of a crossing and not just distance,
  either through observational data, or through route connectivity.

## Slice: an observational predictor

### Target

Build the predictor that
[the observational predictor notes](2026-10-03-observational-predictor.md) describe: a map from
(speed, direction, cell) to the crossings reached, learned from recorded journeys. Measure it
against the predictor the apps run, through the evaluation that LightCone's slice built.

The map holds the journeys it was built from. A test on those journeys measures how well it
recalls them, not how well it predicts.
[Tuning and testing](evaluation.md#tuning-and-testing) sets out how the
evaluation splits sessions for LightCone, whose few settings claim to work on any track. This
slice revisits that doc's choices for a map, which claims to predict later trains over track it
has seen:

- **Split by time.** The test set holds journeys captured after those the map was built from.
  The German capture holds two usable days under one timetable, so this needs a later capture.
- **A third set.** The map learns a distribution in every bucket, and a sweep then chooses its
  resolution, buckets, and back-off. Building the map and choosing those settings each need
  journeys the other has not read.
- **Staleness.** A test set captured weeks after the build measures how fast the map goes stale
  as the network and its services change.

## Slice: Collected Possible Precision/Recall Improvements

### Target

Collect the ideas that could raise a predictor's precision or recall beyond what LightCone's slice
chose. Each is an experiment, measured against the chosen predictor through the evaluation, and
adopted only where its runs beat that predictor.

### Debouncing

A run shows whether debouncing a predictor's predictions improves its precision and recall. The
apps can take a predictor without it, so this experiment can be skipped. Each run starts
`/choose-predictor`, so a debounced predictor can replace the one LightCone's slice chose.

- [ ] Debounce `LightCone`'s predictions and `CrowFlies`', each as a setting of its predictor.
- [ ] Run each predictor with and without its debouncing, over the same sessions and seed, and
      compare precision, recall, and false alarms per hour.

### A trumpet around the heading

LightCone keeps the crossings CrowFlies alerts on that lie within a cone around the heading. The
cone stands for what the train can reach within the horizon, given how far it can turn. It grants
the same turn at every speed. A train turns less the faster it goes, since it cannot take a tight
curve at speed, and the shape of the track limits its turns too. The current speed can therefore
predict the largest turn the train can make. Carried ahead along the heading, that limit draws a
shape narrow near the train and wider further out, like a trumpet.
[The trumpet, as a reachable set](2026-11-16-trumpet-reachable-set.md) names the fields that
study this shape, and derives a bound on it from the physics of a train in a curve.

- [ ] Learn the relationship between speed and the turning angle measured in the recorded sessions.
- [ ] Build the trumpet from that relationship, as a filter on CrowFlies' alerts in place of the
      cone.
- [ ] Run it over the sessions LightCone's runs used, and compare it with the chosen predictor.

## Slice: replay the trains whose legs overlap

### Target

Derive train sessions for the trips the ingest drops as `overlapping`. On the capture to 19
October, that was 7,177 of 47,149 trips, about 15%. In most of them, the next leg was captured
after the leg before it, and departs before that leg's older arrival. Trusting the newer capture
where two legs overlap would keep those trips. `motis_ingest` logs each reason it drops a trip, so
the counts show what a change gains.

Also order a trip's legs that share a departure and an arrival, so that unchanged bronze gives the
same train sessions. `docs/architecture.md` claims this of every derivation, and these legs break
the claim. `Legs::new` sorts by departure and arrival, so such legs keep the order the query
returned them in, and `captures` orders only by departure. They pass the overlap check, since
neither departs before the other arrives.

On 31 October, deriving from `motis_segment_v3` rather than `motis_segment_v2` changed 34 of
165,606 sessions, from identical train segments. Each of the 34 trips has legs sharing a departure.
1,566 samples moved, by up to about 68 km, a distance that suggests a wrong order rather than two
valid ones. A stable tie-break alone would then repeat the wrong route. The order may need to follow
the stops, each leg starting where the last one ended.

## Slice: derive the water crossings in Rust

### Target

Derive silver `water_crossing_v2` in Rust, in place of the `v10` notebook, so that unchanged
extracts give the same crossings. `docs/architecture.md` claims this of every derivation, and the
notebook breaks the claim. The slice "Sessionisation and Water crossings per session + Refactor to
Medallion" kept the pipeline a notebook, with only its write in Rust.

A run on 20 October, over the same pinned extracts, changed 42 of the 10,254 crossings that the
12 October run wrote. At least 40 of them moved onto another segment of the same track, a median
of about 5 m away and at most 13.6 m. The gold pack in use comes from a third run, on 11 October.
It differs from the 12 October run by 40 crossings, and from the 20 October run by 48. A moved
crossing takes a new id and compact id, so packing after any run changes what the device carries.

The notebook names a crossing merged from several parts after the part with the longest overlap,
through `idxmax`. A point crossing, where the rail meets water mapped as a line, overlaps nothing,
and the notebook records its overlap as 0 m. A merged point crossing's parts therefore all tie
at 0 m. `idxmax` then takes the first part, and nothing fixes the order of the parts between runs.
Taking another part puts the crossing elsewhere on the same track, within the 100 m merge
distance. That fits how at least 40 of those 42 moved. On 24 October, 642 of the 1,478 merged
crossings were point crossings. That day's run renamed one of them, and two passes in
`silver/session_crossing` then named an id the store no longer held. A moved line crossing needs
another cause.

The notebook also keeps crossings outside the country it derives them for. DE's crossings include
one of the Moselle near Thionville, in France. The evaluation leaves such crossings out of a run
with a split, as a stopgap. Deriving the crossings in Rust cuts them to the country's areas, and
the evaluation then reads silver as it stands. The cut keeps a crossing on a river that forms the
border, such as the Wurm at Herzogenrath, which German trains pass. Its centre can lie just outside
the country's outline.

Consider tracing each dataset back to what it was derived from, such as the Overture release behind
the crossings. A disparity between the newest Overture extract and a silver dataset could then be
told apart from the two reading different releases, which would guide what to do and where to
debug. The evaluation's split checks, for example, read a country's newest extract, while the
crossings they check came from whichever extract built them.

## Slice: Enrich and use relative direction of POI

### Target

Enrich the water crossings dataset with an angle relative to the train line and travel direction. That allows a recommendation about which direction to look from the train seat.

# Unassigned

Anything that doesn't clearly fit in V1 or V2.

## Slice: apply major audit updates

### Target

`just audit` reports nothing. On 2026-12-22 `just audit-update` could clear none of what it flags,
since each needs a major version or a dependent's upgrade:

- **pyo3 0.28.3** (RUSTSEC-2026-0176, RUSTSEC-2026-0177), fixed in 0.29. The Python extension
  crates and pyo3-arrow 0.16 hold it. "Slice: SedonaDB 0.5.0 and the arrow generation" finds that
  only SedonaDB 0.6.0's arrow 59 reaches a pyo3-arrow on pyo3 0.29.
- **quick-xml 0.38.4** (RUSTSEC-2026-0194, RUSTSEC-2026-0195), fixed in 0.41. object_store 0.12
  holds it, through datafusion 52 and SedonaDB 0.4.1.
- **heapless 0.8.0**, unsound (RUSTSEC-2026-0574 to RUSTSEC-2026-0582), fixed in 0.9.4. rstar 0.12
  and 0.13 hold it, through geo 0.31 in SedonaDB and geo 0.32 in the workspace. rstar 0.14 is on
  heapless 0.9.4. `Cargo.lock` also holds rstar 0.8 to 0.11, with heapless 0.6.1 and 0.7.17, which
  no build compiles.
- **css-what 6.2.2** (GHSA-2xp8-p559-r942, GHSA-4x64-245j-54h4, GHSA-9j36-46c5-8qff), fixed in
  8.1. css-select 5.2.2 holds it, through linkedom 0.18.12 in the Deno snapshot tests.
- **The unmaintained crates** with no fixed release, such as chrono, bincode, and paste. Each needs
  a replacement, or a reason to keep it written into the audit's configuration.

pyo3, quick-xml, and heapless all move with SedonaDB and the arrow and geo generations, so this
slice follows that one or joins it.

## Slice: make the store operable at size

### Target

The store's layout is settled; what it lacks is the ability to be *worked* — to re-derive
part of history rather than all of it, and to stop accumulating files without bound. Both
become urgent at a size we are not at yet, and both are cheaper to build before then.

### Refactors / extensions

- **Give the derivation CLIs a date-range argument**, so a run can ask for less than
  everything. They currently read every partition and filter on data columns, which means
  the partition pruning the layout provides is never exercised: re-deriving one day's output
  costs a full scan. This is also the prerequisite for handing the work to an orchestrator
  later, since a range is what a backfill is expressed in.
- **Write down a compaction plan for the append-shaped layers**, before the small-file
  problem is real rather than after. One file per ingestion is deliberate and correct at the
  point of writing, but a dataset polled on an interval accumulates a file per poll
  indefinitely (the sqlite backfill alone produced 1,307 in one dataset). The standard answer
  is periodic compaction into fewer, larger files per partition; the thing to decide is what
  triggers it and how it preserves immutability, since rewriting files is what that layer
  forbids.
- **Leave the engine catalog traits alone** until registering datasets by hand is genuinely
  annoying, then add a schema provider *over* the dataset definitions rather than replacing
  them. The definitions are plain data every engine can read; a catalog is one engine's view
  of it, and those traits move between that engine's releases.

## Slice: build the device's bindings with the device toolchain's clang

### Target

The device compiles with `esp-1.100.0.0`, but its bindings come from the clang 21.1.3 of
`esp-1.98.1.0`. bindgen 0.71.1, which `esp-idf-sys` 0.37.2 uses, writes dozens of C structs as
empty when it reads clang 22.1.4, the clang that `esp-1.100.0.0` ships.
[The toolchain notes](device.md#toolchain) set out the failure. At the end, the Justfile's
`LIBCLANG_PATH` names the clang of the toolchain the device compiles with, and `esp-1.98.1.0` is
uninstalled.

### Tasks

- [ ] Find the first `esp-idf-sys` release whose bindgen reads clang 22, and the `esp-idf-hal` and
      `esp-idf-svc` releases that build against it.
- [ ] Move `m5plus` to those releases, and point `LIBCLANG_PATH` at the clang of the channel in
      `rust-toolchain.toml`.
- [ ] Build from `just m5plus-clean`, and confirm that the bindings give `spi_transaction_t` its
      fields.
- [ ] Soak the device with a real fix, as for each toolchain upgrade, and add the run to the soak
      table in `docs/device.md`.
- [ ] Drop the clang 22 note from `docs/device.md`, and uninstall `esp-1.98.1.0`.

## Slice: Adding POIs from images taken

### Idea

Assuming we have an iOS App, and it is running whilst people are taking pictures, we can support adding POIs by correlating what the position of the person was and on what line when they took the picture. We can also access the compass sensor to get the direction of the phone at the time. This allows us to establish an angle to the POI relative to the train and so remember what direction you'd need to be facing to be able to see it again.

An onboard model could perhaps be used to do rough interpretation of kind of POI e.g. is it a building or a river or what.

We probably don't want to go down the lines of storing the image, but perhaps there is some on-device or privacy-preserving way to identify exactly what the POI is based on the image.

## Slice: the writing rules applied at the edit, not at the stop

### Target

The writing skills hold the rules, and the prose gate enforces only that the skills were invoked.
On 2026-10-03 a session invoked both before drafting, skipped the technical-writing self-check,
and reported the prose done. The self-check, run on request afterwards, found four sentences over
the cap and four conditions after their clause. It also found a colloquial term and a claim nobody
had verified.
The gate passed that session at every stop, for five reasons:

- **It enforces the invocation, not the work.** A `Skill` call naming each skill satisfies it, and
  nothing in it reads the prose.
- **It counts invocations across the whole session.** One invocation early in a session
  satisfies every later stop. A second invocation returns "already loaded" and shows no rules.
- **It fires once, after the reply.** The Stop hook runs after the reply already reports the work
  done, and `stop_hook_active` limits it to one block per turn.
- **It misses edits made through Bash.** Most of that session's prose went in through `python3`
  and `sed`.
- **It reads `*.md` alone.** Comments in `*.rs` files and `Justfile` recipe help escape it.

At the end the rules reach Claude at the edit that needs them. Until both skills are invoked in
the current turn, an edit to a prose file is refused. Every change to a prose file, through any
tool, puts the self-check in front of Claude before its next step.

### Decisions

- **No prose linter.** The skills already state the rules, and a linter states them a second time.
  The failure is in applying the rules, so the hooks enforce the application.
- **A PreToolUse hook on `Edit|Write` refuses an edit to a prose file.** If the transcript holds no
  `Skill` call for each writing skill since the last user message, the hook returns
  `permissionDecision: "deny"`. Its reason names the missing skills, and the edit does not run.
- **A PostToolUse hook on `Edit|Write` returns the self-check.** Its reason names the file changed
  and carries the technical-writing self-check. It asks Claude to apply the self-check to the lines
  written and report the result before the next step.
- **A PostToolUse hook on `Bash` covers changes made through scripts.** It compares
  `git status -- '*.md'` with the state it last recorded for the session. If a prose file
  changed, it returns the same self-check.
- **The Stop gate stays as the backstop**, and counts only the invocations since the last user
  message.
- **The hooks are modes of `tools/prose-gate`**, which already parses the transcript. Each mode is
  a subcommand, and `.claude/settings.json` wires each to its event.

### Open questions

- Which fields a PostToolUse hook returns for Claude to read. The PreToolUse `permissionDecision`
  field is known. The PostToolUse output is not yet compared with the hook documentation.
- Where the self-check text comes from. A copy in `tools/prose-gate` drifts from the skill. A
  read of the skill's `SKILL.md` at run time depends on the plugin cache path.
- Whether comments in `*.rs` files and `Justfile` recipe help count as prose for all three
  hooks, or for the Stop gate alone.
- Whether this slice belongs to lookout. The gate serves the whole repo, and the slice lives
  here only because lookout is where the failure happened.

### Tasks

#### The turn, not the session

- [ ] Find the last user message in a transcript, and count only the `Skill` calls after it.
      A tool result arrives as a user message too, so the search skips those.
- [ ] Apply that count in the Stop gate. Test it on a session whose only invocations sit in an
      earlier turn.

#### At the edit

- [ ] Add a `pre-edit` subcommand that reads the PreToolUse payload. When a writing skill has no
      invocation in the current turn, deny an edit to a prose file.
- [ ] Add a `post-edit` subcommand: return the self-check for the file the payload names.
- [ ] Add a `post-bash` subcommand that compares the prose files' git state with the state last
      recorded for the session. When a prose file changed, return the self-check.
- [ ] Wire the three subcommands in `.claude/settings.json`.
- [ ] Describe the three hooks in `tools/prose-gate/README.md`, and the turn-scoped count.

#### Proof

- [ ] Start a session, edit a `.md` file without invoking the skills, and confirm the edit is
      refused.
- [ ] Invoke both skills, edit the file, and confirm the self-check arrives before the next step.
- [ ] Change the file through Bash, and confirm the self-check arrives there as well.

## Slice: Realtime data for the UK recorded as Ground Truth

### Target

In "Slice: MOTIS as ground truth for the UK" we discovered we couldn't easily get realtime data. To improve reality of the test data we use for tuning / testing, we should also try to get at least a days-worth of realtime data.

### Straw Man

Use [2026-12-08-great-britain-sources.md](2026-12-08-great-britain-sources.md) as a base.

### Starting points

What "Slice: MOTIS as ground truth for the UK" learned beyond
[2026-12-08-great-britain-sources.md](2026-12-08-great-britain-sources.md):

- **The poller's realtime floor.** `--min-realtime-share` and `--min-realtime-legs` make the poller
  warn when a poll's realtime share falls. With Aubin's feed, the Scotland trial chose 0.9 and 50
  legs. The GB recipes dropped both once no feed remained, so a live feed puts them back.
- **What Aubin's feed showed.** On 17 November 2026, 36,487 of its 36,620 rail trip updates, 99.6%,
  named a trip in Aubin's timetable. No rail vehicle position carried coordinates, so a train's
  position stays interpolated along its leg. Over Scotland, Motis marked every regional leg
  realtime. Long-distance trips that started hours before reaching Scotland stayed unmarked, as did
  two Caledonian Sleeper portions.
- **The server's log.** Motis logs to stdout alone. The local server lost realtime at 19:04 UTC on
  19 November 2026, and the cause stays unknown because that log is lost. A capture with realtime
  keeps the log in a file.
- **The evaluation's pick.** A run picks sessions with `--realtime-at-least`, and Germany's runs
  passed 90. Sessions from the UK capture hold no realtime, so they pass only at 0. Sessions with
  realtime would let a UK run pick as Germany's runs do.
