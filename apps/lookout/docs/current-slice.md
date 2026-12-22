# Current Slice: Rationalise Medallion Types

### Target

Make every reader of the store see each column as the type its row type declares.

Silver's files say what its two geometry columns hold. The column named `geometry` holds the
geography, in lat/lon, and `geometry_projected` holds the geometry, in a country's metres. The code
measures the first on the round Earth and the second on a plane, but a file declares both as planar.
[2026-11-02-geography-and-geometry-columns.md](2026-11-02-geography-and-geometry-columns.md) holds
the assessment.

DuckDB reads each dataset through a view that medallion generates from the dataset's row type. The
view converts what DuckDB's Parquet reader drops, such as a duration, which it reads as an integer
of milliseconds. [2026-11-15-duckdb-types.md](2026-11-15-duckdb-types.md) holds the assessment and
the alternatives.

### What `edges` declares

A file stores a line or a polygon as its vertices. GeoParquet's `edges` key states the path between
two vertices:

- **`planar`**, the default: a straight line in coordinate space, with longitude as x and latitude
  as y. On the globe, this is neither the shortest path nor a constant bearing.
- **`spherical`**: a great-circle arc, the shortest path on the Earth's surface.

A point has no edges, so the key changes nothing in a column of points. It applies to the lines and
polygons: train segments, session traces, water crossings, and water bodies.

Silver's lat/lon column leaves the key unset, so a file declares it planar. The code measures the
column with Haversine, a great-circle distance, and so treats it as spherical. A reader that honours
the key computes from the declaration: a planar distance in lon/lat comes out in degrees, and a
planar polygon test runs on the lon/lat grid.

Between two vertices, the arc and the straight lon/lat line separate by about L²·tan(φ)/(8R), for
an edge of length L at latitude φ on an Earth of radius R. At 52°N:

| Edge length | Greatest separation |
| --- | --- |
| 1 km | 2.5 cm |
| 10 km | 2.5 m |
| 100 km | 250 m |

Silver's vertices come from Motis polylines and from GPS fixes about a second apart, so most edges
run tens to hundreds of metres. The metric work reads the projected column, which is planar by
right. The declaration's effect on derived results is therefore small, and the comparison in the
first task group measures it. The gap grows for a long edge, such as a large water body's boundary
or a bbox. A great-circle edge bulges past the box of its endpoints.

The declaration costs reader support. SedonaDB reads a spherical column as a geography, a separate
type, and its source matches geometry-only functions 42 times against 22 for either type. A query
running a geometry-only `ST_` function on the lat/lon column then fails to plan. DuckDB, geopandas,
and lonboard are unchecked. The first task group is therefore a gate.

### Decisions

Decisions taken before starting, as each changes what gets built. Confirmed 2026-12-22.

- **The columns are renamed whether or not the readers allow spherical edges.** `geography` and
  `geometry` name what the code assumes of each column. If a reader refuses spherical edges,
  `medallion.md` records that the file still declares planar ones. Holding the rename until every
  reader accepts spherical edges would tie the names to readers outside this project's control.
- **The rename and the edges declaration share one new version of each dataset.** Each change
  alone makes a new version, and each dataset re-derives from bronze, so one version costs one
  derivation and one move of the readers.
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
  notebooks. Deleting the dataset first keeps the rename to six datasets.
- **A view names a zone by its PROJJSON, not its EPSG code.** DuckDB 2.0.1 knows `OGC:CRS84` by
  name, and refuses `EPSG:25832` unless the spatial extension is loaded. The PROJJSON files
  medallion already bundles need no extension.
- **The GeoArrow-native measurement moves to "SedonaDB 0.5.0 and the arrow generation".** SedonaDB
  0.4.1 refuses every encoding but WKB, and that slice moves SedonaDB. This slice measures the
  dictionary over the WKB, which every reader reads unchanged.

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

- **GeoArrow-native encoding in this slice.** It waits on a SedonaDB release that reads it, as the
  decision above sets out.
- **Loading DuckDB's spatial extension for EPSG codes.** PROJJSON makes it unnecessary. It returns
  if a view needs a function only the extension provides.

#### Open questions

- If spherical edges change a derived dataset, which result is right, and whether a derivation
  changes to match. The comparison in the first group decides.
- Whether the exploration notebooks under `notebooks/evaluation` move to the new versions, or keep
  reading the old ones until those are deleted.

### Tasks

#### Refactors / extensions

- [ ] Delete `train_session_v3` from `medallion-model`: `TrainSessionRowV3`, its entry in `ALL`
      and the silver targets, its declaration snapshot, and its section of the README.

#### Spherical edges on the lat/lon column

- [ ] Pass `Edges::Spherical` to `Metadata::new` in a test copy of `wkb_field`, and assert the
      `edges` key reaches the file's `geo` metadata.
- [ ] Read that file in `multi_engine.rs` with SedonaDB, DuckDB, and georust. Record which `ST_`
      functions the derivations call that each engine refuses.
- [ ] Read the same file with geopandas in `medallion-py`'s tests, and with lonboard in
      `notebooks/maps`.
- [ ] Decide from those reads whether silver declares spherical edges.

#### New versions with `geography` and `geometry`

- [ ] Rename `GEOMETRY` and `PROJECTED_GEOMETRY` in `crates/medallion/src/geo.rs` to the columns
      `geography` and `geometry`, setting `edges` as the first group decided. Overture's
      `geometry` column in bronze keeps its name.
- [ ] Add the next version of each of the six datasets in `medallion-model`, with its declaration
      snapshot.
- [ ] Re-derive each new version from bronze, and compare it with its predecessor, column for
      column.
- [ ] Move the Rust writers and readers of silver to the new versions: `motis`, `recorder`,
      `session_crossings`, `crossings`, and `map`.
- [ ] Move the Python callers: `session-crossings-py`, and the tests of `medallion-py`,
      `evaluation-py`, and `rerun-py`, with the READMEs that name the columns.
- [ ] Move `notebooks/session_crossings/passes.py` and `notebooks/water_crossings/v10.py`, and the
      evaluation notebooks as the open question settles.
- [ ] Delete the predecessors' files and definitions, only after nothing reads them.

#### A dictionary over the WKB

- [ ] Measure the new `train_segment` version's size with Parquet dictionary encoding on both
      geometry columns, against the plain files.
- [ ] Decide from that measurement whether silver writes the dictionary, and set it in the writer
      options in `geo.rs`.

#### DuckDB views

Only after the rename lands, so the views name the new columns.

- [ ] Generate a view per dataset in `ALL` from its row type: `to_milliseconds` for each
      `DURATIONS` column, and `ST_SetCRS` to `OGC:CRS84` for `geography`.
- [ ] Generate a view per country for each dataset with both columns, adding `geometry` set to the
      zone's PROJJSON.
- [ ] Check in `views.sql`, with a test in `medallion-model` that fails when the generated file
      differs.
- [ ] Run every view in DuckDB against a store the test writes, asserting each duration reads as an
      `INTERVAL` and each geometry column's CRS.
- [ ] Read the views in `.claude/skills/choose-predictor/runs.sql`, dropping its `to_milliseconds`
      calls, and load `views.sql` in the skill's query step.

#### Wrap-up

- [ ] Fold what holds of `2026-11-02-geography-and-geometry-columns.md` into `medallion.md`: the
      column names, the `edges` outcome, and the dictionary measurement. Delete the note.
- [ ] Fold what holds of `2026-11-15-duckdb-types.md` into `medallion.md`: the views, where they
      live, and the CRS and pruning findings. Delete the note.
- [ ] Point the durations bullet of `medallion.md`'s column conventions at the views.
- [ ] Run `just test`, `just clippy`, and `just test-python`.

