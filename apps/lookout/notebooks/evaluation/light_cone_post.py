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
# ]
# requires-python = ">=3.13"
#
# [tool.uv.sources]
# lookout-medallion = { path = "../../crates/medallion-py" }
# lookout-evaluation = { path = "../../crates/evaluation-py" }
# ///

import marimo

__generated_with = "0.25.2"
app = marimo.App(width="medium")


@app.cell
def _():
    import a5
    import a5._backend
    import contextily as cx
    from geographiclib.geodesic import Geodesic
    import lookout_evaluation as evaluation
    import lookout_medallion
    import marimo as mo
    import matplotlib.pyplot as plt
    import numpy as np
    import polars as pl
    import pyarrow as pa

    return Geodesic, a5, cx, evaluation, lookout_medallion, mo, np, pa, pl, plt


@app.cell
def _(mo):
    mo.md(r"""
    # LightCone

    The second evaluation post's story: what LightCone is, why fitting its half-width needs a split of
    the sessions, how that split works by place, and what LightCone scores on the test split. Every
    cell reads what the store holds: the sessions in silver, and the runs of
    `docs/evaluations/2026-11-16-light-cone.md` and `2026-11-16-test-split.md` in gold.
    """)
    return


@app.cell
def _(lookout_medallion, pa, pl):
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
                FROM evaluation_run_v6 r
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
def _(mo):
    mo.md(r"""
    ## What LightCone is

    CrowFlies alerts every crossing within 1 km of the train. LightCone keeps that radius, and alerts a
    crossing only if it also lies within a half-width either side of the train's heading. A crossing
    behind the train, or on a line branching away, then raises no alert. `LastMove` estimates the
    heading from the train's recent samples, and ignores a move of less than 20 m.

    The sessions below come from the tune runs of each, `545e271e` and `882111f4`, which score only
    the crossings in tune cells. Choose one where LightCone drops CrowFlies' false alarms, or one where
    it misses a pass CrowFlies credits.
    """)
    return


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
def _(CROW_FLIES_TUNE, LIGHT_CONE_TUNE, lookout_medallion, pa, pl):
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
def _(lookout_medallion, pa, pl):
    session_extents = pl.DataFrame(
        pa.table(
            lookout_medallion.query_silver(
                "SELECT session_id, "
                "(ST_XMax(geometry_projected) - ST_XMin(geometry_projected)) / 1000 AS width_km, "
                "(ST_YMax(geometry_projected) - ST_YMin(geometry_projected)) / 1000 AS height_km "
                "FROM train_session_v3",
                country="DE",
            )
        )
    ).with_columns(extent_km=pl.max_horizontal("width_km", "height_km"))
    session_extents.select(
        pl.col("extent_km").quantile(_q).alias(f"extent_km p{_q * 100:.0f}")
        for _q in [0.25, 0.5, 0.75]
    )
    return (session_extents,)


@app.cell
def _(mo, pl, session_extents, session_gains):
    EXTENT_KM_AT_MOST = 20
    EXAMPLES_OF_EACH = 15
    _short = session_gains.join(
        session_extents, on="session_id", how="inner", validate="1:1"
    ).filter(pl.col("extent_km") <= EXTENT_KM_AT_MOST)
    _candidates = pl.concat(
        [
            _short.filter(pl.col("passes_lost") == 0)
            .sort("false_alarms_dropped", descending=True)
            .head(EXAMPLES_OF_EACH)
            .with_columns(example=pl.lit("drops false alarms")),
            _short.filter(pl.col("passes_lost") > 0)
            .sort("passes_lost", "extent_km", descending=[True, False])
            .head(EXAMPLES_OF_EACH)
            .with_columns(example=pl.lit("misses a pass")),
        ]
    )
    _options = {
        f"{_row['example']}: {_row['started_at']:%d %b %H:%M}, {_row['extent_km']:.0f} km · "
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
    return (session_choice,)


@app.cell
def _(crossings, lookout_medallion, mo, pa, pl, session_choice):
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
        f"{session_samples.height:,} samples and {session_passes.height} passes, "
        f"from {session_samples['t'].min():%H:%M} to {session_samples['t'].max():%H:%M}"
    )
    return session_passes, session_samples


@app.cell
def _(
    CROW_FLIES_TUNE,
    LIGHT_CONE_TUNE,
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
def _(crossings, outcomes, pl, session_samples):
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
def _(pl, session_alerts, session_passes):
    VIEW_MARGIN = 0.1
    _positions = pl.concat(
        [
            session_alerts.join(
                session_passes.select("crossing_compact_id"),
                on="crossing_compact_id",
                how="semi",
            ).select(lon="train_lon", lat="train_lat"),
            session_passes.select("lon", "lat"),
        ]
    )
    _bounds = _positions.select(
        min_lon=pl.col("lon").min(),
        max_lon=pl.col("lon").max(),
        min_lat=pl.col("lat").min(),
        max_lat=pl.col("lat").max(),
    ).row(0, named=True)
    _margin_lon = VIEW_MARGIN * (_bounds["max_lon"] - _bounds["min_lon"])
    _margin_lat = VIEW_MARGIN * (_bounds["max_lat"] - _bounds["min_lat"])
    view_limits = {
        "lon": (
            _bounds["min_lon"] - _margin_lon,
            _bounds["max_lon"] + _margin_lon,
        ),
        "lat": (
            _bounds["min_lat"] - _margin_lat,
            _bounds["max_lat"] + _margin_lat,
        ),
    }
    view_limits
    return (view_limits,)


@app.cell
def _(
    crossings,
    cx,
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

    def draw_session(ax, predictor):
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
        ax.plot(
            session_samples["lon"],
            session_samples["lat"],
            color="#787878",
            linewidth=1.5,
            zorder=1,
        )
        for _alert in _alerts.iter_rows(named=True):
            ax.annotate(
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
        ax.scatter(
            _alerts["train_lon"],
            _alerts["train_lat"],
            s=12,
            color=ALERTED_FROM_COLOUR,
            zorder=3,
        )
        ax.scatter(
            _crossings["lon"],
            _crossings["lat"],
            s=50,
            c=[OUTCOME_COLOURS[_k] for _k in _crossings["kind"]],
            edgecolors="white",
            zorder=4,
        )
        ax.set_xlim(view_limits["lon"])
        ax.set_ylim(view_limits["lat"])
        ax.set_aspect(1 / np.cos(np.radians(np.mean(view_limits["lat"]))))
        cx.add_basemap(
            ax,
            crs="EPSG:4326",
            source=cx.providers.OpenStreetMap.DE,
            alpha=0.5,
        )
        ax.set_axis_off()
        ax.set_title(predictor)
        return set(_alerts["kind"]) | set(_crossings["kind"])

    _fig, _axes = plt.subplots(1, 2, figsize=(12, 6))
    _shown = set()
    for _ax, _predictor in zip(_axes, ["CrowFlies", "LightCone, 45°"]):
        _shown |= draw_session(_ax, _predictor)
    _fig.legend(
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
        loc="lower center",
        ncols=7,
        fontsize=8,
    )
    _fig
    return ALERTED_FROM_COLOUR, OUTCOME_COLOURS, outcome_kind


@app.cell
def _(mo):
    mo.md(r"""
    ### The cone

    LightCone's cone at each of its alerts on the chosen session, at three of the half-widths the
    sweep evaluated. Each panel is that run's own alerts, so a narrower cone shows fewer arrows: the
    crossings off to the side, and those behind, fall outside it. The heading comes from
    `evaluation.velocities`, which runs LightCone's own `LastMove` over the session's samples, with
    the 20 m the runs used. No run stores the heading.
    """)
    return


@app.cell
def _(evaluation, pa, pl, session_samples):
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
def _(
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
                .filter(pl.col("notified_at").is_not_null())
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
    return CONE_HALF_WIDTHS, CONE_RADIUS_METRES, cone_alerts


@app.cell
def _(
    ALERTED_FROM_COLOUR,
    CONE_HALF_WIDTHS,
    CONE_RADIUS_METRES,
    Geodesic,
    OUTCOME_COLOURS,
    cone_alerts,
    cx,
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

    CONE_FIGURE_MAX_INCHES = 12
    _height_over_width = (view_limits["lat"][1] - view_limits["lat"][0]) / (
        (view_limits["lon"][1] - view_limits["lon"][0])
        * np.cos(np.radians(np.mean(view_limits["lat"])))
    )
    _stacked = _height_over_width < 1
    _width, _height = (
        (12, (12 * _height_over_width + 0.5) * len(CONE_HALF_WIDTHS))
        if _stacked
        else (15, 15 / len(CONE_HALF_WIDTHS) * _height_over_width + 0.5)
    )
    _scale = min(1, CONE_FIGURE_MAX_INCHES / _height)
    _fig, _axes = plt.subplots(
        len(CONE_HALF_WIDTHS) if _stacked else 1,
        1 if _stacked else len(CONE_HALF_WIDTHS),
        layout="constrained",
        figsize=(_width * _scale, _height * _scale),
    )
    _shown = set()
    for _ax, _half_width in zip(_axes, CONE_HALF_WIDTHS):
        _alerts = cone_alerts.filter(
            pl.col("half_width_degrees") == _half_width
        ).with_columns(kind=outcome_kind)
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
                        _half_width,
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
        _ax.set_title(f"±{_half_width:.0f}°: {_alerts.height} alerts")
        _shown |= set(_alerts["kind"])
    _fig.legend(
        handles=[
            plt.Line2D(
                [], [], color=_colour, marker=">", linestyle="-", label=_name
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
        loc="outside lower center",
        ncols=4,
        fontsize=8,
    )
    _fig
    return


@app.cell
def _(mo):
    mo.md(r"""
    ## A setting to fit

    LightCone has a setting CrowFlies lacks: its half-width. The tune runs sweep it from 15° to 90°.
    A narrow cone drops more false alarms, and misses more passes: a train on a curve can have the
    crossing ahead of it fall outside the cone. Recall rises as the cone widens, and precision peaks
    at 45°. CrowFlies at 1 km is the dashed line.
    """)
    return


@app.cell
def _(CROW_FLIES_TUNE, pl, plt, runs):
    _sweep = runs.filter(
        pl.col("predictor") == "light_cone", pl.col("split") == "tune"
    )
    _crow_flies = runs.filter(pl.col("run_id") == CROW_FLIES_TUNE).row(
        0, named=True
    )
    _fig, (_left, _right) = plt.subplots(1, 2, figsize=(11, 4))
    for _measure, _colour in [
        ("precision", "#1f78b4"),
        ("recall", "#33a02c"),
        ("f_half", "#e31a1c"),
    ]:
        _left.errorbar(
            _sweep["half_width_degrees"],
            _sweep[_measure],
            yerr=[
                _sweep[_measure] - _sweep[f"{_measure}_low"],
                _sweep[f"{_measure}_high"] - _sweep[_measure],
            ],
            fmt="o-",
            color=_colour,
            label=_measure.replace("f_half", "F0.5"),
        )
        _left.axhline(
            _crow_flies[_measure], color=_colour, linestyle="--", linewidth=0.8
        )
    _left.set(
        xlabel="half-width (°)",
        ylim=(0, 1),
        xticks=_sweep["half_width_degrees"].to_list(),
    )
    _left.legend(loc="lower right")
    _right.errorbar(
        _sweep["half_width_degrees"],
        _sweep["false_alarms_per_hour"],
        yerr=[
            _sweep["false_alarms_per_hour"]
            - _sweep["false_alarms_per_hour_low"],
            _sweep["false_alarms_per_hour_high"]
            - _sweep["false_alarms_per_hour"],
        ],
        fmt="o-",
        color="#6a3d9a",
    )
    _right.set(
        xlabel="half-width (°)",
        ylabel="false alarms per hour",
        xticks=_sweep["half_width_degrees"].to_list(),
        title=f"CrowFlies at 1 km: {_crow_flies['false_alarms_per_hour']:.1f} an hour",
    )
    _fig.tight_layout()
    _fig
    return


@app.cell
def _(mo):
    mo.md(r"""
    ## Why a split

    Choosing the half-width from the runs makes the runs it was chosen on look better than new track
    would. So the sessions' crossings are split by place: the sweep scores only the tune set, and the
    chosen settings then score the test set once. Each predictor's F0.5 barely moves between the two,
    so the settings hold on track they were not chosen on.
    """)
    return


@app.cell
def _(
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
def _(mo):
    mo.md(r"""
    ## The split by place

    Sessions repeat each other: the same line, every 20 minutes, over the same track. A random split of
    sessions would put the 10:00 and the 10:20 train on opposite sides, and test on the curves it tuned
    on. So the split is by A5 cell, at resolution 8, about 23 km across: each cell falls in the tune
    set or the test set, and so does every crossing in it. Below, each cell holding a crossing, coloured
    by its set, and the counts each run's checks of the split compared. The cells come from `pya5`,
    which wraps the same `a5` crate the runs use, and each cell's set from the evaluation's own
    splitter, under the settings the runs recorded.
    """)
    return


@app.cell
def _(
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
def _(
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
                "FROM evaluation_run_v6 WHERE CAST(run_id AS VARCHAR) IN "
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
def _(a5, crossing_sets, crossings, pa, pl, split_settings, splitter):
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
def _(a5, cell_sets, crossing_sets, crossings, cx, np, plt):
    SET_COLOURS = {"tune": "#1f78b4", "test": "#e66101"}
    _fig, _ax = plt.subplots(figsize=(8, 9))
    for _row in cell_sets.iter_rows(named=True):
        _ax.add_patch(
            plt.Polygon(
                a5.cell_to_boundary(_row["cell"], {"segments": 50}),
                facecolor=SET_COLOURS[_row["set"]],
                edgecolor="white",
                linewidth=0.5,
                alpha=0.45,
            )
        )
    _ax.scatter(
        crossing_sets["lon"],
        crossing_sets["lat"],
        s=2,
        color="#212121",
        linewidths=0,
        label="crossing",
    )
    _ax.set_xlim(crossings["lon"].min() - 0.2, crossings["lon"].max() + 0.2)
    _ax.set_ylim(crossings["lat"].min() - 0.2, crossings["lat"].max() + 0.2)
    _ax.set_aspect(1 / np.cos(np.radians(51)))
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
                markersize=3,
                linestyle="",
                color="#212121",
                label="crossing",
            )
        ],
        loc="upper left",
    )
    _fig
    return


@app.cell
def _(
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
    return


@app.cell
def _(mo):
    mo.md(r"""
    ## Where this gets us

    On the test split, LightCone at 45° against CrowFlies at 1 km: LightCone nearly doubles precision,
    raises a sixth of the false alarms an hour, and gives up a little recall. Below, the measures, and
    where each predictor's false alarms fall, with the passes LightCone misses marked.
    """)
    return


@app.cell
def _(pl, runs, with_interval):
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
    return


@app.cell
def _(
    CROW_FLIES_TEST,
    LIGHT_CONE_TEST,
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

    _light_cone_misses = per_crossing(LIGHT_CONE_TEST, "miss")
    _fig, _axes = plt.subplots(1, 2, figsize=(13, 8))
    _most = per_crossing(CROW_FLIES_TEST, "false_alarm")["outcomes"].max()
    for _ax, (_name, _run) in zip(
        _axes,
        [("CrowFlies", CROW_FLIES_TEST), ("LightCone, 45°", LIGHT_CONE_TEST)],
    ):
        _false_alarms = per_crossing(_run, "false_alarm")
        _points = _ax.scatter(
            _false_alarms["lon"],
            _false_alarms["lat"],
            s=_false_alarms["outcomes"].sqrt() * 4,
            c=_false_alarms["outcomes"],
            cmap="plasma",
            vmin=1,
            vmax=_most,
            alpha=0.8,
            linewidths=0,
        )
        _ax.set_aspect(1 / np.cos(np.radians(51)))
        _ax.set_title(
            f"{_name}: {_false_alarms['outcomes'].sum():,} false alarms"
        )
    _axes[1].scatter(
        _light_cone_misses["lon"],
        _light_cone_misses["lat"],
        marker="x",
        s=40,
        color="#141414",
        label=f"{_light_cone_misses['outcomes'].sum()} passes missed",
    )
    _axes[1].legend(loc="upper left")
    for _ax in _axes:
        _ax.set_xlim(crossings["lon"].min(), crossings["lon"].max())
        _ax.set_ylim(crossings["lat"].min(), crossings["lat"].max())
        cx.add_basemap(
            _ax,
            crs="EPSG:4326",
            source=cx.providers.OpenStreetMap.DE,
            alpha=0.5,
        )
        _ax.set_axis_off()
    _fig.colorbar(
        _points, ax=_axes, shrink=0.5, label="false alarms at the crossing"
    )
    _fig
    return


@app.cell
def _(mo):
    mo.md(r"""
    ### By how busy a place is

    The split left the test set short of the biggest rail hubs: Berlin, Hamburg, München, Köln, and
    Frankfurt all fall in tune cells. Below, the test cells in four bands of equal size, from the
    quietest to the busiest by the passes each holds, and each predictor's measures within each band.
    If LightCone's gain holds in the busiest band, the result does not rest on quiet track alone. The
    store holds no hours per cell, so false alarms per hour has no breakdown, and the bands carry
    counts rather than intervals.
    """)
    return


@app.cell
def _(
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
def _(BUSYNESS_BANDS, busyness_measures, np, pl, plt):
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
    return


@app.cell
def _(mo):
    mo.md(r"""
    ## Not drawn: what no run stores

    One figure the post could use needs data that no dataset holds, so this notebook leaves it out:
    how far trains turn within the horizon, which set the half-width sweep's range of 15° to 90°. The
    `evaluation_cone_angles` binary measures it, and stores nothing.
    """)
    return


if __name__ == "__main__":
    app.run()
