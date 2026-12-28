# Completed Slices: V1 MVP

## bootstrap getting sensor data and saving it in rerun.io format

Aimed to stand up a minimal localhost-only pipeline: a Rust web server serving a page
that reads laptop accelerometer data, streams it over a websocket, and persists it in
rerun.io format. **Abandoned part-way on a learned constraint**, but the transport half
was built and verified.

- Scaffolded a bobby-inspired `crates/` cargo workspace with a new axum `server` crate
  serving static assets on localhost, plus a `/ws` websocket endpoint that receives and
  logs JSON accel samples. Added a vanilla `index.html` + `app.js` front-end doing the
  `DeviceMotionEvent` permission flow, listener, and websocket send.
- Verified the browser→server websocket transport works end to end (socket connects,
  server logs samples). The rerun persistence half and the planned crux/ports-and-adapters
  refactor were not reached.
- **Key constraint discovered:** the dev machine (Apple Silicon M3 MacBook Air) has no
  accelerometer — Apple Silicon dropped the Sudden Motion Sensor, so `DeviceMotionEvent`
  never fires on the laptop. A localhost-only, laptop-only setup can check transport
  and persistence but cannot source real motion data.
- **Implication:** future slices needing real motion must use an external source —
  AirPods (`CMHeadphoneMotionManager`), an IMU game controller (native HID), or an
  iPhone/iPad over HTTPS (needs a cert or tunnel, the LAN work this slice deferred).
  Recorded in `target.md` under Learnings.

## mike is on a train getting data

Built the full pipeline end to end: an iPhone samples GPS + accelerometer over the
train journey, streams them to a fly.io-hosted server, and the data is drained locally
into SQLite and visualised in rerun. The laptop-has-no-accelerometer constraint was
resolved by making the phone the sensor and serving over fly.io's public HTTPS (secure
context for Geolocation / DeviceMotion, `wss://` websocket — no cert/LAN work needed).

- **Frontend**: vanilla page that persists a `crypto.randomUUID()` device id in a cookie,
  samples `devicemotion` + `geolocation.watchPosition` throttled to a fixed interval, and
  sends timestamped JSON samples over the websocket with a best-effort in-memory outbox
  flushed on reconnect (not persisted, drops oldest on overflow).
- **Transport**: server `LPUSH`es samples onto an upstash redis list; pushing goes through
  a `SampleSink` port (`RedisSink` for production) so `/ws` is covered by a Docker-free
  integration test. Redis is optional (log-only when unset) but fails loud when
  configured yet unreachable. Added a `/version` endpoint + build-git-hash startup log
  for debugging.
- **New crates**: `shared` (the `Sample` model), `telemetry` (queue connect/drain, returns
  a lossless `RawSample`), and a `recorder` CLI. Deleted the rerun-as-archive plan.
- **Recorder CLI**: `view-latest` (non-destructive `LRANGE`) and `drain` (destructive
  `BRPOP`) modes writing to SQLite — a lossless `raw(md5,json)` table plus per-sensor
  `accel`/`gps` tables, all `INSERT OR IGNORE`. Per-sensor tables are a rebuildable
  derivation of raw.
- **Visualise**: a Python `uv` project (rerun-sdk 0.34) converting SQLite → rrd, selecting
  by `--since <Nd>` / `--devices`. Blueprint pairs a map view with per-device accel
  time-series. GPS logged as a static `GeoLineStrings` track plus per-fix `GeoPoints` with
  accuracy radii; accel logged as one `send_columns` entity with a derived `|a|` magnitude
  series (the one orientation-invariant signal in gravity-dominated data).
- **Secrets**: bobby's 1Password pattern — checked-in `deploy/*.env` hold only `op://`
  references; local runs wrap in `op run`, fly deploy pushes resolved values via
  `fly secrets set`. No secret values committed.
- Proved on a real journey: 3 devices, 292 accel + 163 GPS samples drained to
  `data/lookout.sqlite`, converted to `.rrd` (`rerun rrd verify` passes), and confirmed
  visible in the rerun viewer.

## improve train-based recording accuracy / reliability

Hardened the capture pipeline so a train journey yields data that both arrives reliably
and means something, targeting iOS/macOS Safari only. Split into a wire-model refactor,
capture-survival work on the frontend, and data-quality additions through to the rerun
views. The pre-journey dry run was deliberately skipped ("risk it on the day").

- **Versioned wire model**: replaced the flat `Sample` with a two-level `Message` enum
  (`Version0` / `Version1`), each wrapping an inner message set. `v` is carried on the
  wire and defaults to 0 when absent, so historical unversioned payloads in `raw` still
  parse. The `shared` crate was reorganised into `message` / `sensor` / `session` modules.
- **Session metadata**: a new `StartSession` message (v1) lets a device announce its
  class (iPhone / iPad / laptop, classified client-side from `navigator`) at record time.
  It is interpreted into a new `device` table keyed on `device_id`; sensor rows seed a
  minimal `unknown` placeholder so every reading has a device row to join to.
- **Capture survival (frontend)**: screen wake lock re-acquired on visibility change
  (surfaced in the UI), an outbox persisted to `localStorage` and re-flushed on startup,
  and server acks so a sample leaves the outbox only once confirmed — a reload or
  mid-flush drop re-sends the un-acked tail instead of losing it.
- **Data quality**: GPS gained Doppler `speed` / `heading` (nulls preserved) and now
  stamps the fix's own timestamp rather than send time; accel is aggregated over the
  window into `rms` / `peak` / `n` (gravity-removed), keeping one raw x/y/z for tilt.
- **Persistence / server**: the queue item became a `RawSample` envelope carrying a
  server-stamped `received_at` beside the verbatim payload (md5 contract intact). The
  archive migrates older schemas on open via `ALTER TABLE ADD COLUMN`, and the recorder
  requeues a sample on archive failure rather than draining past it and losing it.
- **Views**: the rerun track is now coloured by speed (viridis ramp), `rms`/`peak` show
  ride quality superseding the old `|a|` magnitude, and `n` plots as a capture-health
  signal exposing windows where the page was suspended.

## visualise transport geo data for regions

Overlaid the Overture rail network onto the device tracks in rerun, to see where journeys
correspond to transport segments. A new `enrich` CLI derives per-`(device, UTC day)`
bounding boxes from the archive's GPS fixes, fetches the intersecting Overture rail data
live from public S3, and persists it into the same SQLite archive; the Python visualiser
then logs it as a static map backdrop.

- **New `transport` crate** with an `enrich` binary. Fetches Overture `theme=transportation`
  GeoParquet anonymously from S3 via **SedonaDB** (a Rust-native DataFusion/GeoArrow engine,
  a git dep) — chosen over duckdb to grow non-trivial spatial work in-process later.
- **Spatial pruning is essential**: filtering with `ST_Intersects` against a single
  `MULTIPOLYGON` of all bbox envelopes lets SedonaDB prune GeoParquet row groups by their
  bbox covering — ~1 min vs ~13 min for a numeric bbox filter that barely prunes. Geometry is
  read out as WKB via `ST_AsBinary`.
- **Rail only**: keep `subtype = 'rail'` segments and the connectors they reference (ids
  `UNNEST`ed from the segments), excluding `tram`-class rail (and its connectors) via a
  shared `EXCLUDED_CLASSES` predicate that still keeps null-class rows.
- **SQLite geo storage**: geometry as a WKB blob plus flattened bbox columns and an R\*Tree
  virtual table keyed on rowid (for later "within distance of a sample" queries). Idempotent
  `INSERT OR IGNORE` on the Overture GERS id, following the `recorder::store` pattern.
- **Visualise**: the Python converter reads the `transport` table, logs rail segments as
  static `GeoLineStrings` coloured by rail class and connectors as `GeoPoints`, parsing WKB
  with shapely and flipping stored `lon lat` to rerun's `(lat, lon)`. A shared transport map
  pane joins the per-device tiles; an un-enriched archive still visualises.
- **`--near <degrees>` (hack)**: optionally restrict segments to those within a raw planar
  degrees distance of a GPS fix — a rough cut, not true ground distance (which would need
  reprojecting to a metric CRS); caveat noted in the help and code.

## getting a second source of position data from Motis

Added a second, non-GPS reference for train positions by polling a local Motis server
for Germany and folding the results in alongside the GPS traces. The key structural fact:
Motis's `map/trips` gives trip geometry, not vehicle GPS — a train's position at time T is
*interpolated* along the segment spanning T. No German open feed carries VehiclePositions,
so realtime-corrected interpolation is the nationwide ceiling; the server was configured
with a GTFS-RT feed to make that interpolation delay-aware.

- **New `motis` crate** (lib + `motis_poll`, `motis_ingest` binaries), depending on the
  maintained `motis-openapi-progenitor` client and the `polyline` crate. A `client` wraps
  `.trips()` and `/trip`; a `window` module keeps a rolling GPS set and derives a buffered
  bounding box; a `store` appends raw segments to a duplication-allowed `motis.sqlite`.
- **Capture loop** (`motis_poll`): reads recent GPS off redis non-destructively, builds a
  buffered bbox, queries Motis, filters to rail modes, resolves each trip via `/trip` for
  agency + train number, and appends segments. **Ingest** (`motis_ingest`) deduplicates
  on the scheduled leg, decodes polylines to WKB linestrings, and writes a derived
  `train_segment` table into `lookout.sqlite`. **Visualise** interpolates each train along its line by
  realtime-corrected timing into moving, labelled, mode-coloured dots sharing the GPS view.
- **Moved the server dataset from gtfs.de free to DELFI** (a plain public URL swap, static
  then RT feed). This fixed the core data gap: DELFI carries correct `route_type`, so `mode`
  alone now separates ICE/IC from S-Bahn, retiring the agency-based classification hack; and
  train numbers arrive via `/trip`'s `trip_short_name`. RT ingest went to ~99.97% success.
- **`BBox` promoted to `shared`**; geo types reuse external crates (`geo` `BoundingRect`/
  `Scale`, `wkt`, `wkb`) rather than hand-rolled arithmetic.
- **Parked (not done): pfaedle rail track geometry.** DELFI's `shapes.txt` covers only
  bus/coach, so rail interpolation still cuts corners. The pfaedle tooling was built and
  produces correct curved rail, but importing its `shapes.txt` breaks GTFS-RT realtime, so
  this is parked. Full write-up and resume steps are in `docs/next-slices.md`.

## minimal version of water crossings

Built a dataset of where visible water bodies cross rail lines in Germany, entirely in marimo
notebooks (no new crates) under `apps/lookout/notebooks/water_crossings/`, using DuckDB's
`spatial` extension to read Overture GeoParquet directly, intersect rail against water in SQL,
and visualise with lonboard. Each notebook is a self-contained version building on the last;
outputs export to GeoParquet and to uncompressed native GeoArrow for kepler.gl.

- Progressed from a four-state extract to all of Germany; added deduplication to collapse the
  many redundant crossings down to roughly one per physical track × water body; and added a filter
  to drop crossings the train cannot see (tunnels, non-running track).
- Built a small bbox test-case harness with a per-case viewer (linking to the OvertureMaps
  explorer) to check counts against hand-checked truth — which caught a wrong assumption.
- **The durable learnings — where the real difficulty lay (deduplication is water-side + spatial,
  not rail-side; a 2D intersection is not "visible water"; Overture's representation quirks) — are
  captured in `docs/target.md` under Learnings.**

## Spikes on Device Support

Showed that the pieces a live predictor would depend on can each run on an M5StickC PLUS2 with
an AT6668 GPS unit — enough to say it looks feasible, not that it works. Five standalone spikes
in `apps/lookout/spikes/m5/` build on each other: toolchain and flash, screen, Crux on device,
GPS in, BLE out. The end state shows time and lat/lon on the panel and publishes position over
BLE; no prediction logic exists yet. New crates on device: `esp-idf-svc`, `mipidsi` +
`embedded-graphics`, `nmea`, `esp32-nimble`, and `crux_core`.

- **Core and shell must be separate crates.** `esp-idf-sys`'s build script aborts on a host
  target, so anything depending on it can never be tested off-device — and host-testability was
  the whole reason for Crux. Each spike from 2 onward is an esp-free `core/` plus an esp-idf
  `shell/`, with the shell importing the core directly (no typegen or bridge; those are for
  non-Rust shells).
- **The shell only carries out effects.** The core owns what the screen says and, in spike 4,
  the BLE payload and the decision of when publishing is worthwhile — all asserted in host
  tests. This is the division the predictor wants: predictions as effects.
- **NMEA parsing lives in the core**, against sentences captured off the real receiver, because
  a GPS needs sky view and a slow cold start so deskbound iteration is the norm. Fixtures
  written from NMEA 0183 documentation were wrong — the unit speaks 4.1. Raw captures are
  gitignored: a fix records where and when someone was.
- **`crux_core` is pinned to `=0.16.2` on device.** On 0.19, Crux plus BLE rebooted the board
  every few minutes from inside crux's per-effect machinery. The pin fixes it; the cause was
  never identified, only avoided.
- **Hardware facts worth not re-deriving** — the power-hold pin, panel offset, and bus ceiling,
  which Grove pin is RX, UART buffer sizing, and that stack overflow on this board always
  presents as a fault in unrelated code — are in `docs/device.md`.
- **GNSS noise is worse than the predictor's straw man assumes**: held still with poor
  satellite geometry, the receiver reported metres-per-second of phantom motion and a false
  multi-knot speed. Carried into the new "Deploy predictor on M5 device" slice, along with the
  crux pin as a constraint on the shared core.

## Spike on device support for distance lookup

Showed that an M5StickC PLUS2 can hold the German water crossings and find the nearest ones to
a live GPS fix, fast enough to keep up with the receiver. A new `crossings` crate derives a
flat point buffer from the crossings GeoParquet; three spikes under `spikes/m5/` load it, scan
it, and render the result. New dependencies: `parquet` and `rand`/`rand_chacha` on the host,
`geo`, `bytemuck`, and `battery-estimator` on device.

- **A brute-force nearest-neighbour scan is enough, with about 20× headroom on time.** No
  index at all: every fix walks the whole set, taking a great-circle distance to each of the
  5,749 crossings, and one pass yields both the nearest few for the screen and everything
  within a radius for the predictor. The budget is the gap between fixes — one a second, and a
  scan must finish before the next arrives. This takes **~4.7 ms of that second**, so a k-d
  tree or anything more advanced is not needed.
- **The device and the notebook agree** about which crossings are nearest Dresden and how far,
  to 0.27 m over 2.3 km, and both count the same number within 5 km — the stricter check, since
  a membership question flips where a distance merely wobbles. `f32` coordinates are enough.
- **A crossing is named by what it is** — a hash of track, water, and position along the track —
  so an id survives a rebuild and a device prediction can be matched to a laptop ground truth.
  Track and water alone are not unique: a meandering river meets one segment a dozen times.
- **The buffer is parallel columns of coordinates and ids** behind a small header, cast in
  place from flash rather than parsed, so a scan copies nothing. Implemented twice — packer and
  device — kept honest by a packed file committed as a fixture.
- **Crux puts the hardware in the shell and the meaning in the core**, for the GPS and the
  battery alike. The shell only moves bytes — NMEA off a UART, millivolts off an ADC — handing
  each to the core as an event; parsing a fix, scanning, and reading a voltage as a charge
  level all happen in the core, which tests on the laptop. So a full discharge and a route's
  worth of sentences are unit tests rather than trips to the hardware. Measure timings on
  release, though: the dev profile is 1.7× slower.
- **Deferred**: showing whether a crossing is closing or receding — it needs judging on a live
  train, and there is no travel for a few weeks.

## Sessionisation and Water crossings per session + Refactor to Medallion

Started as "minimal predictor and evaluation framework", narrowed once the crow-flies predictor
reached the M5 device under its own spike: the store refactor and the ground truth proved
substantial in themselves, so the predictor and its evaluation moved to their own slices. What
landed is a medallion-layered store, GPS traces sessionised into silver, and water crossings
per session as ground truth. New crates: `medallion`, `medallion-py` (the `lookout_medallion`
Python module), and `session_crossings`; SQLite and `rusqlite` are gone, as are `enrich` and the
one-shot backfills.

- **Every layer moved to parquet under `data/medallion` in the repo**, so bronze is versioned
  with the code that wrote it. Bronze is append-shaped and immutable, silver is GeoParquet 1.1
  with WKB and a pre-projected metric column. A round-trip test holds silver readable by
  DuckDB, SedonaDB, and georust with no engine-specific handling.
- **The layer is part of a dataset's type**, so replacing or sweeping a bronze partition is a
  missing method rather than a runtime error. `medallion` is the only door into the silver
  format for Rust and Python alike, which is what makes the store's rules enforceable.
- **Silver keeps every sample and flags the doubtful ones** — reported accuracy and implied
  speed — rather than filtering, so each consumer draws its own line instead of inheriting one
  baked into the store.
- **A session's country is derived from where it starts**, not passed in per run, since the
  projected CRS follows from it. Sessions and legs partition by country above their date.
- **A reported session start absorbs the fix that precedes it**, after the first run showed
  devices fixing position seconds before announcing; that artefact was a third of the sessions.
- **The crossings pipeline stays a notebook and only its write is Rust**, so silver has one
  writer implementation. A crossing is named by water, track, and position along it — the first
  two are not unique, since a meandering river meets one segment repeatedly.
- **The ground truth is thin but real**: 165 recorded passes, each one crossing passed in one
  session at the instant of the nearest sample, spread across 16 of the 31 sessions. Enough for
  a first precision and recall number, not enough to read much into small differences. The
  250 m match radius is where nearest-sample distances stop decaying and go flat, so more
  ground truth needs more recording rather than a wider radius.

## Bring data up-to-date + clarify documentation

A clean-up slice. Refreshed every layer of the store from current sources, then made the
documentation state what is true now rather than how it came to be. No new crates.

- **Two additions to the store's CLIs.** `just summarise` reports what each bronze, silver,
  and gold dataset holds, with `--partitions` for the breakdown. `extract` split into
  `backfill`, which re-fetches an existing extract's release, country, and window, and `new`,
  with the Justfile defaulting to backfilling the latest.
- **The store was rebuilt end to end**: device data drained from redis, Overture extracts
  re-taken against the 2026-07-22.0 release, and silver and gold re-derived over both.
- **Both prose skills are now always-on rules** in the repo `CLAUDE.md` —
  `writing-clearly-and-concisely` for the general principles, `technical-writing` for what
  technical text adds — with three recorded departures: British spelling, `data` as a mass
  noun, and permission-sense `may`, which the house style uses to state what the rules allow.
- **Claude-specific notes became durable docs.** `device.md`, `motis.md`, and
  `architecture.md` now sit beside `medallion.md`, absorbing three `.claude/memory` notes, the
  spike READMEs, and the GNSS gotchas from `next-slices.md`. `docs/` no longer refers to the
  spikes, so they can go.
- **`medallion.md` separates its rules from the alternatives.** The reference material states
  only what the store does. A table format, parquet's native geometry types, and silver
  history retention moved to an "Options considered or deferred" section, each with what
  would justify revisiting it.
- **Reference docs dropped their own history.** Retellings of past wrong diagnoses came out,
  and `.claude/memory/docs-style.md` gained the rule behind that: state what holds now, and
  leave the discovery story to the slice record.
- **Checking the docs against the code caught two errors**: the crossings README claimed the
  packed point set lives in RAM when it is `static` in rodata, and the UK slice still planned
  country partitioning that the medallion refactor had already landed.

## Crow-flies predictor on the M5 device and in rerun

Turned the M5 spikes into production code and gave the predictor a replay view. New crates:
`predictor` (the normalised sample, an NMEA parser, and the crow-flies state machine),
`platform-core` (the Crux core and its panel view model), `platform/m5plus` (the device shell,
in its own workspace), and `platform/rerun-py` (a pyo3 extension and the python runner).
`visualise/` and `spikes/m5/` are gone.

- **The core consumes a normalised sample, not GNSS strings** — timestamp, position, and
  optional speed, heading, and quality — so the device parses NMEA while the runner reads
  silver columns straight through. A position is a `geo_types::Point`: georust already has the
  type, and the spikes' own coordinate newtypes bought nothing.
- **Everything that measures is generic over its float.** The ESP32 emulates `f64` in software,
  which a per-fix scan of thousands of crossings cannot afford. Off the device `f64` costs
  nothing and is what the store holds. `f32` resolves latitude to 0.42 m, so a speed derived from
  two fixes carries that error in each — near 1% for a train covering 30 m a second.
- **The state machine knows nothing of crux.** It takes a sample or a clock advance, and
  answers the distance to each crossing ahead and the instant we reach it. It refuses an event
  dated before the clock rather than absorbing it. Unknown speed falls back to the step from
  the previous fix; zero speed gives a distance and no time.
- **Crux stays pinned to `=0.16.2`.** 0.20 double-faults on the first event with no radio on the
  board at all, which refutes the earlier belief that BLE was the precondition. Only hardware
  could settle it.
- **The device shell starts fresh from the esp-idf template**, built from the board facts in
  `device.md` rather than the spikes' accreted shape, and confirmed on a live fix. The M5 helper
  crates pin ESP-IDF below what this board runs, so we declined them. ESP-IDF now installs
  globally, one copy per machine instead of 4.3 GB per worktree.
- **Crux has no python shell, so we wrote the binding**: pyo3 over the state machine directly,
  leaving the core on the device. The runner reads sessions through `medallion-py`'s new
  `query_silver` rather than opening DuckDB itself, and `medallion` gained bound parameters and
  now derives a query's datasets from its parsed table references.
- **The runner replays a named session through the same state machine**, drawing the samples and
  the predictions on four streams. Their names are constants, so the blueprint, the tests, and
  the drawing all name the same thing.

## Embed Predictor on website

Put the crow-flies predictor in the browser and left the site with four pages: `/` as a
summary, `/record` as the recording page moved off the homepage, `/live` predicting from
browser geolocation, and `/kiosk` replaying recorded sessions. New crates: `web-core` and
`web-bridge` under `crates/platform/web`, `m5-core` and `m5plus` under `crates/platform/m5`,
`domain` and `medallion-model` — the two halves of the old `model` — and `doclinks`.

- **One core, a projection per platform.** `platform-core` holds the prediction state and a
  `Shell` trait; the device projects padded panel strings, the browser projects positions.
- **A platform either carries its crossings or asks for them.** The device is built with the
  set in its flash and never asks; the browser starts with none, so the core raises
  `GetCrossings` beside `Render` and the page answers it with a fetched JSON asset.
- **The bridge is crux's, over JSON.** Bincode would have needed a Node toolchain for
  typegen, so `BridgeWithSerializer` with `serde_json` buys the same bridge; `web-bridge`'s
  tests assert the exact JSON of an event, a request, and a view, since nothing else checks
  the boundary.
- **A custom element owns the wasm and the canvas**; the page owns the source and the clock.
  `d3-geo` gives the bearing, and `d3-scale`'s symlog how far out, both vendored rather than
  fetched from a CDN. The clock takes the later of a fix and a tick, so `/live` ticks and
  `/kiosk`, replaying fixes recorded months ago, does not.
- **The kiosk replays sessions chosen in gold** by how many crossings they passed, each in a
  minute whatever it took to record, driven by the paint clock rather than a timer.
- **Splitting the core by platform exposed the medallion store's rules inside domain types.**
  Most of `medallion-model` moved to `domain` — crossing, sample, ids, pass, bbox, device
  type — each entity described once, with the store row as a projection of it.
- **A no-comments-by-default rule now covers Rust, Python, JavaScript, and Justfiles**, and the
  sweep applied it to every crate. What the comments said became READMEs and `docs/`, and
  `doclinks` now checks every link between them with the tests.

## extend to UK

Added the UK as a second country throughout the store, from an Overture extract to the point
set carried on the device. No new crates; `proj4rs` moved to 0.2, which resolves CRS
definitions that name their datum.

- **The UK is `GB`, projected through EPSG:25830.** ETRS89 / UTM zone 30N needs no datum
  transformation, so every engine writing the projected column reaches the same numbers.
  British National Grid is the more accurate projection over GB, and was rejected anyway. Its
  OSGB36 datum leaves PROJ and proj4rs free to pick different transformations, and where the
  definition names no datum a point lands up to 125 m out.
- **A country is added on its own, and adding one leaves the others standing.** What places a
  point is now the union of each country's newest extract, rather than the store's newest
  extract alone. Filling in bronze takes every extract the manifest records, skipping the ones
  whose rows are already there.
- **A country is named to Overture by its GERS id, not by its code.** A new `GersId` newtype in
  `medallion-model` maps each country to its division. Three reads key on it: placing a point,
  taking a bbox, and clipping the crossings region. The bbox keeps the territorial waters,
  which carries GB west to Rockall at -14.02.
- **A geometry column carries one CRS, so a two-country dataset is not read in one scan.**
  Partitioning by country gives the projected column a zone per partition, and SedonaDB
  refuses a scan spanning them: coordinates on two grids are not comparable. Reads are now
  scoped to a country, and a dataset with no projected column takes a union read instead. The
  countries come from the partitions the store holds rather than from the variants a build
  knows.
- **The crossings derivation covers both countries in one run and one write**, as a new
  notebook version. A silver write replaces the dataset and sweeps the countries it does not
  cover, so both have to go in together. GB yields 4,508 crossings, and DE still yields 5,760.
- **The kiosk keeps the best sessions per country**, which is what keeps the single qualifying
  British session beside the three German ones.
- **The device invariant holds.** 10,268 points pack into 123,228 bytes, and a scan costs
  8,949 µs — 0.89% of the second between fixes — so no more compact representation is needed.
- **Python reads bronze through the store.** Every bronze dataset registers as a nameable
  table, `overture_extract` by theme and type across every extract, which took duckdb out of
  the inspection notebook.

## Slice: upgrades

Moved the pinned versions that had fallen behind, one commit per move, and added a report that
finds them. No new crates.

### The report

- **`just outdated` reports each pinned version that has a newer release.** It covers the crates
  of both cargo workspaces, each uv project, the SedonaDB tag, and the ESP toolchain, in about
  20 seconds. A rule scoped to lookout runs it whenever a slice is chosen.

### SedonaDB

- **SedonaDB moved to 0.4.1, and the scan panic it was meant to fix remains.** The panic comes
  from nested columns, not from the projection bug it had been credited to. The native geometry
  statistics skip struct and list columns, and the lookup counts by arrow field position.
  0.5.0-rc0 has the same code.
- **A dated doc holds the cause and the smallest reproduction**, and the store crate's README
  describes the workaround, which stays.
- **The panic goes unreported.** Chasing it upstream is beyond this work's capacity, and an
  unchased report adds noise for the maintainers. The next SedonaDB upgrade re-examines it.
- **The move past 0.4.1 is deferred to its own slice**, aimed at the latest stable release when
  picked up. A trial build on 0.5.0-rc0 needed no source change. It did need newer serde_arrow,
  and newer geo in the two crates the device shares.

### The ESP toolchain

- **The ESP toolchain is pinned by name, at 1.98.1.0, the newest release that builds
  unchanged.** 1.99.0.0 does not compile `std` for ESP-IDF, and the slice dropped it without
  investigation. The device soaked 33 minutes without a reboot.
- **espup moved to 0.18.0**, built without its lockfile to avoid a yanked dependency.

### The writing skills

- **One session's missing writing skill stays unexplained.** The plugin is installed and
  enabled, and the slice records what to capture on a recurrence.
- **The prose gate checks only that the writing skills were invoked**, which let unchecked prose
  through. A slice that applies the rules at each edit is queued.

## Slice: milestones above slices

Grouped the upcoming slices under milestones, each with a Target stating what its slices achieve
together. No new crates.

- **A milestone is a level-one heading with its own Target, above its slices.** Slices keep their
  heading levels, so moving one into, out of, or between milestones moves its block and changes
  nothing inside it. Slices with no milestone sit under an Unassigned heading, last in the doc.
- **Only the list of upcoming slices names milestones.** The current slice and the archive carry
  no milestone, so a slice returned to the list is placed by hand.
- **Choosing a slice lists the slices by milestone, and leaves an emptied milestone in place.**
  Completing a slice asks about each milestone with no slices left, and archives a finished one
  here with its Target.
- **Two milestones exist.** V1 MVP is a crow-flies predictor measured against motis data,
  notifying on the web and the device, for the UK and Germany. V2 adds the phone apps, a second
  device, and a predictor that uses reachability. Five slices stay unassigned.
- **No slice covers V1's visual notifications yet.**

## Slice: up to date on the latest Overture release

Moved the DE and GB extracts together from 2026-07-22.0 to 2026-09-23.1, the newest release the
bucket served, and re-derived silver, gold, the device set and the kiosk sessions from them.
Mirroring Overture became a tool of its own, `tools/overture-mirror`, a separate cargo project
beside `tools/motis-server`.

### The mirror

- **The mirror takes a whole release, not the themes an extract reads.** It serves work outside
  this repo, and a whole release is 577 GiB against 122 GiB for the three themes.
- **The mirror's path is stated once**, and imported by the tool's recipes and by lookout's.
- **A later `.N` of the same date supersedes a release.** The tool marks a superseded release
  and refuses to mirror it.
- **A resumed sync copies only the files a signature check finds missing or differing.** A
  signature is a file's size with its first and last kibibyte. A separate verify reports the
  same check with no copy.
- **A source is the bucket or another mirror**, so one mirror backs up and verifies another.
- **Progress counts bytes, not files**, with the rate and time left taken over the last minute.

### The release

- **No release is pinned any more.** A new extract takes the latest release its source holds,
  unless a release is named.
- **The extract reads the mirror when it is mounted, and the public bucket otherwise.**
- **The nested columns kept their shape**, so the bump needed no schema work.

### What moved

- **Every geographic test case found its baseline count at the new release.** The geographic
  tests now print each case's expected count, found count and country, and replace a slower
  notebook check that did the same.
- **8,804 of the 10,268 crossings, 86%, kept their id across the release.**
- **The firmware stayed at about 851 KB**, carrying a set that fell from 10,268 crossings to
  10,254.

### Python extensions

- **Each python extension rebuilds only when a crate it wraps changes**, by uv's cache keys, in
  place of a forced reinstall on every run.

## Slice: Motis as ground truth

Brought the local Motis server up to Transitous's standard, and captured six days of every German
train from it, as the ground truth the evaluation framework scores against. The crate
`session-crossings-py` is new.

### Caveat: realtime stops partway through the capture

**Most of the capture has no realtime, and this came to light only as the slice closed.** Realtime
fell from above 90% to 0% during 20 October 2026, between 04:00 and 05:00 UTC, and never recovered.
Polling carried on normally, so nothing reported the fall. About 73% of silver's legs date from 20
October onwards, and their arrival times are almost all the timetable's. Shapes and scheduled times
are unaffected.

Share of captured rows marked realtime, by the day they were polled:

| Day | All rail | Regional | Long-distance | High-speed |
| --- | --- | --- | --- | --- |
| 18 October | 85.0% | 92.3% | 5.3% | 10.0% |
| 19 October | 90.4% | 96.2% | 9.3% | 15.9% |
| 20 October | 6.3% | 6.7% | 1.4% | 0.2% |
| 21 October | 0.0% | 0.0% | 0.2% | 0.0% |
| 22 October | 0.0% | 0.0% | 1.3% | 0.0% |
| 23 October | 0.0% | 0.0% | 1.2% | 0.0% |
| 24 October | 0.1% | 0.0% | 1.3% | 0.0% |
| 25 October, 6 polls | 0.0% | 0.0% | 0.0% | 0.0% |

The cause is unknown. One server log entry on 25 October shows 19.2% of 109,572 realtime entries
resolving, against 99.98% on 17 October. High-speed realtime stays low even before the fall.

### The local server

- **Rail follows the track.** The import computes shapes with `route_shapes`, and loads Transitous's
  train-name script. pfaedle's shapes are rejected, since importing a feed carrying them broke
  realtime.
- **A side-by-side pass checked it against Transitous.** Every joined leg lies within 12.6 m of
  Transitous's shape, and regional arrivals agree. SIRI ET forecasts are deferred.

### The capture

- **A source names each capture**: its server, feed, Motis version, area, and an optional label.
- **An area keeps a leg lying wholly within its country**, since the server draws a leg straight
  beyond its OSM extract.
- **Polls land in landing, and a drain moves them into bronze.** Each polyline is stored once, which
  makes a day about 54 times smaller on disk.
- **An invalid polyline costs only its own row**, and is logged and counted.

### Silver

- **Train segments and train sessions derive from the whole capture**, across every source, with one
  `train_segment` version.
- **A session's pass is now one per visit**, at the visit's nearest sample, so a session reversing
  over a crossing passes it twice.
- **The UUID namespaces behind session and source ids are derived from their names**, with UUID v5,
  so each shows what it is, rather than being a bare number.

### Rows

- **Deriving silver holds each leg and shape once, and projects each geometry once.**
- **Rows name geography and geometry.** A `GeographyRow` holds lat/lon, and a `GeometryRow` holds a
  projection only `Projector` builds. The stored columns keep their names, which a later slice
  addresses.

## Slice: Gate /record to avoid accidental misuse

Gated `/record/` and its websocket behind passkeys, so only a device the admin allows can record.
Anyone can register, but a registration grants nothing until the admin allows it.

### The gate

- **Passkeys run on webauthn-rs, on the existing axum server, with a vendored OpenSSL.** cot.rs was
  not chosen for this: its auth has no passkeys, and adopting it rewrites the server.
- **The gate covers `/record/` and `/ws`, and checks the passkey on every request.** Revoking a
  passkey ends its sessions at their next request, and an open socket closes within a minute.
- **Sign-in is discoverable, and every passkey belongs to one account, `recording`.** No credential
  ID leaves the server before sign-in, and registering again replaces a device's passkey.
- **Only a sign-in creates a session.** A ceremony waits under its own ID for 10 minutes and
  finishes once. Sessions use tower-sessions over the existing redis client, and last 30 days from
  their last use.

### Registration and the admin

- **A registration waits under an 8-character short code for an hour, and the admin allows it with
  a CLI.** Invites before registration lost.
- **The server takes `--store redis` or `--store in-memory`, and refuses to start without one.** The
  gate stays on in memory, where a passkey for `localhost` is allowed at once.

### What the manual test found

- **Browsers reused answers without `Cache-Control`.** Every answer now sets one, `no-store` by
  default. The iPhone kept a stale `app.js` until its site data was cleared.
- **`/record/` shows a revoked or signed-out recording as signed out**, with the count of samples
  it keeps.
- **iOS Safari passes the server's JSON options straight through**, and a 1Password passkey made on
  the laptop signs in from the iPhone.

### Hardening

- **cargo-mutants runs over the branch's diff, with Docker and without.** Each survivor gained a
  test, and two unbounded ID loops are now bounded with `backon`.
- **Two security reviews found nothing at HIGH or MEDIUM.** The first found path variants such as
  `//record/` served the page past the gate, which no longer happens.
- **A caller no longer sees webauthn-rs's reason for refusing a credential**, and only the log
  carries it.
- **`test-passkeys` is a new crate**, holding the test authenticator, and Rust moved to 1.99.1.
- **`access.md` is a new doc**, on who can record and the risks the gate accepts.

## Slice: Spike on Maps using Kiosk display as an example

On a screen at least 768 CSS px wide, `/kiosk/` now shows a map behind the predictor, with the
replayed journey's route, a moving dot, and the rail and water the crossings name. One PMTiles
file in gold holds both the replay and the base map, and a narrower screen lays out as before.

### The artefact

- **`map` is a new crate, whose `pack_map` writes the sessions worth replaying and the base map
  into one file.** `tippecanoe` tiles it, and `mlt convert` encodes it as MapLibre Tile, chosen
  over Mapbox Vector Tile to stay on community-governed formats.
- **The kiosk reads its journeys from the tiles, not from `sessions.json`.** Each session is a
  route line carrying its bounds, and its samples are points with their values as attributes, at
  one zoom level below the base map. The sessions artefact, `pack_sessions`, and their recipes
  went.
- **The file packs to zoom level 12 and is committed, at 13.9 MB.** A client fetches single tiles
  through range requests, which the server supported without change, so the size costs only git.

### The base map

- **The base map is the Overture rail and water that `water_crossing_v2` names, read live from the
  extract each crossing came from.** `medallion.md` now lets gold read an upstream reference
  extract by the ids silver names, and nothing else in bronze.
- **Features stay whole, unclipped by any corridor or country boundary.** Two notebooks under
  `notebooks/maps` measured the features and the tiles, and clipping to land saved little outside
  GB's ocean polygons.

### The page

- **MapLibre GL JS, `pmtiles`, and `@maplibre/mlt` are vendored by `just vendor`, with their
  versions in the file names.** The page loads MapLibre only when the map opens, and reads tiles
  for the replay through the MLT decoder.
- **The map can be zoomed and panned, and each journey fits it again.** Rail draws dashed, and
  water draws as blue areas and lines.

## Slice: Show map context within App itself

The browser's predictor now draws the rail near the fix and a trail of where it has been, under
its predicted crossings, on `/live` and `/kiosk`. The core asks for the rail and keeps the trail,
and the shell only answers with what the map holds. The device's panel stays as it was.

### The core

- **A shell says whether it draws lines, and only one that does is asked for them or keeps a
  trail.** The device says no, so its core asks for nothing.
- **The core asks for the rail in a box around the fix, and again before the fix reaches its
  edge.** The box reaches three radii out.
- **Each answer matches its request by id.** A request's id is a UUIDv5 under a UUIDv4 drawn at
  each reset, so a late answer from one journey cannot match the next.
- **The trail is the fixes of the last two minutes.** A window of time covers the same stretch of
  track at any fix rate, where a count of fixes would not.

### Across the bridge

- **Lines cross as WKB in base64, both ways, so neither side sees a tile.** GeoJSON and WKT spell
  coordinates out as text and are too verbose. georust's `wkb` reads and writes it in the core,
  and loaders.gl's WKB reader and writer is vendored for the page.
- **The view hands the display lines named `rail` and `trace`, and the element picks their
  style.**

### The page

- **The element answers from the map's `rail` layer at its most detailed zoom level**, through a
  tile reader it now shares with the kiosk. That layer holds only the rail a water crossing names,
  so track away from water stays undrawn.
- **Each vertex is placed as a crossing is, and lines are cut at the outer ring.** Rail draws
  dashed, and the trail draws pale over it.

## Slice: Evaluation framework with associated Crow Flies predictor improvement (LightCone)

The predictor now gives each crossing a state, and an evaluation measures it against train
sessions derived from the Motis capture. The apps moved from CrowFlies to LightCone on the strength
of that evaluation. New crates: `evaluation`, `evaluation-py`, `countries`, `py-common`, and
`code_version`.

### States

- **Each crossing is out of reach, a candidate, alerted on, or passed**, as types that make an
  illegal transition unrepresentable. A tracker turns predictions and passes into states, and an
  online detector reports passes within 250 m.
- **The apps show the states.** The browser rings an alerted crossing dashed and a passed one
  solid, and the M5 panel marks them `!` and `*`.

### The evaluation

- **A run picks sessions, replays them, scores each notification, and summarises the scores.**
  Train sessions with their passes are the ground truth, kept only where most positions are
  realtime.
- **A notification earns credit by its lead to its next pass**, with a ramp past the horizon.
  Repeats, false alarms, and misses score 0. Precision, recall, false alarms per hour, and F0.5
  carry intervals from a bootstrap over sessions.
- **Tuning and testing split by A5 cell**, so trains on one track fall in one set. Sessions replay
  whole, and each unit is scored in its crossing's cell. A run checks the split against the store.
- **A run is reproducible and written once.** Its id hashes its settings, code, and input
  fingerprints, and a build from uncommitted code is refused.

### The predictor

- **LightCone keeps CrowFlies' alerts that lie within a cone around the heading**, with the heading
  from the train's last real move. Swept on the tune split and run once on the test split, it
  scored F0.5 0.711 against CrowFlies' 0.415, and the apps run it at 1 km and 45°.

### Storage

- **A run is stored as episodes and compact outcomes, with sessions in route order**, in about a
  quarter of the bytes of one row per transition. Bronze and gold write at zstd level 19.

### Docs

- **`docs/evaluation.md` describes the evaluation**, `medallion.md` how a committed dataset is laid
  out, and a notebooks README holds advice on drawing A5 cells. The exploration notebooks stay, as
  a starting point for the Demonstrable Behaviour slice.

## Slice: refuse `expect` and `unwrap` outside tests

Clippy now refuses `unwrap` and `expect` outside tests across both cargo workspaces, the device's
included. Each call that remains cannot fail, and states why under an `#[expect]` that warns once
it suppresses nothing. New crates: `test-countries` and `test-predictor`.

### Where a panic is the report

- **Tests, test-only crates, and build scripts allow both lints at their root**, since each reports
  failure by panicking. Fixtures that only one crate's tests use moved into its test module, and
  fixtures shared across crates moved into crates of their own.
- **A binary returns an error through `?`** wherever its `main` can, rather than panicking.

### Library code

- **A fallible call became an error the caller handles**, and the rest became calls that cannot
  fail.
- **Ids minted as UUIDs hold a UUID**, so a conversion from one cannot fail. Device, polyline, Motis
  source, and run ids changed this way, and the Python store binding now refuses a run id that is
  not a UUID.
- **A narrower check can keep a dataset's version.** `medallion.md` gained the rule: a change to a
  checked type alone keeps the version where the new check accepts every value the old one did, or
  where it narrows by design and a query of each store finds no value it refuses. Every stored id
  passed, so each dataset kept its version.
- **A constructor keeps what its check computed**, such as a span its age, so later methods have
  nothing to unwrap.
- **The build checks constants.** Types with constants gained a `const fn` check, and each constant
  is built at compile time, so a wrong one stops the build with its reason. Two related radii
  became one type, and the device's carried crossings are checked in full at build time.

### Allowances

- **Every allowance is an `#[expect]` with a reason**, enforced by lint, so a stale one warns.
  Generated code keeps an `#[allow]`, since its output decides what it suppresses.
- **The Rust rules now describe all of this**, and absorbed the investigation behind it.

### Toolchain

- **Rust and the ESP toolchain both moved to 1.100**, after the device built and soaked without a
  reboot. The crates the device shares declare that version, so Clippy flags a newer library item.
- **The resolver skips a release under seven days old**, except when patching an advisory.

## Slice: the security upgrades that need no SedonaDB move

Upgrades that clear security advisories without moving SedonaDB. `just audit` now reports only the
pyo3 and quick-xml advisories, which wait for SedonaDB's next arrow release.

- **DuckDB moved to 2.0.1**: the Rust crate, the library it links, and the Python package. This
  cleared the zip and rkyv advisories.
- **rstar moved to 0.14 and nmea to 0.8**, on the host and the device.
- **curve25519-dalek moved to 5.1.0** for a new advisory.
- **Older heapless releases stay in the lock** until geo and SedonaDB move.
- **Each Python project pins Python 3.13**, which pyarrow has wheels for.
- **The bootstrap test builds its own store**, so it passes without the real one.
- **The device was not flashed**, so nmea 0.8 is checked only by the parser's tests.

## Slice: MOTIS as ground truth for the UK

A local Motis server for Great Britain, and a week of the country's trains predicted from its
timetable. The capture holds no realtime: Aubin withdrew its free feeds midway through the slice,
and no public feed replaces them.

### The server

- **Each country's server sits in its own directory under `tools/motis-server`**, as a just module,
  on ports 10000 and 10001. Motis moved to v2.11.4 first.
- **The UK server imports gb-transit's nightly National Rail timetable**, after Aubin's feeds
  started refusing requests. A script of our own sets Transitous's route types and drops every
  route that is not rail. Both servers keep tiles and geocoding, so a capture can be checked by
  hand on the web map.
- **A side-by-side with Transitous checked the import.** On one timetable, every leg joined and
  no shape lay more than 8.3 m from Transitous's.

### Polled and predicted captures

- **A capture is polled or predicted.** A prediction asks the timetable about back-to-back windows
  from a given start, so a day takes minutes rather than a day. `motis_predict_area` sits beside
  the renamed `motis_poll_area`, and both share their sampling arguments.
- **A source records its method in a column of its own.** A source id became versioned: stored
  ids keep their bare form, and a new source takes a `v2:` id hashed from its fields as named JSON.
  Registration reuses a stored source whose fields match.
- **A captured leg records the instant it asked about** beside when its request ran, and a train
  session carries its source's method. Bronze migrated to the new versions through one-off
  binaries, which then went.
- **The poller warns when realtime falls below a floor**, though the UK recipes pass none. It also
  no longer runs a poll due at its deadline.

### The capture

- **The week of 14–20 December holds 123,101 predicted sessions.** On the routes the capture keeps,
  it missed 44 of the timetable's trips. Thameslink, the suburban lines, and replacement buses fall
  outside the capture by design.

### Left for later

- **Realtime for the UK** moved to a slice of its own, with the options of Aubin's paid access, a
  bridge from Darwin, or a converted feed still in planning.
- **Trip lookups run one at a time**, the likely bottleneck if a prediction needs to be faster.

## Slice: Use GB Ground Truth MOTIS data to re-check `LightCone`

The week of GB trains, played as a movie and scored under the settings LightCone was tuned to on
DE. Those settings score lower on GB on every measure, and the apps keep LightCone as it is.

### The movie

- **A new notebook plays a week of any country's trains**, from a sample of its sessions. Each
  train can take the colour of its destination's H3 cell, beside a graph of the trains running.

### MOTIS

- **Every country's downloads sit in one place under `tools/motis-server`**, so a file both
  countries use is downloaded once. That covers the OSM extracts, the timetables, and MOTIS's
  release archive, which setup unpacks into each country's server. `just clean` deletes them.
- **MOTIS's map draws the sea.** Setup downloads OSM's land polygons and names them as the tiles'
  coastline, and below zoom 8 land and sea no longer share one colour.

### Picking by method

- **A run picks its sessions by capture method**, polled or predicted, and records the method.
  The run's row moved to a new version, and every earlier run migrated as polled. GB's polled
  sessions hold side-by-sides that capture each train twice, so the GB runs pick predicted
  sessions alone.

### The runs

- **Every run takes the apps' settings and scores the test split.** DE and GB each ran 5,000
  sessions, and GB ran its whole week. CrowFlies ran beside each LightCone run, for interest.
- **The DE settings score lower on GB**, with F0.5 falling from 0.716 to 0.637 and false alarms
  per hour rising by about two thirds. The runs leave the cause open. GB's sessions come from the
  timetable, with no realtime, and pass crossings nearly twice as often.
- **CrowFlies also scores lower on GB**, so the drop is not LightCone's alone. LightCone still
  ranks first by F0.5 on both countries' data.
- **The apps keep LightCone**, at the settings DE tuned, as
  [the report](evaluations/2026-12-19-de-settings-on-gb.md) records.

### Observations

- **A sample of 5,000 sessions stands for a whole run.** On GB, the sample and the week overlap
  on every measure's interval. The sample takes about a minute, and the week about half an hour,
  within this machine's memory.

## Slice: Simple notifications in the App

The browser's picture now marks a crossing changing state, but only with a short animation. This is because, whilst we still have a precision hovering around 0.6 or 0.7 we probably don't want to be doing very pro-active notifications e.g. like a pop-up or similar. 

The picture moved from a canvas to SVG, and is tested by snapshot.

### Notices

- **The core sends a notice when a crossing is alerted, passed, or missed**, as a new effect beside
  the render.
- **Only a shell that draws notices gets them**, so the board gets none.

### The picture

- **The picture is SVG, animated with d3-transition**, in place of a canvas and a hand-written
  animation loop.
- **Every animation is centred on us.** A pass bursts green from the centre, a miss bursts red, and
  an alert closes in onto the half-way ring.
- **An alerted crossing's dashed ring turns**, to show the alert is live.

### The kiosk

- **Previous and next buttons step between journeys.**
- **A switch plays a journey sped up or in real time.**

### Snapshot tests

- **Deno runs snapshot tests of the picture's markup**, with linkedom as the DOM and pretty-format
  printing the snapshots.
- **The drawing moved into a module of its own**, which draws a view with no wasm loaded.
- **`just outdated` and `just audit` cover the Deno packages.**

## Slice: Show Water bodies in the App

The browser's picture now draws the water the crossings name, under the rail, and the rail turned
grey so that green stays with the crossings and our own position. Water comes from the map's
existing water layer, with no new dataset in silver.

### Drawing water

- **An area is a blue cross-hatch with no outline**, and water mapped as a line is a blue stroke.
- **The core asks for water beside the rail**, in a request of its own, tracked and dropped apart
  from the rail's.
- **The rail is grey dashes**, lighter than the kiosk map's so that it shows on the dark screen.

### Display subtleties

- **The map unions the named water areas across every country before tiling**, since Overture's
  features overlap and neighbouring extracts share some. The packed map shrank to 12.8 MB.
- **The core unions the water of each answer too**, since a tile repeats its neighbour's pieces in
  its buffer. On `/kiosk` the hatch no longer doubles.
- **The core densifies water and rail to segments of at most 200 m**, so a long edge bends with
  the picture's scale. That keeps the error under half a pixel, for a fifth more points.

### Winding

- **Within the core, a polygon winds by the right-hand rule of RFC 7946**, as the source data does.
  Tiles wind the other way, as the MVT and MLT specifications require.
- **Rail and water arrive in events that name their tile source.** The core refuses tile water
  wound otherwise, then rewinds it.
- **The core holds rail and water as decoded geometry**, and the view writes WKB at its boundary,
  where writing is now infallible.

## Slice: Rationalise Medallion Types

Every reader of the store now sees each column as the type its row type declares. The code names
silver's lat/lon column in the standards' terms, and DuckDB reads the store through generated views.

### Geometry in the standards' terms

- **Silver keeps planar edges, and the lat/lon column keeps the name `geometry`.** Every standard
  calls a lon/lat column with straight edges a geometry. Every reader tested either ignores a
  spherical declaration or refuses measures on it.
- **The code's "geography" names became lat/lon names.** `medallion.md` records the planar
  declaration as a known issue, immaterial at the length of silver's edges.

### A dictionary over the WKB

- **Silver keeps every shape of a geometry column in the column's dictionary**, which cut the train
  segments from 7.6 GB to 772 MB.

### Rows with and without a dataset

- **`DatasetRow` splits from `Row`**, so a type can have an Arrow encoding without a dataset. A
  projection became a `Row` too.
- **The fuller transition and outcome rows left gold**, as in-memory rows rebuilt from the compact
  layouts a run stores. `train_session_v3` went too.
- **Two versions of a dataset coexist only while readers move from one to the next**, such as
  during a migration.

### DuckDB views

- **A checked-in `views.sql` defines a view of each dataset outside landing.** A test generates it
  from the row types, and rewrites it on a change.
- **A view reads each duration as an interval, and sets each geometry's CRS.** A dataset with a
  projected column also has a view per country, in the country's zone.
- **The views load only from a store that holds every dataset**, since DuckDB refuses a view over a
  pattern that matches no files.
- **A test runs every view in DuckDB**, against a store holding one example of each row type.
- **The evaluation report's query reads the views**, and its output is unchanged.

## Slice: share Claude instructions through `claude-dev`, with `prose-gate` and `doclinks` as repos of their own

The Claude Code rules, skills, and notes that hold in any project moved out of geo into
[claude-dev](https://github.com/mikemoraned/claude-dev). Two tools moved out as repos of their own,
each with its history and installed with `cargo install --git`.
geo, [prose-gate](https://github.com/mikemoraned/prose-gate),
[bobby](https://github.com/mikemoraned/bobby) and [fosdem](https://github.com/mikemoraned/fosdem)
now share one set of instructions.

### Three new repos

- **claude-dev** holds the shared rules, skills, and notes, extracted from geo with each file's
  history. It vendors the `technical-writing` skill, so no project needs the plugin.
- **prose-gate**, the Stop hook that blocks a session which changed prose without the writing
  skills, left `tools/` for a repo of its own.
- **[doclinks](https://github.com/mikemoraned/doclinks)** replaced lookout's `doclinks` crate. It
  runs over doc roots, reports each file as a test of its own, and ignores a link only where a
  root's config names it with a reason.

### How a project takes claude-dev

- **Each project commits a squashed `git subtree` copy at `.claude/shared/`**, linked into
  `.claude/rules/` and `.claude/skills/`, so every clone works as checked out.
- **`/claude-dev-push` and `/claude-dev-pull` sync a copy.** A push lists the commits that a split
  holds and claude-dev lacks. A pull now proposes updated index lines for any note it changed.
- **Each project runs prose-gate as its Stop hook, and doclinks over its docs and its copy.**

### Conventions that changed

- **A slice is chosen only from a milestone, and names it.** Each milestone keeps its own
  completed-slices doc, so lookout's history became V1 MVP's.
- **Every memory and setting lives in a repo.** The notes Claude kept outside the repos moved in,
  and the copies outside were deleted.
- **A doc records nothing of its own history**, and a change is verified with an integration test.

### The other projects

- **fosdem's yearly TODO lists became a completed-slices doc per year**, one milestone each. Its
  unfinished items became its current and next slices.
- **bobby's next slices gained a V2 milestone.** Its older copies of the shared rules and skills
  gave way to claude-dev's.
- **The survey of fosdem's and bobby's code against the shared rules sits in their own slice
  docs**, for a session in each project to carry out.

## Slice: blog posts describing `1.0.0-alpha.1`, aiming towards a FOSDEM submission

The slice backfilled the devblog on geo.houseofmoran.io up to `1.0.0-alpha.1`, and gave the
FOSDEM 2027 Geospatial devroom proposal a stable site to link to. The site and the proposal came
first, since the submission deadline fell before the posts were due. The proposal was submitted,
and the devroom accepted it.

### The site

- **Lookout moved to `lookout.houseofmoran.io`, origin included.** Each recording device
  registered its passkey again, since a passkey works only on the origin it was registered on.
- **Every page reports to Plausible and links to the hub post as its About.**
- **The pages became Askama templates on the existing axum server.** A broken template fails the
  build, and the server renders the footer's version without a second request.
- **The workspace carries one version, `1.0.0-alpha.1`, which every member inherits.** The footer
  shows it beside the git hash, and the version moves by hand in one edit.

### The posts

- **The points of interest post was finished, without the text it repeated from the device
  post.**
- **The evaluation post split in two.** The first derives CrowFlies and the evaluation that
  measures it against the oracle. The second adds LightCone and shows why it scores higher, by
  comparing both predictors on the same session at the settings the apps run.
- **The posts' notebooks only read the runs in gold**, so the posts' numbers equal those in the
  evaluation docs. A figure that needed data no run holds was raised as a gap.
- **Named test cases frame the posts' session maps.** Both notebooks offer the same sessions in
  the same order, so both posts draw the same train.
- **A movie shows two days of trains crossing Germany**, from a notebook of its own.
- **`evaluation-py` gained a country's A5 cover**, through the same code as the split's
  within-the-country check, so the split map draws the cells the runs checked against.

### The blog

- **The sitemap dates edits, lists the notebooks and slides, and names each header image.**
- **Each post is marked as an article**, with a canonical link, a social preview, and a written
  description.

## Slice: make the reference docs stand alone

No reference doc now refers to a research doc. The two that did restate what they took from one.

- **The Motis doc names Great Britain's timetable sources**, and states that no public realtime
  feed covers National Rail.
- **The store's README explains the SedonaDB panic**, and links the upstream fix due in 0.6.0.

## Slice: extend the M5 UI to show notifications + kiosk mode

The M5 board now shows each change of a crossing's state on its panel, and a kiosk mode replays
the journeys the web kiosk replays. Five of a cycle's six replays played as designed on the board,
and the unsolved crux fault struck in the sixth.

### The replays

- **`pack_map` writes the replays beside the map, in the same version**, so the board and the web
  play the same journeys. The board builds them into its firmware.
- **The replay file is packed columns, read in place from flash.** `platform-core` defines the
  layout once, for `map` to write and the board to read. Each journey carries its recorded start.
- **The firmware and replays fill 14% of the app partition**, so no partition table was needed.

### The panel

- **A crossing's line takes its state's colour for as long as the state holds**: green while
  alerted, grey while passed.
- **Each notice sweeps a band across the panel in 0.8 s**: green up for an alert, green down for a
  pass, red down for a miss. A loop turn is too slow to move a band, so the sweep draws whole.
  Sweeps that follow one another overflow the receiver's buffer, a task the crash slice now holds.

### Kiosk mode

- **The front button steps from live data through each replay and back.** Left alone, each journey
  plays in two minutes, and the last hands back to live data.
- **The button is read on a thread of its own**, since the main loop missed presses during slow
  replayed fixes.
- **The core's handling of `Event::Reset`, sent as each journey starts, overflowed the main
  task's 48 KB stack**, so the stack rose to 80 KB.
- **With notices on, the slowest replayed fix takes about 300 ms**, against 262 ms before.

### The crash

- **The crux fault's rate changed with the code layout.** One added log call made the board reboot
  within seconds of most startups.
- **The best lead is a double free of the effects crux returns**, caught by the allocator with a
  full backtrace. The slice "find what corrupts a stack frame on the device" takes it up.
