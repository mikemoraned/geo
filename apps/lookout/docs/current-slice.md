# Current Slice: Rationalise Medallion Types

### Target

Make every reader of the store see each column as the type its row type declares.

Silver's files say what its two geometry columns hold. The column named `geometry` holds the
geography, in lat/lon, and `geometry_projected` holds the geometry, in a country's metres. The code
measures the first on the round Earth and the second on a plane, but a file declares both as planar.
[medallion.md](medallion.md) holds what survives of the assessment.

DuckDB reads each dataset through a view that medallion generates from the dataset's row type. The
view converts what DuckDB's Parquet reader drops, such as a duration, which it reads as an integer
of milliseconds. [medallion.md](medallion.md) holds what survives of the assessment.

### What `edges` declares

A file stores a line or a polygon as its vertices. GeoParquet's `edges` key states the path between
two vertices:

- **`planar`**, the default: a straight line in coordinate space, with longitude as x and latitude
  as y. On the globe, this is neither the shortest path nor a constant bearing.
- **`spherical`**: a great-circle arc, the shortest path on the Earth's surface.

A point has no edges, so the key changes nothing in a column of points. It applies to the lines and
polygons: train segments, session traces, water crossings, and water bodies.

Silver's lat/lon column leaves the key unset, so a file declares it planar. Sampling and densifying
place points between two vertices on the great circle through them, and so read the edges as
spherical. A Haversine distance between two positions involves no edge, and reads nothing either
way. A reader that honours the key computes from the declaration: a planar distance in lon/lat
comes out in degrees, and a planar polygon test runs on the lon/lat grid.

Between two vertices, the arc and the straight lon/lat line separate by about L²·tan(φ)/(8R), for
an edge of length L at latitude φ on an Earth of radius R. At 52°N:

| Edge length | Greatest separation |
| --- | --- |
| 1 km | 2.5 cm |
| 10 km | 2.5 m |
| 100 km | 250 m |

Silver's vertices come from Motis polylines and from GPS fixes about a second apart, so most edges
run tens to hundreds of metres. The metric work reads the projected column, which is planar by
right. The difference between the two readings of an edge is therefore centimetres. The gap grows
for a long edge, such as a large water body's boundary or a bbox. A great-circle edge bulges past
the box of its endpoints.

Declaring spherical edges loses SedonaDB's measures. SedonaDB, as silver builds it, reads a
spherical column as a geography, and refuses `ST_Intersects`, `ST_Distance`, and `ST_Length` on it.
The other readers ignore the declaration. The Investigation records each reader.

### Decisions

Decisions taken before starting, as each changes what gets built. Confirmed 2026-12-22, and
revised 2026-12-23 after the readers were tested and the intermediate tables were assessed.

- **Silver keeps planar edges, and the lat/lon column keeps the name `geometry`.** PostGIS,
  GeoJSON, Parquet, GeoParquet, and Iceberg all call a lon/lat column with straight edges a
  geometry. Overture's files declare theirs so. Today, every reader either ignores a spherical
  declaration or refuses measures on it. Once a DuckDB release carries `GEOGRAPHY`, the
  declaration also changes the column's type there. [medallion.md](medallion.md) holds the
  evidence.
- **The code and docs stop calling the lat/lon geometry a "geography".** `GeographyRow`,
  `write_geography_rows`, `ZonedGeometry::geography`, and `medallion.md` use the word for lat/lon
  measured on the round Earth. The standards use it for a type whose edges follow the Earth. A
  lat/lon name, such as `LatLonRow`, says what the value holds without that claim.
- **The edges go into a "Known issues" section of `medallion.md`.** A file declares planar edges,
  and sampling and densifying interpolate on great circles. At silver's vertex spacing the two
  differ by centimetres. The section states when spherical edges are worth revisiting.
- **The generated views live in one checked-in `views.sql`.** A test in `medallion-model`
  generates the file from the row types and fails when the checked-in copy differs, as the
  declaration snapshots do. A DuckDB session loads it with `.read`, and a diff shows each change to
  a view. A file written into the store has no review, and a `medallion-py` function serves Python
  alone.
- **Each dataset gets a view across its countries, and each country a view with its projected
  column.** A column carries one CRS, and the projected column holds a different zone in each
  country. `train_session_v4` reads the lat/lon column alone, set to `OGC:CRS84`.
  `train_session_v4_de` adds the projected column, set to the zone's PROJJSON. This follows the
  store's rule that a read across countries carries no projected column. One view per dataset would
  either drop the projected column, leaving a metric query to read the files, or keep it with no
  CRS.
- **`train_session_v3` is deleted first.** The store holds no files of it, so only the exploration
  notebooks still name it, and their queries already fail. "Demonstrable Behaviour" removes those
  notebooks.
- **A view names a zone by its PROJJSON, not its EPSG code.** DuckDB 2.0.1 knows `OGC:CRS84` by
  name, and refuses `EPSG:25832` unless the spatial extension is loaded. The PROJJSON files
  medallion already bundles need no extension.
- **The GeoArrow-native measurement is dropped.** GeoParquet 2.0 removes the GeoArrow encodings,
  so silver keeps WKB. This slice measures the dictionary over the WKB, which every reader reads
  unchanged.
- **`EvaluationTransitionRowV1` and `EvaluationOutcomeRowV2` become in-memory `Row`s, before the
  DuckDB views.** Gold declares their datasets, but no run stores either, and a view over a dataset
  with no files fails to load. `Row` splits from `DatasetRow`, so that a type can have an Arrow
  encoding without a dataset.
  [medallion.md](medallion.md) and the `medallion` crate's README hold what survives of the
  assessment.

#### Settled since the assessments

Both assessments predate several slices. Checked on 2026-12-22:

- `medallion.md` already states the geography and geometry distinction, and that neither column
  sets `edges`. The projector already pairs each geography with its geometry, through
  `ZonedGeometry`.
- The six datasets holding both columns are now `session_v3`, `session_sample_v3`,
  `train_segment_v4`, `train_session_v4`, `train_session_sample_v3`, and `water_crossing_v2`.
  `train_session_v3` is still declared, but the store holds no files of it. The assessment's sizes
  describe older versions.
- DuckDB 2.0.1's `GEOMETRY` carries a CRS. `ST_SetCRS(geometry, 'OGC:CRS84')` returns
  `GEOMETRY('OGC:CRS84')`, and `ST_SetCRS` also takes a zone's PROJJSON.
- A view over `read_parquet(..., hive_partitioning = true)` keeps partition pruning. A filter on
  `country` and `start_date` through a view of `train_session_v4` read 16.3 kB, and the unfiltered
  count read all 27 files.
- `crates/medallion/tests/multi_engine.rs` already reads one file with SedonaDB, DuckDB, and
  georust, and asserts each engine's CRS.

#### Rejected / deferred

- **Renaming the columns to `geography` and `geometry`.** GeoParquet's guidance reserves the name
  `geography` for spherical edges. The rename would also hand `geometry` to the projected column,
  so a query reading `geometry` would receive metres with no error. A geography column, if silver
  adds one, sits beside `geometry`.
- **Declaring spherical edges.** Every reader but SedonaDB ignores the declaration, and SedonaDB, as
  silver builds it, then refuses the measures. It returns when a derivation needs a predicate or a
  measure along lat/lon edges, and the readers in use carry geography functions.
- **GeoArrow-native encoding.** GeoParquet 2.0 removes it.
- **Loading DuckDB's spatial extension for EPSG codes.** PROJJSON makes it unnecessary. It returns
  if a view needs a function only the extension provides.

### Investigation

#### Reading a spherical column, 2026-12-23

Tests in commit `4591d99b` wrote the lat/lon column with `edges: spherical`, and read it with each
engine.

- **SedonaDB 0.4.1** reads the column as a geography. `ST_AsBinary`, `ST_X`, and `ST_Y` accept it,
  and these are the only functions the derivations and `query_silver`'s callers apply to the
  column. `ST_Intersects`, `ST_Distance`, and `ST_Length` refuse it with "No kernel matching
  arguments". Silver builds SedonaDB without its `s2geography` feature, which holds those kernels.
- **DuckDB 2.0.1** ignores `edges`, and reads the column as `GEOMETRY`, as it reads a planar one.
  `ST_AsWKB` and `ST_SetCRS` accept it. `ST_X` needs the spatial extension for either declaration.
- **georust** decodes the WKB, which `edges` leaves unchanged.
- **geopandas 1.2.1** reads the column as planar, and warns that it ignores spherical edges.
  `test_spherical_edges.py` in `medallion-py` asserted the warning.
- **lonboard 0.16.0** draws the column with `PathLayer` and `viz`, and takes no account of
  `edges`.

A file's `geo` metadata is the only place `edges` and the CRS reach. The Arrow schema the file
stores names the GeoArrow extension but carries no metadata for it. lonboard reads the Arrow schema,
so it warns "No CRS exists on data" for a planar file as much as for a spherical one.

The notebooks' `ST_Intersects`, `ST_Dump`, and `ST_LineLocatePoint` run in DuckDB over Overture's
`geometry` in bronze, which this slice leaves planar.

### Observations

#### A dictionary over the WKB, 2026-12-23

`train_segment_v4` holds 27 files in the local store, 8.17 GB on disk. Each large file holds 12 to
23 rows per distinct shape. Silver's writer starts each geometry column with a dictionary, and
falls back to plain encoding once the dictionary page passes 1 MB. A column of WKB passes it early.

pyarrow 27.0.0 rewrote each file twice, with ZSTD at level 3, as silver writes:

| Dictionary page limit | `geometry` | `geometry_projected` | All columns |
| --- | --- | --- | --- |
| 1 MB, the default | 3.08 GB | 4.91 GB | 8.02 GB |
| 1 GB | 0.29 GB | 0.47 GB | 0.79 GB |

A dictionary that holds every shape cuts the dataset to a tenth of its size. parquet-rs 57.3.3 sets
the limit per column, through `set_column_dictionary_page_size_limit`.

With silver's writer set to a 256 MiB limit on both geometry columns, `motis_ingest` re-derived the
same 3,026,274 rows of `train_segment_v4` into 772 MB, against 7.6 GB before. `train_session_v4`
fell from 2.5 GB to 1.7 GB, and `train_session_sample_v3` from 4.7 GB to 4.0 GB. The largest file's
distinct shapes take 68 MB in one geometry column, which the writer holds until the file closes.

### Tasks

#### Refactors / extensions

- [x] Delete `train_session_v3` from `medallion-model`: `TrainSessionRowV3`, its entry in `ALL`
      and the silver targets, its declaration snapshot, and its section of the README.

#### Spherical edges on the lat/lon column

- [x] Pass `Edges::Spherical` to `Metadata::new` in a test copy of `wkb_field`, and assert the
      `edges` key reaches the file's `geo` metadata.
- [x] Read that file in `multi_engine.rs` with SedonaDB, DuckDB, and georust. Record which `ST_`
      functions the derivations call that each engine refuses.
- [x] Read the same file with geopandas in `medallion-py`'s tests, and with lonboard in
      `notebooks/maps`. A probe script checked lonboard instead, since no test environment holds
      it.
- [x] Decide from those reads whether silver declares spherical edges.
- [x] Remove the spherical-edges tests, since silver keeps planar edges: the `spherical` helper and
      its four tests from `multi_engine.rs`, with the fixture back to one field, and
      `test_spherical_edges.py` from `medallion-py`. Where the research doc and the Investigation
      name the tests, cite commit `4591d99b`, which holds them.

#### The lat/lon geometry named as the standards name it

- [x] Rename `GeographyRow`, `write_geography_rows`, and `write_geography_rows_by_country` in
      `medallion` to lat/lon names, such as `LatLonRow`, with their callers. The row's
      `geography` field became `geometry`, the name of the column it fills.
- [x] Rename `ZonedGeometry::geography`, the `geography` parameters of `Projector`, and the local
      `geography` names in `derive.rs` and `geo.rs` to the same lat/lon name. They became
      `lat_lon`, under a naming convention now stated in `crates/medallion/README.md`. Under the
      same convention, `GeometryRow::geometry` became `zoned`, and the `projected` field of
      `table::Columns` became `geometry_projected`.
- [x] Rewrite the "geography" of `crates/medallion/README.md` and of the geometry section of
      `docs/medallion.md` in the standards' terms.
- [x] Add a "Known issues" section to `docs/medallion.md`: the planar declaration, the
      great-circle interpolation, the gap at silver's vertex spacing, and when to revisit. The
      section leaves out when to revisit, since a spherical declaration gains little and lat/lon
      columns are typically declared planar.

#### A dictionary over the WKB

- [x] Measure `train_segment_v4`'s size with Parquet dictionary encoding on both geometry columns,
      against the plain files.
- [x] Decide from that measurement whether silver writes the dictionary, and set it in the writer
      options in `geo.rs`. The options live in `write.rs`, and only silver sets the limit, since
      bronze's Overture shapes are distinct.

#### Row and DatasetRow

- [x] Split `DatasetRow` out of `Row` in `medallion` and in every row type. `Row` keeps the
      example row, `INSTANTS`, and `DURATIONS`, and `DatasetRow` takes `Layer`, `DATASET`,
      `GEOMETRY`, and `UNIQUE`. Bound the encoding helpers on `Row`, and the reads, writes, and
      targets on `DatasetRow`. `Dated` extends `DatasetRow`.
- [x] Make `Projection` a `Row` whose `Of` is a `Row`, and read projected samples in
      `evaluation-py` through `rows_of` in place of `from_batches`.
- [x] Turn `EvaluationTransitionRowV1` and `EvaluationOutcomeRowV2` into in-memory `Row`s, named
      `EvaluationTransitionRow` and `EvaluationOutcomeRow`. Drop their `DatasetSpec`s, their
      entries in `ALL` and gold's targets, their declaration snapshots, and their README entries,
      and move `test_gold.py` to `evaluation_episode_v1`.

#### DuckDB views

- [x] Generate a view per dataset in `ALL` from its row type: `to_milliseconds` for each
      `DURATIONS` column, and `ST_SetCRS` to `OGC:CRS84` for `geometry`. Landing gets no view: a
      drain empties it, and DuckDB refuses a view over a glob that matches no files.
      `overture_extract` gets none either, since it has no row type.
- [x] Generate a view per country for each dataset with both columns, adding `geometry_projected`
      set to the zone's PROJJSON. A macro per zone, such as `epsg_25832()`, returns the PROJJSON,
      so each zone's 7 kB appears once rather than in every view of its country.
- [x] Check in `views.sql`, with a test in `medallion-model` that fails when the generated file
      differs. The file sits at the app's root, beside `data/`, since its paths are relative to
      the directory DuckDB runs in. A failing test rewrites it, so the next run passes and the
      diff shows the change.
- [x] Run every view in DuckDB against a store the test writes, asserting each duration reads as an
      `INTERVAL` and each geometry column's CRS.
- [x] Read the views in `.claude/skills/choose-predictor/runs.sql`, dropping its `to_milliseconds`
      calls, and load `views.sql` in the skill's query step.

#### Wrap-up

- [x] Fold what holds of `2026-11-02-geography-and-geometry-columns.md` into `medallion.md`: the
      standard terms, how the readers treat `edges`, and the dictionary measurement. Delete the
      note.
- [x] Fold what holds of `2026-11-15-duckdb-types.md` into `medallion.md`: the views, where they
      live, and the CRS and pruning findings. Delete the note.
- [x] Fold what holds of `2026-12-23-intermediate-tables.md` into `medallion.md` and
      `crates/medallion/README.md`: the versions principle, and the rules for `Row`, `DatasetRow`,
      and `Projection`. Delete the note.
- [x] Point the durations bullet of `medallion.md`'s column conventions at the views.
- [x] Review the branch with `/simplify`, from four angles: reuse, simplification, efficiency, and
      altitude. The efficiency review found nothing.
- [ ] Apply the review's findings:
  - [x] In `duckdb.rs`, build a view's directories through `Root::rows_of` and
        `Dataset::partition`, in place of joining the layer, the name, and the `country=` segment
        by hand.
  - [x] In `duckdb.rs`, build the `EXCLUDE` and `REPLACE` clauses through one helper. Have each
        view's `match` return its finished column lists, rather than concatenating vectors.
  - [x] Drop the second import of `Geometry` from the test module of `duckdb.rs`.
  - [x] In `views.rs`, write gold's examples with `write_run`, in place of choosing a partition
        value by key name.
  - [ ] In `views.rs`, take the two points from `domain::places`, with `domain`'s `fixtures`
        feature in `medallion-model`'s dev-dependencies.
  - [ ] In `views.rs`, assert the cross-country view's geometry inside the `LatLonAndProjected`
        arm, rather than matching on the geometry twice. Inline `checked_in`.
  - [ ] In `check_instants_of`, in `medallion-model`'s `lib.rs`, name an in-memory row through
        `std::any::type_name`, in place of a string literal.
  - [ ] Decide whether one registry of row types replaces the five lists kept by hand: `ALL`, the
        declaration test, the instants check, and the views and examples in `views.rs`. The repo's
        Rust rules admit a macro only where a function cannot do the job and the duplication costs
        much. Three of the lists are checked against `ALL`.
  - [-] Write the geometry examples through `write_lat_lon_rows` and
        `write_lat_lon_rows_by_country`. Each call replaces the whole dataset, so a second
        country's write deletes the first's. One call holding both countries breaks the uniqueness
        check on `session_id`.
- [ ] Run `just test`, with Docker running, and `just clippy`.

