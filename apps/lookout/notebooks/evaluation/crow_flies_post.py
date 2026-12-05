# /// script
# dependencies = [
#     "lonboard==0.17.0",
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
    from datetime import timedelta

    import lonboard
    from lonboard._geoarrow.ops.bbox import Bbox
    from lonboard._viewport import bbox_to_zoom_level
    import lookout_evaluation as evaluation
    import lookout_medallion
    import marimo as mo
    import matplotlib.pyplot as plt
    import numpy as np
    import polars as pl
    import pyarrow as pa

    return (
        Bbox,
        bbox_to_zoom_level,
        evaluation,
        lonboard,
        lookout_medallion,
        mo,
        np,
        pa,
        pl,
        plt,
        timedelta,
    )


@app.cell
def _(mo):
    mo.md(r"""
    # Evaluation first: CrowFlies against the oracle

    This notebook illustrates the first evaluation post. It only reads what the store holds: the train
    sessions in silver, and the runs of `docs/evaluations/2026-11-10-crow-flies-radius.md` in gold. It
    replays, scores, and derives nothing, so every number here is the number those runs recorded.

    The story runs in order: the sessions we measure against, a day of them moving, how one pass is
    found, how a notification is scored, and what CrowFlies scores against the oracle at each radius.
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

    The ground truth is the Motis capture: every German train a local Motis server reported, polled
    through October, each train's run a session. A session's positions are both the predictor's input
    and what it is scored against, so a run keeps only sessions whose positions are mostly realtime,
    90% or more. Realtime stopped partway through 20 October, so almost every kept session falls on 18
    or 19 October.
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
    ## Two days of trains

    Every train on 18 and 19 October, the two days the evaluation's sessions come from, as a dot with
    a ten-minute trail. A day plays in 30 seconds: 30 frames a second, each stepping 96 seconds of the
    day. Each train keeps one position a minute, which is all a trail needs.
    """)
    return


@app.cell
def _(lookout_medallion, pa, pl):
    MOVIE_DAYS = ["2026-10-18", "2026-10-19"]
    movie_positions = pl.DataFrame(
        pa.table(
            lookout_medallion.query_silver(
                f"""
                SELECT session_id, t, lon, lat FROM (
                    SELECT session_id, t, lon, lat,
                           row_number() OVER (
                               PARTITION BY session_id, date_trunc('minute', t) ORDER BY t
                           ) AS nth
                    FROM train_session_sample_v3
                    WHERE sample_date IN ({", ".join(f"'{_day}'" for _day in MOVIE_DAYS)})
                ) WHERE nth = 1
                """,
                country="DE",
            )
        )
    )
    movie_positions.select(
        trains=pl.col("session_id").n_unique(),
        positions=pl.len(),
        first=pl.col("t").min(),
        last=pl.col("t").max(),
    )
    return (movie_positions,)


@app.cell
def _(mo, movie_positions, pa, pl):
    movie_positions_path = mo.notebook_dir() / "movie_positions.arrow"
    _table = movie_positions.to_arrow(
        compat_level=pl.CompatLevel.oldest()
    ).cast(
        pa.schema(
            [
                pa.field("session_id", pa.string()),
                pa.field("t", pa.timestamp("ms", "UTC")),
                pa.field("lon", pa.float64()),
                pa.field("lat", pa.float64()),
            ]
        )
    )
    with pa.ipc.new_file(movie_positions_path, _table.schema) as _writer:
        _writer.write_table(_table)
    mo.md(
        f"Wrote {movie_positions.height:,} positions to `{movie_positions_path.name}`, "
        f"{movie_positions_path.stat().st_size / 1e6:,.0f} MB, for kepler.gl"
    )
    return


@app.cell
def _(mo, movie_positions, pa, pl):
    TRIP_SCHEMA = pa.schema(
        [
            pa.field("session_id", pa.string()),
            pa.field(
                "geometry",
                pa.list_(
                    pa.field(
                        "vertices",
                        pa.struct(
                            [
                                pa.field("x", pa.float64(), False),
                                pa.field("y", pa.float64(), False),
                            ]
                        ),
                        False,
                    )
                ),
                metadata={
                    "ARROW:extension:name": "geoarrow.linestring",
                    "ARROW:extension:metadata": '{"crs": "OGC:CRS84"}',
                },
            ),
            pa.field("timestamps", pa.list_(pa.timestamp("s", "UTC"))),
        ]
    )
    trips = (
        movie_positions.sort("session_id", "t")
        .group_by("session_id", maintain_order=True)
        .agg(geometry=pl.struct(x="lon", y="lat"), timestamps="t")
        .filter(pl.col("timestamps").list.len() >= 2)
        .to_arrow()
        .cast(TRIP_SCHEMA)
    )
    mo.md(f"{trips.num_rows:,} trains with at least two positions")
    return TRIP_SCHEMA, trips


@app.cell
def _(lonboard, mo, movie_positions, timedelta, trips):
    TRAIL = timedelta(minutes=10)
    TICK = timedelta(milliseconds=100)
    STEP = timedelta(seconds=288)
    MOVIE_START = movie_positions["t"].min()
    FRAMES = (movie_positions["t"].max() - MOVIE_START) // STEP + 1
    trips_layer = lonboard.TripsLayer(
        table=trips,
        get_timestamps=trips["timestamps"],
        trail_length=TRAIL.total_seconds(),
        get_color=[220, 30, 30],
        width_min_pixels=2,
    )
    mo.md(
        f"{FRAMES} frames, a tick every {TICK.total_seconds()} s stepping {STEP}: "
        f"a day plays in {timedelta(days=1) / STEP * TICK.total_seconds():.0f} s"
    )
    return FRAMES, MOVIE_START, STEP, TICK, trips_layer


@app.cell
def _(FRAMES, MOVIE_START, STEP, movie_positions, pl):
    _spans = movie_positions.group_by("session_id").agg(
        first=pl.col("t").min(), last=pl.col("t").max()
    )
    _frames = pl.DataFrame(
        {
            "t": pl.datetime_range(
                MOVIE_START,
                MOVIE_START + (FRAMES - 1) * STEP,
                STEP,
                eager=True,
            )
        }
    )
    trains_running = (
        _frames.join(
            _frames.join_where(
                _spans,
                pl.col("t") >= pl.col("first"),
                pl.col("t") <= pl.col("last"),
            )
            .group_by("t")
            .agg(trains=pl.len()),
            on="t",
            how="left",
            validate="1:1",
        )
        .with_columns(pl.col("trains").fill_null(0))
        .sort("t")
    )
    trains_running.select(
        frames=pl.len(),
        fewest=pl.col("trains").min(),
        most=pl.col("trains").max(),
    )
    return (trains_running,)


@app.cell
def _(MOVIE_START, TRIP_SCHEMA, lonboard, mo, pl, trains_running):
    GRAPH_WEST, GRAPH_SOUTH, GRAPH_WIDTH, GRAPH_HEIGHT = 13.2, 49.2, 4.5, 1.2
    _curve = trains_running.with_columns(
        x=GRAPH_WEST
        + (pl.col("t") - MOVIE_START)
        / (trains_running["t"].max() - MOVIE_START)
        * GRAPH_WIDTH,
        y=GRAPH_SOUTH
        + pl.col("trains") / pl.col("trains").max() * GRAPH_HEIGHT,
    )
    _line = (
        _curve.select(
            geometry=pl.struct("x", "y").implode(),
            timestamps=pl.col("t").implode(),
        )
        .to_arrow()
        .cast(TRIP_SCHEMA.remove(0))
    )
    graph_backdrop = lonboard.PathLayer(
        table=_line.drop(["timestamps"]),
        get_color=[0, 190, 230, 140],
        width_min_pixels=1,
    )
    graph_trace = lonboard.TripsLayer(
        table=_line,
        get_timestamps=_line["timestamps"],
        trail_length=(trains_running["t"].max() - MOVIE_START).total_seconds(),
        fade_trail=False,
        get_color=[255, 210, 0],
        width_min_pixels=2,
        cap_rounded=True,
    )
    mo.md(f"Graph of {trains_running.height} frames, over Czechia")
    return graph_backdrop, graph_trace


@app.cell
def _(TICK, mo):
    player = mo.ui.refresh(
        options=[TICK.total_seconds(), 0.2, 1], label="play"
    )
    get_frame, set_frame = mo.state(0)
    player
    return get_frame, player, set_frame


@app.cell
def _(FRAMES, player, set_frame):
    player
    set_frame(lambda _frame: (_frame + 1) % FRAMES)
    return


@app.cell
def _(
    MOVIE_START,
    STEP,
    get_frame,
    graph_trace,
    mo,
    trains_map,
    trains_running,
    trips_layer,
):
    trips_layer.current_time = MOVIE_START + get_frame() * STEP
    graph_trace.current_time = trips_layer.current_time
    trains_map.custom_attribution = (
        f"{trips_layer.current_time:%a %d %b %H:%M} UTC, "
        f"{trains_running['trains'][get_frame()]:,} trains running"
    )
    mo.md(f"**{trips_layer.current_time:%A %d %B, %H:%M} UTC**")
    return


@app.cell
def _(graph_backdrop, graph_trace, lonboard, trips_layer):
    trains_map = lonboard.Map(
        [trips_layer, graph_backdrop, graph_trace],
        controls=(),
        basemap=lonboard.basemap.MaplibreBasemap(
            style=lonboard.basemap.CartoStyle.DarkMatter
        ),
        view_state={"longitude": 11.8, "latitude": 51.0, "zoom": 5.2},
    )
    trains_map
    return (trains_map,)


@app.cell
def _(mo):
    mo.md(r"""
    ## One session

    A session from the oracle's run, which shares its 1,000 sessions with every CrowFlies run over
    1,000 sessions. The sessions offered pass between 5 and 15 crossings the oracle credits, enough to
    show without crowding the map.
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
                        "count(*) FILTER (WHERE o.outcome IN ('credited', 'miss')) AS passes "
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
                f_half=1.25
                * pl.col("precision")
                * pl.col("recall")
                / (0.25 * pl.col("precision") + pl.col("recall")),
            )
        )

    session_measures = (
        session_f_half(ORACLE)
        .join(
            session_f_half(CROW_FLIES_1KM_STILL_20M).drop("started_at"),
            on="session_id",
            suffix="_crow_flies",
            validate="1:1",
        )
        .join(
            session_f_half(LIGHT_CONE_1KM_45).drop("started_at"),
            on="session_id",
            suffix="_light_cone",
            validate="1:1",
        )
        .rename({"f_half": "f_half_oracle"})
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
def _(mo, pl, session_extents, session_measures):
    EXTENT_KM_AT_MOST = 20
    _candidates = (
        session_measures.join(
            session_extents, on="session_id", how="inner", validate="1:1"
        )
        .filter(pl.col("extent_km") <= EXTENT_KM_AT_MOST)
        .sort(pl.col("light_cone_gap").abs(), descending=True)
    )
    _options = {
        f"{_row['started_at']:%d %b %H:%M}, {_row['extent_km']:.0f} km · F0.5: "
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
    return session_passes, session_route, session_samples


@app.cell
def _(lonboard, session_passes, session_route, session_samples):
    lonboard.Map(
        [
            lonboard.PathLayer(
                table=session_route, get_color=[60, 60, 60], width_min_pixels=2
            ),
            lonboard.ScatterplotLayer(
                table=session_samples.select(
                    "t", "realtime", "geometry"
                ).to_arrow(),
                get_fill_color=[120, 120, 120],
                radius_min_pixels=2,
            ),
            lonboard.ScatterplotLayer(
                table=session_passes.select(
                    "crossing_id", "crossed_at", "geometry"
                ).to_arrow(),
                get_fill_color=[30, 90, 200],
                get_radius=session_passes["match_radius_m"].to_numpy(),
                opacity=0.4,
                radius_min_pixels=4,
            ),
        ],
        controls=(),
        basemap=lonboard.basemap.MaplibreBasemap(
            style=lonboard.basemap.CartoStyle.Positron
        ),
    )
    return


@app.cell
def _(mo):
    mo.md(r"""
    ### A pass

    A pass is one visit of a session to a crossing: the run of samples within the match radius. The
    nearest of them gives the pass its instant. Below, one pass of the session: its crossing, the match
    radius around it, the session's samples, and the sample at the pass's instant in red.
    """)
    return


@app.cell
def _(mo, session_passes):
    _options = {
        f"{_row['crossed_at']:%H:%M:%S}, nearest sample {_row['distance_m']:.0f} m, "
        f"{_row['samples_within']} samples within": _row["crossing_id"]
        for _row in session_passes.iter_rows(named=True)
    }
    pass_choice = mo.ui.dropdown(
        options=_options, value=next(iter(_options)), label="pass"
    )
    pass_choice
    return (pass_choice,)


@app.cell
def _(lonboard, mo, pass_choice, pl, session_passes, session_samples):
    mo.stop(pass_choice.value is None, mo.md("Choose a pass."))
    _pass = session_passes.filter(
        pl.col("crossing_id") == pass_choice.value
    ).row(0, named=True)
    _nearest = session_samples.filter(pl.col("t") == _pass["crossed_at"])
    lonboard.Map(
        [
            lonboard.ScatterplotLayer(
                table=session_passes.filter(
                    pl.col("crossing_id") == pass_choice.value
                )
                .select("crossing_id", "geometry")
                .to_arrow(),
                get_fill_color=[30, 90, 200],
                get_radius=_pass["match_radius_m"],
                opacity=0.25,
            ),
            lonboard.ScatterplotLayer(
                table=session_samples.select("t", "geometry").to_arrow(),
                get_fill_color=[90, 90, 90],
                radius_min_pixels=3,
            ),
            lonboard.ScatterplotLayer(
                table=_nearest.select("t", "geometry").to_arrow(),
                get_fill_color=[220, 30, 30],
                radius_min_pixels=6,
            ),
        ],
        controls=(),
        basemap=lonboard.basemap.MaplibreBasemap(
            style=lonboard.basemap.CartoStyle.Positron
        ),
        view_state={
            "longitude": _nearest["lon"][0],
            "latitude": _nearest["lat"][0],
            "zoom": 14,
        },
    )
    return


@app.cell
def _(mo):
    mo.md(r"""
    ## The score of a notification

    A notification is scored by its lead: the time from the notification to the next pass of its
    crossing. A horizon of 5 minutes and a last moment of 30 seconds divide the leads into three
    classes. Below, every credited notification of CrowFlies at 1 km over 1,000 sessions, its score
    against its lead, as the run stored them. They trace the rule:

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

    The chosen session on a map, with each run's outcomes as it stored them. The track is grey, and a
    black dot marks where the train was each time the predictor alerted. An arc leaves that dot for
    each crossing the alert named, faint at the train and solid at the crossing. Its colour says what
    came of the alert: a hit, too early, at the last moment, a false alarm, or a repeat of an earlier
    alert. Each crossing is a dot coloured by its best
    outcome, with black for a pass no alert announced.

    The oracle alerts each pass exactly its horizon before it, so its arcs are long and all hits.
    CrowFlies alerts whatever comes within 1 km, so its arcs are short, and some end at crossings the
    train never passes.

    The last two choices are the runs the LightCone post compares, over every session rather than
    1,000. Both leave out a train that has moved less than 20 m. LightCone also alerts only for a
    crossing within 45° of the train's heading.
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
def _(Bbox, bbox_to_zoom_level, crossings, outcomes, pl, session_alerts):
    VIEW_MARGIN = 0.1
    ZOOM_IN = 2
    _bounds = (
        pl.concat(
            [
                session_alerts.select(lon="train_lon", lat="train_lat"),
                crossings.join(
                    outcomes.filter(pl.col("outcome") != "unscored").select(
                        "crossing_compact_id"
                    ),
                    on="crossing_compact_id",
                    how="semi",
                ).select("lon", "lat"),
            ]
        )
        .select(
            min_lon=pl.col("lon").min(),
            max_lon=pl.col("lon").max(),
            min_lat=pl.col("lat").min(),
            max_lat=pl.col("lat").max(),
        )
        .with_columns(
            lon_margin=(pl.col("max_lon") - pl.col("min_lon")) * VIEW_MARGIN,
            lat_margin=(pl.col("max_lat") - pl.col("min_lat")) * VIEW_MARGIN,
        )
        .row(0, named=True)
    )
    session_view = {
        "longitude": (_bounds["min_lon"] + _bounds["max_lon"]) / 2,
        "latitude": (_bounds["min_lat"] + _bounds["max_lat"]) / 2,
        "zoom": bbox_to_zoom_level(
            Bbox(
                minx=_bounds["min_lon"] - _bounds["lon_margin"],
                miny=_bounds["min_lat"] - _bounds["lat_margin"],
                maxx=_bounds["max_lon"] + _bounds["lon_margin"],
                maxy=_bounds["max_lat"] + _bounds["lat_margin"],
            )
        )
        + ZOOM_IN,
    }
    session_view
    return (session_view,)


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
    lonboard,
    mo,
    np,
    outcomes,
    pl,
    predictor_choice,
    session_alerts,
    session_route,
    session_samples,
    session_view,
):
    OUTCOME_COLOURS = {
        "hit": [46, 160, 67],
        "too early": [130, 80, 223],
        "last moment": [235, 170, 52],
        "miss": [20, 20, 20],
        "false alarm": [207, 34, 46],
        "repeat": [137, 135, 129],
    }
    _rank = {
        _kind: _position for _position, _kind in enumerate(OUTCOME_COLOURS)
    }

    def _colours(kinds):
        return np.array([OUTCOME_COLOURS[_k] for _k in kinds], dtype=np.uint8)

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
    _alert_colours = _colours(_alerts["kind"])
    _from_colours = np.column_stack(
        [_alert_colours, np.full(len(_alert_colours), 30, dtype=np.uint8)]
    )
    _shown = set(_alerts["kind"]) | set(_crossings["kind"])
    _alerted_from = session_samples.filter(
        pl.col("t").is_in(_alerts["notified_at"].implode())
    ).unique("t")
    mo.vstack(
        [
            mo.md(
                "Colours: "
                + ", ".join(
                    f"<span style='color: rgb({_r},{_g},{_b})'>●</span> {_name}"
                    for _name, (_r, _g, _b) in OUTCOME_COLOURS.items()
                    if _name in _shown
                )
                + ", <span style='color: rgb(33,33,33)'>●</span> where the train alerted"
            ),
            lonboard.Map(
                [
                    lonboard.PathLayer(
                        table=session_route,
                        get_color=[120, 120, 120],
                        width_min_pixels=2,
                    ),
                    lonboard.ArcLayer(
                        table=_alerts.select(
                            "crossing_compact_id",
                            "kind",
                            "notified_at",
                            "lead",
                        ).to_arrow(),
                        get_source_position=_alerts.select(
                            "train_lon", "train_lat"
                        ).to_numpy(),
                        get_target_position=_alerts.select(
                            "lon", "lat"
                        ).to_numpy(),
                        get_source_color=_from_colours,
                        get_target_color=_alert_colours,
                        get_tilt=90,
                        width_min_pixels=2,
                    ),
                    lonboard.ScatterplotLayer(
                        table=_alerted_from.select("t", "geometry").to_arrow(),
                        get_fill_color=[33, 33, 33],
                        radius_min_pixels=3,
                    ),
                    lonboard.ScatterplotLayer(
                        table=_crossings.select(
                            "crossing_id", "kind", "geometry"
                        ).to_arrow(),
                        get_fill_color=_colours(_crossings["kind"]),
                        radius_min_pixels=4,
                    ),
                ],
                controls=(),
                basemap=lonboard.basemap.MaplibreBasemap(
                    style=lonboard.basemap.CartoStyle.Positron
                ),
                view_state=session_view,
            ),
            _outcomes.group_by("kind").len().sort("len", descending=True),
        ]
    )
    return


@app.cell
def _(mo):
    mo.md(r"""
    ## The measures

    Precision is the credit earned over the notifications raised, and recall the credit earned over
    the passes. F0.5 weighs precision above recall, since the product would rather miss a crossing than
    notify about one the train does not reach. Each measure carries a 95% interval from a bootstrap
    over sessions.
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

    CrowFlies alerts every crossing within its radius. A wider radius alerts earlier and more often:
    recall rises to 2 km and falls after it, as early notifications lose credit, while precision falls
    throughout. The oracle sits at the top right. The dashed curves join points of equal F0.5.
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

    The same three radii over the 1,000 sessions picked under seed 1, and over all 34,521 sessions
    the filter keeps. The values barely move, and the intervals narrow: more sessions buy certainty,
    not a different answer.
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

    How long before its pass each credited notification came. The oracle notifies every pass exactly
    5 minutes ahead. CrowFlies at 1 km notifies when the crossing comes within 1 km, which at train
    speeds is under a minute ahead: most of its credit is earned, but late.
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

    Each crossing CrowFlies at 1 km raised a false alarm for, sized and coloured by how many. A false
    alarm is a notification with no pass of its crossing still to come: a crossing on a nearby line,
    or one already passed. This is where the second post picks up.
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
def _(false_alarms, lonboard, plt):
    _shares = (
        false_alarms["false_alarms"] / false_alarms["false_alarms"].max()
    ).to_numpy()
    lonboard.Map(
        lonboard.ScatterplotLayer(
            table=false_alarms.select(
                "crossing_id", "false_alarms", "geometry"
            ).to_arrow(),
            get_fill_color=lonboard.colormap.apply_continuous_cmap(
                _shares, plt.get_cmap("plasma")
            ),
            get_radius=(false_alarms["false_alarms"].sqrt() * 300).to_numpy(),
            radius_min_pixels=2,
        ),
        controls=(),
        basemap=lonboard.basemap.MaplibreBasemap(
            style=lonboard.basemap.CartoStyle.Positron
        ),
        view_state={"longitude": 10.4, "latitude": 51.2, "zoom": 5.3},
    )
    return


if __name__ == "__main__":
    app.run()
