# Geometry and geography columns in silver

*Assessment of 2026-11-02, revised 2026-12-23. The evidence is the store's files, an Overture extract
in bronze, this repo's code and tests, and the sources linked at each claim. Whatever survives
belongs in [medallion.md](medallion.md), and the rest goes stale.*

This doc covers which standard terms fit silver's two geometry columns, and whether the lat/lon
column declares spherical edges. It also covers where the store's readers are heading, and whether
the code can measure distances on a plane. It is for whoever picks up the slice "Rationalise
Medallion Types", or a later slice on spherical edges, GeoParquet 2.0, or planar distances.

## The terms in the standards

Each standard that governs silver's files separates a geometry from a geography by its edges, the
path between two vertices. The coordinates do not decide it.

- **PostGIS.** "The basis for the PostGIS geometry data type is a plane. The shortest path between
  two points on the plane is a straight line." A geometry can hold lat/lon. The geography type uses
  "great circle arcs as the "interpolation line" between two points". It has "fewer functions
  defined on GEOGRAPHY than there are on GEOMETRY".
  [Section 4.3 of the PostGIS manual](https://postgis.net/docs/using_postgis_dbmanagement.html#PostGIS_Geography)
  holds all three statements.
- **GeoJSON.** "A line between two positions is a straight Cartesian line, the shortest line between
  those two points in the coordinate reference system". That system is WGS 84 lon/lat, and the RFC
  adds that the line "may markedly differ from the geodesic path".
  [RFC 7946, section 3.1.1](https://www.rfc-editor.org/rfc/rfc7946#section-3.1.1)
- **Parquet.** Format 2.11.0 added two native types, the logical types `GEOMETRY` and `GEOGRAPHY`.
  `GEOMETRY` holds WKB "with linear/planar edge interpolation". `GEOGRAPHY` holds WKB "with an
  explicit (non-linear/non-planar) edge interpolation algorithm": `SPHERICAL`, `VINCENTY`,
  `THOMAS`, `ANDOYER`, or `KARNEY`.
  [Parquet's geospatial types](https://parquet.apache.org/docs/file-format/types/geospatial/)
- **GeoParquet.** Version 2.0.0, released on 5 November 2026, requires the native types. Its `edges`
  key is `planar` by default, or `spherical`, or one of the four ellipsoidal algorithms
  ([the 2.0.0 specification](https://github.com/opengeospatial/geoparquet/blob/v2.0.0/format-specs/geoparquet.md)).
  Its guidance for plain Parquet files ties the name to the edges: "If the column is named
  "geometry" then the edges must be "planar". If the column is named "geography" then the edges
  must be "spherical"."
  [Compatible Parquet](https://github.com/opengeospatial/geoparquet/blob/v2.0.0/format-specs/compatible-parquet.md)
- **Iceberg.** Version 3 has a `geography` type, parameterised by a CRS and an edge algorithm. These
  default to `OGC:CRS84` and spherical. [The Iceberg specification](https://iceberg.apache.org/spec/)

A lat/lon column with straight edges is therefore a geometry under each standard. A geography is a
separate type: its edges follow the Earth's surface, and a reader applies a separate set of
functions to it.

## Why Overture names its lat/lon column `geometry`

Overture's files declare the column a planar geometry, twice. The `segment` file of release
`2026-07-22.0`, held in bronze, carries:

- GeoParquet 1.1.0 metadata, with `geometry` as the primary column, and no `edges` or `crs` key. The
  column is therefore planar, in `OGC:CRS84`.
- The native type `GEOMETRY`, with no CRS, which defaults to `OGC:CRS84`. The type has planar edges
  by definition.

Overture's schema defines the type as a "GeoJSON geometry value"
([Geometry types](https://docs.overturemaps.org/schema/reference/system/geometric/)). GeoJSON names
that member `geometry`, and draws its edges straight in lon/lat. Overture's documentation states no
edge model and gives no reason for the name. Its files follow the standards: lon/lat coordinates
with straight edges make a geometry.

## What silver holds

| Column | CRS | `edges` in the file |
| --- | --- | --- |
| `geometry` | `OGC:CRS84` | Unset, so planar |
| `geometry_projected` | A country's zone, such as `EPSG:25832` | Unset, so planar |

The code treats the lat/lon column in two ways:

- **It measures between positions on a sphere.** The predictor and the evaluation's oracle take the
  Haversine distance between two points. A distance between positions says nothing about edges.
  PostGIS measures a geometry the same way: `ST_DistanceSphere` "Returns minimum distance in meters
  between two lon/lat geometries using a spherical earth model"
  ([ST_DistanceSphere](https://postgis.net/docs/ST_DistanceSphere.html)).
- **It places points along edges on great circles.** Sampling places a train between two vertices
  of its leg, on the great circle through them. Densifying a line for the device inserts points
  along great circles, at most 200 m apart. Both read an edge as spherical, where the file declares
  it planar.

A reader that follows the file places such a point on the straight lon/lat line instead. The two
lines separate by about L²·tan(φ)/(8R), for an edge of length L at latitude φ on an Earth of radius
R. At 52°N:

| Edge length | Greatest separation |
| --- | --- |
| 1 km | 2.5 cm |
| 10 km | 2.5 m |
| 100 km | 250 m |

Silver's vertices come from Motis polylines and from GPS fixes about a second apart. Most edges run
tens to hundreds of metres, so the gap is centimetres.

The code and `medallion.md` call the lat/lon geometry a "geography": `GeographyRow`,
`write_geography_rows`, and the statement "The lat/lon column holds a row's geography". This follows
PostGIS's sense of measuring on the round Earth, not the standards' sense of a type whose edges
follow it. The column name `geometry` already matches the standards. The word "geography" in the
code and docs departs from them.

## Declaring spherical edges

Tests on 2026-12-23 wrote the lat/lon column with `edges: spherical`, and read it with each reader.
Commit `4591d99b` holds the tests, in `multi_engine.rs` in `medallion` and in
`test_spherical_edges.py` in `medallion-py`. A later commit removed them, since silver keeps planar
edges. A script tested lonboard, since no test environment holds it.

| Reader | Reads the column as | Result |
| --- | --- | --- |
| SedonaDB 0.4.1, as silver builds it | A geography | `ST_AsBinary`, `ST_X`, and `ST_Y` work. `ST_Intersects`, `ST_Distance`, and `ST_Length` fail with "No kernel matching arguments". |
| DuckDB 2.0.1 | `GEOMETRY` | Unchanged. DuckDB ignores `edges`. |
| geopandas 1.2.1 | A planar geometry | It warns that it ignores spherical edges. |
| lonboard 0.16.0 | A planar geometry | It draws the column, and reports nothing about edges. |
| georust | WKB | Unchanged. |

The derivations and the notebooks apply only `ST_AsBinary`, `ST_X`, and `ST_Y` to the lat/lon
column through SedonaDB, so none of them fails.

The SedonaDB failures come from silver's build. SedonaDB's geography kernels sit behind its
`s2geography` cargo feature, which is off by default and off in silver. SedonaDB 0.4.0 rewrote "most
operations using s2geography"
([SedonaDB 0.4.0](https://sedona.apache.org/latest/blog/2026/06/19/sedonadb-040-release/)). It lists
31 functions on s2geography, among them `ST_Intersects`, `ST_Distance`, `ST_Length`, `ST_DWithin`,
and `ST_LineLocatePoint`. The feature builds Google's s2geometry with CMake, against an installed
abseil and OpenSSL. SedonaDB links into the derivation crates and the Python extensions, and not
into the server.

Every other reader ignores the declaration. A spherical declaration today therefore improves no
reader's answer, and takes the measures away from SedonaDB as silver builds it.

## Where the readers are heading

Geography is arriving in each reader as a type of its own, beside geometry:

- **DuckDB** merged a core `GEOGRAPHY` type on 17 November 2026
  ([#28092](https://github.com/duckdb/duckdb/pull/28092)). DuckDB 2.0.1, the latest release,
  refuses the type name. With the change, a GeoParquet column with non-planar `edges` reads as
  `GEOGRAPHY`. Its edges are spherical only: "an ellipsoidal edge algorithm declared in a Parquet
  file/Arrow is ignored and read as spherical". It adds one geodetic predicate, the bounding-box
  operator `&&`, and leaves "the rest for extensions". The community extension
  [`geography`](https://duckdb.org/community_extensions/extensions/geography) supplies them, on
  s2geometry.
- **SedonaDB** 0.4.0 holds the s2geography kernels. Its plan for 0.5.0 is "to expand geography
  coverage to include the union of supported geography functions in PostGIS and BigQuery".
- **geopandas** reads spherical edges as planar, with a warning. Support through spherely, a binding
  to s2geometry, is a draft pull request ([#3770](https://github.com/geopandas/geopandas/pull/3770)).
  Geodesic area and length for a geographic CRS become the default in geopandas 2.0
  ([changelog](https://geopandas.org/en/latest/docs/changelog.html)). That change covers
  measurement, not edges.
- **BigQuery and Snowflake** have geography types with spherical edges, as the GeoParquet
  specification records.

Two consequences follow:

- **A spherical declaration becomes a type change in DuckDB.** From the release that carries #28092,
  the column reads as `GEOGRAPHY`, and the two types cast only explicitly. A query that applies a
  `GEOMETRY` function to the column then fails until it casts.
- **The standards add a geography as a type, not as a flag on a geometry.** A spherical declaration
  on the existing column changes its type under every query that reads it. A separate geography
  column, or a dataset version that holds one, adds the type without changing an existing query.

Spherical edges therefore belong in a later slice. That slice starts when a derivation needs a
predicate or a measure along lat/lon edges, and the readers in use carry geography functions for it.

## GeoParquet 2.0 and the native types

GeoParquet 2.0 is a separate question from edges. Silver writes GeoParquet 1.1 metadata over plain
`BYTE_ARRAY` columns. The [2.0.0 release](https://github.com/opengeospatial/geoparquet/releases)
changes four things that bear on silver:

- A geometry column holds a native type.
- WKB is again the only encoding. The GeoArrow encodings are removed.
- The Parquet `crs` property holds the CRS, and the `geo` metadata restates it.
- A reader reads a file of native types that carries no `geo` metadata.

The release does not say whether a 1.1 file remains valid.

The native types have wide support
([implementation status](https://parquet.apache.org/docs/file-format/implementationstatus/)). Arrow
C++ supports them from 21.0.0, parquet-java from 1.16.0, arrow-rs from 57.0.0, and DuckDB from
1.4.0. polars reads them, and arrow-go supports neither.

- **arrow-rs 57**, silver's writer, writes `GEOMETRY` from a GeoArrow WKB field under its
  `geospatial` feature. A field that declares spherical edges becomes `GEOGRAPHY`. Silver does not
  enable the feature.
- **DuckDB 2.0.1** writes the native type, with the CRS as PROJJSON, when `GEOPARQUET_VERSION` is
  `V2` or `BOTH`. The default, `V1`, writes GeoParquet 1.0 metadata over a plain column.
- **SedonaDB 0.4.0** writes plain Parquet, or GeoParquet 1.0, 1.1, or 2.0.
- **geopandas 1.2.0** reads and writes GeoParquet 2.0.
- **Overture** writes the native type beside GeoParquet 1.1 metadata, the shape DuckDB's `BOTH`
  writes.

The native type carries the CRS where silver's files lack it. A silver file holds its CRS only in the
`geo` metadata. Its stored Arrow schema names the GeoArrow extension without the extension's
metadata. A reader of the Arrow schema alone therefore sees no CRS: lonboard warns "No CRS exists on
data" for every silver file. The native type puts the CRS into the Parquet schema. No test yet shows
which readers take it from there. pyarrow converts a native type to GeoArrow only "if it has been
registered by GeoArrow"
([Arrow 21.0.0](https://arrow.apache.org/blog/2025/07/17/21.0.0-release/)).

GeoParquet 2.0 changes every file silver writes, so it is a slice of its own.

## Encodings and the dictionary

GeoParquet 1.1 allows GeoArrow-native encodings, and 2.0 removes them. A native encoding is
therefore no direction for silver.

A dictionary over the WKB remains open under both versions. It is a Parquet encoding of the
`BYTE_ARRAY` beneath any logical type. Geometry takes most of silver's disk. These figures come from
the captures to 25 October, in dataset versions since replaced:

| Dataset | `geometry` | `geometry_projected` | Other columns |
| --- | --- | --- | --- |
| `train_segment_v4` | 1.81 GB | 3.07 GB | 0.02 GB |
| `train_session_v2` | 0.75 GB | 0.77 GB | 0.01 GB |
| `train_session_sample_v2` | 0.69 GB | 0.71 GB | 1.26 GB |

The 1.70 million rows of `train_segment_v4` hold 26,965 distinct shapes, which repeat within each
file. A dictionary needs no change in any reader, and its saving is unmeasured.

## Measuring distances on a local plane

The device and the evaluation measure lat/lon distances with Haversine, and the evaluation's light
cone with the WGS84 geodesic. The store's derivations measure on the projected column, which is
planar already. Every decision the device makes rests on distances of 5 km or less. Several rest
only on an order or a threshold.

A local plane is the candidate simplification. It places points in metres east and north of a
reference latitude, scaling a longitude difference by the latitude's cosine. Mapbox's
[cheap-ruler](https://github.com/mapbox/cheap-ruler) works this way: it projects "coordinates to a
flat surface that approximates the ellipsoid around a certain latitude".

### What the code measures

| Where | Measure | What the result feeds |
| --- | --- | --- |
| Device, each fix, against all 10,254 carried crossings, twice | Haversine distance | Watching within 5 km, and a pass within 250 m |
| Device, each watched crossing | Haversine distance | Alerting within 1 km, arrival time as distance over speed, and the order nearest first |
| Device, between two fixes | Haversine distance and bearing | Moving beyond 20 m, speed, and heading |
| Device, each watched crossing | Haversine bearing | The light cone's half-width of 45° |
| Device, drawing | Haversine densifying and destination | Segments of at most 200 m, and a box of metres around a centre |
| Host, sampling a train | Haversine length and interpolation | Positions along a leg, as fractions of its length |
| Host, the evaluation | Haversine distance, and geodesic distance and bearing | The oracle's metres, and the light cone's steps |
| Host, the store's derivations | Planar distance on the projected column | Matching samples to crossings, and implied speed |

The device computes in `f32`. A fix arrives once a second, so the device makes about 20,500
Haversine distance calls a second.

### Accuracy

The reference is the WGS84 geodesic, as pyproj computes it. Each figure is the worst over bearings,
from a point at 52°N:

| Distance | Haversine | Local plane on a sphere | Local plane on WGS84's radii | Raw degrees |
| --- | --- | --- | --- | --- |
| 20 m | 0.32% (6 cm) | 0.32% (6 cm) | under 0.001% | 62% |
| 1 km | 0.32% (3.2 m) | 0.32% (3.2 m) | 0.004% (4 cm) | 62% |
| 5 km | 0.32% (16 m) | 0.32% (16 m) | 0.019% (0.96 m) | 62% |
| 50 km | 0.32% (160 m) | 0.45% (223 m) | 0.19% (97 m) | 62% |
| 500 km | 0.32% (1.6 km) | 2.0% (10 km) | 2.1% (10 km) | 62% |

- **Haversine's error comes from its sphere, not from the distance.** It is 0.32% at every distance
  at 52°N, rising from 0.29% at 47.3°N to 0.36% at 58.6°N.
- **A local plane on WGS84's radii beats Haversine up to 50 km**, by a factor of about 17 at 5 km.
  It takes the radii at the reference latitude, as cheap-ruler does.
- **Raw degrees are wrong at any distance.** They overstate an east–west distance by 62% at 52°N,
  and reverse an order: a point 1,200 m north measures nearer than a point 900 m east.
- **`f32` coordinates step about 0.42 m in latitude and 0.065 m in longitude** near 52°N, 13.7°E.
  Below about 130 m, that step is larger than Haversine's error.
- **Bearings agree to a fraction of a degree.** At 5 km, a planar bearing lies within 0.03° of the
  geodesic azimuth, and a Haversine bearing within 0.07°.
- **The projected column, for comparison,** measures within 0.04% at its zone's central meridian,
  and within 0.17% at 6° from it.

### Cost

- **Haversine** makes two sines, two cosines, a square root, and an arcsine per pair, in geo's
  implementation.
- **A local plane** takes one cosine per fix. Each crossing then costs two subtractions, a few
  multiplications, and a square root. A threshold or an order compares squared distances, and skips
  the square root.
- **The ESP32's floating point unit handles single precision only.** ESP-IDF's
  [speed guide](https://docs.espressif.com/projects/esp-idf/en/stable/esp32/api-guides/performance/speed.html)
  states that `double` calculations "are emulated in software and are very slow". The device
  computes in `f32`, so its arithmetic runs on the unit. A sine or an arcsine is a library routine
  on it, not an instruction.
- **No measurement of the time per fix exists.** The count of calls grows with each country the
  device carries.

### For and against

For a local plane on WGS84's radii:

- At the distances the device decides on, it is more accurate than Haversine.
- It takes the trigonometry out of the loop over the carried crossings. An order or a threshold
  needs no square root.
- Linear interpolation in lon/lat places a point on the straight edge the files declare. Sampling
  and densifying on the plane therefore remove the departure "Naming" records as a known issue.

Against:

- No crate in use provides it. geo 0.32 offers Euclidean, Geodesic, Haversine, and Rhumb measures.
  The Rust port, [cheap-ruler](https://crates.io/crates/cheap-ruler) 0.4.0, measures on geo-types
  points, but has had no release since November 2023. Code of the project's own needs agreement
  first.
- Its error grows with distance from the reference latitude. A long line is measured segment by
  segment, each segment with its own reference.
- geo's `Euclidean` on lon/lat looks like the same simplification, and is 62% wrong. A test pins the
  scaling, such as the order of the point 1,200 m north and the point 900 m east.
- Every distance the predictor reports moves, by up to 0.32%. The device's test of its nearest
  crossing, 2.3 km from Dresden, allows 1 m, and the distance moves by up to 7.5 m. Evaluation runs
  before and after the change differ for that reason alone. A local plane on a sphere avoids the
  shift, and keeps Haversine's 0.32% error.

### Assessment

A local plane on WGS84's radii, referenced at the fix, suits every distance the device and the
predictor measure. Raw degrees suit none. The accuracy gain holds without a measurement. The gain in
time on the device is unmeasured, and an optimisation stays only once a measurement justifies it. A
spatial index over the carried crossings, such as a tree, shrinks the device's work another way. A
fix then measures only the crossings near it. A change of measure moves the predictor's outputs, so
it lands with a fresh evaluation run. It belongs in a slice of its own, which measures the time per
fix on the device first.

## Naming

Three ways forward:

1. **Keep both column names, and rename the code's and docs' "geography".** `geometry` stays the
   lat/lon column, as in Overture's files and GeoParquet's guidance. `GeographyRow`,
   `write_geography_rows`, and the "geography" of `medallion.md` take a name for a lat/lon geometry.
   No dataset changes version.
2. **Rename the columns to `geography` and `geometry`.** The lat/lon column then takes the name
   GeoParquet's guidance reserves for spherical edges, while it declares planar ones. `geometry`
   moves to the projected column. A query that reads `geometry` then receives metres where it
   received degrees, with no error, since both columns hold WKB. Six datasets change version, and
   each re-derives from bronze.
3. **Declare spherical edges, then rename.** The tests under "Declaring spherical edges" show what
   each reader does with the declaration.

Option 1 matches the standards at the least cost. It leaves one departure: the file declares planar
edges, and sampling and densifying interpolate on great circles. That departure is a known issue,
recorded where the store's format is described. Measuring on a local plane, as "Measuring distances
on a local plane" sets out, removes it.

## Recommended order

1. Rename the code's and docs' "geography" for the lat/lon geometry, and keep the column names.
2. Record the edges as a known issue: the planar declaration, the great-circle interpolation, and
   the gap at silver's vertex spacing.
3. Measure a dictionary over the WKB.
4. Leave GeoParquet 2.0's native types to a later slice. Leave spherical edges to a slice after
   that one, once the readers carry geography functions.
5. Leave planar distances to a later slice, which first measures the device's time per fix.
