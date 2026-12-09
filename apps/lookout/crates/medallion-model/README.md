# medallion-model

Every dataset lookout holds, defined once: its layer, its partition key, and its columns.
[The datasets](#the-datasets) says what each one means and why the store keeps it.
[medallion.md](../../docs/medallion.md) describes that layout in prose, and this is it in code, so
a writer and a reader of one dataset agree by referring to one definition rather than each
spelling out a name, a key and a struct of its own.

Everything here is the store's, and all of it depends on arrow. What a device and the store both
hold is [`domain`](../domain/README.md).

## A dataset is a spec and a row type

The columns of a dataset are a row type declared beside its spec. Geometry is the exception: a
geometry column is arrow the writer builds rather than a traced Rust field, so a row type declares
the other columns and the writer appends the lat/lon and projected ones. The list of all the
datasets holds summaries rather than the specs, since a spec carries its layer in its type and
datasets of different layers cannot sit in one array.

A caller that cannot hold a Rust row type — a table built in another language — names a silver
dataset instead, and the name resolves to the definition a Rust writer uses. Only silver datasets
can be named that way, because writing a table replaces what it writes, and silver is the layer a
derivation may replace.

## The datasets

Each dataset has a heading of its own below, saying what a row stands for and why the store keeps
it. The row type beside the dataset's spec gives its columns, and
[medallion.md](../../docs/medallion.md) gives the rules every dataset of a layer follows.
[The pipeline](../../docs/architecture.md#derivation) shows which dataset derives from which.

### Landing

#### `motis_poll_v3`

What one poll of a Motis server saw: each leg, with its polyline as the server sent it, the instant
the poll ran, and the instant it asked about. A poll lands here first, and a drain moves it into
[`motis_segment_v4`](#motis_segment_v4) and [`motis_polyline_v2`](#motis_polyline_v2).
[motis.md](../../docs/motis.md#a-capture-names-the-server-that-answered-it) describes the drain.

### Bronze

Bronze records what arrived, rather than a normalised form of it.

#### `raw_sample`

Every telemetry payload, verbatim, keyed on its md5. The readings below are interpreted from it, so
it holds what a device sent, whatever the interpretation. [The telemetry wire](../../docs/telemetry.md)
describes a payload.

#### `gps_reading_v2`

Each GPS fix a device reported, as its receiver gave it. No fix is judged or grouped yet.

#### `accel_reading_v2`

Each accelerometer reading a device reported. A reading summarises a window of motion rather than
an instant, as [the telemetry wire](../../docs/telemetry.md#an-accelerometer-reading-is-a-window-not-an-instant)
describes.

#### `device_session_v2`

What a device said about itself as recording began: its type, its platform, and its operating
system. The report also starts a session, as
[recorder](../recorder/README.md#what-starts-a-session) describes.

#### `motis_source_v4`

Each Motis server setup a capture came from: the server, its version, its feed, its area, and a
label. [`motis_source_v5`](#motis_source_v5) holds each of its rows as polled, under the same id.

#### `motis_source_v5`

Each Motis server setup a capture came from: the server, its version, its feed, its area, a label,
and its method, polled or predicted. A capture names its source, so every train says which server
answered for it. [motis.md](../../docs/motis.md#a-capture-names-the-server-that-answered-it)
describes what makes one setup a new source, and the two versions of a source's id.

#### `motis_segment_v3`

Every leg each poll saw, repeats included, with its path as a polyline id, from drains that did not
record the instant a poll asked about. [`motis_segment_v4`](#motis_segment_v4) takes its place.

#### `motis_segment_v4`

Every leg each poll saw, repeats included, with its path as a polyline id, and both the instant the
poll ran and the instant it asked about. Polls overlap, so one leg appears many times here.
[`train_segment_v4`](#train_segment_v4) collapses the repeats.

#### `motis_polyline_v2`

Each distinct polyline a capture has seen, once, as the service encoded it. Polyline text is most
of a capture's bytes, so a leg holds an id in its place, as
[motis.md](../../docs/motis.md#polyline-text-dominates-a-capture) measures.

#### `overture_extract`

Point-in-time Overture rows for one country: its rail, its water, and its administrative divisions.
The rows keep the upstream's own shape and layout, so they have no row type here. They keep
whatever columns the release gives them, plus the `extract_id` joining them to
[`extract_manifest_v3`](#extract_manifest_v3). An `ExtractId` is the instant the extract was taken,
in compact UTC. Within an extract, each Overture type lies under its theme and type, which
`OvertureType` names, so every crate that reads an extract finds a type in the same place.
[overture.md](../../docs/overture.md) describes taking an extract.

#### `extract_manifest_v3`

One row per extract taken: when, from which Overture release, for which country, and within which
bounds. A store can hold the manifest without the rows, and filling bronze in takes every extract
it records.

Its bbox is four bounds — `xmin`, `ymin`, `xmax`, `ymax` — rather than a geometry column in a
Simple Features encoding. It is provenance, answering "what was this restricted to", which
comparing numbers settles. It is also the upstream's own shape:
[an extracted row](../../docs/overture.md#every-row-carries-its-own-bbox) carries a bbox of the
same four bounds beside its geometry, so both are read the same way.

### Silver

#### `session_v3`

A journey a device recorded: a contiguous run of its samples, from a start to the last sample
before a long enough silence. It carries the thresholds that split it, so it stays interpretable
after the defaults change. [recorder](../recorder/README.md#a-session-is-a-contiguous-run-of-samples-from-one-device)
describes the split.

#### `session_sample_v3`

Each GPS fix of a [recorded session](#session_v3), in time order. Every fix is kept, and a
doubtful one is flagged rather than dropped, as
[sessions keep every sample](#sessions-keep-every-sample-and-flag-the-doubtful-ones) explains.

#### `train_segment_v4`

One row per scheduled leg a capture saw, its newest capture winning, so a realtime correction
survives. Only the modes [motis](../motis/README.md#what-counts-as-a-train) counts as trains are
kept. [motis.md](../../docs/motis.md#a-legs-identity-is-its-source-trip-departure-stop-and-scheduled-departure)
sets out what makes two captures one leg.

#### `train_session_v3`

A train's trip, shaped as a [recorded session](#session_v3) is, as derived before a session
carried its source's method. [`train_session_v4`](#train_session_v4) takes its place.

#### `train_session_v4`

A train's trip, shaped as a [recorded session](#session_v3) is, so whatever replays a recorded
session replays a train too. One trip from one source is one session. Its realtime percentage says
how much of it places the train where it was, rather than where it was planned to be. Its source's
label and method say which server setup captured it, and whether the captures were polled or
predicted. [motis](../motis/README.md#a-train-as-a-session) describes the derivation.

#### `train_session_sample_v3`

The positions of a [train session](#train_session_v4), as a device on board would have recorded
them. They stand in for the vehicle positions that
[no German open feed provides](../../docs/motis.md#there-is-no-vehicle-position-from-any-german-open-feed).
Each says whether it was placed at a stop or along the leg's shape, and whether its time is
realtime.

#### `water_crossing_v2`

Each place a stretch of track crosses a body of water, taken from an Overture extract. These are
the points of interest a device alerts on.
[A crossing carries how it was collapsed](#a-crossing-carries-how-it-was-collapsed-because-that-defines-it)
says what makes one crossing. The [water crossings notebooks](../../notebooks/water_crossings/)
derive it.

#### `session_crossing_v3`

The ground truth for [recorded sessions](#session_v3): each time a session passed a water
crossing. [session_crossings](../session_crossings/README.md#a-crossing-is-passed-when-a-sample-comes-near-it)
states the rule that decides a pass, and its known failure.

#### `train_session_crossing_v1`

The ground truth for [train sessions](#train_session_v3), which an evaluation scores a predictor
against. [session_crossings](../session_crossings/README.md#train-sessions) describes how it
differs from a recorded session's.

### Gold

Each dataset here holds the rows of evaluation runs, one partition per run.
[evaluation.md](../../docs/evaluation.md) sets out what a run measures, and why.

#### `evaluation_run_v6`

One row per run: the predictor and its settings, the code it was built from, and a fingerprint of
each dataset it read. The same settings over the same code and data identify the same run, so gold
holds a run once.

#### `evaluation_session_v3`

Each session a run replayed, numbered in route order, with how much of it was scored. The number
names a session in the run's other datasets in place of its id.

#### `evaluation_episode_v1`

Each stay of a crossing within the predictor's reach, holding the states the predictor moved
through and the time between them. Episodes and [compact outcomes](#evaluation_outcome_v3) store a
run in about a quarter of the bytes of one row per transition, as
[the gold layer](../../docs/medallion.md#gold) sets out.

#### `evaluation_outcome_v3`

What each notification and each miss came to: credited, a repeat, a false alarm, unscored, or a
miss. Its times are offsets from the session's start, which keeps a run's rows small.
[Scoring a notification](../../docs/evaluation.md#scoring-a-notification) defines each outcome.

#### `evaluation_summary_v3`

A run's [measures](../../docs/evaluation.md#measures), each with its
[interval](../../docs/evaluation.md#intervals). A report compares runs by these rows.

#### `evaluation_skew_v2`

Given an online pass detector, how its passes compare with the ground truth's: how many it saw,
how many of its visits match no pass, and how far apart in time they lie.
[Online and offline passes](../../docs/evaluation.md#online-and-offline-passes) describes both.

#### `evaluation_split_v1`

Given a split, the counts its checks compared, so a run keeps the evidence that its split held.
[Checks of a split](../../docs/evaluation.md#checks-of-a-split) describes each check.

#### `evaluation_transition_v1`

Each change in a crossing's state within a session: the table a step of a run works on. A run
stores its transitions as [episodes](#evaluation_episode_v1), and `transition_rows_of` rebuilds this
table from them.

#### `evaluation_outcome_v2`

Each outcome with its instants: the table a step of a run works on. A run stores its outcomes as
[`evaluation_outcome_v3`](#evaluation_outcome_v3), and `outcome_rows_of` rebuilds this table from
them.

## Sessions keep every sample and flag the doubtful ones

What counts as a usable sample is a threshold of whoever is reading — a ground truth and a
predictor are entitled to disagree — so these datasets carry the columns a filter needs and leave
the line to the consumer. `implied_speed_mps` is the clearest case: a value far above what the
vehicle could do marks a bad sample, and the column reports it rather than the store acting on it.
It is absent on a session's first sample, which has no previous one to step from.

A session is closed only in the sense that no later sample has been recorded yet, so `ended_at` on
the most recent one moves as more arrive. `seq` counts a sample's place in its session from zero,
and a sample is identified by `(device_id, t)`, the identity it was deduped from bronze on. A
sample carries `device_id` as well as its session's id, so a partition of samples reads without
joining back.

## A crossing carries how it was collapsed, because that defines it

A crossing is the collapsed representative of the parts a stretch of track and one body of water
overlap in — a bridge is one crossing, not one per span — so a row carries its own overlap, the
total over the parts merged into it, and how many parts those were. `frac` says where along the
named segment it sits, from 0 at the start to 1 at the end. `track_id` is the connected stretch of
physical track, named canonically from its own members rather than by a label a run assigned;
`overture_rail_id` is the upstream segment the representative part lies on, one of possibly
several making up the track.

The columns saying how close two parts had to be to merge, and the shortest overlap the run kept,
travel with the row. Unlike the sessions, where a threshold belongs to whoever is reading: two
runs that collapsed differently do not agree on what a crossing *is*, and a ground truth and a
prediction counting different things cannot be compared. Changing how the collapse works therefore
means rebuilding the dataset.

A crossing carries both of its names, and each identifies it on its own: the store's, and the four
bytes a device holds instead. A compact id shared by two crossings is one a device could not tell
apart, so it is refused here rather than at the buffer that packs it.

## What the tests hold steady

Tracing the schema from Rust types means a change to a type changes the stored columns.
`declaration.rs` snapshots each dataset's declaration, so such a change fails the tests and goes
to the review [medallion's README](../medallion/README.md#each-datasets-declaration-is-snapshotted)
describes. The other tests assert the properties a reader depends on: that a dataset's identity
cannot collide or drift, that only what the store permits to be replaced is replaceable, that a
column a row type calls an instant really is one, and that the values readers join and filter on
keep the type they are stored as. Each test is named for the property it holds, so a failure reads
as the rule that broke.
