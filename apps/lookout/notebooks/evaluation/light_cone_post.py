# /// script
# dependencies = [
#     "contextily==1.7.1",
#     "geographiclib==2.1",
#     "lookout-evaluation",
#     "lookout-medallion",
#     "marimo",
#     "matplotlib==3.11.2",
#     "numpy==2.5.5",
#     "polars==2.1.0",
#     "pya5==1.0.0",
#     "pyarrow==25.0.0",
#     "shapely==2.2.0",
# ]
# requires-python = ">=3.13"
#
# [tool.uv.sources]
# lookout-medallion = { path = "../../crates/medallion-py" }
# lookout-evaluation = { path = "../../crates/evaluation-py" }
# ///

import marimo

__generated_with = "0.26.1"
app = marimo.App(width="medium")


@app.cell
def imports():
    import json
    from pathlib import Path

    import a5
    import a5._backend
    import contextily as cx
    from geographiclib.geodesic import Geodesic
    import lookout_evaluation as evaluation
    import lookout_medallion
    import marimo as mo
    from matplotlib.collections import LineCollection, PolyCollection
    from matplotlib.colors import LogNorm
    import matplotlib.pyplot as plt
    import numpy as np
    import polars as pl
    import pyarrow as pa
    import shapely

    return (
        Geodesic,
        LineCollection,
        LogNorm,
        Path,
        PolyCollection,
        a5,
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
def figure_saving(Path, mo):
    FIGURES_DIR = mo.notebook_dir() / "figures"
    FIGURE_DPI = 150

    def saved(figure, name):
        FIGURES_DIR.mkdir(exist_ok=True)
        figure.savefig(
            FIGURES_DIR / f"{Path(__file__).stem}_{name}.png",
            dpi=FIGURE_DPI,
            bbox_inches="tight",
        )
        return figure

    return (saved,)


@app.cell
def title_text(mo):
    mo.md(r"""
    # LightCone

    Figures for the LightCone post, read from the sessions in silver and the runs of
    `docs/evaluations/2026-11-16-light-cone.md` and `2026-11-16-test-split.md` in gold.
    """)


@app.cell
def load_runs(lookout_medallion, pa, pl):
    CROW_FLIES_TUNE = "545e271e-3980-5d24-8457-0a957c68716f"
    LIGHT_CONE_TUNE = "882111f4-c49d-5a18-b1d5-d3c848cccd90"
    HALF_WIDTH_SWEEP = [
        "39253c48-5b74-5c9a-9aad-f3f5ca78461a",
        "00e77d0f-36dc-5902-88f8-937874acb9e6",
        LIGHT_CONE_TUNE,
        "cd2de653-b05f-5978-90a6-866dfc8e0ded",
        "b36e97b6-d1b7-5f84-965c-f558045640ce",
        "21b57e06-49e4-5eb4-9be7-ebe4c758e736",
    ]
    CROW_FLIES_TEST = "7ff72ea5-efff-5c07-816b-eab468d12888"
    LIGHT_CONE_TEST = "92e6ba69-e0ae-5281-ae79-4c2a1f6e7b46"
    runs = pl.DataFrame(
        pa.table(
            lookout_medallion.query_gold(
                f"""
                SELECT CAST(r.run_id AS VARCHAR) AS run_id, r.predictor,
                       r.split_settings[arrow_cast('split', 'LargeUtf8')] AS split,
                       CAST(r.predictor_settings[arrow_cast('half_width_degrees', 'LargeUtf8')] AS DOUBLE)
                           AS half_width_degrees,
                       s.* EXCLUDE (run_id, run_date)
                FROM evaluation_run_v7 r
                JOIN evaluation_summary_v3 s ON CAST(r.run_id AS VARCHAR) = CAST(s.run_id AS VARCHAR)
                WHERE CAST(r.run_id AS VARCHAR) IN ({
                    ", ".join(
                        f"'{_id}'"
                        for _id in [
                            CROW_FLIES_TUNE,
                            *HALF_WIDTH_SWEEP,
                            CROW_FLIES_TEST,
                            LIGHT_CONE_TEST,
                        ]
                    )
                })
                """
            )
        )
    ).sort(
        "split",
        "predictor",
        "half_width_degrees",
        descending=[True, False, False],
    )
    runs.select(
        pl.col("run_id").str.slice(0, 8),
        "predictor",
        "split",
        "half_width_degrees",
        "precision",
        "recall",
        "false_alarms_per_hour",
        "f_half",
    )
    return (
        CROW_FLIES_TEST,
        CROW_FLIES_TUNE,
        LIGHT_CONE_TEST,
        LIGHT_CONE_TUNE,
        runs,
    )


@app.cell
def what_light_cone_is_text(mo):
    mo.md(r"""
    ## What LightCone is

    One session through the chosen test case, under the oracle, and under CrowFlies at 1 km and
    LightCone at 45° from the tune runs `545e271e` and `882111f4`. Each map is a cell of its own.
    """)


@app.cell
def load_crossings(lookout_medallion, pa, pl):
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
def tally_sessions(
    CROW_FLIES_TUNE,
    LIGHT_CONE_TUNE,
    lookout_medallion,
    pa,
    pl,
):
    def session_tallies(run_id: str) -> pl.DataFrame:
        return pl.DataFrame(
            pa.table(
                lookout_medallion.query_gold(
                    "SELECT s.session_id, s.started_at, "
                    "count(*) FILTER (WHERE o.outcome = 'credited') AS credited, "
                    "count(*) FILTER (WHERE o.outcome = 'false_alarm') AS false_alarms, "
                    "count(*) FILTER (WHERE o.outcome = 'miss') AS misses "
                    "FROM evaluation_outcome_v3 o JOIN evaluation_session_v3 s "
                    "ON o.run_id = s.run_id AND o.session_index = s.session_index "
                    "WHERE o.run_id = $run GROUP BY s.session_id, s.started_at",
                    params={"run": run_id},
                )
            )
        )

    session_gains = (
        session_tallies(CROW_FLIES_TUNE)
        .join(
            session_tallies(LIGHT_CONE_TUNE).drop("started_at"),
            on="session_id",
            how="inner",
            suffix="_light_cone",
            validate="1:1",
        )
        .with_columns(
            false_alarms_dropped=pl.col("false_alarms")
            - pl.col("false_alarms_light_cone"),
            passes_lost=pl.col("misses_light_cone") - pl.col("misses"),
        )
    )
    session_gains.select(
        sessions=pl.len(),
        false_alarms_dropped=pl.col("false_alarms_dropped").sum(),
        sessions_with_a_pass_lost=(pl.col("passes_lost") > 0).sum(),
    )
    return (session_gains,)


@app.cell
def load_test_cases(json, mo, pl, shapely):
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
def choose_test_case(mo, test_cases):
    test_case_choice = mo.ui.dropdown(
        options=test_cases["name"].to_list(),
        value=test_cases["name"][0],
        label="test case",
    )
    test_case_choice
    return (test_case_choice,)


@app.cell
def frame_test_case(pl, test_case_choice, test_cases):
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
def choose_session(
    crossings,
    lookout_medallion,
    mo,
    pa,
    pl,
    session_gains,
    test_case,
):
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
    ORACLE = "09f24e97-2e2c-56f3-8c71-7f9e8ff48eb6"
    _oracle_sessions = pl.DataFrame(
        pa.table(
            lookout_medallion.query_gold(
                "SELECT session_id FROM evaluation_session_v3 WHERE run_id = $run",
                params={"run": ORACLE},
            )
        )
    )
    _candidates = (
        session_gains.join(
            _passes_inside, on="session_id", how="inner", validate="1:1"
        )
        .join(_oracle_sessions, on="session_id", how="semi")
        .sort("passes_inside", "started_at", descending=[True, False])
    )
    _options = {
        f"{_row['started_at']:%d %b %H:%M}, {_row['passes_inside']} of "
        f"{_crossings_inside.height} crossings passed · "
        f"false alarms {_row['false_alarms']} → {_row['false_alarms_light_cone']}, "
        f"misses {_row['misses']} → {_row['misses_light_cone']}": _row[
            "session_id"
        ]
        for _row in _candidates.iter_rows(named=True)
    }
    session_choice = mo.ui.dropdown(
        options=_options, value=next(iter(_options)), label="session"
    )
    session_choice
    return ORACLE, session_choice


@app.cell
def load_session(crossings, lookout_medallion, mo, pa, pl, session_choice):
    session_samples = pl.DataFrame(
        pa.table(
            lookout_medallion.query_silver(
                "SELECT session_id, t, seq, lon, lat FROM train_session_sample_v3 "
                "WHERE session_id = $session",
                country="DE",
                params={"session": session_choice.value},
            )
        )
    ).sort("t", "seq")
    session_passes = pl.DataFrame(
        pa.table(
            lookout_medallion.query_silver(
                "SELECT crossing_id, crossed_at FROM train_session_crossing_v1 "
                "WHERE session_id = $session",
                params={"session": session_choice.value},
            )
        )
    ).join(
        crossings.select("crossing_id", "crossing_compact_id", "lon", "lat"),
        on="crossing_id",
        validate="m:1",
    )
    mo.md(
        f"Session `{session_choice.value}`: "
        f"{session_samples.height:,} samples and {session_passes.height} passes, "
        f"from {session_samples['t'].min():%H:%M} to {session_samples['t'].max():%H:%M}"
    )
    return session_passes, session_samples


@app.cell
def load_outcomes(
    CROW_FLIES_TUNE,
    LIGHT_CONE_TUNE,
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
            session_outcomes(ORACLE).with_columns(predictor=pl.lit("Oracle")),
            session_outcomes(CROW_FLIES_TUNE).with_columns(
                predictor=pl.lit("CrowFlies")
            ),
            session_outcomes(LIGHT_CONE_TUNE).with_columns(
                predictor=pl.lit("LightCone, 45°")
            ),
        ]
    ).filter(pl.col("outcome") != "unscored")
    outcomes.pivot(
        on="predictor",
        index=["outcome", "class"],
        values="session_id",
        aggregate_function="len",
    ).sort("outcome", "class")
    return outcomes, session_outcomes


@app.cell
def locate_alerts(crossings, outcomes, pl, session_samples):
    session_alerts = (
        outcomes.filter(pl.col("notified_at").is_not_null())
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
    session_alerts.group_by("predictor").agg(alerts=pl.len()).sort("predictor")
    return (session_alerts,)


@app.cell
def number_crossings(crossings, outcomes, pl):
    crossing_labels = (
        outcomes.group_by("crossing_compact_id")
        .agg(
            passed_or_notified_at=pl.coalesce(
                pl.col("crossed_at").min(), pl.col("notified_at").min()
            )
        )
        .join(
            crossings.select("crossing_compact_id", "lon", "lat"),
            on="crossing_compact_id",
            validate="1:1",
        )
        .sort("passed_or_notified_at", "crossing_compact_id")
        .with_row_index("label", offset=1)
    )
    crossing_labels.select(
        "label", "crossing_compact_id", "passed_or_notified_at"
    )
    return (crossing_labels,)


@app.cell
def toggle_crossing_labels(mo):
    label_crossings = mo.ui.checkbox(label="label crossings")
    label_crossings
    return (label_crossings,)


@app.cell
def session_map_drawing(
    crossing_labels,
    crossings,
    cx,
    label_crossings,
    np,
    outcomes,
    pl,
    plt,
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
    SESSION_FIGURE_WIDTH_INCHES = 12
    _rank = {
        _kind: _position for _position, _kind in enumerate(OUTCOME_COLOURS)
    }
    outcome_kind = (
        pl.when(pl.col("outcome") == "credited")
        .then(pl.col("class").str.replace("_", " "))
        .when(pl.col("outcome") == "false_alarm")
        .then(pl.lit("false alarm"))
        .otherwise(pl.col("outcome"))
    )

    def draw_crossing_labels(ax):
        if not label_crossings.value:
            return
        for _crossing in crossing_labels.iter_rows(named=True):
            ax.annotate(
                str(_crossing["label"]),
                (_crossing["lon"], _crossing["lat"]),
                xytext=(6, 6),
                textcoords="offset points",
                fontsize=9,
                fontweight="bold",
                bbox={
                    "boxstyle": "round,pad=0.15",
                    "facecolor": "white",
                    "alpha": 0.8,
                },
                zorder=5,
            )

    def session_figure(predictor):
        _outcomes = outcomes.filter(
            pl.col("predictor") == predictor
        ).with_columns(kind=outcome_kind)
        _crossings = (
            _outcomes.with_columns(rank=pl.col("kind").replace_strict(_rank))
            .sort("rank")
            .group_by("crossing_compact_id")
            .first()
            .select("crossing_compact_id", "kind")
            .join(crossings, on="crossing_compact_id")
        )
        _alerts = session_alerts.filter(
            pl.col("predictor") == predictor
        ).with_columns(kind=outcome_kind)
        _height_over_width = (
            view_limits["lat"][1] - view_limits["lat"][0]
        ) / (
            (view_limits["lon"][1] - view_limits["lon"][0])
            * np.cos(np.radians(np.mean(view_limits["lat"])))
        )
        _fig, _ax = plt.subplots(
            layout="constrained",
            figsize=(
                SESSION_FIGURE_WIDTH_INCHES,
                SESSION_FIGURE_WIDTH_INCHES * _height_over_width,
            ),
        )
        _ax.plot(
            session_samples["lon"],
            session_samples["lat"],
            color="#787878",
            linewidth=1.5,
            zorder=1,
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
        draw_crossing_labels(_ax)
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
                    [],
                    [],
                    marker="o",
                    linestyle="",
                    color=_colour,
                    label=_name,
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
        return _fig

    return (
        ALERTED_FROM_COLOUR,
        OUTCOME_COLOURS,
        SESSION_FIGURE_WIDTH_INCHES,
        draw_crossing_labels,
        outcome_kind,
        session_figure,
    )


@app.cell
def session_map_oracle(saved, session_figure):
    saved(session_figure("Oracle"), "session_map_oracle")


@app.cell
def session_map_crow_flies(saved, session_figure):
    saved(session_figure("CrowFlies"), "session_map_crow_flies")


@app.cell
def session_map_light_cone(saved, session_figure):
    saved(session_figure("LightCone, 45°"), "session_map_light_cone")


@app.cell
def cone_text(mo):
    mo.md(r"""
    ### The cone

    LightCone's alerts on the session at three half-widths, with the cone at each alert. Headings come
    from `evaluation.velocities`.
    """)


@app.cell
def derive_headings(evaluation, pa, pl, session_samples):
    session_velocities = pl.DataFrame(
        pa.table(
            evaluation.velocities(
                samples=session_samples.select(
                    "session_id", "t", "seq", "lon", "lat"
                ).to_arrow(),
                still_within_metres=20,
            )
        )
    ).unique("t", keep="last", maintain_order=True)
    session_velocities.select(
        samples=pl.len(),
        without_heading=pl.col("heading_degrees").null_count(),
    )
    return (session_velocities,)


@app.cell
def load_cone_alerts(
    crossings,
    pl,
    runs,
    session_outcomes,
    session_samples,
    session_velocities,
):
    CONE_HALF_WIDTHS = [15.0, 45.0, 90.0]
    CONE_RADIUS_METRES = 1000
    cone_alerts = (
        pl.concat(
            [
                session_outcomes(_run["run_id"])
                .filter(
                    pl.col("notified_at").is_not_null(),
                    pl.col("outcome") != "unscored",
                )
                .with_columns(
                    half_width_degrees=pl.lit(_run["half_width_degrees"])
                )
                for _run in runs.filter(
                    pl.col("predictor") == "light_cone",
                    pl.col("split") == "tune",
                    pl.col("half_width_degrees").is_in(CONE_HALF_WIDTHS),
                ).iter_rows(named=True)
            ]
        )
        .join(
            session_velocities.select("t", "heading_degrees"),
            left_on="notified_at",
            right_on="t",
            validate="m:1",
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
    cone_alerts.group_by("half_width_degrees").agg(
        alerts=pl.len(), without_heading=pl.col("heading_degrees").null_count()
    ).sort("half_width_degrees")
    return CONE_RADIUS_METRES, cone_alerts


@app.cell
def cone_map_drawing(
    ALERTED_FROM_COLOUR,
    CONE_RADIUS_METRES,
    Geodesic,
    OUTCOME_COLOURS,
    SESSION_FIGURE_WIDTH_INCHES,
    cone_alerts,
    cx,
    draw_crossing_labels,
    np,
    outcome_kind,
    pl,
    plt,
    session_passes,
    session_samples,
    view_limits,
):
    def cone(lon, lat, heading, half_width, radius_metres, steps=24):
        _edge = [
            Geodesic.WGS84.Direct(lat, lon, _azimuth, radius_metres)
            for _azimuth in np.linspace(
                heading - half_width, heading + half_width, steps + 1
            )
        ]
        return [(lon, lat), *((_end["lon2"], _end["lat2"]) for _end in _edge)]

    def cone_figure(half_width):
        _alerts = cone_alerts.filter(
            pl.col("half_width_degrees") == half_width
        ).with_columns(kind=outcome_kind)
        _height_over_width = (
            view_limits["lat"][1] - view_limits["lat"][0]
        ) / (
            (view_limits["lon"][1] - view_limits["lon"][0])
            * np.cos(np.radians(np.mean(view_limits["lat"])))
        )
        _fig, _ax = plt.subplots(
            layout="constrained",
            figsize=(
                SESSION_FIGURE_WIDTH_INCHES,
                SESSION_FIGURE_WIDTH_INCHES * _height_over_width,
            ),
        )
        _ax.plot(
            session_samples["lon"],
            session_samples["lat"],
            color="#787878",
            linewidth=1.5,
        )
        for _alert in (
            _alerts.unique("notified_at")
            .drop_nulls("heading_degrees")
            .iter_rows(named=True)
        ):
            _ax.add_patch(
                plt.Polygon(
                    cone(
                        _alert["train_lon"],
                        _alert["train_lat"],
                        _alert["heading_degrees"],
                        half_width,
                        CONE_RADIUS_METRES,
                    ),
                    facecolor="#2a6fdb",
                    edgecolor="#2a6fdb",
                    alpha=0.15,
                    linewidth=0.8,
                )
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
            )
        _ax.scatter(
            _alerts["train_lon"],
            _alerts["train_lat"],
            s=12,
            color=ALERTED_FROM_COLOUR,
            zorder=3,
        )
        _ax.scatter(
            session_passes["lon"],
            session_passes["lat"],
            s=110,
            facecolors="none",
            edgecolors="#141414",
            linewidths=1.2,
            zorder=4,
        )
        draw_crossing_labels(_ax)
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
        _ax.legend(
            handles=[
                plt.Line2D(
                    [],
                    [],
                    color=_colour,
                    marker=">",
                    linestyle="-",
                    label=_name,
                )
                for _name, _colour in OUTCOME_COLOURS.items()
                if _name in set(_alerts["kind"])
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
                ),
                plt.Line2D(
                    [],
                    [],
                    marker="o",
                    markersize=9,
                    linestyle="",
                    markerfacecolor="none",
                    markeredgecolor="#141414",
                    label="pass",
                ),
                plt.Rectangle(
                    (0, 0), 1, 1, color="#2a6fdb", alpha=0.15, label="cone"
                ),
            ],
            loc="upper left",
            fontsize=8,
        )
        return _fig

    return (cone_figure,)


@app.cell
def cone_map_15(cone_figure, saved):
    saved(cone_figure(15.0), "cone_map_15")


@app.cell
def cone_map_45(cone_figure, saved):
    saved(cone_figure(45.0), "cone_map_45")


@app.cell
def cone_map_90(cone_figure, saved):
    saved(cone_figure(90.0), "cone_map_90")


@app.cell
def setting_to_fit_text(mo):
    mo.md(r"""
    ## A setting to fit

    The half-width sweep on the tune split. Dashed lines: CrowFlies at 1 km.
    """)


@app.cell
def half_width_sweep(CROW_FLIES_TUNE, pl, runs):
    light_cone_sweep = runs.filter(
        pl.col("predictor") == "light_cone", pl.col("split") == "tune"
    ).sort("half_width_degrees")
    crow_flies_tune_measures = runs.filter(
        pl.col("run_id") == CROW_FLIES_TUNE
    ).row(0, named=True)
    light_cone_sweep.select(
        "half_width_degrees",
        "precision",
        "recall",
        "f_half",
        "false_alarms_per_hour",
    )
    return crow_flies_tune_measures, light_cone_sweep


@app.cell
def half_width_sweep_measures_chart(
    crow_flies_tune_measures,
    light_cone_sweep,
    plt,
):
    _fig, _ax = plt.subplots(figsize=(11, 5))
    for _measure, _colour, _label_side in [
        ("precision", "#1f78b4", "below"),
        ("recall", "#33a02c", "above"),
        ("f_half", "#e31a1c", "above"),
    ]:
        _ax.errorbar(
            light_cone_sweep["half_width_degrees"],
            light_cone_sweep[_measure],
            yerr=[
                light_cone_sweep[_measure]
                - light_cone_sweep[f"{_measure}_low"],
                light_cone_sweep[f"{_measure}_high"]
                - light_cone_sweep[_measure],
            ],
            fmt="o-",
            color=_colour,
            label=_measure.replace("f_half", "F0.5"),
        )
        _ax.axhline(
            crow_flies_tune_measures[_measure],
            color=_colour,
            linestyle="--",
            linewidth=0.8,
        )
        _ax.annotate(
            f"CrowFlies: {crow_flies_tune_measures[_measure]:.2f}",
            xy=(
                light_cone_sweep["half_width_degrees"].min(),
                crow_flies_tune_measures[_measure],
            ),
            xytext=(0, -4 if _label_side == "below" else 4),
            textcoords="offset points",
            ha="left",
            va="top" if _label_side == "below" else "bottom",
            color=_colour,
        )
    _ax.set(
        xlabel="half-width (°)",
        ylabel="precision, recall, and F0.5",
        ylim=(0, 1),
        xticks=light_cone_sweep["half_width_degrees"].to_list(),
    )
    _ax.legend(loc="lower right")
    _fig.tight_layout()
    _fig


@app.cell
def half_width_sweep_false_alarms_chart(
    crow_flies_tune_measures,
    light_cone_sweep,
    plt,
):
    _fig, _ax = plt.subplots(figsize=(11, 5))
    _ax.errorbar(
        light_cone_sweep["half_width_degrees"],
        light_cone_sweep["false_alarms_per_hour"],
        yerr=[
            light_cone_sweep["false_alarms_per_hour"]
            - light_cone_sweep["false_alarms_per_hour_low"],
            light_cone_sweep["false_alarms_per_hour_high"]
            - light_cone_sweep["false_alarms_per_hour"],
        ],
        fmt="o-",
        color="#6a3d9a",
    )
    _ax.axhline(
        crow_flies_tune_measures["false_alarms_per_hour"],
        color="#6a3d9a",
        linestyle="--",
        linewidth=0.8,
    )
    _ax.annotate(
        f"CrowFlies: {crow_flies_tune_measures['false_alarms_per_hour']:.1f}",
        xy=(
            light_cone_sweep["half_width_degrees"].max(),
            crow_flies_tune_measures["false_alarms_per_hour"],
        ),
        xytext=(0, -4),
        textcoords="offset points",
        ha="right",
        va="top",
        color="#6a3d9a",
    )
    _ax.set(
        xlabel="half-width (°)",
        ylabel="false alarms per hour",
        xticks=light_cone_sweep["half_width_degrees"].to_list(),
    )
    _fig.tight_layout()
    _fig


@app.cell
def why_a_split_text(mo):
    mo.md(r"""
    ## Why a split

    F0.5 of the chosen settings on the tune and test splits.
    """)


@app.cell
def f_half_by_split_table(
    CROW_FLIES_TEST,
    CROW_FLIES_TUNE,
    LIGHT_CONE_TEST,
    LIGHT_CONE_TUNE,
    pl,
    runs,
):
    def with_interval(measure: str, digits: int = 3) -> pl.Expr:
        return pl.format(
            "{} [{}, {}]",
            *(
                pl.col(_column).round(digits)
                for _column in [measure, f"{measure}_low", f"{measure}_high"]
            ),
        ).alias(measure)

    runs.filter(
        pl.col("run_id").is_in(
            [
                CROW_FLIES_TUNE,
                LIGHT_CONE_TUNE,
                CROW_FLIES_TEST,
                LIGHT_CONE_TEST,
            ]
        )
    ).select("predictor", "split", with_interval("f_half")).pivot(
        on="split", index="predictor", values="f_half"
    )
    return (with_interval,)


@app.cell
def f_half_on_test_chart(CROW_FLIES_TEST, LIGHT_CONE_TEST, pl, plt, runs):
    _predictors = {"crow_flies": "CrowFlies", "light_cone": "LightCone"}
    _test = (
        runs.filter(pl.col("run_id").is_in([CROW_FLIES_TEST, LIGHT_CONE_TEST]))
        .with_columns(
            position=pl.col("predictor").replace_strict(
                {_name: _i for _i, _name in enumerate(_predictors)}
            )
        )
        .sort("position")
    )
    _fig, _ax = plt.subplots(figsize=(11, 5))
    _ax.errorbar(
        _test["position"],
        _test["f_half"],
        yerr=[
            _test["f_half"] - _test["f_half_low"],
            _test["f_half_high"] - _test["f_half"],
        ],
        fmt="o",
        capsize=4,
        color="#e66101",
    )
    _ax.set(
        xticks=range(len(_predictors)),
        xticklabels=list(_predictors.values()),
        xlim=(-0.5, len(_predictors) - 0.5),
        ylabel="F0.5 on the test set",
        ylim=(0, 1),
    )
    _fig.tight_layout()
    _fig


@app.cell
def germany_cells_text(mo):
    mo.md(r"""
    ## Germany in A5 cells

    Every A5 cell at the runs' resolution that overlaps Germany's land and maritime areas.
    """)


@app.cell
def cover_germany(
    crossing_cells,
    crossing_sets,
    evaluation,
    pa,
    pl,
    split_settings,
):
    germany_cells = pl.DataFrame(
        {
            "cell": pa.array(
                evaluation.country_cover(
                    country="DE",
                    resolution=split_settings["resolution"].item(),
                )
            )
        }
    )
    _scored_cells = (
        crossing_cells.join(
            crossing_sets.select("crossing_compact_id"),
            on="crossing_compact_id",
            how="semi",
        )
        .select("cell")
        .unique()
    )
    pl.DataFrame(
        {
            "cells": [germany_cells.height],
            "scored_cells": [_scored_cells.height],
            "scored_cells_outside_the_cover": [
                _scored_cells.join(germany_cells, on="cell", how="anti").height
            ],
        }
    )
    return (germany_cells,)


@app.cell
def germany_cells_map(
    SESSION_FIGURE_WIDTH_INCHES,
    a5,
    cx,
    germany_cells,
    np,
    plt,
    saved,
):
    _boundaries = [
        a5.cell_to_boundary(_cell, {"segments": 50})
        for _cell in germany_cells["cell"]
    ]
    _corners = np.concatenate(
        [np.array(_boundary) for _boundary in _boundaries]
    )
    _lon = (_corners[:, 0].min() - 0.2, _corners[:, 0].max() + 0.2)
    _lat = (_corners[:, 1].min() - 0.2, _corners[:, 1].max() + 0.2)
    _height_over_width = (_lat[1] - _lat[0]) / (
        (_lon[1] - _lon[0]) * np.cos(np.radians(np.mean(_lat)))
    )
    _fig, _ax = plt.subplots(
        layout="constrained",
        figsize=(
            SESSION_FIGURE_WIDTH_INCHES,
            SESSION_FIGURE_WIDTH_INCHES * _height_over_width,
        ),
    )
    for _boundary in _boundaries:
        _ax.add_patch(
            plt.Polygon(
                _boundary,
                facecolor="#5e3c99",
                edgecolor="white",
                linewidth=0.5,
                alpha=0.45,
            )
        )
    _ax.set_xlim(_lon)
    _ax.set_ylim(_lat)
    _ax.set_aspect(1 / np.cos(np.radians(np.mean(_lat))))
    cx.add_basemap(
        _ax, crs="EPSG:4326", source=cx.providers.OpenStreetMap.DE, alpha=0.5
    )
    _ax.set_axis_off()
    saved(_fig, "germany_cells_map")


@app.cell
def split_by_place_text(mo):
    mo.md(r"""
    ## The split by place

    Each A5 cell holding a crossing the runs scored, coloured by its set, with the kept sessions' routes,
    and the counts each run's split checks compared.
    """)


@app.cell
def split_scored_crossings(
    CROW_FLIES_TEST,
    CROW_FLIES_TUNE,
    LIGHT_CONE_TEST,
    LIGHT_CONE_TUNE,
    crossings,
    lookout_medallion,
    pa,
    pl,
):
    def scored_crossings(run_ids: list[str]) -> pl.DataFrame:
        return pl.DataFrame(
            pa.table(
                lookout_medallion.query_gold(
                    "SELECT DISTINCT crossing_compact_id FROM evaluation_outcome_v3 "
                    f"WHERE CAST(run_id AS VARCHAR) IN ({', '.join(repr(_id) for _id in run_ids)})"
                )
            )
        )

    crossing_sets = pl.concat(
        [
            scored_crossings([CROW_FLIES_TUNE, LIGHT_CONE_TUNE]).with_columns(
                set=pl.lit("tune")
            ),
            scored_crossings([CROW_FLIES_TEST, LIGHT_CONE_TEST]).with_columns(
                set=pl.lit("test")
            ),
        ]
    ).join(
        crossings.select("crossing_compact_id", "lon", "lat"),
        on="crossing_compact_id",
    )
    crossing_sets.group_by("set").agg(
        crossings=pl.len(),
        in_both=pl.col("crossing_compact_id").is_duplicated().sum(),
    )
    return (crossing_sets,)


@app.cell
def load_split_settings(
    CROW_FLIES_TEST,
    CROW_FLIES_TUNE,
    LIGHT_CONE_TEST,
    LIGHT_CONE_TUNE,
    a5,
    evaluation,
    lookout_medallion,
    pa,
    pl,
):
    split_settings = pl.DataFrame(
        pa.table(
            lookout_medallion.query_gold(
                "SELECT DISTINCT "
                "CAST(split_settings[arrow_cast('resolution', 'LargeUtf8')] AS INT) AS resolution, "
                "split_settings[arrow_cast('salt', 'LargeUtf8')] AS salt, "
                "CAST(split_settings[arrow_cast('tune_buckets', 'LargeUtf8')] AS INT) AS tune_buckets "
                "FROM evaluation_run_v7 WHERE CAST(run_id AS VARCHAR) IN "
                f"('{CROW_FLIES_TUNE}', '{LIGHT_CONE_TUNE}', '{CROW_FLIES_TEST}', '{LIGHT_CONE_TEST}')"
            )
        )
    ).with_columns(a5_backend=pl.lit(a5._backend.BACKEND))
    splitter = evaluation.Splitter(
        resolution=split_settings["resolution"].item(),
        salt=split_settings["salt"].item(),
        tune_buckets=split_settings["tune_buckets"].item(),
    )
    split_settings
    return split_settings, splitter


@app.cell
def assign_cells(
    a5,
    crossing_sets,
    crossings,
    pa,
    pl,
    split_settings,
    splitter,
):
    crossing_cells = crossings.select(
        "crossing_compact_id", "lon", "lat"
    ).with_columns(
        cell=pl.struct("lon", "lat").map_elements(
            lambda _point: a5.lonlat_to_cell(
                (_point["lon"], _point["lat"]),
                split_settings["resolution"].item(),
            ),
            return_dtype=pl.UInt64,
        )
    )
    _cells = crossing_cells.select(pl.col("cell").unique()).with_columns(
        centre=pl.col("cell").map_elements(
            lambda _cell: list(a5.cell_to_lonlat(_cell)),
            return_dtype=pl.List(pl.Float64),
        )
    )
    cell_sets = _cells.with_columns(
        set=pl.Series(
            pa.array(
                splitter.splits(
                    lon=pa.array(_cells["centre"].list.get(0).to_list()),
                    lat=pa.array(_cells["centre"].list.get(1).to_list()),
                )
            )
        )
    ).drop("centre")
    _disagreeing = (
        crossing_sets.join(
            crossing_cells.select("crossing_compact_id", "cell"),
            on="crossing_compact_id",
        )
        .join(cell_sets, on="cell", suffix="_of_cell")
        .filter(pl.col("set") != pl.col("set_of_cell"))
    )
    cell_sets.group_by("set").agg(
        cells_holding_crossings=pl.len()
    ).with_columns(
        scored_crossings_in_a_cell_of_the_other_set=pl.lit(_disagreeing.height)
    )
    return cell_sets, crossing_cells


@app.cell
def load_session_routes(lookout_medallion, pa, pl, shapely):
    REALTIME_AT_LEAST = 90
    ROUTE_SIMPLIFIED_TO_DEGREES = 0.005
    session_routes = shapely.simplify(
        shapely.from_wkb(
            pa.table(
                lookout_medallion.query_silver(
                    "SELECT ST_AsBinary(geometry) AS wkb FROM train_session_v4 "
                    "WHERE realtime_percentage >= $realtime",
                    country="DE",
                    params={"realtime": REALTIME_AT_LEAST},
                )
            )["wkb"].to_numpy(zero_copy_only=False)
        ),
        ROUTE_SIMPLIFIED_TO_DEGREES,
    )
    pl.DataFrame(
        {
            "routes": [len(session_routes)],
            "vertices": [
                int(shapely.get_num_coordinates(session_routes).sum())
            ],
        }
    )
    return (session_routes,)


@app.cell
def split_map(
    LineCollection,
    SESSION_FIGURE_WIDTH_INCHES,
    a5,
    cell_sets,
    crossing_cells,
    crossing_sets,
    crossings,
    cx,
    np,
    plt,
    saved,
    session_routes,
    shapely,
):
    SET_COLOURS = {"tune": "#1f78b4", "test": "#e66101"}
    CROSSING_COLOUR = "#c51b7d"
    _lon = (crossings["lon"].min() - 0.2, crossings["lon"].max() + 0.2)
    _lat = (crossings["lat"].min() - 0.2, crossings["lat"].max() + 0.2)
    _height_over_width = (_lat[1] - _lat[0]) / (
        (_lon[1] - _lon[0]) * np.cos(np.radians(np.mean(_lat)))
    )
    _fig, _ax = plt.subplots(
        layout="constrained",
        figsize=(
            SESSION_FIGURE_WIDTH_INCHES,
            SESSION_FIGURE_WIDTH_INCHES * _height_over_width,
        ),
    )
    _scored_cells = cell_sets.join(
        crossing_cells.join(
            crossing_sets.select("crossing_compact_id"),
            on="crossing_compact_id",
            how="semi",
        ).select("cell"),
        on="cell",
        how="semi",
    )
    for _row in _scored_cells.iter_rows(named=True):
        _ax.add_patch(
            plt.Polygon(
                a5.cell_to_boundary(_row["cell"], {"segments": 50}),
                facecolor=SET_COLOURS[_row["set"]],
                edgecolor="white",
                linewidth=0.5,
                alpha=0.45,
            )
        )
    _ax.add_collection(
        LineCollection(
            [shapely.get_coordinates(_route) for _route in session_routes],
            colors="#212121",
            linewidths=0.4,
            alpha=0.08,
        )
    )
    _ax.scatter(
        crossing_sets["lon"],
        crossing_sets["lat"],
        s=10,
        color=CROSSING_COLOUR,
        linewidths=0,
        label="crossing",
    )
    _ax.set_xlim(_lon)
    _ax.set_ylim(_lat)
    _ax.set_aspect(1 / np.cos(np.radians(np.mean(_lat))))
    cx.add_basemap(
        _ax, crs="EPSG:4326", source=cx.providers.OpenStreetMap.DE, alpha=0.5
    )
    _ax.set_axis_off()
    _ax.legend(
        handles=[
            plt.Rectangle(
                (0, 0), 1, 1, color=_colour, alpha=0.45, label=f"{_set} cell"
            )
            for _set, _colour in SET_COLOURS.items()
        ]
        + [
            plt.Line2D(
                [],
                [],
                marker="o",
                markersize=5,
                linestyle="",
                color=CROSSING_COLOUR,
                label="crossing",
            ),
            plt.Line2D(
                [], [], color="#212121", linewidth=1, label="train route"
            ),
        ],
        loc="upper left",
    )
    saved(_fig, "split_map")


@app.cell
def split_checks_table(
    CROW_FLIES_TEST,
    CROW_FLIES_TUNE,
    LIGHT_CONE_TEST,
    LIGHT_CONE_TUNE,
    lookout_medallion,
    pa,
    pl,
    runs,
):
    pl.DataFrame(
        pa.table(
            lookout_medallion.query_gold(
                "SELECT CAST(run_id AS VARCHAR) AS run_id, * EXCLUDE (run_id, run_date) "
                "FROM evaluation_split_v1 WHERE CAST(run_id AS VARCHAR) IN "
                f"('{CROW_FLIES_TUNE}', '{LIGHT_CONE_TUNE}', '{CROW_FLIES_TEST}', '{LIGHT_CONE_TEST}')"
            )
        )
    ).join(runs.select("run_id", "predictor", "split"), on="run_id").select(
        "predictor", "split", pl.all().exclude("run_id", "predictor", "split")
    ).sort("split", "predictor", descending=[True, False])


@app.cell
def where_this_gets_us_text(mo):
    mo.md(r"""
    ## Where this gets us

    LightCone at 45° against CrowFlies at 1 km on the test split, and false alarms per A5 cell, leaving
    out cells with none, with each run's missed passes marked.
    """)


@app.cell
def test_measures_table(pl, runs, with_interval):
    runs.filter(pl.col("split") == "test").select(
        "predictor",
        with_interval("precision"),
        with_interval("recall"),
        with_interval("false_alarms_per_hour", 2),
        with_interval("f_half"),
        "passes",
        "notifications",
        "false_alarms",
        "misses",
    )


@app.cell
def false_alarm_map_drawing(
    CROW_FLIES_TEST,
    LogNorm,
    PolyCollection,
    SESSION_FIGURE_WIDTH_INCHES,
    a5,
    crossing_cells,
    crossings,
    cx,
    lookout_medallion,
    np,
    pa,
    pl,
    plt,
):
    def per_crossing(run_id: str, outcome: str) -> pl.DataFrame:
        return pl.DataFrame(
            pa.table(
                lookout_medallion.query_gold(
                    "SELECT crossing_compact_id, count(*) AS outcomes FROM evaluation_outcome_v3 "
                    "WHERE run_id = $run AND outcome = $outcome GROUP BY crossing_compact_id",
                    params={"run": run_id, "outcome": outcome},
                )
            )
        ).join(
            crossings.select("crossing_compact_id", "lon", "lat"),
            on="crossing_compact_id",
        )

    def false_alarms_by_cell(run_id: str) -> pl.DataFrame:
        return (
            per_crossing(run_id, "false_alarm")
            .join(
                crossing_cells.select("crossing_compact_id", "cell"),
                on="crossing_compact_id",
                validate="1:1",
            )
            .group_by("cell")
            .agg(false_alarms=pl.col("outcomes").sum())
        )

    FALSE_ALARMS_IN_A_CELL_AT_MOST = false_alarms_by_cell(CROW_FLIES_TEST)[
        "false_alarms"
    ].max()

    def false_alarm_figure(name: str, run_id: str):
        _cells = false_alarms_by_cell(run_id)
        _misses = per_crossing(run_id, "miss")
        _lon = (crossings["lon"].min(), crossings["lon"].max())
        _lat = (crossings["lat"].min(), crossings["lat"].max())
        _height_over_width = (_lat[1] - _lat[0]) / (
            (_lon[1] - _lon[0]) * np.cos(np.radians(np.mean(_lat)))
        )
        _fig, _ax = plt.subplots(
            layout="constrained",
            figsize=(
                SESSION_FIGURE_WIDTH_INCHES,
                SESSION_FIGURE_WIDTH_INCHES * _height_over_width,
            ),
        )
        _heat = _ax.add_collection(
            PolyCollection(
                [
                    a5.cell_to_boundary(_cell, {"segments": 10})
                    for _cell in _cells["cell"]
                ],
                array=_cells["false_alarms"].to_numpy(),
                cmap="plasma",
                norm=LogNorm(vmin=1, vmax=FALSE_ALARMS_IN_A_CELL_AT_MOST),
                edgecolors="white",
                linewidths=0.3,
                alpha=0.85,
            )
        )
        _ax.scatter(
            _misses["lon"],
            _misses["lat"],
            marker="x",
            s=40,
            color="#141414",
            label=f"{_misses['outcomes'].sum()} passes missed",
        )
        _ax.set_xlim(_lon)
        _ax.set_ylim(_lat)
        _ax.set_aspect(1 / np.cos(np.radians(np.mean(_lat))))
        cx.add_basemap(
            _ax,
            crs="EPSG:4326",
            source=cx.providers.OpenStreetMap.DE,
            alpha=0.5,
        )
        _ax.set_axis_off()
        _colour_scale = _ax.inset_axes([0.03, 0.95, 0.35, 0.02])
        _fig.colorbar(
            _heat,
            cax=_colour_scale,
            orientation="horizontal",
            label="false alarms in the cell",
        )
        _ax.legend(loc="upper left", bbox_to_anchor=(0, 0.86), fontsize=8)
        return _fig

    return (false_alarm_figure,)


@app.cell
def false_alarms_crow_flies(CROW_FLIES_TEST, false_alarm_figure, saved):
    saved(
        false_alarm_figure("CrowFlies", CROW_FLIES_TEST),
        "false_alarms_crow_flies",
    )


@app.cell
def false_alarms_light_cone(LIGHT_CONE_TEST, false_alarm_figure, saved):
    saved(
        false_alarm_figure("LightCone, 45°", LIGHT_CONE_TEST),
        "false_alarms_light_cone",
    )


@app.cell
def busyness_text(mo):
    mo.md(r"""
    ### By how busy a place is

    Each predictor's measures on the test cells, in four bands of equal size by the passes each cell
    holds.
    """)


@app.cell
def measure_by_busyness(
    CROW_FLIES_TEST,
    LIGHT_CONE_TEST,
    crossing_cells,
    lookout_medallion,
    pa,
    pl,
):
    BUSYNESS_BANDS = ["quietest", "quiet", "busy", "busiest"]

    def cell_tallies(run_id: str) -> pl.DataFrame:
        return (
            pl.DataFrame(
                pa.table(
                    lookout_medallion.query_gold(
                        "SELECT crossing_compact_id, "
                        "coalesce(sum(score) FILTER (WHERE outcome = 'credited'), 0) AS credit, "
                        "count(*) FILTER (WHERE outcome IN ('credited', 'repeat', 'false_alarm')) "
                        "AS notifications, "
                        "count(*) FILTER (WHERE outcome IN ('credited', 'miss')) AS passes "
                        "FROM evaluation_outcome_v3 WHERE run_id = $run GROUP BY crossing_compact_id",
                        params={"run": run_id},
                    )
                )
            )
            .join(
                crossing_cells.select("crossing_compact_id", "cell"),
                on="crossing_compact_id",
                validate="1:1",
            )
            .group_by("cell")
            .agg(pl.col("credit", "notifications", "passes").sum())
        )

    _busyness = cell_tallies(CROW_FLIES_TEST).select(
        "cell",
        band=pl.col("passes").qcut(len(BUSYNESS_BANDS), labels=BUSYNESS_BANDS),
        cell_passes="passes",
    )
    busyness_measures = (
        pl.concat(
            [
                cell_tallies(_run).with_columns(predictor=pl.lit(_name))
                for _name, _run in [
                    ("CrowFlies", CROW_FLIES_TEST),
                    ("LightCone, 45°", LIGHT_CONE_TEST),
                ]
            ]
        )
        .join(_busyness, on="cell", validate="m:1")
        .group_by("band", "predictor")
        .agg(
            cells=pl.len(),
            passes=pl.col("passes").sum(),
            notifications=pl.col("notifications").sum(),
            credit=pl.col("credit").sum(),
        )
        .with_columns(
            precision=pl.col("credit") / pl.col("notifications"),
            recall=pl.col("credit") / pl.col("passes"),
        )
        .with_columns(
            f_half=1.25
            * pl.col("precision")
            * pl.col("recall")
            / (0.25 * pl.col("precision") + pl.col("recall"))
        )
        .sort("band", "predictor")
    )
    busyness_measures.select(
        "band",
        "predictor",
        "cells",
        "passes",
        "notifications",
        pl.col("precision", "recall", "f_half").round(3),
    )
    return BUSYNESS_BANDS, busyness_measures


@app.cell
def busyness_chart(BUSYNESS_BANDS, busyness_measures, np, pl, plt):
    _fig, _axes = plt.subplots(1, 3, figsize=(12, 3.5), sharey=True)
    _positions = np.arange(len(BUSYNESS_BANDS))
    for _ax, _measure in zip(_axes, ["precision", "recall", "f_half"]):
        for _offset, (_predictor, _colour) in zip(
            [-0.2, 0.2],
            [("CrowFlies", "#d95f02"), ("LightCone, 45°", "#2a6fdb")],
        ):
            _rows = busyness_measures.filter(
                pl.col("predictor") == _predictor
            ).sort("band")
            _ax.bar(
                _positions + _offset,
                _rows[_measure],
                width=0.4,
                color=_colour,
                label=_predictor,
            )
        _ax.set(
            title=_measure.replace("f_half", "F0.5"),
            xticks=_positions,
            xticklabels=BUSYNESS_BANDS,
            ylim=(0, 1),
        )
    _axes[0].legend(loc="upper left", fontsize=8)
    _fig.tight_layout()
    _fig


@app.cell
def not_drawn_text(mo):
    mo.md(r"""
    ## Not drawn

    How far trains turn within the horizon. No dataset stores it.
    """)


if __name__ == "__main__":
    app.run()
