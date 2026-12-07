# /// script
# dependencies = [
#     "contextily==1.7.1",
#     "lookout-evaluation",
#     "lookout-medallion",
#     "marimo>=0.26.0",
#     "matplotlib==3.11.2",
#     "numpy==2.5.5",
#     "polars==2.1.0",
#     "pyarrow==25.0.0",
#     "shapely==2.2.0",
# ]
# requires-python = ">=3.13"
#
# [tool.uv.sources]
# lookout-evaluation = { path = "../../crates/evaluation-py" }
# lookout-medallion = { path = "../../crates/medallion-py" }
# ///

import marimo

__generated_with = "0.25.2"
app = marimo.App(width="medium")


@app.cell
def _():
    import json

    import contextily as cx
    import lookout_evaluation as evaluation
    import lookout_medallion
    import marimo as mo
    import matplotlib.pyplot as plt
    import numpy as np
    import polars as pl
    import pyarrow as pa
    import shapely

    return (
        cx,
        evaluation,
        json,
        lookout_medallion,
        mo,
        np,
        pa,
        pl,
        plt,
        shapely,
    )


@app.cell
def _(mo):
    mo.md(r"""
    # Evaluation first: CrowFlies against the oracle

    Figures for the CrowFlies post, read from the sessions in silver and the runs of
    `docs/evaluations/2026-11-10-crow-flies-radius.md` in gold.
    """)
    return


@app.cell
def _(lookout_medallion, pa, pl):
    ORACLE = "09f24e97-2e2c-56f3-8c71-7f9e8ff48eb6"
    CROW_FLIES_1KM = "dde3b0ed-5380-5bef-aa52-7a9878f7c4d5"
    CROW_FLIES_1KM_STILL_20M = "545e271e-3980-5d24-8457-0a957c68716f"
    LIGHT_CONE_1KM_45 = "882111f4-c49d-5a18-b1d5-d3c848cccd90"
    REPORT_RUNS = [
        ORACLE,
        CROW_FLIES_1KM,
        "0d1df184-cb23-524d-bac0-631aa685d823",
        "2201a262-a0fc-5a69-a78a-b2576b9f6bc9",
        "71643c94-e994-5e24-b441-8f894005b6a2",
        "903347e0-fb5b-5fdf-a5e8-ae34113d329c",
        "fc0f0c49-bfb6-57fb-871a-095dff0d2b57",
        "22d7d4cf-21ae-5fbb-8474-186a25939144",
        "0a27ba0f-d395-5439-8733-a63f9ea7df8b",
        "27013fff-1ae7-58c3-81ee-0098a4461cbd",
        "35d02716-001e-5aab-b004-62fd02642d53",
        "8d19431d-16ad-5baf-bdc6-aa5f58a68510",
    ]
    runs = pl.DataFrame(
        pa.table(
            lookout_medallion.query_gold(
                f"""
                SELECT r.run_id, r.predictor, r.sessions AS run_sessions,
                       CAST(r.predictor_settings[arrow_cast('radius_metres', 'LargeUtf8')] AS DOUBLE) / 1000 AS radius_km,
                       s.* EXCLUDE (run_id, run_date, sessions)
                FROM evaluation_run_v6 r
                JOIN evaluation_summary_v3 s ON CAST(r.run_id AS VARCHAR) = CAST(s.run_id AS VARCHAR)
                WHERE CAST(r.run_id AS VARCHAR) IN ({", ".join(f"'{_id}'" for _id in REPORT_RUNS)})
                """
            )
        )
    ).sort(
        "predictor",
        "run_sessions",
        "radius_km",
        descending=[True, False, False],
    )
    runs.select(
        "predictor",
        "run_sessions",
        "radius_km",
        "passes",
        "notifications",
        "precision",
        "recall",
        "f_half",
    )
    return (
        CROW_FLIES_1KM,
        CROW_FLIES_1KM_STILL_20M,
        LIGHT_CONE_1KM_45,
        ORACLE,
        runs,
    )


@app.cell
def _(mo):
    mo.md(r"""
    ## The sessions

    The Motis capture's train sessions by day, and the share of each session's positions from
    realtime, with the 90% filter marked.
    """)
    return


@app.cell
def _(lookout_medallion, pa, pl):
    sessions = pl.DataFrame(
        pa.table(
            lookout_medallion.query_silver(
                "SELECT session_id, start_date, realtime_percentage FROM train_session_v3",
                country="DE",
            )
        )
    )
    (
        sessions.group_by("start_date")
        .agg(
            sessions=pl.len(), kept=(pl.col("realtime_percentage") >= 90).sum()
        )
        .sort("start_date")
    )
    return (sessions,)


@app.cell
def _(plt, sessions):
    _fig, _ax = plt.subplots(figsize=(8, 3.5))
    _ax.hist(sessions["realtime_percentage"], bins=50, color="#4287f5")
    _ax.axvline(90, color="#dc1e1e", linestyle="--", label="kept: 90% or more")
    _ax.set(
        xlabel="share of a session's positions from realtime (%)",
        ylabel="train sessions",
        yscale="log",
    )
    _ax.legend()
    _fig
    return


@app.cell
def _(mo):
    mo.md(r"""
    ## One session

    One session through the chosen test case, from the oracle's 1,000 sessions, and its route.
    """)
    return


@app.cell
def _(ORACLE, lookout_medallion, pa, pl):
    run_sessions = pl.DataFrame(
        pa.table(
            lookout_medallion.query_gold(
                "SELECT session_index, session_id, started_at, duration "
                "FROM evaluation_session_v3 WHERE run_id = $run",
                params={"run": ORACLE},
            )
        )
    ).join(
        pl.DataFrame(
            pa.table(
                lookout_medallion.query_gold(
                    "SELECT session_index, count(*) AS passes FROM evaluation_outcome_v3 "
                    "WHERE run_id = $run AND outcome = 'credited' GROUP BY session_index",
                    params={"run": ORACLE},
                )
            )
        ),
        on="session_index",
        how="left",
        validate="1:1",
    )
    run_sessions.select(
        sessions=pl.len(), with_passes=pl.col("passes").is_not_null().sum()
    )
    return


@app.cell
def _(
    CROW_FLIES_1KM_STILL_20M,
    LIGHT_CONE_1KM_45,
    ORACLE,
    lookout_medallion,
    pa,
    pl,
):
    def session_f_half(run_id: str) -> pl.DataFrame:
        return (
            pl.DataFrame(
                pa.table(
                    lookout_medallion.query_gold(
                        "SELECT s.session_id, s.started_at, "
                        "sum(o.score) FILTER (WHERE o.outcome = 'credited') AS credit, "
                        "count(*) FILTER (WHERE o.outcome IN ('credited', 'repeat', 'false_alarm')) "
                        "AS notifications, "
                        "count(*) FILTER (WHERE o.outcome IN ('credited', 'miss')) AS passes, "
                        "count(*) FILTER (WHERE o.outcome = 'false_alarm') AS false_alarms "
                        "FROM evaluation_outcome_v3 o JOIN evaluation_session_v3 s "
                        "ON o.run_id = s.run_id AND o.session_index = s.session_index "
                        "WHERE o.run_id = $run GROUP BY s.session_id, s.started_at",
                        params={"run": run_id},
                    )
                )
            )
            .with_columns(
                precision=pl.col("credit") / pl.col("notifications"),
                recall=pl.col("credit") / pl.col("passes"),
            )
            .select(
                "session_id",
                "started_at",
                "passes",
                "false_alarms",
                f_half=1.25
                * pl.col("precision")
                * pl.col("recall")
                / (0.25 * pl.col("precision") + pl.col("recall")),
            )
        )

    session_measures = (
        session_f_half(ORACLE)
        .join(
            session_f_half(CROW_FLIES_1KM_STILL_20M).drop(
                "started_at", "passes"
            ),
            on="session_id",
            suffix="_crow_flies",
            validate="1:1",
        )
        .join(
            session_f_half(LIGHT_CONE_1KM_45).drop("started_at", "passes"),
            on="session_id",
            suffix="_light_cone",
            validate="1:1",
        )
        .rename({"f_half": "f_half_oracle"})
        .drop("false_alarms")
        .drop_nulls()
        .with_columns(
            light_cone_gap=pl.col("f_half_light_cone")
            - pl.col("f_half_crow_flies")
        )
    )
    session_measures.select(
        sessions=pl.len(),
        light_cone_better=(pl.col("light_cone_gap") > 0).sum(),
        light_cone_worse=(pl.col("light_cone_gap") < 0).sum(),
    )
    return (session_measures,)


@app.cell
def _(json, mo, pl, shapely):
    test_cases = pl.DataFrame(
        [
            {
                "name": _feature["properties"]["name"],
                **dict(
                    zip(
                        ["min_lon", "min_lat", "max_lon", "max_lat"],
                        shapely.geometry.shape(_feature["geometry"]).bounds,
                    )
                ),
            }
            for _feature in json.loads(
                (mo.notebook_dir() / "test_cases.geojson").read_text()
            )["features"]
        ]
    )
    test_cases
    return (test_cases,)


@app.cell
def _(mo, test_cases):
    test_case_choice = mo.ui.dropdown(
        options=test_cases["name"].to_list(),
        value=test_cases["name"][0],
        label="test case",
    )
    test_case_choice
    return (test_case_choice,)


@app.cell
def _(pl, test_case_choice, test_cases):
    test_case = test_cases.filter(
        pl.col("name") == test_case_choice.value
    ).row(0, named=True)
    view_limits = {
        "lon": (test_case["min_lon"], test_case["max_lon"]),
        "lat": (test_case["min_lat"], test_case["max_lat"]),
    }
    view_limits
    return test_case, view_limits


@app.cell
def _(crossings, lookout_medallion, mo, pa, pl, session_measures, test_case):
    _crossings_inside = crossings.filter(
        pl.col("lon").is_between(test_case["min_lon"], test_case["max_lon"]),
        pl.col("lat").is_between(test_case["min_lat"], test_case["max_lat"]),
    )
    _passes_inside = (
        pl.DataFrame(
            pa.table(
                lookout_medallion.query_silver(
                    "SELECT session_id, crossing_id FROM train_session_crossing_v1 "
                    f"WHERE crossing_id IN ({', '.join(repr(_id) for _id in _crossings_inside['crossing_id'])})"
                )
            )
        )
        .group_by("session_id")
        .agg(passes_inside=pl.len())
    )
    _candidates = session_measures.join(
        _passes_inside, on="session_id", how="inner", validate="1:1"
    ).sort("passes_inside", "started_at", descending=[True, False])
    _options = {
        f"{_row['started_at']:%d %b %H:%M}, {_row['passes_inside']} of "
        f"{_crossings_inside.height} crossings passed · "
        f"false alarms: CrowFlies {_row['false_alarms_crow_flies']}, "
        f"LightCone {_row['false_alarms_light_cone']} · F0.5: "
        f"oracle {_row['f_half_oracle']:.2f}, CrowFlies {_row['f_half_crow_flies']:.2f}, "
        f"LightCone {_row['f_half_light_cone']:.2f}": _row["session_id"]
        for _row in _candidates.iter_rows(named=True)
    }
    session_choice = mo.ui.dropdown(
        options=_options,
        value=next(iter(_options)),
        label="session",
    )
    session_choice
    return (session_choice,)


@app.cell
def _(lookout_medallion, pa, pl):
    crossings = pl.DataFrame(
        pa.table(
            lookout_medallion.query_silver(
                "SELECT crossing_id, crossing_compact_id, ST_X(geometry) AS lon, "
                "ST_Y(geometry) AS lat, geometry FROM water_crossing_v2",
                country="DE",
            )
        )
    )
    crossings.select(crossings=pl.len())
    return (crossings,)


@app.cell
def _(crossings, lookout_medallion, mo, pa, pl, session_choice):
    mo.stop(session_choice.value is None, mo.md("Choose a session."))
    session_route = pa.table(
        lookout_medallion.query_silver(
            "SELECT session_id, started_at, ended_at, geometry FROM train_session_v3 "
            "WHERE session_id = $session",
            country="DE",
            params={"session": session_choice.value},
        )
    )
    session_samples = pl.DataFrame(
        pa.table(
            lookout_medallion.query_silver(
                "SELECT t, lon, lat, realtime, geometry FROM train_session_sample_v3 "
                "WHERE session_id = $session",
                country="DE",
                params={"session": session_choice.value},
            )
        )
    )
    session_passes = (
        pl.DataFrame(
            pa.table(
                lookout_medallion.query_silver(
                    "SELECT crossing_id, crossed_at, distance_m, samples_within, match_radius_m "
                    "FROM train_session_crossing_v1 WHERE session_id = $session",
                    params={"session": session_choice.value},
                )
            )
        )
        .join(crossings, on="crossing_id", validate="m:1")
        .sort("crossed_at")
    )
    mo.md(
        f"{session_samples.height:,} samples and {session_passes.height} passes, "
        f"from {session_samples['t'].min():%H:%M} to {session_samples['t'].max():%H:%M}"
    )
    return session_passes, session_samples


@app.cell
def _(cx, np, plt, session_passes, session_samples, view_limits):
    _track = session_samples.sort("t")
    _fig, _ax = plt.subplots(figsize=(10, 6))
    _ax.plot(
        _track["lon"], _track["lat"], color="#3c3c3c", linewidth=1.5, zorder=1
    )
    _ax.scatter(_track["lon"], _track["lat"], s=3, color="#787878", zorder=2)
    _ax.scatter(
        session_passes["lon"],
        session_passes["lat"],
        s=60,
        color="#1e5ac8",
        alpha=0.5,
        zorder=3,
        label="pass",
    )
    _ax.set_xlim(view_limits["lon"])
    _ax.set_ylim(view_limits["lat"])
    _ax.set_aspect(1 / np.cos(np.radians(np.mean(view_limits["lat"]))))
    cx.add_basemap(
        _ax,
        crs="EPSG:4326",
        source=cx.providers.OpenStreetMap.DE,
        alpha=0.5,
    )
    _ax.set_axis_off()
    _ax.legend(loc="upper left", fontsize=8)
    _fig
    return


@app.cell
def _(mo):
    mo.md(r"""
    ## The score of a notification

    Each credited notification of CrowFlies at 1 km over 1,000 sessions, its score against its lead,
    beside the scoring rule:

    | Class | Notified | Score |
    | --- | --- | --- |
    | Too early | more than 5 minutes before the pass | falls along a 1-minute ramp to a floor of 0.05 |
    | Hit | from 5 minutes to 30 seconds before | 1 |
    | Last moment | less than 30 seconds before | 0.25 |
    """)
    return


@app.cell
def _(CROW_FLIES_1KM, lookout_medallion, pa, pl):
    credited = pl.DataFrame(
        pa.table(
            lookout_medallion.query_gold(
                "SELECT class, score, crossed_offset_ms, notified_offset_ms "
                "FROM evaluation_outcome_v3 WHERE run_id = $run AND outcome = 'credited'",
                params={"run": CROW_FLIES_1KM},
            )
        )
    ).with_columns(
        lead_minutes=(
            pl.col("crossed_offset_ms") - pl.col("notified_offset_ms")
        )
        / 60_000
    )
    credited.group_by("class").agg(
        notifications=pl.len(),
        score_min=pl.col("score").min(),
        score_max=pl.col("score").max(),
    )
    return (credited,)


@app.cell
def _(credited, plt):
    CLASS_COLOURS = {
        "hit": "#1b9e77",
        "too_early": "#d95f02",
        "last_moment": "#7570b3",
    }
    _traced = credited.sort("lead_minutes")
    _fig, _ax = plt.subplots(figsize=(8, 3.5))
    _ax.plot(
        _traced["lead_minutes"],
        _traced["score"],
        color="#999999",
        linewidth=1,
        zorder=1,
    )
    for _class, _rows in _traced.group_by("class"):
        _ax.scatter(
            _rows["lead_minutes"],
            _rows["score"],
            s=6,
            color=CLASS_COLOURS[_class[0]],
            label=_class[0].replace("_", " "),
            zorder=2,
        )
    _ax.set(
        xlabel="lead (minutes before the pass)", ylabel="score", xlim=(0, 10)
    )
    _ax.legend()
    _fig
    return


@app.cell
def _(mo):
    mo.md(r"""
    ## The oracle and CrowFlies on one session

    The session's alerts under the chosen predictor, each an arc from the train to its crossing,
    coloured by outcome.
    """)
    return


@app.cell
def _(
    CROW_FLIES_1KM,
    CROW_FLIES_1KM_STILL_20M,
    LIGHT_CONE_1KM_45,
    ORACLE,
    evaluation,
    lookout_medallion,
    pa,
    pl,
    session_choice,
):
    def session_outcomes(run_id: str) -> pl.DataFrame:
        _sessions = pa.table(
            lookout_medallion.query_gold(
                "SELECT * EXCLUDE (run_date, run_id) FROM evaluation_session_v3 "
                "WHERE run_id = $run AND session_id = $session",
                params={"run": run_id, "session": session_choice.value},
            )
        )
        _outcomes = pa.table(
            lookout_medallion.query_gold(
                "SELECT * EXCLUDE (run_date, run_id) FROM evaluation_outcome_v3 "
                "WHERE run_id = $run AND session_index = $index",
                params={
                    "run": run_id,
                    "index": _sessions["session_index"][0].as_py(),
                },
            )
        )
        return pl.DataFrame(
            pa.table(
                evaluation.outcomes_of(sessions=_sessions, outcomes=_outcomes)
            )
        )

    outcomes = pl.concat(
        [
            session_outcomes(ORACLE).with_columns(predictor=pl.lit("oracle")),
            session_outcomes(CROW_FLIES_1KM).with_columns(
                predictor=pl.lit("CrowFlies, 1 km")
            ),
            session_outcomes(CROW_FLIES_1KM_STILL_20M).with_columns(
                predictor=pl.lit("CrowFlies, 1 km, still within 20 m")
            ),
            session_outcomes(LIGHT_CONE_1KM_45).with_columns(
                predictor=pl.lit("LightCone, 1 km, 45°, still within 20 m")
            ),
        ]
    )
    outcomes.pivot(
        on="predictor",
        index=["outcome", "class"],
        values="session_id",
        aggregate_function="len",
    ).sort("outcome", "class")
    return (outcomes,)


@app.cell
def _(crossings, outcomes, pl, session_samples):
    session_alerts = (
        outcomes.filter(
            pl.col("notified_at").is_not_null(),
            pl.col("outcome") != "unscored",
        )
        .join(
            session_samples.unique("t").select(
                "t", train_lon="lon", train_lat="lat"
            ),
            left_on="notified_at",
            right_on="t",
            validate="m:1",
        )
        .join(
            crossings.select("crossing_compact_id", "lon", "lat"),
            on="crossing_compact_id",
            validate="m:1",
        )
    )
    session_alerts.group_by("predictor").agg(alerts=pl.len())
    return (session_alerts,)


@app.cell
def _(mo):
    predictor_choice = mo.ui.radio(
        options=[
            "oracle",
            "CrowFlies, 1 km",
            "CrowFlies, 1 km, still within 20 m",
            "LightCone, 1 km, 45°, still within 20 m",
        ],
        value="CrowFlies, 1 km",
        label="predictor",
    )
    predictor_choice
    return (predictor_choice,)


@app.cell
def _(
    crossings,
    cx,
    mo,
    np,
    outcomes,
    pl,
    plt,
    predictor_choice,
    session_alerts,
    session_samples,
    view_limits,
):
    OUTCOME_COLOURS = {
        "hit": "#2ea043",
        "too early": "#8250df",
        "last moment": "#ebaa34",
        "miss": "#141414",
        "false alarm": "#cf222e",
        "repeat": "#898781",
    }
    ALERTED_FROM_COLOUR = "#212121"
    _rank = {
        _kind: _position for _position, _kind in enumerate(OUTCOME_COLOURS)
    }
    _kind = (
        pl.when(pl.col("outcome") == "credited")
        .then(pl.col("class").str.replace("_", " "))
        .when(pl.col("outcome") == "false_alarm")
        .then(pl.lit("false alarm"))
        .otherwise(pl.col("outcome"))
    )
    _outcomes = outcomes.filter(
        pl.col("predictor") == predictor_choice.value,
        pl.col("outcome") != "unscored",
    ).with_columns(kind=_kind)
    _crossings = (
        _outcomes.with_columns(rank=pl.col("kind").replace_strict(_rank))
        .sort("rank")
        .group_by("crossing_compact_id")
        .first()
        .select("crossing_compact_id", "kind")
        .join(crossings, on="crossing_compact_id")
    )
    _alerts = session_alerts.filter(
        pl.col("predictor") == predictor_choice.value
    ).with_columns(kind=_kind)
    _track = session_samples.sort("t")
    _fig, _ax = plt.subplots(figsize=(10, 6))
    _ax.plot(
        _track["lon"], _track["lat"], color="#787878", linewidth=1.5, zorder=1
    )
    for _alert in _alerts.iter_rows(named=True):
        _ax.annotate(
            "",
            xy=(_alert["lon"], _alert["lat"]),
            xytext=(_alert["train_lon"], _alert["train_lat"]),
            arrowprops={
                "arrowstyle": "-|>",
                "color": OUTCOME_COLOURS[_alert["kind"]],
                "linewidth": 1.2,
                "shrinkA": 2,
                "shrinkB": 5,
                "connectionstyle": "arc3,rad=0.2",
            },
            zorder=2,
        )
    _ax.scatter(
        _alerts["train_lon"],
        _alerts["train_lat"],
        s=12,
        color=ALERTED_FROM_COLOUR,
        zorder=3,
    )
    _ax.scatter(
        _crossings["lon"],
        _crossings["lat"],
        s=50,
        c=[OUTCOME_COLOURS[_k] for _k in _crossings["kind"]],
        edgecolors="white",
        zorder=4,
    )
    _ax.set_xlim(view_limits["lon"])
    _ax.set_ylim(view_limits["lat"])
    _ax.set_aspect(1 / np.cos(np.radians(np.mean(view_limits["lat"]))))
    cx.add_basemap(
        _ax,
        crs="EPSG:4326",
        source=cx.providers.OpenStreetMap.DE,
        alpha=0.5,
    )
    _ax.set_axis_off()
    _shown = set(_alerts["kind"]) | set(_crossings["kind"])
    _ax.legend(
        handles=[
            plt.Line2D(
                [], [], marker="o", linestyle="", color=_colour, label=_name
            )
            for _name, _colour in OUTCOME_COLOURS.items()
            if _name in _shown
        ]
        + [
            plt.Line2D(
                [],
                [],
                marker="o",
                markersize=4,
                linestyle="",
                color=ALERTED_FROM_COLOUR,
                label="where the train alerted",
            )
        ],
        loc="upper left",
        fontsize=8,
    )
    mo.vstack(
        [_fig, _outcomes.group_by("kind").len().sort("len", descending=True)]
    )
    return


@app.cell
def _(mo):
    mo.md(r"""
    ## The measures

    Precision, recall, false alarms per hour, and F0.5, with 95% intervals, for each run.
    """)
    return


@app.cell
def _(pl, runs):
    def with_interval(measure: str, digits: int = 3) -> pl.Expr:
        return pl.format(
            "{} [{}, {}]",
            *(
                pl.col(_column).round(digits)
                for _column in [measure, f"{measure}_low", f"{measure}_high"]
            ),
        ).alias(measure)

    measures = runs.select(
        "predictor",
        "run_sessions",
        "radius_km",
        with_interval("precision"),
        with_interval("recall"),
        with_interval("false_alarms_per_hour", 1),
        with_interval("f_half"),
        "passes",
        "notifications",
        "false_alarms",
    )
    measures
    return


@app.cell
def _(mo):
    mo.md(r"""
    ## The radius sweep

    CrowFlies' precision against recall at each radius, with the oracle and curves of equal F0.5, and
    false alarms per hour against radius.
    """)
    return


@app.cell
def _(pl, plt, runs):
    _sweep = runs.filter(
        pl.col("predictor") == "crow_flies", pl.col("run_sessions") == 1000
    )
    _oracle = runs.filter(pl.col("predictor") == "oracle")
    _fig, (_left, _right) = plt.subplots(1, 2, figsize=(11, 4.5))
    for _f in [0.1, 0.2, 0.3, 0.4, 0.6, 0.8]:
        _recall = [
            _r / 100
            for _r in range(1, 101)
            if 1.25 * _r / 100 > 1.25 * _f * 0.2 + 0.01
        ]
        _precision = [_f * _r / (1.25 * _r - 0.25 * _f) for _r in _recall]
        _recall, _precision = zip(
            *((_r, _p) for _r, _p in zip(_recall, _precision) if _p <= 1)
        )
        _left.plot(
            _recall, _precision, color="#cccccc", linestyle="--", linewidth=0.8
        )
        _left.annotate(
            f"F0.5 = {_f}", (1.0, _precision[-1]), fontsize=7, color="#999999"
        )
    _left.errorbar(
        _sweep["recall"],
        _sweep["precision"],
        xerr=[
            _sweep["recall"] - _sweep["recall_low"],
            _sweep["recall_high"] - _sweep["recall"],
        ],
        yerr=[
            _sweep["precision"] - _sweep["precision_low"],
            _sweep["precision_high"] - _sweep["precision"],
        ],
        fmt="o",
        color="#d95f02",
        label="CrowFlies",
    )
    for _row in _sweep.iter_rows(named=True):
        _left.annotate(
            f"{_row['radius_km']:g} km",
            (_row["recall"], _row["precision"]),
            fontsize=8,
        )
    _left.scatter(
        _oracle["recall"],
        _oracle["precision"],
        color="#1f78b4",
        label="oracle",
        zorder=3,
    )
    _left.set(
        xlabel="recall", ylabel="precision", xlim=(0, 1.05), ylim=(0, 1.05)
    )
    _left.legend(loc="lower left")
    _right.errorbar(
        _sweep["radius_km"],
        _sweep["false_alarms_per_hour"],
        yerr=[
            _sweep["false_alarms_per_hour"]
            - _sweep["false_alarms_per_hour_low"],
            _sweep["false_alarms_per_hour_high"]
            - _sweep["false_alarms_per_hour"],
        ],
        fmt="o-",
        color="#d95f02",
    )
    _right.set(xlabel="radius (km)", ylabel="false alarms per hour")
    _fig.tight_layout()
    _fig
    return


@app.cell
def _(mo):
    mo.md(r"""
    ## The intervals

    Precision, recall, and F0.5 at 1, 2, and 3 km, over 1,000 sessions and over all 34,521.
    """)
    return


@app.cell
def _(pl, plt, runs):
    _both = runs.filter(
        pl.col("predictor") == "crow_flies", pl.col("radius_km") <= 3
    )
    _fig, _axes = plt.subplots(1, 3, figsize=(11, 3.5), sharey=False)
    for _ax, _measure in zip(_axes, ["precision", "recall", "f_half"]):
        for _offset, (_sessions, _colour) in zip(
            [-0.1, 0.1], [(1000, "#fdae6b"), (34521, "#d95f02")]
        ):
            _rows = _both.filter(pl.col("run_sessions") == _sessions)
            _ax.errorbar(
                _rows["radius_km"] + _offset,
                _rows[_measure],
                yerr=[
                    _rows[_measure] - _rows[f"{_measure}_low"],
                    _rows[f"{_measure}_high"] - _rows[_measure],
                ],
                fmt="o",
                capsize=3,
                color=_colour,
                label=f"{_sessions:,} sessions",
            )
        _ax.set(
            title=_measure.replace("f_half", "F0.5"),
            xlabel="radius (km)",
            xticks=[1, 2, 3],
        )
    _axes[0].legend()
    _fig.tight_layout()
    _fig
    return


@app.cell
def _(mo):
    mo.md(r"""
    ## The lead

    The lead of each credited notification under CrowFlies at 1 km, against the oracle's.
    """)
    return


@app.cell
def _(ORACLE, credited, lookout_medallion, pa, pl, plt):
    _oracle_leads = pl.DataFrame(
        pa.table(
            lookout_medallion.query_gold(
                "SELECT crossed_offset_ms, notified_offset_ms FROM evaluation_outcome_v3 "
                "WHERE run_id = $run AND outcome = 'credited'",
                params={"run": ORACLE},
            )
        )
    ).select(
        lead_minutes=(
            pl.col("crossed_offset_ms") - pl.col("notified_offset_ms")
        )
        / 60_000
    )
    _fig, _ax = plt.subplots(figsize=(8, 3.5))
    _ax.hist(
        credited["lead_minutes"],
        bins=[_b / 6 for _b in range(0, 61)],
        color="#d95f02",
        label="CrowFlies, 1 km",
    )
    _ax.axvline(
        _oracle_leads["lead_minutes"].median(),
        color="#1f78b4",
        linewidth=2,
        label=f"oracle: all {_oracle_leads.height:,} at 5 minutes",
    )
    _ax.set(
        xlabel="lead (minutes before the pass)",
        ylabel="credited notifications",
        xlim=(0, 10),
    )
    _ax.legend()
    _fig
    return


@app.cell
def _(mo):
    mo.md(r"""
    ## Where CrowFlies goes wrong

    False alarms per crossing under CrowFlies at 1 km.
    """)
    return


@app.cell
def _(CROW_FLIES_1KM, crossings, lookout_medallion, pa, pl):
    false_alarms = (
        pl.DataFrame(
            pa.table(
                lookout_medallion.query_gold(
                    "SELECT crossing_compact_id, count(*) AS false_alarms "
                    "FROM evaluation_outcome_v3 WHERE run_id = $run AND outcome = 'false_alarm' "
                    "GROUP BY crossing_compact_id",
                    params={"run": CROW_FLIES_1KM},
                )
            )
        )
        .join(crossings, on="crossing_compact_id", validate="1:1")
        .sort("false_alarms", descending=True)
    )
    false_alarms.select(
        crossings=pl.len(),
        false_alarms=pl.col("false_alarms").sum(),
        most=pl.col("false_alarms").max(),
    )
    return (false_alarms,)


@app.cell
def _(cx, false_alarms, np, plt):
    _fig, _ax = plt.subplots(figsize=(8, 9))
    _points = _ax.scatter(
        false_alarms["lon"],
        false_alarms["lat"],
        s=false_alarms["false_alarms"].sqrt() * 6,
        c=false_alarms["false_alarms"],
        cmap="plasma",
        alpha=0.8,
        linewidths=0,
    )
    _ax.set_aspect(1 / np.cos(np.radians(51)))
    cx.add_basemap(
        _ax,
        crs="EPSG:4326",
        source=cx.providers.OpenStreetMap.DE,
        alpha=0.5,
    )
    _ax.set_axis_off()
    _fig.colorbar(_points, ax=_ax, shrink=0.5, label="false alarms")
    _fig
    return


if __name__ == "__main__":
    app.run()
