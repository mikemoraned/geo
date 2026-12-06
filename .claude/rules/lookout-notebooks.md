---
paths:
  - "apps/lookout/**/notebooks/**"
---

# Lookout Notebooks

A notebook is built with the user in a live marimo session, one step at a time, never drafted
alone in a file. The user starts the session. Each step adds or changes one cell, then stops for
review before the next. A step changes its cell through the session, with the `marimo-pair` skill.
An edit to the notebook's file bypasses the session, which can write over it on its next save.
Querying the store through the medallion binding, for example from the session's scratchpad, to
learn what the data holds before proposing a step is permitted.

A notebook is written so the user can check it for correctness, in two ways:

- **Each query step in its own cell, with a preview.** A long query is split into its named
  steps. Each cell adds one step to the steps before it and shows a small result, such as a count,
  a before-and-after, or a check that a join key is unique. A long chain of steps in one cell
  can't be checked one step at a time.
- **Each step stated as a dataframe operation.** A step is written in `polars`, whose named
  operations, such as `shift().over(...)`, `join_where`, and `group_by`, say what the step does. A
  step is never a numpy idiom whose meaning has to be worked out, such as a prefix sum indexed by
  offsets or a composite sort key. A calculation no dataframe operation states, such as a
  geodesic distance, sits in a small named function the step calls.
- **Geographic work shown on a map.** Wherever a join or a measure involves shapes, examples are
  drawn: the whole dataset on a map, chosen cases such as the smallest, median, and largest, and a
  table whose selected rows draw on a map. A wrong shape is easier to spot drawn than as a number.

A place a notebook shows as an example is a named test case, kept in `test_cases.geojson` beside
the notebooks that draw it. Each test case is a bounding box with a `name` and `notes`, in the
style of `water_crossings/test_cases.geojson`. A test case comes from three steps:

1. Find an area worth showing interactively, by the characteristics that matter, such as where one
   predictor drops another's false alarms.
2. Capture the area in `test_cases.geojson`, with notes stating what it shows and the counts behind
   them.
3. Choose the test case by name in each notebook that shows it, and frame that notebook's maps on
   its bounds.

Where a notebook draws one session through a test case, every notebook offers the same pool of
sessions in the same order, so each defaults to the same train. The evaluation notebooks offer the
oracle's sessions that pass the test case's crossings, ordered by crossings passed, then by start
time.

A session or a start time chosen inside one notebook identifies a place poorly: many sessions share
a start time, and another notebook's filters can leave the session out. Two notebooks that read
the same test case show the same place in the same frame.

Datasets load through the medallion library's Python binding, in a cell and while exploring alike,
never through duckdb.
Joins stay in SQL, run by the binding on Sedona and DataFusion, and results stay in Arrow until a
step needs a dataframe, which is `polars`, or geopandas.
