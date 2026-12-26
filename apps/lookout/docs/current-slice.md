# Current Slice: Blog posts describing `V1 alpha1` aiming towards Fosdem submission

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
- **The LightCone notebook draws Germany's cover from `evaluation-py`.** Confirmed 2026-12-26. A
  new `country_cover` returns the A5 cells that overlap a country's areas in the store's newest
  Overture extract, through the code the split's within-the-country check runs. The figure then
  shows the cells the runs checked against. Building the cover in the notebook with `pya5`'s
  `polygon_to_cells` is the alternative: it calls the same a5 crate, but repeats how the check
  reads the areas.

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
- **The cone in the browser's picture.** Dropped 2026-12-26, to keep the slice's scope to the
  posts. The LightCone post shows the cone through the notebook's maps instead. It returns as a
  slice of its own, if `/live` and `/kiosk` come to need it.
- **How far trains turn within the horizon.** Dropped 2026-12-21. The LightCone post explains the
  sweep's range of 15° to 90° without it, and no dataset stores it: the `evaluation_cone_angles`
  binary measures it, and stores nothing. It returns if the post needs to justify the range.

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

- [-] Add the cone to the browser's `ViewModel` in `crates/platform/web/core/src/view.rs`: the
  heading LightCone last took, and its half-width
  - Dropped to keep the slice's scope to the posts. See Rejected / deferred.
- [-] Draw the cone as a wedge in `crates/server/static/lookout-predictor.js`, on `/live` and
  `/kiosk`
  - Dropped with the cone in the browser's picture.
- [-] Describe the cone in the picture in `docs/web.md`
  - Dropped with the cone in the browser's picture.
- [-] Choose like-for-like examples from `notebooks/evaluation/explore8.py`: passes where LightCone
  drops a CrowFlies false alarm, and passes where it misses one CrowFlies credits
  - Superseded by test cases in `notebooks/evaluation/test_cases.geojson`.
- [x] Build `notebooks/evaluation/light_cone_post.py` with the user in a live session, reading the
  runs of `docs/evaluations/2026-11-16-light-cone.md` from gold: each example mapped under both
  predictors with the cone drawn, and the half-width sweep as precision, recall, and false alarms
  per hour
  - [The LightCone notebook](#the-lightcone-notebook) sets out its steps, following the post's
    outline. It also reads the test-split runs.
- [x] Draw every A5 cell covering Germany above the split map in
  `notebooks/evaluation/light_cone_post.py`
  - [x] List a cover's cells through `A5Cover::cells` in `crates/evaluation/src/a5.rs`
  - [x] Share the country's cover between `SplitCheck::read` and a new `country_cover` in
    `crates/evaluation/src/check.rs`
  - [x] Expose `country_cover` in `evaluation-py`, and describe it in its README
  - [x] Add the section: Germany's cover, with a preview of its cells, and a map of the cells
    over a basemap
- [x] Delete the "Not drawn" cell from `notebooks/evaluation/light_cone_post.py`
- [x] Capture the notebook's figures, and the kiosk replaying one example with the cone, into
  `web/static/images/lookout/`
  - [x] Capture the cone maps at 15°, 45°, and 90°
  - [x] Choose the rest of the figures the post uses, and capture them
  - [-] Capture the kiosk replaying one example with the cone — only after the wedge lands
    - Moot, since the wedge was dropped.
- [x] Draft the post in `web/content/posts/`, and link the slices and docs behind it at its end
  - [x] Finish "What is a `LightCone`?" in `web/content/posts/2026-12-07.md`, whose last sentence
    breaks off
    - The post moved to `web/content/posts/2026-12-26.md`.
  - [x] Write "Fitting a parameter needs a tune/test split", covering the split by A5 cell
  - [x] Write "Performance", LightCone against CrowFlies on the test split, in place of the `...`
    and the "Things to cover" list
  - [x] Write a `description` in the post's front matter
  - [x] Link the slices and docs behind it at the post's end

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

- [x] Build the blog with `zola build` in `web/`, and follow each new post's links
  - Internal links and anchors checked. External links were not followed.
- [x] Open each page of `https://lookout.houseofmoran.io`, and check that Plausible counts the visit
