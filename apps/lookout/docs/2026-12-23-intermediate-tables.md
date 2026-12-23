# Intermediate tables, and what a version is for

*Assessment of 2026-12-23. The evidence is this repo's code, docs, and local store, and the sources
linked at each claim. Whatever survives belongs in [medallion.md](medallion.md), and the rest goes
stale.*

This doc covers why gold declares two datasets that no run stores, and how other practice handles
a pipeline's intermediate tables. It then weighs three ways forward. It is for whoever takes
`evaluation_transition_v1` and `evaluation_outcome_v2` out of gold.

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

`py-common`'s `rows_of` and `table_of` convert through `Row`, and a `Row` names its dataset. Each
type therefore keeps a `DatasetSpec`, an entry in `ALL` and in gold's targets, a declaration
snapshot, and a README entry. A DuckDB view over either dataset fails to load, since DuckDB 2.0.1
refuses a glob that matches no files.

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

## Ways forward

### 1. Give the fuller rows plain types

The two row types lose their `DatasetSpec`, their entries in `ALL` and gold's targets, their
declaration snapshots, and their README entries. Each takes a name for its concept, with no version
suffix.

A narrower trait, which `Row` extends, carries what Arrow conversion needs: an example row, and
the columns holding instants and durations. `rows_of` and `table_of` take the narrower trait.
`medallion` already has a trait of this kind: a `Projection` describes columns without a dataset
of its own.

Python callers receive the same tables. `test_gold.py`, which uses `evaluation_transition_v1` as
its example dataset, moves to `evaluation_episode_v1`.

A run still writes gold step by step, as now. Picking records the run and its sessions, and
replaying, scoring, and summarising each write their own datasets. The fuller rows stay in memory,
as they do today. Both of gold's writers then refuse them: `write_run` takes a gold `Row`, and
Python's `write_gold` finds its dataset among gold's targets.

This matches dbt's ephemeral models and Lakeflow's private tables. A run's steps and the rebuilding
functions use the fuller rows, and gold declares only what a run stores. The cost is a trait split
in `medallion`, and renames across `medallion-model`, `evaluation`, `evaluation-py`, and
`py-common`.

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

Option 1 fixes the cause: the fuller rows need a type, not a dataset. It matches how dbt and
Lakeflow treat intermediate tables, and changes no file in the store.

Option 2 fixes the naming too, and adds storage for a problem the store does not have. Once a
partial run reaches a reader, or a step needs to resume from the fuller rows, it becomes worth its
cost.

The principle belongs in `medallion.md`'s "Dataset versions": a dataset's name stands for one
concept, and two versions coexist only while readers migrate from one to the next. The fuller rows
a reader rebuilds from a dataset are not a version of it.

## Open questions

- The names of the two plain types.
- Which slice takes option 1: this one, before the DuckDB views, or "Demonstrable Behaviour", which
  removes the notebooks that read the old datasets.
