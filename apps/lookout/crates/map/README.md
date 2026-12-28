# map

Packs the map a kiosk draws and replays into one [PMTiles](https://docs.protomaps.com/pmtiles/)
file: the sessions worth replaying, and the rail and water that the water crossings name. Beside
it goes `journeys.replays`, the same sessions packed for the M5 board.

```sh
just gold-pack-map                                         # defaults, run from apps/lookout
just gold-pack-map --medallion-root <store> --output <dir>
just kiosk-map                                             # copy the adopted version to static
```

`pack_map` chooses the sessions as the session crossings' gold derivation does, by
`--min-crossings` and `--max-sessions`. `gold-pack-map` adopts what it packs in `map.version`.

## The layers

| Layer | Geometry | Zoom levels | Attributes |
| --- | --- | --- | --- |
| `route` | one line per session | 0–12 | `session`, `crossings`, `samples_zoom`, `min_lon`, `min_lat`, `max_lon`, `max_lat` |
| `samples` | one point per sample | 6 only | `session`, `seq`, `t`, `lat`, `lon`, `alt`, `acc`, `speed`, `heading` |
| `rail` | each rail segment a crossing names | 7–12 | `class` |
| `water` | the union of the water areas the crossings name, and each water line they name | 7–12 | none |

A reader lists the sessions from `route` at the file's lowest zoom level, then reads a session's
samples from the `samples` tiles covering its bounding box at `samples_zoom`. A sample's values
are attributes rather than its position, since a tile quantises a position to its grid. A sample
near a tile's edge also appears in the neighbouring tile's buffer, so a reader keeps one per
`seq`. `tippecanoe` drops a null attribute, so a reader takes a missing one as null.

The samples sit below the base map's lowest zoom level, so reading a session fetches no rail or
water.

The browser's predictor element reads the `rail` and `water` layers, each at zoom level 12, from
the tiles covering the box its core asks for. [`tippecanoe`](https://github.com/felt/tippecanoe)
cuts a feature at a tile's edge and carries it on into the tile's buffer, so the pieces from
neighbouring tiles overlap there. A line drawn from overlapping pieces needs no join. Overlapping
areas would draw twice under a fill that is not opaque, so the core unions the water areas it is
sent.

## Ring winding

A tile winds its polygons as the [MVT
specification](https://github.com/mapbox/vector-tile-spec/blob/master/2.1/README.md#4344-polygon-geometry-type)
requires. An exterior ring has a positive area by the surveyor's formula in tile coordinates, and
a hole a negative one. A tile's y axis points down, so an exterior runs clockwise on the ground.
[MapLibre Tile](https://maplibre.org/maplibre-tile-spec/specification/v1/) keeps the same rule,
and lets a decoder rely on it. A ring that encloses no area winds either way.

The data the map is packed from winds the other way, by the right-hand rule of
[RFC 7946](https://datatracker.ietf.org/doc/html/rfc7946#section-3.1.6). The browser's tile
reader keeps each polygon's winding from its tile. It groups a multipolygon's rings into polygons
by that winding, since the decoder returns them as one list. The core rewinds each polygon as it
arrives.

## Where the base map comes from

The rail and water are the features the water crossings name, whole, across every country. Each
crossing names its rail segment and water feature by their Overture ids, and the extract it was
derived from. `pack_map` joins each country's crossings to that extract's segments and water on
both ids, so a feature is read from the extract its crossing came from. A crossing naming a
feature its extract lacks stops the pack.

Overture's water areas overlap, and neighbouring countries' extracts can hold the same feature.
`pack_map` therefore merges every country's named water areas into one set of polygons with
[`geo`'s `unary_union`](https://docs.rs/geo/0.32.0/geo/algorithm/bool_ops/fn.unary_union.html), and
writes each polygon as a feature of its own. A water line passes unchanged. A merged polygon stands
for many features, so the layer carries no attributes. The union moves each coordinate by about
10⁻¹⁰ degrees, far below the tile grid.

## The replays the board carries

The board builds `journeys.replays` into its firmware from the version `map.version` names, so it
replays the sessions the web kiosk replays. The board has no decoder for PMTiles or MapLibre Tile,
so the file holds the samples as packed columns, read in place from flash.
[`platform-core`](../platform-core/README.md)'s `replay` module defines the layout once. This crate
writes the file through it, and the board reads it through it.

Every number is little-endian:

| Offset | Holds |
| --- | --- |
| 0 | `RPLY` |
| 4 | the layout's version, a `u32`, now 2 |
| 8 | the number of journeys, N, a `u32` |
| 12 | each journey's number of samples, a `u32` each |
| 12 + 4N | each journey's start, as milliseconds since the Unix epoch, an `i64` each |
| 12 + 12N | six columns, each holding every sample, journey after journey |

The columns hold, in order, a sample's milliseconds since its journey's start as a `u32`, then its
latitude, longitude, speed, heading, and accuracy as `f32`. NaN marks a missing reading. A
journey starts at its first sample, so that sample's offset is 0. A column starts on a four-byte
boundary, so the board casts its bytes where they lie.

`pack_map` refuses a session it cannot pack whole: one with no samples, or one with a sample more
than a `u32` of milliseconds, about 49 days, after its start. The reader refuses a journey with no
samples, one whose start is not a time, one whose samples go back in time, and a position off the
globe. Six sessions of 2,632
samples pack to 63,252 bytes.

## How the file is made

`pack_map` writes the features as newline-delimited GeoJSON, each with its layer and zoom range in
a `tippecanoe` member. [`tippecanoe`](https://github.com/felt/tippecanoe) tiles
them into an MVT PMTiles file in a temporary directory, keeping every feature at every zoom level.
[`mlt convert --profile web`](https://github.com/maplibre/maplibre-tile-spec) re-encodes that as
[MapLibre Tile](https://maplibre.org/maplibre-tile-spec/) into the output. Both tools are in
`just prerequisites`.

## Size

Over five sessions, 5,920 rail segments, and 4,779 water areas and lines, the file is 12.8 MB at
maximum zoom level 12. Each further zoom level adds about 60%. A client fetches single tiles
through range requests, so the total costs only the copy committed to git:

| Zoom level | Tiles | Median tile | Largest tile |
| --- | --- | --- | --- |
| 0–5 | 13 | 0.4 KB | 0.8 KB |
| 6 | 2 | 66.2 KB | 107.6 KB |
| 7 | 39 | 11.2 KB | 29.5 KB |
| 9 | 403 | 2.4 KB | 52.6 KB |
| 12 | 11,684 | 0.2 KB | 54.5 KB |
