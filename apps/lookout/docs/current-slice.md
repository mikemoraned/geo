# Current Slice: MOTIS as ground truth for the UK

### Target

Replicate as much as possible for the UK what the slice "Motis as ground truth" builds for Germany. 

At minimum this means a day-long capture of the whole country from MOTIS. Ideally, we'd also include realtime data, but that is sacrificable. The main purpose of this slice is ensuring we have some coverage of UK which includes real timings and arrival times, which we can then use for evaluating predictors (in a separate slice).

### Straw Man

Take [2026-10-23-great-britain-capture.md](https://github.com/mikemoraned/geo/blob/1e7244f6e4b74e2bf5532dec079362ca5a2c95a5/apps/lookout/docs/2026-10-23-great-britain-capture.md) as the straw man, enriched with further knowledge from [2026-12-08-great-britain-sources.md](2026-12-08-great-britain-sources.md).

### Refactor

The German setup moves from the top level of `tools/motis-server` into a subdirectory, so the
UK's setup can sit beside it. The Justfile, `motis_server`, and `geo_data` at that top level serve
Germany alone.

### Decisions

Decisions taken before starting, as each changes what gets built. Confirmed 2026-11-17, and revised
2026-12-08 after Aubin withdrew its feeds.

#### The server

- **The server imports gb-transit's National Rail only timetable, and polls no realtime feed.**
  Revised 2026-12-08. Aubin withdrew its timetable and realtime feed on 18 November, and refuses
  requests for both, as `docs/2026-12-08-great-britain-sources.md` sets out. gb-transit publishes
  each night with no key, and Transitous imports the same feed. Its trip ids build on the train's
  UID, as Aubin's did. TravelWhiz's timetable is the alternative, rejected below.
- **A download replaces the previous file only once it completes.** Each file downloads under a
  `.part` name, and moves into place afterwards. On 8 December, a 403 from Aubin left the
  timetable empty, since wget had already truncated it.
- **Each country's server sits in its own directory under `tools/motis-server`, as a just module.**
  `de/` and `gb/` each hold a Justfile, `motis_server`, and `geo_data`. The top Justfile keeps
  `VERSION`, `TARGET`, and `prerequisites`, and declares `mod de` and `mod gb`. A recipe runs as
  `just de motis_server`. `apps/lookout/Justfile` reads `VERSION` from the top Justfile, and keeps
  doing so. One Justfile with a country argument on every recipe loses to this, since the two
  setups share few steps.
- **Motis moves to v2.11.4 first, in a commit of its own.** v2.11.4 was released on 21 October,
  and the rule in `.claude/rules/lookout-upgrades.md` upgrades what a slice touches before the slice
  starts. The client's API spec is fetched again for the new version.
- **Both servers import tiles and geocoding.** Revised 2026-12-08. Each server's web map then draws
  the map and finds a stop by name, so a capture can be checked by hand. Germany's import keeps
  both, at 7.6 GiB of tiles and 2.6 GiB of geocoding on 8 December. The capture uses neither, and
  skipping both for the UK, to save disk and import time, is the alternative.
- **The German server listens on port 10000 and the British one on 10001.** Each module sets
  `PORT`, and `server_port` writes it into the imported config. Another project on this machine
  holds 8081, and moving both servers keeps their ports together.
- **A script of our own, `gb-rail.lua`, sets Transitous's route types and drops every route that is
  not rail.** Transitous's `gb-great-britain.lua` is under the MIT licence, which permits copying
  it into the tree with its credit. Dropping the rail replacement buses at import keeps them out of
  the shapes the import computes.
- **`gb-rail.lua` sets the London Overground, the Elizabeth line, and Merseyrail suburban.**
  Confirmed 2026-12-08. gb-transit gives their nine routes plain rail, where Aubin gave them
  suburban. The capture leaves suburban trains out, as Germany's leaves out the S-Bahn. Keeping them
  as regional rail is the alternative.
- **The download drops `shapes.txt` from the timetable**, as Transitous does. gb-transit's shapes
  run from station to station, and `route_shapes` computes rail shapes afresh. A 2.3 GB
  `shapes.txt` coincided with broken realtime in Germany, as `docs/motis.md` records. Keeping the
  file is the alternative, and the straw man took it.

#### The capture

- **The poller warns when a poll's realtime share falls below a floor.** The realtime share is the
  share of a poll's captured legs that Motis marks realtime. `--min-realtime-share` sets the floor,
  and with no floor the poller only logs the share. A fixed floor beats a drop relative to the
  previous poll, since the share differs by mode and by country: German high-speed rail held
  10–16% even before its realtime fell.
- **The UK floor is 0.9.** Across the Scotland trial's polls the share held 0.975–0.994, and
  regional rail, 95% of legs, was marked in every one. A dead feed takes the share to about 0.05.
  A floor near 0.98 would warn whenever one more train went unmarked.
- **A poll of fewer than 50 legs never warns.** At night a few unmarked trains decide the share:
  at 01:07 on 19 November, 7 of Scotland's 10 legs were marked, and the poll warned with the feed
  healthy. A dead feed in the day still warns, over hundreds of legs. `--min-realtime-legs` sets the
  count. A floor that changes with the hour loses to it, since the timetable sets how many trains
  run, not the clock.
- **The GB recipes pass no floor in this slice.** Revised 2026-12-08. No feed gives the server
  realtime, so every poll of 50 legs or more would warn. Without a floor, the poller still logs
  each poll's share. Passing the floor and reading past its warnings is the alternative.
- **A 2-hour side-by-side of Scotland checks the gb-transit import before the capture.** Confirmed
  2026-12-08. Transitous runs the same timetable, so a leg that fails to join, or a shape far from
  Transitous's, points at the import. Capturing Great Britain straight after the import is the
  alternative.
- **The capture predicts any 24 hours inside the timetable's declared window.** Confirmed
  2026-12-08. Any day serves a first capture. A weekday that is not a bank holiday is the
  alternative, since gb-transit does not model bank holiday running.
- **The UK capture runs through landing**, as Germany's does, with `--country GB`.

#### Polled and predicted captures

Confirmed 2026-12-08.

- **A capture is polled or predicted.** A polled capture asks a server about the present, as each
  poll comes due. A predicted capture asks the local server about a series of instants, back to
  back, and its timetable answers each. With no realtime feed, both give the same legs, and a
  prediction covers a day in minutes rather than 24 hours. Polling for 24 hours is the alternative.
- **A source records its method, `polled` or `predicted`, in a column of its own.** A label is free
  text, so no reader can rely on it to say how a capture was made. Bronze's sources migrate as
  polled. A label such as `.sweep` is the alternative.
- **A source id is versioned: a V1 id is a bare UUID, and a V2 id carries a `v2:` prefix.**
  Confirmed 2026-12-09. A V1 id hashes the source's fields joined line by line, with an optional
  field joining only when present, as every stored id does. A V2 id is a UUID v5 of the source's
  fields serialised as named JSON, as an evaluation run's id is, so no value shifts position. Stored
  ids keep their form, so segments, train sessions, and gold's evaluation runs keep pointing at
  them. A new source gets a V2 id. Remapping every id, gold's included, is one alternative.
  Chaining the method into the V1 hash only when predicted is another, which a label spelling
  `predicted` would collide with.
- **Registration reuses a stored source whose fields match, whatever its id's version.** An
  existing setup then keeps its V1 id, rather than gaining a V2 duplicate that splits its legs
  across two ids. Only a setup never seen before gets a V2 id, and every predicted source is one.
- **`captured_at` stays the instant a request ran, and `as_of` holds the instant its window centres
  on.** For a poll the two coincide. The new column makes `motis_poll_v3` and `motis_segment_v4`,
  and bronze's segments migrate with `as_of` set to `captured_at`. Keeping `captured_at` for the
  predicted instant is the alternative, at the cost of a column whose meaning changes by source.
- **Train sessions carry the source's method**, as `source_method` in `train_session_v4`, beside
  `source_label`. An evaluation then picks polled or predicted sessions without reading bronze.
  Joining `motis_source_v5` on `source_id` is the alternative.
- **Polling and predicting are two binaries, `motis_poll_area` and `motis_predict_area`**, each
  with its own arguments. They share the area, the source's registration, and the capture. Both
  sample a duration at an interval, through `MotisSampleArgs`'s `--sample-duration` and
  `--sample-interval`, at the user's choice on 2026-12-09.
  `motis_track_area` is renamed to match. One binary with two subcommands, or a start time on the
  poller, is the alternative.
- **The day of Great Britain is predicted, and the gb-transit side-by-side stays polled.**
  Transitous asks for light use, so its half polls, and the local half polls beside it.

#### Consequences elsewhere

- `Captured` in `crates/motis` gains a count of the legs Motis marks realtime.
- `crates/motis/README.md` and `docs/motis.md` link to the top Justfile, and name the German
  recipes by their new paths.
- The German server sets up afresh in `de/`. Its old data, 13 GiB in the main checkout on 17
  November, goes.
- An evaluation of UK sessions picks them with `--realtime-at-least 0`. Germany's runs passed 90,
  and no session from this capture holds realtime. The evaluation slice passes it, with no change
  to code.
- `docs/motis.md` describes gb-transit's timetable in place of Aubin's. The facts about Aubin's
  realtime feed sit in "Slice: Realtime data for the UK recorded as Ground Truth", in
  `docs/next-slices.md`.
- Every reader of `train_session_v3` moves to v4: `crates/evaluation`, `crates/evaluation-py`,
  `crates/session_crossings`, `crates/medallion-model`, the `silver-motis-ingest` recipe's help, and
  `notebooks/evaluation/crow_flies_post.py`. The explore notebooks keep reading v3, since "Slice:
  Demonstrable Behaviour" folds them into others and removes them.
- Evaluation runs already in gold recorded `train_session_v3` as their input, and stay as they are.
- `MotisSourceId`'s check widens to accept a `v2:` id. A check that accepts every value it did
  before keeps a dataset's version, under `docs/medallion.md`. Only Rust code parses a source id,
  and the notebooks and SQL read it as text.
- `notebooks/realtime_share/trial.py` and `side_by_side.py` read `motis_source_v4`, and
  `crates/medallion-py`'s landing test reads `motis_poll_v2`. Each moves to the new version.

#### Rejected / deferred

- **Realtime for the UK.** Deferred to "Slice: Realtime data for the UK recorded as Ground Truth".
  No public GTFS-RT feed covers National Rail. Access from Aubin, or a bridge from Darwin, brings
  it back, and the GB recipes' floor with it.
- **TravelWhiz's timetable.** Rejected for this slice. It takes 152 MB against gb-transit's
  24.6 MB, and its route ids name corridors, which `gb-rail.lua` does not key. Its
  `realtime_trip_id` serves a bridge from Darwin, which would bring it back.
- **The passes of Great Britain's water crossings.** Left to the evaluation slice, at the user's
  choice on 2026-12-08. Silver holds GB's water crossings, and `just silver-session-crossings`
  derives the passes.

### Observations

- **The Scotland trial, 20:22–00:22 UTC on 18 November**, labelled
  `aubin-2026-11-18.route-shapes`. `notebooks/realtime_share/trial.py` reads it from landing.
  Its 25 polls held a share of 0.975–0.994, with 2–4 trips unmarked in each. From 23:32 the
  trips fell from 115 to 42 a poll, while 2–3 stayed unmarked, and the share fell from 0.989 to
  0.975.
  - Regional rail: all 6,708 legs marked.
  - Long-distance: 0.916 of 273 legs. Three trips were unmarked, each from its first poll in
    Scotland to its last: two CrossCountry trips ending in Edinburgh, and one Avanti West Coast
    trip ending in Glasgow. They had started at 11:15, 14:27, and 19:30, hours before their first
    leg in Scotland.
  - Night rail: 0.381 of 113 legs. Two Caledonian Sleeper trips, one on the West Highland line and
    one reaching Aberdeen, were unmarked in every poll. Their trip IDs name the main train,
    `C04565`, which was marked in all 23 of its polls. The two trips starting at 23:41 were
    marked in all 5 of theirs.
- **The side-by-side, 19 November**, labelled `aubin-2026-11-18.route-shapes.side-by-side`.
  `notebooks/realtime_share/side_by_side.py` read it from landing. Transitous had dropped Aubin's timetable for
  gb-transit's the day before, so the runs compare two timetables, each shaped by Motis.
  - The first run, 09:38–15:31 UTC, has gaps where the laptop slept. Its 49 polls hold 18,462
    segments.
  - The second run, 16:04–20:04 UTC, held 25 polls per server: 9,815 local legs and 10,515 from
    Transitous. Over 793 trains, 6,133 legs joined, 155 were local only, and 772 Transitous only.
    Late trains explain 42 of the local-only legs and 185 of Transitous's. 300 Transitous-only legs
    belong to trains the local server never returned.
  - Shapes: a median Hausdorff distance of 34.5 m over 6,027 regional legs, 633 of them over
    100 m. Over 103 long-distance legs, the median was 90.6 m, with 50 over 100 m. Legs from or to
    Glasgow Central lie 1,765 m apart, though the two timetables place that stop about 160 m apart.
  - Transitous marked no leg realtime. The local server's share held 0.979–0.998 until 18:54, and
    was 0.0 in the last 7 polls, from 19:04.
- **Aubin withdrew its feeds on 18 November 2026**, and refuses requests for both, as
  `docs/2026-12-08-great-britain-sources.md` sets out. The cause of the local server's loss of
  realtime at 19:04 on 19 November stays unconfirmed, since its log is lost.
- **The gb-transit side-by-side, 10:08–12:20 UTC on 9 December**, labelled
  `gb-transit-2026-12-08.route-shapes.side-by-side`.
  `notebooks/realtime_share/gb_transit_side_by_side.py` read it from landing. Both servers ran gb-transit's
  timetable on Motis v2.11.4.
  - The 12 paired polls held the same legs and trips on both servers. All 3,456 legs joined, and
    each pair agreed on mode, route, destination stop, and every time.
  - Shapes: 2,782 legs share their polyline exactly, and no pair lies more than 8.3 m apart. Legs
    from or to Glasgow Central lie at most 1.1 m apart. The 1,765 m gap of 19 November therefore
    came from the two timetables, not from Motis's routing or its OSM data.
  - The local poller ran a 13th poll at 12:20, and Transitous's did not. Twelve 10-minute intervals
    end exactly at the 2-hour deadline, and `tokio::select!` picks between the tick and the
    deadline at random.
  - Polls came 10 to 12.5 minutes apart, about 12 minutes longer in all than 12 intervals. The
    laptop slept, and the poller's timers stop while it sleeps.
- **The first prediction, 00:28–00:31 UTC on 10 December**, of Great Britain on 14 December,
  labelled `gb-transit-2026-12-08.route-shapes`. Its 144 windows held 320,631 legs from 19,081
  trips, about 0.7 s a window.
  - The predictor looks up each new trip's details one request at a time, in
    `TripDetailsCache::resolve`, so these lookups likely take most of a window's time. Unmeasured:
    each "sampled motis" log line gives `trip_took` beside `map_trips_took` and `log_took`.
  - If a longer prediction needs the speed, `buffer_unordered` from `futures` runs the lookups
    concurrently, collected into a map keyed by trip id. Running whole windows at once costs more:
    `Capture` takes `&mut self`, and two landing files written in one millisecond share a name.
- **The predicted week, 14–20 December**, under the same source.
  `notebooks/realtime_share/gb_transit_week.py` counts it against gb-transit's calendar.
  - Captured trains a day: 18,898–18,912 Monday to Thursday, 18,975 on Friday, 17,644 on Saturday,
    and 10,603 on Sunday. Over the week, 106,067 regional, 16,710 long-distance, and 60 night.
  - No captured train falls on a day the timetable does not run it.
  - The routes the capture keeps lost 44 of their 122,881 scheduled trips, at most 11 on one route.
  - The routes the capture leaves out account for every other scheduled trip it lacks: the nine
    suburban routes, Thameslink, which `map/trips` answers as `METRO`, and the 14 routes of rail
    replacement buses, type 714. Thameslink alone runs 4,288 trips over the week.

### Tasks

#### Refactors / extensions

- [x] Move Motis to v2.11.4 in `tools/motis-server/Justfile`, and run `just motis-openapi`. Rebuild
      `crates/motis`, and run its tests.
- [x] Move the German recipes into `tools/motis-server/de/Justfile`, as a just module. The top
      Justfile keeps `VERSION`, `TARGET`, and `prerequisites`. A module does not see its parent's
      variables, so `motis.just` holds the three, and the top Justfile and `de/Justfile` import it.
- [-] Move the German server's `motis_server` and `geo_data` from the main checkout into `de/`,
      and start the server from there. Moot: the German server sets up afresh in `de/` instead.
- [x] Set up the German server afresh in `de/`, under v2.11.4, with `just de setup`. The user
      deletes the old data in the main checkout.
- [x] Update the links in `crates/motis/README.md` and `docs/motis.md`.

#### The realtime warning

- [x] Count realtime legs in `Captured`, and log the realtime share in "polled motis".
- [x] Make the poller log a warning when a poll's share of realtime legs falls below the floor
      `--min-realtime-share` sets in `PollArgs`. The German capture
      lost its realtime on 20 October 2026, and nothing reported it, as
      [its caveat](completed-slices.md#caveat-realtime-stops-partway-through-the-capture) sets out.
- [x] Leave a poll of fewer legs than `--min-realtime-legs` unwarned, and pass 50 in the GB
      recipes.

#### The UK server

- [x] Add `tools/motis-server/gb/Justfile`, downloading Geofabrik's `great-britain-latest.osm.pbf`
      and Aubin's timetable into `gb/geo_data`.
  - gb-transit's timetable replaces Aubin's, under [gb-transit](#gb-transit).
- [x] Read the dates the timetable's calendar covers, and record its horizon in `docs/motis.md`.
- [x] Add `gb/motis_server/scripts/gb-rail.lua`, with Transitous's route types, its credit, and a
      `process_route` that drops every route that is not rail. It sits in `gb/scripts`, since git
      ignores `motis_server`.
- [x] Add a `motis_setup` recipe: config, `route_shapes` as Germany has it, the script, no tiles,
      no geocoding, and its own port. Add `setup` beside it, as `de/Justfile` has.
- [x] Import, and record the time, peak memory, data size, routes matched, and segments beelined.
      The user ran the `route_shapes` step.
- [x] Add an `enable_rt` recipe, putting Aubin's realtime feed in the dataset's `rt` list with a
      `User-Agent` naming lookout.
  - Removed under [gb-transit](#gb-transit), once Aubin refused the feed.
- [x] Start the server, and read realtime resolution from its log.
- [x] Move the German server to port 10000 and the British one to 10001, with `server_port`, and
      the client's default to 10000.

#### The Scotland trial

- [x] Capture `--region GB-SCT` for a few hours, with a label naming the timetable build.
- [x] Read the realtime share by mode, and the route types ScotRail and the unscripted operators
      take. Choose the floor for the day-long capture. ScotRail's routes take regional rail. The
      trial held no unscripted operator.
- [x] Drain the trial's landing into bronze with `just bronze-promote-motis-landing`, once its four
      hours end and before the side-by-side starts. Rerun `notebooks/realtime_share/trial.py` on
      all four hours first, since it reads landing only. Commit the bronze it writes.
- [x] Capture Scotland from the local server and Transitous together, and compare shapes and
      arrivals, as the German side-by-side pass did.
  - [x] Capture two runs on 19 November, and compare them in
        `notebooks/realtime_share/side_by_side.py`.
  - [x] Drain the second run, 50 polls from 16:04 to 20:04 UTC, into bronze with
        `just bronze-promote-motis-landing`, and commit it. Only before the gb-transit side-by-side.
  - [-] Correct the notebook's introduction in a live session. Transitous ran gb-transit's
        timetable, with no realtime.
    - Moot: a new notebook takes any further analysis.

#### Polled and predicted captures

A source says whether its server was polled live or its timetable predicted, and a predict CLI
writes predicted captures beside the poller.

- [x] Rename `motis_track_area` to `motis_poll_area` in `crates/motis`, the recipes in
      `apps/lookout/Justfile`, and `crates/motis/README.md`.
- [x] Make `MotisSourceId` an enum of V1 and V2 in `crates/medallion-model`, serialised as a bare
      UUID and as `v2:<uuid>`. Test that each parses back, with literal ids.
- [x] Add `CaptureMethod`, `polled` or `predicted`, to `MotisSource`, and mint a new source's id as
      V2: a UUID v5 of its fields as named JSON. Test with literal ids.
  - `v1_id` gives a polled source its V1 id, and refuses a predicted one with an error.
- [x] Add `motis_source_v5`, with a `method` column, and register sources there in
      `crates/motis/src/source.rs`, reusing a stored source whose fields match.
- [x] Migrate `motis_source_v4` into `motis_source_v5` as polled, keeping each id as stored, through
      a one-off binary. Check each V1 id against its fields.
  - Done with `motis_source_v5` in one commit, by `motis_migrate_source_v5`, so registration finds
    every existing setup in v5. All 12 sources kept their V1 ids.
- [x] Add `motis_poll_v3` and `motis_segment_v4`, each with an `as_of` column, and write them in the
      capture log and the drain. Only with landing empty.
  - `motis_poll_v3` replaces v2 outright, since landing held nothing.
- [x] Migrate `motis_segment_v3` into `motis_segment_v4` through a one-off binary, with `as_of` set
      to `captured_at`. Commit the binary with the data it wrote.
  - `motis_migrate_segment_v4` copied 2,788,220 rows over 18 poll dates through the drain's writer,
    one file per date, and checked each date's count.
- [x] Add `train_session_v4`, with `source_method` beside `source_label`, and derive it in
      `motis_ingest` from `motis_segment_v4` and `motis_source_v5`.
- [x] Move every reader of `train_session_v3` to v4, as Consequences elsewhere lists, and re-derive
      silver with `just silver-motis-ingest`.
  - `crow_flies_post.py` moves with the other notebooks. The re-derive on 9 December gave 165,406
    sessions, 3,149 of them in Great Britain.
- [x] Move `notebooks/realtime_share/trial.py` and `side_by_side.py` to `motis_source_v5` and
      `motis_poll_v3`, and `notebooks/evaluation/crow_flies_post.py` to `train_session_v4`.
  - A plain edit of each file's dataset names, at the user's word on 2026-12-09, since the change
    is a rename.
- [x] Delete the files of `motis_source_v4` and `motis_segment_v3`, once the user has inspected the
      migrations. Remove the migration binaries in a later commit.
  - The row types and snapshots of both went with the binaries.
- [x] Split `PollArgs` into `MotisSampleArgs`, which both binaries share, and the poller's
      realtime floor. Rename `--poll-duration` and `--poll-interval` to `--sample-duration` and
      `--sample-interval`, in the binaries and the recipes.
- [x] Stop the poll loop in `crates/motis/src/polling.rs` at its deadline when a tick falls due with
      it, through a `biased` `select!` that checks the deadline first. Test with a duration that is
      a whole number of intervals.
  - Done with `take_until` from `futures` over tokio-stream's `IntervalStream` instead, which polls
    the deadline before the ticks, at the user's choice on 2026-12-09.
- [x] Add `motis_predict_area`: from `--from`, for `--sample-duration`, a window every
      `--sample-interval`, back to back. Test that its windows follow each other with no gap and no overlap.
- [x] Add a `landing-predict-local-gb label from duration` recipe in `apps/lookout/Justfile`.
- [x] Describe predicted captures in `docs/motis.md`, `docs/architecture.md`, and
      `crates/motis/README.md`, and the new versions in `crates/medallion-model/README.md`.

#### gb-transit

The local server on gb-transit's timetable, with no realtime.

- [x] Download gb-transit's `gtfs-national-rail-only.zip` in `download_geo_data` in `gb/Justfile`,
      through a `.part` file, and remove `enable_rt`.
- [x] Drop `--min-realtime-share` and `--min-realtime-legs` from `landing-poll-local-gb-sct` and
      `landing-poll-local-gb` in `apps/lookout/Justfile`. Name a gb-transit build in their help's
      label, such as `gb-transit-2026-12-08.route-shapes`.
- [x] Import with `just gb download_geo_data` and `just gb motis_setup`, and record the time, peak
      memory, data size, routes matched, and segments beelined. The user runs both.
- [x] Read the dates gb-transit's calendar covers, and its routes by type.
- [x] Set route type 109 in `gb-rail.lua` for the London Overground's six lines, the Elizabeth line,
      and Merseyrail's two lines.
- [x] Import again with `just gb motis_setup`, so the nine routes run as suburban. The user runs it.
  - `map/trips` answers them with mode `METRO`, as it does Thameslink. The capture keeps rail
    modes alone, so it leaves `METRO` out.
- [x] Replace the Aubin sections of `docs/motis.md` with gb-transit's import figures, horizon, and
      routes.

#### The web map

Each server's web map draws the map and finds a stop by name, for checking a capture by hand.

- [x] Keep tiles and geocoding in the UK import: drop `del(.tiles)`, `geocoding`, and
      `reverse_geocoding` from `rail_only` in `gb/Justfile`, and update its help.
- [x] Import again with `just gb motis_setup`, and record the tiles and geocoding steps' time, peak
      memory, and size in `docs/motis.md`. The user runs it, before the gb-transit side-by-side.
- [x] Open the UK server's web map at `http://localhost:10001/`. Check that it draws the map, and
      finds a station by name, such as Edinburgh Waverley.
- [x] Open the German server's web map at `http://localhost:10000/`, and check the same with a
      station such as Erfurt Hbf.

#### The gb-transit side-by-side

A check that the import serves Scotland as Transitous does, before a day of Great Britain.

- [x] Capture Scotland side by side for 2 hours with `just landing-poll-side-by-side-gb-sct`,
      labelled `gb-transit-<build>.route-shapes.side-by-side`. Only after the import.
- [x] Read the side-by-side's joins and shape distances in a new notebook, built in a live session.
- [x] Drain the side-by-side into bronze with `just bronze-promote-motis-landing`, and commit it.
- [x] Derive the train segments and train sessions with `just silver-motis-ingest`, and check that
      `train_segment_v4` and `train_session_v4` gain a `country=GB` partition.
  - Both already held one, from the Aubin captures. The side-by-side added 488 local sessions and
    462 from Transitous, as many as each server had trips.

#### The capture

- [x] Predict 24 hours of Great Britain through landing, with `just landing-predict-local-gb`,
      inside the timetable's declared window. Only after the gb-transit side-by-side.
  - Extended to a week, Monday 14 to Sunday 20 December, at the user's choice on 2026-12-10: one
    run of a day, then one of six days under the same source.
- [-] If the warning fires during a capture, investigate the cause before the capture ends. Compare
      the realtime feed's trip ids with the imported timetable's.
  - Moot: the capture polls no realtime feed.
- [x] Drain landing into bronze with `just bronze-promote-motis-landing`, and commit it.
  - The week's 2,090,755 legs, over 1,008 windows, sit under `polled_date=2026-12-10`, the date the
    requests ran.
- [x] Derive the train segments and train sessions with `just silver-motis-ingest`.
  - Great Britain holds 123,101 predicted sessions beside 4,099 polled ones.
- [x] Count the capture's trains and legs by mode and by hour, against the trips gb-transit's
      timetable runs that day.
  - Counted over the week, in `notebooks/realtime_share/gb_transit_week.py`.
- [-] Report the realtime share by hour and mode, as the German caveat's table does.
  - Moot: the capture holds no realtime. The count of trains and legs takes its place.

#### Wrap-up

- [x] Move the section of `docs/2026-10-23-great-britain-capture.md` on a bridge from Darwin into
      `docs/2026-12-08-great-britain-sources.md`, which the realtime slice builds on.
- [x] Fold what else holds of `docs/2026-10-23-great-britain-capture.md` into `docs/motis.md`, and
      delete it.
- [x] Decide whether `notebooks/realtime_share/side_by_side.py` stays, and delete it if the new
      notebook covers what it shows.
  - Both side-by-side notebooks went, at the user's choice on 2026-12-10. Each read landing, which
    the drains had emptied, and Observations keeps what each showed.
- [ ] Fold what holds of `docs/2026-11-15-maplibre-tile.md` into `docs/web.md` and
      `docs/medallion.md`, as its header directs, and delete it.
- [ ] Run `just test-no-docker` before every commit. The user runs `just test`.
