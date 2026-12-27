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

## Slice: App UI on Web that loads and is usable in seconds on a slow connection

### Target

The intent of `https://lookout.houseofmoran.io` is that it loads you very quickly into the App, on the understanding that people will want to use the App immediately. So the hierarchy of positive needs is roughly:
1. "I want to use this": Homepage loads the App widget immediately, and it can show GPS status and initial set of nearby crossing points immediately (in less than a second) even on a slow ("E" connection).
2. "What is this?": Homepage can have some explanatory text and link to live demo (kiosk)

Hierarchy of negative needs (things we should avoid):
1. "Is this tracking me?": We want to avoid people making the conclusion that the App is there to track their position. Peoples location is very private data and we want to ensure that people realise this is only downloading reference data and not saving their data elsewhere.

### Straw Man

The needs lead to a few implications:
* Homepage becomes something like:
  * Header, but small
  * Embedded widget sitting above the fold and in full view on even small device sizes
  * Further down the fuller explanation sits, with link to blog, and perhaps the embedded kiosk, though this probably deserves to still be on a separate page so that all asset loading for that doesn't block main app needs.
* We need a live test and/or an asset size check that shows the main page can load in less than a second on an "E" connection. This may not be fully possible in first try, so we at least need to start making it so that everything loads in < 10 seconds. Note that we don't need to need to have fully loaded the tracks and water in this time, but we do need to have a live UI showing the GPS status and crossings are loaded.
* It might be good to have a small indicator of liveness e.g. a small dot in top-left of widget that blinks on/off or between white/gray every time there is a view update received from the core.
* The `/record/` link and associated functionality needs to go from front-page and perhaps even disappear to it's own separate website e.g. `lookout-record.houseofmoran.io`. This way people inspecting what is loaded can have high confidence the main App isn't subtly recording them.

## Slice: extend the M5 UI to show notifications + kiosk mode

### Target

It'd be good to bring the M5 UI up to the minimum bar of being able to show notifications visually e.g. pulsing the screen whenever an Alert is received. Some minimal usage of color + direction could suffice e.g.
* a bottom to top pulse goes through the screen whenever a new crossing is alerted, and then maybe the new crossing briefly shows in bold?
* a top to bottom pulse shows when the crossing is passed, and perhaps briefly the crossing shows in gray before it disappears. A failed crossing could perhaps show as red pulse or show in color when it happens.

To be able to see this easily, M5 probably also needs extended to have a kiosk mode that it can be put into by pressing the main button. We should download the same example sessions shown on website, as they should be small enough. 


### Straw Man

The kiosk mode might work something like:
* initial load shows default UI with real data
* pressing the main button once goes to first replay.
  * left alone, it will cycle through all replays and then go back to the real data
* pressing the button again cycles to next replay or back to real data if the replay is the last one

## Slice: the FOSDEM 2027 talk

### Target

A 30-minute talk on Lookout in the Geospatial devroom at FOSDEM, on Sunday 31 January 2027 in
Brussels. The devroom accepted the proposal.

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
  `evaluation_outcome_v2`, and `evaluation_session_v2` among them. `explore2.py`,
  `explore2_spacing.py`, `explore3.py`, `explore4.py`, `explore6.py`, `explore8.py`, and
  `explore9.py` read `train_session_v3`, which "Rationalise Medallion Types" deletes. Each notebook
  needs moving to the replacement datasets before it runs.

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

LightCone raises repeats that CrowFlies does not, when its heading swings around a curve. On
session `dea52525-f675-5faa-b944-f634012c5425` in tune run `882111f4`, it notifies crossing
`1990556979` at 06:12:30. At 06:12:40 the heading swings to 48° off the crossing, so LightCone drops
it, and at 06:12:50 it notifies the crossing again, a repeat scoring 0. Hysteresis, which keeps an
alerted crossing until the train passes it or leaves its radius, is one form of debouncing that
removes such a repeat.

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

## Slice: SedonaDB 0.6.0 and the arrow generation

### Target

The store moves to SedonaDB 0.6.0 once it is released, and skips 0.5.0. On `main` in December
2026, 0.6.0 moves arrow and parquet to 59.3, datafusion to 55.2, and pyo3 to 0.30. Every crate the
store shares a `RecordBatch` with moves with them.

0.6.0 carries [#1430](https://github.com/apache/sedona-db/pull/1430), the fix for the panic in
[2026-10-03-sedona-nested-column-panic.md](2026-10-03-sedona-nested-column-panic.md). Bronze's
Overture `segment` files then read through SedonaDB, and the workaround goes. Arrow 59 also
reaches pyo3-arrow 0.19, the first on pyo3 0.29, which clears the pyo3 advisories.

### Decisions

- **The slice starts once 0.6.0 is released, and the geo crates build on arrow 59.** geoparquet,
  geoarrow-schema, geoarrow-array, pyo3-arrow, and serde_arrow each need a release on arrow 59.
  None of them builds against a new arrow alone, so they share one commit.
- **0.5.0 is skipped.** It fixes no bug the store has, and 0.6.0 would repeat its move to arrow 58.
  Releases have come three to four months apart, and 0.5.0 came out on 2 October 2026.
- **geo moves to the version `sedona-geo` resolves.** `crates/domain` and `crates/predictor` pin
  `geo` themselves. Until they move too, the lock fails. The device build depends on both, so the
  move needs a device build.
- **parquet and arrow lock at a release `just audit` does not flag.**

#### Open questions

- **Whether 0.6.0's `object_store` clears the `quick-xml` advisories.** `quick-xml` 0.38 reaches
  the store only through `object_store` 0.12, and 0.41 fixes the advisories.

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
- **domutils 3.2.2** (six advisories, among them GHSA-42h4-gpjh-8xhf and GHSA-67qx-9g9r-35qr),
  fixed in 4.1. htmlparser2 10.1.0 holds it, through linkedom 0.18.15 in the Deno snapshot tests.
  linkedom 0.18.15 moved css-select to 7.0.0, which cleared the css-what advisories.
- **The unmaintained crates** with no fixed release, such as chrono, bincode, and paste. Each needs
  a replacement, or a reason to keep it written into the audit's configuration.

On the same date, the compatible upgrades stopped rustls at 0.23.46. rustls 0.23.48 deprecates its
*ring* provider, which lacks post-quantum algorithms, and the server, recorder, and motis binaries
install that provider. ureq 3.6 needs the later rustls, so the upgrades also stopped ureq, which
libduckdb-sys pulls in, at 3.3.0. Upgrading either means moving those binaries to the aws-lc-rs
provider.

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

## Slice: GeoParquet 2.0

### Target

Silver writes GeoParquet 2.0. Each geometry column holds Parquet's native `GEOMETRY` type, with its
CRS in the Parquet schema. Every reader in use reads the files, and finds each column's CRS.

### Starting points

- **The format.** GeoParquet 2.0.0, released on 5 November 2026, requires the native types and
  removes the GeoArrow encodings. The Parquet `crs` property holds the CRS, and the `geo` metadata
  restates it. The [release](https://github.com/opengeospatial/geoparquet/releases) does not say
  whether a 1.1 file remains valid.
- **The writer.** arrow-rs 57 writes `GEOMETRY` from a GeoArrow WKB field under its `geospatial`
  feature, which silver does not enable. The GeoParquet encoder's output schema keeps the
  extension's name and drops its metadata. The writer therefore receives no CRS for either column.
- **The readers.** Arrow C++ from 21.0.0, parquet-java from 1.16.0, arrow-rs from 57.0.0, and DuckDB
  from 1.4.0 support the native types
  ([implementation status](https://parquet.apache.org/docs/file-format/implementationstatus/)).
  SedonaDB 0.4.0 writes GeoParquet 2.0, and geopandas 1.2.0 reads and writes it. DuckDB 2.0.1 writes
  the native type when `GEOPARQUET_VERSION` is `V2` or `BOTH`. Overture writes it beside GeoParquet
  1.1 metadata.
- **The gap it addresses.** lonboard reads the Arrow schema, and warns "No CRS exists on data" for
  every silver file. No test shows whether the native type ends the warning.
- **The store's rule.** `medallion.md` lists the native types as unused until every reader in use
  reads them, and this slice revisits that entry.

## Slice: measure distances on a local plane

### Target

Lat/lon distances and bearings come from a local plane, scaled by WGS84's radii at a reference
latitude, in place of Haversine. The device, the predictor, and the evaluation all measure this way.
Sampling and densifying interpolate linearly in lon/lat, as the store's files declare planar edges.

### Starting points

- **Priority.** Low. A spatial index over the carried crossings, such as a tree, shrinks the
  device's work another way. A fix then measures only the crossings near it. The plane's accuracy
  gain holds either way.
- **Accuracy at 52°N, against the WGS84 geodesic.** Haversine errs by 0.32% at every distance, since
  its sphere stands in for the ellipsoid. A local plane on WGS84's radii at the fix errs by 0.004% at
  1 km, and 0.019% at 5 km. Raw degrees err by 62%, and reverse an order: a point 1,200 m north
  measures nearer than one 900 m east.
- **The device's work.** Each fix measures the Haversine distance to all 10,254 carried crossings
  twice, in `f32`. One scan finds the crossings within 5 km to watch, and the other a pass within
  250 m. A fix arrives once a second. Each call computes two sines, two cosines, a square root, and an
  arcsine. The ESP32's floating point unit handles single precision only. The time per fix is
  unmeasured, so the slice measures it first.
- **The edges.** Sampling and densifying interpolate on great circles, while the store's files
  declare planar edges. Interpolating linearly in lon/lat follows the declared edges.
- **The costs.** geo 0.32 has no local-plane measure. The Rust port of
  [cheap-ruler](https://github.com/mapbox/cheap-ruler), `cheap-ruler` 0.4.0, has had no release
  since November 2023. Every distance the predictor reports moves by up to 0.32%. The device's
  nearest-crossing test, 2.3 km from Dresden, allows 1 m, and the distance moves by up to 7.5 m.
  Evaluation runs before and after the change differ for that reason alone.

## Slice: a glossary, and the code renamed to follow it

### Target

A `docs/glossary.md` defines each term whose meaning spans the system. Every doc, and the code in
every layer, uses each term in its glossary sense. The first two terms are alert and notification:

- An **alert** is what the tracker raises when a crossing enters its alerted state. It belongs to
  the predictor, the tracker, and the tracker's state machine.
- A **notification** is what a shell shows the user. An alert does not always produce one: a shell
  can suppress alerts, such as while it replays state.

Other terms recur across the docs, such as crossing, pass, session, sample, and run. Each is a
candidate for the glossary.

### Where the names differ

On 2026-12-25 the docs use alert and notification in these senses. `docs/evaluation.md` defines
both, and the READMEs that describe the evaluation and the tracker say alert. The code does not:

- **The evaluation and gold** call an alert a notification: `Outcome::Notification`,
  `NotificationClass`, `notified_at` and `notified_offset_ms` in the outcome rows, and a summary's
  `notifications`. So do the tests' names, and `notification_id` in the medallion run tests.
  Renaming a gold column takes a new version of its table, written through the row types.
- **The Python binding and the notebooks** expose the same names. `evaluation-py` returns
  `notified_at`, and the evaluation notebooks read `notified_at`, `notified_offset_ms`, and
  `notifications`.
- **The core and the shells** pass notices: `Notice`, `NoticeKind`, and the `Notify` effect. A
  notice covers a crossing alerted, passed, or missed. The web shell draws notices, and the device
  shell draws none.
- **The tracker** already says alert: `StateKind::AlertedPass` and the alerting radius.

The READMEs of `evaluation-py` and `platform-core` name these identifiers, and change with them.

### Open questions

- **Whether a notice is a notification.** A notice also covers passed and missed crossings. The
  glossary decides whether a notification covers them too, or a notice keeps its own name.
