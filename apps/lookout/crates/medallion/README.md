# medallion

Paths and writers for the store [medallion.md](../../docs/medallion.md) describes. Every binary
that reads or writes it comes through here rather than joining strings, so the layer names, the
Hive layout and the rules a partition name must meet live in one place. What the layers are for is
that doc's; this is how the store is reached.

## A dataset is a value, and its layer is a type

A dataset is named once, as a spec carrying its name and its partition key, and passed around as
that value, so readers and writers agree on the layout by construction rather than by each
repeating a string. Whoever owns the data defines the datasets themselves, so this crate holds no
list of them.

The layer is the spec's type rather than a field. `DatasetSpec<layers::Bronze>` and
`DatasetSpec<layers::Silver>` are different types, and the operations that rewrite or delete
partitions are implemented for the replaceable layers alone. Code that replaces a bronze partition
does not compile: the method is not there to call. Landing alone lists its files and deletes one, so
a drain can remove a file once bronze holds its rows. Deleting a file takes a value the listing
returned rather than a path, so it reaches nothing outside the dataset.

A dataset's columns are the row type declared beside it. A writer therefore states a schema by
naming its rows, and a reader of a dataset it did not write reads it back through the same type.
Instants are declared as UTC millisecond timestamps in that one place, so no two datasets can
drift apart on how time is stored.

## A row type, and the dataset that stores it

A `Row` is a struct with an Arrow encoding. It gives an example, and names the columns that hold
instants and durations. Code indifferent to where its rows come from takes a `Row`, as `batch`
does.

A `DatasetRow` is a `Row` that a dataset stores. It adds the dataset, the dataset's layer, its
geometry, and its unique columns. Code that reads or writes one version on disk takes a
`DatasetRow`, as `Query::read` does. `Dated` extends `DatasetRow`.

A `Projection` is a `Row` whose columns are a subset of another `Row`'s, which it names as `Of`.
`Read::rows_as` reads a projection of the rows a read covers, and scans only the projection's
columns.

Four rules govern the types:

- A `Row` can live in memory only, and a `DatasetRow` is always a `Row`.
- Where possible, one type is both, and stands for its concept.
- Two `DatasetRow` types stand for one concept only while readers move from one to the next,
  such as during a migration.
- A version suffix belongs on a type tied to one stored version: a `DatasetRow`, or a projection
  of one. A `Row` tied to no stored version carries none.

## A dataset's schema is traced from its row type

A dataset's schema is traced through serde from an example of its row type, so no schema is written
out by hand. Every row type supplies its example through `Row::example`.

The trace reads an example rather than the type alone, since a trace of the type deserialises each
text field from an empty string. A field whose type checks its text refuses an empty string, so a
trace of the type fails. Reading a row back still checks each value, since the example changes only
how the schema is traced.

The trace learns each field's type from the value the example holds there. Two kinds of field need
a particular value:

- **An `Option` holds `Some`.** A field holding `None` shows no type, and the trace fails.
- **An enum whose variants carry no data holds its first variant.**

The enum rule follows from how the trace reads such an enum. For each value, serde hands the trace
its variant's name and its position in the declaration, counting from 0. The trace stores the enum
as text only when it has seen every position from 0 up to the highest one handed to it. An example
holds a single value, so it covers every position only when that value is at position 0. For
example, with `enum Colour { Red, Green, Blue }`:

- An example holding `Colour::Red` covers position 0, so the column is stored as text. `Green` and
  `Blue` need not appear.
- An example holding `Colour::Green` leaves position 0 unseen, and the trace fails with
  `Encountered null only field Green`.

### Adding a dataset

1. Define the dataset as a `DatasetSpec` constant, with a name ending in `_v1` and any partition
   key.
2. Define its row type beside it, with one field per column, deriving `Serialize` and `Deserialize`.
3. Implement `Row` for the row type. Set `INSTANTS` for fields holding instants, and `DURATIONS`
   for fields holding spans of time. A field named in `DURATIONS` holds a `TimeDelta`, serialised
   with `medallion::duration::milliseconds`, or `milliseconds_option` for an `Option<TimeDelta>`.
4. Implement `DatasetRow` for the row type, setting `DATASET` to the dataset. Set `GEOMETRY` for
   rows written with a geometry, and `UNIQUE` for identifying columns.
5. If the dataset is partitioned by date, implement `Dated` to give the date each row is stored
   under.
6. Implement `example`, returning a row that follows the two rules for an example.
7. Call `fields` on the row type in a test. An example that breaks either rule then fails the tests,
   not the first write.
8. Add the row type to the list in `crates/medallion-model/src/declaration.rs`, and to both lists
   in `crates/medallion-model/src/views.rs`: the views, and the examples the DuckDB test writes.
9. Run `just test-no-docker`. The run records the dataset's snapshot, adds its view to
   `views.sql`, and fails once. The next run passes.

## Each dataset's declaration is snapshotted

A dataset's declaration is what its code states about it, as
[medallion.md](../../docs/medallion.md#dataset-versions) defines it. A test in `medallion-model`
records each declaration as an `insta` snapshot. It holds the dataset's layer, partition key, and
unique columns. It also holds the columns its files store, in order, with the variants of each enum
column. `file_schema` lays the columns out with the functions the writers use.

A column holding a newtype lists the hash of each check the newtype runs. `#[hashfn]` on the
check's function computes the hash from its code. The hash covers that function alone, not the
functions it calls, so a helper holding part of a check carries `#[hashfn]` too.

Every newtype a row holds takes one shape, so the test can find it:

- It serializes under its own name: it takes neither `serde(transparent)` nor `serde(into = …)`,
  and a hand-written `Serialize` calls `serialize_newtype_struct`. Arrow and JSON still store its
  inner value.
- It is read through `serde(try_from = …)` or `serde(from = …)`, which calls an inherent `new`
  holding its check.
- `new` carries `#[hashfn]`, even where it accepts every value, so a check added later changes the
  hash.
- The test's list of newtypes names it, with its checks. A row holding a newtype the list lacks
  fails the test.

`just test-rust` and `just test-no-docker` run with `INSTA_UPDATE=unseen`. A snapshot no run has
recorded, such as a new version's, is then recorded on its first run. A changed snapshot fails the
test, and goes to review, by a person or an agent:

1. Run `cargo insta review` to see each change.
2. Accept a change no reader can see, such as a check refactored without changing what it accepts.
3. Reject any other change, and give the dataset a new version under a new name.

A change of meaning leaves the declaration as it was, so the test cannot find one. Where a person
judges one significant, they give the dataset a new version under a new name.

A snapshot stores the declaration as text, so a failure shows how it changed, where a hash would
show only that it did. Tracing a type shows its structure but not what a check does, which is why
each check carries a hash of its code. That hash changes on any edit to the function, a refactor
included, which is why review can accept a change. A snapshot of a check's results over fixed inputs
would change only with its behaviour, but only for the inputs listed.

## Appending never overwrites; deriving always replaces

The immutable layers append. A batch lands in a file named for the instant of the write, at
millisecond precision: a writer that batches — a drain, a backfill — issues several writes in
quick succession, and at second resolution the second would land on the first. A write that would
land on a file already there fails rather than replacing it, since the rows already written are
not this caller's to discard.

A derived partition is one file, whose name never varies, replaced whenever the partition is
derived again.

## A rebuild deletes what it no longer produces

A partition a run produces no rows for is deleted, not left standing. A derived dataset is built
wholesale from its source, so a partition left behind states something the derivation no longer
states, and a reader cannot tell it from a current one. A run therefore has to derive the whole of
what it sweeps: one covering some values of a key would read as a run that produced nothing for
the rest.

Every sweep is bounded by the key it is given, so nothing outside what the dataset itself writes
is ever removed, and a sweep of one level never reaches a partition of another. What a swept
dataset leaves is empty directories, which read as nothing written — the same as a dataset never
written.

## Two ways in, one implementation

A derivation written in Rust hands over rows of a row type; one written in another language hands
over an arrow table. Both go through the same layout, sweep and uniqueness checks, so which
language derived a dataset does not change what is stored.

Either way the caller supplies rows and the definition supplies the rest. The date a row is stored
under is read from the row itself, so a partition key and the column feeding it are paired where
the dataset is defined. A `LatLonRow` holds a row's lat/lon and its country, and the store
derives the row's projected geometry. The zone a country's metres are in is the store's choice, and
deriving it here is what stops a caller projecting into one zone while the file declares another.
A caller that needs those metres itself asks `Projector` for a `ZonedGeometry`, and hands that over
in a `GeometryRow`. Only `Projector` builds a `ZonedGeometry`, and it names the country it
projected for, so the same rule holds and each lat/lon geometry is projected once. Partition values
are read from the columns the layout names, and go into the path rather than the file.

Emptiness has to be said with a table rather than implied by silence. A query matching nothing
still writes a readable, correctly typed file, since a partition holding no rows is an answer. A
table of no rows is a derivation that produced nothing, and sweeps the dataset away; a call with
no batches at all carries no schema to check, and does nothing.

## Geometry, and the CRS it declares

A row has two geometries: its shape in lat/lon, and the same shape in a country's metres. Both
have straight edges, so the standards call both geometries rather than geographies.
[Silver's rules](../../docs/medallion.md#silver) set out the terms.

Both are WKB simple features, with the CRS in the file metadata as PROJJSON. The `geoparquet`
encoder produces that metadata rather than this crate assembling it, so a file conforms to the spec
version that crate implements.

[One projected zone per country](../../docs/medallion.md#silver), chosen here, so a dataset states
which country's geometry it holds and never picks a zone of its own.

A struct whose fields map to a file's columns names each field after its column: `geometry` for
the lat/lon and `geometry_projected` for the country's metres. Any other struct names them
`lat_lon` and `projected`. A field holding both, as a `ZonedGeometry` does, is named `zoned`.

## DuckDB views

`duckdb_view` returns the SQL of a view over a dataset's files, and `duckdb_country_view` the SQL
of a view over one country's partition. `duckdb_zone_macro` returns the SQL of a macro that gives a
zone's PROJJSON, which the country views call.
[Reading in DuckDB](../../docs/medallion.md#reading-in-duckdb) sets out what each view converts.

## Reading the store, and summarising it

A dataset is registered as a table by name, which walks its partition directories and reads its
geometry columns back with their CRS, so a caller expresses what it wants as a query rather than
as file traversal.

A read in Rust can name a row type instead of a table. `Query::read_of_country` returns a `Read` of
that type over one country's partition. `Query::read` returns one over a whole dataset that has no
country level. Each refuses a dataset laid out the other way. A `Read`'s `filter`, `sort`, and `limit` take the engine's own
expressions, and `rows` returns rows of the type, reading only its columns. The engine plans and
runs these operators as it does a SQL query. [What a read
costs](../../docs/medallion.md#what-a-read-costs) sets out what that saves.

A summary answers "is this dataset there, and how much of it" without reading a row: the counts
come from each parquet file's own footer, so the cost is a seek per file rather than a scan.
Nothing in it interprets a dataset's columns, which is what lets one summary cover every dataset —
including those whose partitions hold different schemas, and so cannot be read as one table. A
dataset nothing has written is summarised as holding nothing, so the gaps show alongside the
contents.

## Geometry a scan cannot read

A filtered SedonaDB scan panics on a file that stores native parquet geometry with a struct or list
column ahead of it. Bronze Overture `segment` files have that shape, and so does any fixture copying
a release's column order.

The panic comes from row-group pruning, which reads the geometry statistics a native parquet
geometry column carries. Two functions count columns differently:

- `top_level_column_indices`, in
  [`sedona-geoparquet/src/file_opener.rs`](https://github.com/apache/sedona-db/blob/apache-sedona-db-0.4.1/rust/sedona-geoparquet/src/file_opener.rs),
  collects statistics for each parquet leaf column whose path has one part. A struct or a list has
  only longer paths, so it contributes none.
- `TableGeoStatistics::try_from_stats_and_schema`, in
  [`sedona-expr/src/spatial_filter.rs`](https://github.com/apache/sedona-db/blob/apache-sedona-db-0.4.1/rust/sedona-expr/src/spatial_filter.rs),
  looks the statistics up by arrow field. A struct or a list counts as one field.

Each nested column ahead of the geometry therefore moves the lookup one place past the statistics,
and the scan indexes out of bounds. A file that stores its geometry as plain WKB bytes skips the
pruning, and reads.

Every SedonaDB release up to 0.5.0 panics.
[apache/sedona-db#1430](https://github.com/apache/sedona-db/pull/1430) fixes the panic on `main`,
for the 0.6.0 release.

There are two workarounds:

- **Read the dataset as plain parquet.** `Query::register_at_without_geometry` registers it without
  SedonaDB's geometry handling, so the geometry column arrives as WKB bytes. `medallion::geometries`
  decodes them.
- **Write the geometry first.** A file whose geometry precedes every nested column reads normally.
  Every silver file holds its geometry columns ahead of its other columns, as a workaround until a
  SedonaDB release fixes the panic. A silver
  dataset holding a struct, such as [`train_session_v4`](../medallion-model/README.md#train_session_v4) and its `bbox`, therefore reads with typed
  geometry. A fixture can use this workaround too. Bronze cannot, since it keeps the column order
  of the release it records.

## Where the store is

The default is [the store in the repo the caller is working in](../../docs/medallion.md#root),
found the way cargo finds a workspace. Every CLI takes the same `--medallion-root` to override it,
from one flag defined here.

A gold artefact is a file rather than a dataset, laid out by what it is and by the run that
produced it. Something outside the store holding one has no way to say which run that was, so a
rerun adds a version beside the last rather than replacing it. Wherever that version is named — a
build embedding an artefact, a deploy serving one — the same function the path uses spells it.
