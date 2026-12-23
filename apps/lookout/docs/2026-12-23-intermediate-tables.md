# Intermediate tables, and what a version is for

*Assessment of 2026-12-23. The evidence is this repo's code, docs, and local store, and the sources
linked at each claim. Whatever survives belongs in [medallion.md](medallion.md), and the rest goes
stale.*

This doc covers why gold declares two datasets that no run stores, and how other practice handles
a pipeline's intermediate tables. It also covers typed dataframes, which hold such tables in memory,
and weighs three ways forward. It is for whoever takes `evaluation_transition_v1` and
`evaluation_outcome_v2` out of gold.

## The problem

A dataset's name stands for one concept, and its versions exist so that readers can move from one
declaration to the next. An old version lasts only until they have moved. `medallion.md`'s "Dataset
versions" states how a change makes a version and how a reader moves to the next one, but leaves
out how long two versions coexist.

Two of gold's datasets break that rule. Each holds the fuller rows that a reader rebuilds from
another dataset, the compact layout a run stores:

- **`evaluation_outcome_v2` holds the fuller rows of `evaluation_outcome_v3`.** The compact layout
  gives each outcome by its session index, with its times as offsets from the session's start.
  `outcome_rows_of` rebuilds the fuller rows, with instants and a lead. The two versions are one
  outcome in two layouts, and no migration joins them.
- **`evaluation_transition_v1` holds the fuller rows of `evaluation_episode_v1`.** An episode
  stores a crossing's transitions within one stay in reach, and `transition_rows_of` rebuilds the
  transitions.

No run writes either, so the local store holds no files of them. A run writes the compact layouts,
and keeps the fuller rows in memory. On 2026-11-17, the slice "Evaluation framework with
associated Crow Flies predictor improvement (LightCone)" moved runs to the compact layouts, in
commits `951863db` and `68cd0760`. The old row types remained as the types of the fuller rows.

The code still needs both types:

- **A run's steps work on the fuller rows.** Replay produces transitions, scoring reads them and
  produces outcomes, and summarising reads the outcomes. A step that `evaluate` resumes rebuilds its
  input from the compact layout in gold.
- **Python receives the fuller rows as Arrow tables.** `evaluation-py`'s step functions return
  them, and the blog notebooks call `outcomes_of`.

`py-common`'s `rows_of` and `table_of` convert through `Row`, and today a `Row` names its
dataset. Each type therefore keeps a `DatasetSpec`, an entry in `ALL` and in gold's targets, a
declaration snapshot, and a README entry. A DuckDB view over either dataset fails to load, since
DuckDB 2.0.1 refuses a glob that matches no files.

## How others handle intermediate tables

Four practices keep a pipeline's intermediate tables apart from the tables readers query:

- **dbt keeps intermediate models out of the production schema.** "Intermediate models should
  generally not be exposed in the main production schema. They are not intended for output to final
  targets like dashboards or applications"
  ([Intermediate](https://docs.getdbt.com/best-practices/how-we-structure/3-intermediate)). It
  suggests ephemeral models to start, which dbt inlines into each model that references them. It
  calls views in a separate schema the more robust option.
- **Databricks' Lakeflow pipelines have private tables.** "The `PRIVATE` clause instructs the
  pipeline to create a table that is available to the pipeline but should not be accessed outside
  the pipeline." A private table gets no catalog metadata, and "persists for the lifetime of the
  pipeline that creates it"
  ([Lakeflow pipelines SQL](https://learn.microsoft.com/en-us/azure/databricks/ldp/developer/sql-dev)).
  Lakeflow formerly called them temporary tables.
- **Kimball separates a back room from a front room.** The architecture splits "the backroom
  extract, transformation and load (ETL) environment and the front room presentation area"
  ([Technical DW/BI system architecture](https://www.kimballgroup.com/data-warehouse-business-intelligence-resources/kimball-techniques/technical-dw-bi-system-architecture/)).
  The staging area "should be off-limits to the business users and reporting/delivery application
  developers". Its reason is that a user there reads "interim staging pots while data preparation
  is still in process"
  ([Data Warehouse Dining Experience](http://www.kimballgroup.com/2004/01/01/data-warehouse-dining-experience/)).
- **Write-audit-publish holds a write back until it passes a check.** In Iceberg, "Writes are
  performed on a separate `audit-branch` independent from the main table history". "After
  validation, the main branch can be `fastForward` to the head of `audit-branch`"
  ([Branching and Tagging](https://iceberg.apache.org/docs/latest/branching/)). Landing in this store
  resembles it. A recording waits in landing until a drain writes it into bronze, checks that bronze
  holds every row, and deletes the landing files.

None of these practices makes an intermediate table an earlier version of a published one. dbt
uses versions to move consumers across a breaking change: "model versions and deprecation offer a
pathway for model producers to sunset old models, and consumers the time to migrate across
breaking changes"
([Model versions](https://docs.getdbt.com/docs/mesh/govern/model-versions)).

## Typed dataframes

The fuller rows need a typed dataframe: a collection of structs that an engine reads as columns.
Spark calls it a Dataset.

- **Spark pairs a typed collection with an untyped one.** "A Dataset is a strongly typed collection
  of domain-specific objects that can be transformed in parallel using functional or relational
  operations." "Each Dataset also has an untyped view called a `DataFrame`, which is a Dataset of
  org.apache.spark.sql.Row." An encoder converts between the two: "The encoder maps the domain
  specific type `T` to Spark's internal type system"
  ([Dataset, Spark 4.3.0](https://spark.apache.org/docs/latest/api/scala/org/apache/spark/sql/Dataset.html)).
  Spark's `Row` is the untyped row, the reverse of medallion's.
- **DataFusion has only the untyped half.** "A DataFrame represents a logical set of rows with the
  same named columns, similar to a Pandas DataFrame or Spark DataFrame"
  ([DataFrame API](https://datafusion.apache.org/user-guide/dataframe.html)). A query names its
  columns as text, and no API ties them to a Rust struct.

Three crates supply the encoder. Each maps a struct to an Arrow schema, and converts between a `Vec`
of the struct and Arrow arrays:

- **`serde_arrow` traces a schema through serde.** medallion uses it. It traces from a type or from
  sample values, and defines no trait for a struct to implement. An overwrite sets a traced field's
  type, "e.g., to ensure a field is a `Timestamp`"
  ([TracingOptions](https://docs.rs/serde_arrow/latest/serde_arrow/schema/struct.TracingOptions.html)).
  `Row` carries what the tracing needs: an example row, and the columns holding instants and
  durations.
- **`typed-arrow` derives a schema at compile time.** `#[derive(Record)]` "Generates Arrow schema
  traits for structs" ([typed-arrow 0.8.0](https://docs.rs/typed-arrow/latest/typed_arrow/)). A
  feature selects one arrow-rs version, from 55 to 59. A field takes the crate's own types, such as
  `TimestampTz<U, Z>` and `Duration<U>`, in place of chrono's. An enum becomes an Arrow union. A
  batch reads through borrowed views, and each view converts to an owned struct. The crate has an
  optional serde feature, and its docs do not say what the feature does.
- **`arrow_convert` targets a later arrow.** It converts "between nested rust types and Arrow"
  ([arrow_convert 0.12.1](https://docs.rs/crate/arrow_convert/latest)). Its latest release targets
  arrow 59, while the store pins arrow 57, the version SedonaDB builds against.

medallion's row types rely on serde in three ways, and a derived schema bypasses all three. Reading
a row validates each checked newtype through `#[serde(try_from = "String")]`. medallion stores an
enum as text, and `#[serde(with = ...)]` encodes each chrono instant and duration. `typed-arrow`
would replace each of these in every row type, or run beside `serde_arrow` as a second encoder.

So the concept to reuse is the encoder, not a crate's type. medallion's `Row` holds it today,
beside what a stored version adds, and option 1 separates the two. A `Vec` of a `Row` type is then
the typed collection and a `RecordBatch` the untyped one, as `Dataset[T]` and `DataFrame` are in
Spark. The struct carries the type safety wherever Rust code handles the rows. A DataFusion query
still names its columns as text.

## Ways forward

### 1. Split `Row` from `DatasetRow`, and keep the fuller rows in memory

The two fuller row types stop being datasets. Each loses its `DatasetSpec`, its entries in `ALL`
and gold's targets, its declaration snapshot, and its README entry.

Today's `Row` splits in two:

- **A `Row` is a struct with an Arrow encoding.** It gives an example row, and the columns holding
  instants and durations. Code indifferent to where its rows came from, a dataset or a derivation
  in memory, takes a `Row`, as `rows_of` and `table_of` do.
- **A `DatasetRow` is a `Row` that a dataset stores.** It adds its layer, dataset, geometry
  columns, and unique columns. Code that reads or writes one version on disk takes a `DatasetRow`,
  as `write_run`, `Query::read`, and the silver and gold targets do. `Dated` extends `DatasetRow`.

A `Projection` is a `Row` whose columns are a subset of another `Row`'s, as
`trait Projection: Row { type Of: Row; }` states. It needs no dataset. The dataset enters where a
read starts, since `Query::read` takes a `DatasetRow`, and `Read::rows_as` then selects the
projection's columns. `evaluation-py` receives projected samples from Python as Arrow tables, and
calls `from_batches` itself because `rows_of` takes only a `Row`. Once a projection is a `Row`,
`rows_of` serves it.

The rules:

- A `Row` can live only in memory, and a `DatasetRow` is always a `Row`.
- Where possible, one type is both, and stands for its concept.
- Two `DatasetRow` types stand for one concept only during a migration.
- A version suffix belongs on a type tied to one stored version: a `DatasetRow`, or a projection
  of one. A `Row` tied to no stored version carries none.

The fuller rows fit these rules with no exception. Each is an in-memory `Row`, rebuilt from a
stored `DatasetRow`:

| Concept | Stored, a `DatasetRow` | In memory only, a `Row` | Rebuilt by |
| --- | --- | --- | --- |
| Transitions | `EvaluationEpisodeRowV1` | `EvaluationTransitionRow` | `transition_rows_of`, from episodes and sessions |
| Outcomes | `EvaluationOutcomeRowV3` | `EvaluationOutcomeRow` | `outcome_rows_of`, from compact outcomes and sessions |

A run stores its outcomes because a later checkout cannot recompute them. Scoring reads the passes
in silver's `train_session_crossing_v1` and its water crossings, and a re-derive can change both.

Python callers receive the same tables. `test_gold.py`, which uses `evaluation_transition_v1` as
its example dataset, moves to `evaluation_episode_v1`.

A run still writes gold step by step, as now. Picking records the run and its sessions, and
replaying, scoring, and summarising each write their own datasets. The fuller rows stay in memory,
as they do today. Both of gold's writers then refuse them: `write_run` takes a gold `DatasetRow`,
and Python's `write_gold` finds its dataset among gold's targets.

This matches dbt's ephemeral models and Lakeflow's private tables. A run's steps and the rebuilding
functions use the fuller rows, and gold declares only what a run stores. The cost is mechanical but
wide. Each of the 47 `impl Row` blocks, test types included, splits in two, and most bounds on
`Row` become `DatasetRow`. The split touches every crate that names `Row`.

### 2. Stage each run, and promote it to gold once complete

Each step of a run writes its output to a staging area, in place of gold. Picking stages the run and
its sessions, and replaying and scoring stage their fuller rows. Once the run is summarised, a
promotion moves the whole run into gold. It compacts the fuller rows, checks that the compact layout
rebuilds them exactly, and deletes the staged files, as the drain from landing does. The fuller rows
become datasets of the staging area, under names of their own, and gold declares only the compact
layouts.

Gains:

- A run reaches gold only once complete.
- A step resumes from the rows the previous step wrote, rather than rebuilding them.
- Each run checks the round trip on its own rows. A property test checks it today, on generated
  rows.

Costs:

- A staging area needs a layout, a lifetime, and a clean-up. Landing holds raw recordings that
  await a drain into bronze, so either landing takes a second meaning or a new area joins the
  layers.
- The fuller rows take about four times the compact layout's bytes, as gold's layout rules record.

Staging also answers a question the naming does not raise: whether gold ever holds a partial run.
All 39 runs in the local store reached every step, and `runs.sql` reads a run only through its
summary.

### 3. Keep both declarations, and document the exception

It needs no code. The names keep claiming versions that no migration joins, and the view
generator has to skip datasets with no files.

## Assessment

Option 1 fixes the cause: the fuller rows need a type, not a dataset. After the split, that type
is a `Row` with no `DatasetRow`. It matches how dbt and Lakeflow treat intermediate tables, and
changes no file in the store.

Option 2 fixes the naming too, and adds storage for a problem the store does not have. Once a
partial run reaches a reader, or a step needs to resume from the fuller rows, it becomes worth its
cost.

The principle belongs in `medallion.md`'s "Dataset versions": a dataset's name stands for one
concept, and two versions coexist only while readers migrate from one to the next. The fuller rows
a reader rebuilds from a dataset are not a version of it.

## Open questions

- Which slice takes option 1: this one, before the DuckDB views, or "Demonstrable Behaviour", which
  removes the notebooks that read the old datasets.
