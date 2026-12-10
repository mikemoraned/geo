# Pipeline

How an observation reaches the store, and what is derived from it. The store's own layout,
formats and rules are in [medallion.md](medallion.md); this is what fills it.

## Capture

A phone runs the recording page that the `server` crate serves from fly.io. The page samples GPS
and accelerometer, and sends timestamped JSON over a websocket, in the format of [the telemetry
wire](telemetry.md). Only a signed-in device can open the page or the websocket. The server starts
with one of two stores. Under `--store redis`, it `LPUSH`es each sample onto an Upstash redis list,
and keeps passkeys and sessions in the same redis. Under `--store in-memory`, it logs each sample
rather than queueing it, and keeps passkeys and sessions in memory until it restarts. Production
runs the redis store, and `just serve` runs the in-memory one.

The queue is a landing format, not an archive. `recorder` drains it into the bronze
telemetry datasets — the verbatim payload alongside the readings interpreted from it — and
draining is destructive, so what has not been drained is the only copy.

The other two bronze writers pull rather than receive. A Motis poller queries a Motis server,
either for trains near recently logged positions or for every train in one country or region. A
Motis predictor asks the server's timetable about every train in one country or region over a span
of time, one window after another. Each appends every capture to a capture log; see
[motis.md](motis.md). A train runs through many captures, so the same scheduled leg is captured
many times over. A capture is what one poll or prediction saw, and collapsing those into one row
per leg is silver's work.
`extract` takes point-in-time Overture extracts of a country's rail, water, and administrative
divisions; see [overture.md](overture.md). A store commonly holds the manifest rather than the
rows, so filling bronze in takes every extract the manifest records, each from the release its own
row names, and skips the ones whose rows are already there. One extract covers one country, so
filling in the newest alone would leave every other country without areas.

## Derivation

Silver is derived from bronze, and gold from silver. Each derivation replaces what it
produces, so any of them can be re-run over unchanged input to the same result.

```
bronze telemetry       ──sessionise──────▶ session_v3, session_sample_v3
bronze motis log       ──motis_ingest────▶ train_segment_v4, train_session_v4,
                                           train_session_sample_v3
bronze overture        ──notebook────────▶ water_crossing_v2
session_v3 + crossings ──match_crossings─▶ session_crossing_v3
train_session_v4 +
  crossings            ──match_crossings─▶ train_session_crossing_v1
water_crossing_v2      ──pack_crossings──▶ gold crossings.pointset, crossings.json
session_crossing_v3 +
  session_sample_v3 +
  water_crossing_v2 +
  bronze overture      ──pack_map────────▶ gold map.pmtiles
train_session_v4 +
  train_session_sample_v3 +
  train_session_crossing_v1 +
  water_crossing_v2 +
  bronze overture      ──evaluate────────▶ gold evaluation_run_v6, evaluation_session_v3,
                                           evaluation_episode_v1, evaluation_outcome_v3,
                                           evaluation_summary_v3, evaluation_skew_v2,
                                           evaluation_split_v1
```

[medallion-model](../crates/medallion-model/README.md#the-datasets) says what each dataset in the
graph means.

Two properties of that graph matter more than the order:

- **An Overture extract is a prerequisite for the observation derivations, not only for the
  crossings.** A session and a train leg are each placed in a country, and the country
  decides the projected CRS their geometry is written in. The areas come from each country's
  newest extract, so an observation in a country with no extract is reported as unplaceable
  rather than derived, and a store with no extract at all derives no silver.
- **The crossings half is the slow half.** Intersecting a country's rail against its water is
  the longest step in a rebuild, and its result changes only when the extract or the collapse
  tuning does. Re-deriving sessions after a drain does not require re-deriving it.

Gold is read by a build rather than by a query: the crossings are compiled into the device's
firmware and fetched by a browser, and the sessions are fetched by a browser. A checkout
cannot re-derive either, so the versions in use are committed — see
[medallion.md](medallion.md).

An evaluation run is also gold, and is read by a query. It records how a predictor scored against
the silver of its day, which a later re-derive can change, so every run is committed as well.

## Languages

**Rust derives; Python reads.** Every derivation that writes the store is Rust, or is a
notebook writing through the Rust implementation — there is one implementation of the silver
format and no second one to keep in step. Python reads: the rerun runner replays a recorded
session through the predictor, and notebooks explore the store.

The one exception proves the rule. The water crossings derivation stays a marimo notebook,
because the work is spatial SQL and iteration on it is visual, but its write goes through
the `lookout_medallion` extension module rather than through a python parquet writer.

## Consumers

The rerun runner replays a session's samples through the predictor, and draws where the
session went against the crossings the predictor expected it to reach; see
[`crates/platform/rerun-py`](../crates/platform/rerun-py/README.md). The M5 device holds the
gold point set in flash and scans it against each GPS fix; see [device.md](device.md). A
browser runs the same core compiled to WebAssembly, fetching the crossings rather than carrying
them. A kiosk also fetches the map, reading the sessions it replays from the map's tiles and
drawing them over the rail and water the crossings name; see [web.md](web.md). Every page
showing the predictor reads the map's rail around the fix as well, which the core shows beside
its crossings.

## Secrets

The redis URL is the only secret. Checked-in `deploy/*.env` files hold `op://` references
rather than values; local runs wrap the binary in `op run`, and deploys push the resolved
value with `fly secrets set`.
