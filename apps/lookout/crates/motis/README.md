# motis

Trains near where a device has been, or across one country or region: poll a Motis server for the
trips there, or predict them from its timetable, keep every answer, and derive from them one row
per scheduled leg and one train session per trip. `motis_follow_gps` polls around recent GPS fixes.
`motis_poll_area` polls one country or region, named by its ISO 3166 code, such as `DE` or `DE-TH`,
and `motis_predict_area` predicts one.

[motis.md](../../docs/motis.md) covers what the server and the feed behind it can answer;
[medallion.md](../../docs/medallion.md) covers the layers the three stages write.

## The three stages

A **poll** has two parts: one decides where to look, and the other captures what Motis shows
there. Near recent GPS, the first reads the newest queued telemetry samples, keeps the GPS fixes
younger than its lookback, and holds them in a rolling window pruned by age. The area it names is
the window's own bbox scaled about its centre, so a train just off the trace still comes back.
While the window is empty it names no area, and nothing is captured. Over a fixed country or
region, the first names the same area at every poll: its Overture shape. The capture queries Motis
over the bounding box of the area it is given, whatever decided it, and keeps the legs that touch
the area.

The **capture log** takes what a poll saw, one file per poll, verbatim: the times as instants and
the polyline as the encoded string the server sent. Nothing is rewritten, so overlapping polls
each keep their own view of a leg.

The **ingest** collapses those to one row per leg, the newest capture winning so that realtime
corrections survive, and decodes each polyline into geometry. A leg is written under the country
it starts in, since that fixes the zone its projected geometry is measured in; a leg starting
outside every country the store knows is counted and left unwritten.

## A train as a session

The ingest also derives one train session per trip, from the same collapsed legs. A train session
is shaped as a recorded session is, so whatever replays a recorded session replays a train too. Its
samples simulate a device recording on board the train: one every 10 s, as a device
[sends them](../../docs/telemetry.md).

Each sample's `geometry_source` says where its position came from:

- `Stop`: the train at a stop, at a leg's departure or arrival there. A poll states both directly.
- `Interpolated`: every other sample. Between a departure and the next arrival, the train moves
  along the leg's shape at the leg's own speed: the shape's length over the time from departure to
  arrival. Between an arrival and the next departure, it waits at the stop.

A sample falling on a departure or an arrival is one sample, a `Stop`. Each leg's times are its
newest capture's, realtime where Motis had it. Motis gives them to the whole minute, which bounds
how closely any sample places the train.

Each sample's `realtime` says whether its time came from realtime data. It takes the `realTime` flag
of the trip segment the sample lies on, from the `/api/v6/map/trips` endpoint of
[Motis's API](https://github.com/motis-project/motis/blob/v2.11.3/openapi.yaml). Where the flag is
false, the time is the timetable's. A session's `realtime_percentage` is the share of its samples
that are realtime, from 0 to 100. A sample placed by the timetable shows where the train was
planned to be, not where it was. A consumer that takes a session's positions as ground truth
therefore keeps only the sessions whose share reaches a threshold.

A trip's legs are collapsed by the stop each leaves from, the newest capture winning, since a
changed delay moves a leg's departure. The ingest drops a trip it cannot replay, and logs how
many it dropped for each reason:

- `shapeless`: a leg has no shape, and its stops are in one place.
- `arrives_before_departing`: a leg arrives before it departs.
- `overlapping`: a leg departs before the one before it arrives. Each leg's times are its own
  newest capture's. A leg the train has run keeps the times of the last capture to include it,
  and a newer capture of the next leg can bring that leg's departure forward, past the older
  arrival.
- `unplaceable`: the trip starts outside every country the store knows.

A train session is named by a UUID v5 of its source and its trip, and carries both ids where a
recorded session carries its device. It also carries its source's label, such as
`delfi-2026-10-10.route-shapes`, so a query can keep or leave out the captures of one server
setup. A source registered without a label, such as Transitous, leaves it null. Its source's
method, `polled` or `predicted`, lets a query tell captures of the present from captures the
timetable answered for another instant. It leaves out
what only a device reports: altitude, accuracy, speed, heading, and how the recorder opened the
session.

## What counts as a train

Mainline and regional rail, by Motis's own modes: highspeed, long-distance, night, regional-fast,
regional and plain rail. Urban transit and road modes are dropped, so the capture is trains rather
than all transit.

A segment does not carry its operating agency or its train number, so the poller asks the server
for them. It asks once per trip per run, and every later poll seeing that trip reuses the answer.
A remote server sees one request per train rather than one per poll. A trip whose lookup fails is
still captured without those two fields, and is asked about again at the next poll. A segment
without exactly one trip is not captured. Each poll reports both kinds of failure, and the poller
logs them as errors.

## A fall in realtime warns

Each poll logs its realtime share: the share of the legs it captured that Motis marks realtime.
If a poll's share falls below `--min-realtime-share`, the poller logs a warning. A poll that
captures no legs has no share, and never warns. Nor does a poll of fewer legs than
`--min-realtime-legs`, since at night a few trains without realtime decide its share. The poller
carries on either way, since a server that loses its realtime feed still answers from the timetable.

## How long a run lasts

A poller polls at its start and then every `--sample-interval`, and stops once `--sample-duration`
has passed. A poll due at the moment the run ends does not run. On macOS and Linux, the poller
measures both on a clock that stops while the machine sleeps. A run therefore counts only time the machine is awake, and lasts its duration plus however
long the machine slept. Each sleep also delays every later poll by the sleep's length.

A poll that fails, on a full disk or an unreachable server, moves neither the end of the run nor
any later poll. The poller logs the error and writes no file for that poll.

A predictor asks about one window every `--sample-interval` from `--from`, back to back, until the
windows cover `--sample-duration`. A duration ending partway through a window takes that whole
window. It asks for each window as soon as the one before is written, and stops after the last. A
prediction that fails is logged, and the predictor carries on with the next window. It checks no
realtime floor, since a prediction asks the timetable.

## The client

The client is generated at build time from `openapi.json`, the API spec of the Motis version
[`tools/motis-server`](../../../../tools/motis-server/motis.just) pins. After a Motis upgrade,
`just motis-openapi` fetches the matching spec, and the next build regenerates the client from it.

## Testing against a server

One test drives a poll against a live Motis server at the default base URL, and one against a
mock; their names decide which profile runs which, as `.config/nextest.toml` sets out.
[`tools/motis-server/de`](../../../../tools/motis-server/de/Justfile) brings a German server up,
which the live test needs.
