# Current Slice: Use GB Ground Truth MOTIS data to re-check `LightCone`

### Target

We need to:
1. Visualise the 7 days as an animation, like we did for DE
2. Test `LightCone` against this new GB data:
  1. Extend evaluation framework as needed to GB e.g. ensuring we have A5 regions etc
  2. Re-test `LightCone` with exactly same params as current best config, but against GB (note that we should not require realtime at all as we don't have that yet)

### Decisions

Decisions taken before starting, as each changes what gets built. Confirmed 2026-12-10.

- **The run picks GB's predicted sessions alone.** A new `--source-method` setting on `pick` keeps
  the sessions whose `source_method` matches. GB's 4,099 polled sessions include the side-by-sides,
  which capture each train from two servers, so the same train would score twice. Picking every GB
  session with `--realtime-at-least 0` is the alternative.
- **The run records the method it picked, so `evaluation_run_v6` becomes v7.** A run's id hashes
  its settings, and a setting the row leaves out could not be read back. A new column makes a new
  version, under `docs/medallion.md`. A base name keeps one live version, so v6's runs migrate into
  v7, and v6 goes. Keeping both versions live is the alternative.
- **Every run names its method.** Each of v6's 33 runs picked DE sessions with at least 90%
  realtime, and every DE session is polled, so each migrates as `polled`. A run with no method,
  meaning it picked from every method, is the alternative.
- **The runs re-measure DE and GB under one set of settings.** The question is whether the settings
  tuned and tested on DE score as well on GB. Each country gets a run over a sample of 5,000
  sessions, and GB a run over every session. Comparing GB with the November DE runs is the
  alternative, but those runs differ in their sample and their online pass radius. Decided
  2026-12-19.
- **The settings are the apps' defaults.** LightCone at 1 km, 45°, `LastMove` at 20 m, a horizon of
  5 minutes, `f32`, and an online pass radius of 250 m. Scoring: horizon 5 min, last moment 30 s,
  ramp 1 min, last-moment score 0.25, floor 0.05, warm-up 1 min. Bootstrap: 1,000 resamples under
  seed 1. Pick seed 1.
- **Each country picks as its data allows.** DE picks polled sessions with at least 90% realtime,
  as the November runs did: 34,521 sessions, from 19 July to 24 October 2026. GB picks its
  predicted sessions with `--realtime-at-least 0`, since a predicted session holds no realtime data.
- **Every run scores the test split** of DE's splitter: A5 resolution 8, salt `tune-test-1`, and 70
  tune buckets. No tuning saw GB, so all of GB is held out, but one split keeps every setting the
  same across the runs. The cost is the 70% of GB's crossings in tune cells. Scoring every GB
  crossing is the alternative.
- **CrowFlies runs beside each LightCone run**, at 1 km under the same settings, for interest. The
  baseline is LightCone's DE runs, since DE's geography tuned its settings.
- **A5 needs no work for GB.** The splitter assigns cells from coordinates alone, and the split's
  checks build each country's cover from its own polygons.
- **The week plays in a new notebook**, after `notebooks/evaluation/two_days_of_trains.py`: a
  lonboard `TripsLayer` stepped by a marimo timer, recorded from the screen. Parametrising the DE
  notebook is the alternative.

#### Consequences elsewhere

- Every reader of `evaluation_run_v6` moves to v7: `crates/evaluation`, `crates/evaluation-py`,
  the evaluation notebooks, and the `medallion-model` and `medallion-py` READMEs.

#### Open questions

- **How long the week's replay takes**, and its peak memory. The answer decides whether one run
  fits a sitting.
- **How many positions a week of GB holds** at one a minute. DE's two days held 2.4 million, and a
  browser has to hold the week. The answer decides whether the movie plays a week or a day at a
  time.

### Tasks

#### Passes

- [x] Derive GB's `train_session_crossing_v1` with `just silver-session-crossings`, and record its
      time, peak memory, and the passes it found. The recipe derives DE and GB together: 289,456
      train sessions, 264,793 of them passing a crossing, for 7,336,092 passes. It took 36 s, with
      a peak resident set of 4.8 GB.

#### The movie

- [x] Count the week's positions at one a minute, through `lookout_medallion`. The predicted week
      holds 9.0 million: about 1.39 million each weekday, 1.30 million on Saturday, and 0.78
      million on Sunday. DE's two days held 2.4 million. The movie therefore plays the whole week
      from a sample of its sessions, kept where a hash of the session id falls in a chosen
      fraction. A quarter keeps about 2.3 million positions.
- [x] Build the GB notebook in a live session, after `two_days_of_trains.py`.
- [x] The user records the movie from the screen.
- [x] Rename `a_week_of_gb_trains.py` to `a_week_of_trains.py`, since it now shows any country, once
      no session has it open.
- [x] Keep the downloads in one place under `tools/motis-server`, so a file both countries use is
      downloaded once. Each country keeps its own `motis_server`, and so its own server.
  - [x] Download every country's OSM extract and timetable into one `tools/motis-server/geo_data`.
  - [x] Download MOTIS's release archive once, into `tools/motis-server`, and unpack it into each
        country's `motis_server`.
  - [x] Point each country's `motis config` at the shared `geo_data`.
  - [x] Have `just clean` in `tools/motis-server` delete the shared `geo_data` and release archive.
- [x] Draw the sea on MOTIS's map. Neither import gives MOTIS a coastline file, so the tiles hold
      no `coastline` layer. Land and sea then share the background colour, and below zoom 8 the
      map shows little beyond major roads. Zooming to a city shows streets and parks.
  - [x] Add a recipe to `tools/motis-server` that downloads OSM's `land-polygons-complete-4326.zip`
        from osmdata.openstreetmap.de once, into the shared `geo_data`. MOTIS draws the sea as
        each tile minus the land polygons, so OSM's water polygons would draw the land as sea.
  - [x] Find the config key that names the coastline file under `tiles`, in MOTIS's source. It is
        `tiles.coastline`, a path. A new file changes only the tiles' hash, so an import rebuilds
        only the tiles.
  - [x] Set that key in each country's `config.yml` with `yq`, as `route_shapes` does, and call
        the recipe from `motis_setup`.
  - [x] The user deletes every download and each country's `motis_server`, runs `setup` for GB
        and DE from scratch, and checks that the sea shows at zoom 5.

#### Picking by method

- [x] Add `evaluation_run_v7` in `crates/medallion-model`, with a `source_method` beside
      `realtime_at_least`.
- [x] Migrate gold's `evaluation_run_v6` into v7 as `polled`, through a one-off binary, and commit
      the binary with the runs it wrote.
- [x] Add a required `--source-method` to `pick` in `crates/evaluation`, filtering on
      `train_session_v4`'s `source_method`, and record it in the run. Test that a pick of predicted
      leaves polled out.
- [x] Move the readers of `evaluation_run_v6` to v7, as Consequences elsewhere lists. The explore
      notebooks stay as they ran, so their queries of v6 and their picks without a method no longer
      run. The two posts read v7.
- [x] Delete v6's files, its row type, and the migration binary, once the user has inspected the
      migration.

#### The GB run

- [x] Time a run of 5,000 predicted GB sessions, and record its time and peak memory. Run
      `a7097c12` took 66 s, with a peak resident set of 0.97 GB and a peak memory footprint of
      0.48 GB. It used the apps' online pass radius of 250 m, where the DE runs used 100 m. The
      radius changes only the skew, not the scores. The run scored every crossing, so it was
      deleted from gold, leaving only test-split runs.
- [-] Run LightCone over the whole week with `just evaluate run --country GB --source-method
      predicted --realtime-at-least 0 --sessions all`, and the apps' other settings. Superseded by
      the runs under one set of settings, below.
- [-] Run CrowFlies at 1 km over the same sessions, as the comparison the DE report makes.
      Superseded by the runs below.
- [-] Report both runs with `choose-predictor`, against the DE runs `882111f4` and `545e271e`.
      Superseded by the report below.

#### Runs under one set of settings

Each run takes the settings the decisions list, and scores the test split with `--split test
--split-resolution 8 --split-salt tune-test-1 --tune-buckets 70`.

- [x] Read the apps' settings from the code. `platform-core` builds LightCone from
      `predictor`'s defaults: an alerting radius of 1 km over 5 minutes, a half-width of 45°,
      `LastMove` at 20 m, and an online pass radius of 250 m, all in `f32`.
- [x] Run LightCone over 5,000 DE sessions, with `--country DE --realtime-at-least 90
      --source-method polled --sessions 5000 --seed 1`. Run `463046be`.
- [x] Run CrowFlies over the same DE sessions. Run `f49ae7a1`.
- [x] Run LightCone over 5,000 GB sessions, with `--country GB --realtime-at-least 0
      --source-method predicted --sessions 5000 --seed 1`. If the split's checks refuse GB, stop
      and report what they found. Run `ebc72607`. The checks passed.
- [x] Run CrowFlies over the same GB sessions. Run `233dd47b`.
- [x] Run LightCone over every predicted GB session, with `--sessions all`, and record its time and
      peak memory. The 5,000-session run suggests about 27 minutes, and up to 24 GB resident, all
      of this machine's memory. Run `cceb8c98` took 32.5 minutes, with a peak memory footprint of
      11.1 GB and a peak resident set of 8.7 GB, and never swapped.
- [x] Run CrowFlies over the same GB sessions. Run `e7c9a9be` took 31.5 minutes, with a peak
      memory footprint of 11.2 GB.
- [x] Report the six runs with `choose-predictor`. The report compares LightCone's DE and GB samples,
      to show whether the DE settings hold on GB, and GB's sample with its whole week. GB's sample
      against its week moved to Observations, since it bears on sizing runs rather than on the
      settings.

#### Wrap-up

- [-] Record the GB results in `docs/evaluation.md`, beside DE's. Moot: `docs/evaluation.md` sets
      out the method and holds no results. DE's results sit in the reports under
      `docs/evaluations/`, and GB's report sits beside them.
- [x] Run `just test-no-docker` before every commit. The user runs `just test`. Run once, after
      the last commit of the GB runs, rather than before each: 1,251 Rust tests passed with the
      29 Docker tests skipped, and every Python suite passed.

### Observations

- **A sample of 5,000 sessions stands for a whole run** (2026-12-19). On GB's test split,
  LightCone's 5,000 sessions (`ebc72607`) and its week of 123,101 (`cceb8c98`) overlap on every
  measure's interval. The same holds for CrowFlies (`233dd47b` and `e7c9a9be`). On DE's test split,
  5,000 sessions (`463046be`, `f49ae7a1`) match November's 34,521 (`92e6ba69`, `7ff72ea5`) within
  their intervals. The sample takes about a minute, and GB's week about 32 minutes at a peak of
  11 GB.
