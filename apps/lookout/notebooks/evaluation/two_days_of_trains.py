# /// script
# dependencies = [
#     "lonboard==0.17.0",
#     "lookout-medallion",
#     "marimo>=0.26.1",
#     "polars==2.1.0",
#     "pyarrow==25.0.0",
# ]
#
# [tool.uv.sources]
# lookout-medallion = { path = "../../crates/medallion-py" }
# ///

import marimo

__generated_with = "0.25.2"
app = marimo.App(width="medium")


@app.cell
def _():
    from datetime import timedelta

    import lonboard
    import lookout_medallion
    import marimo as mo
    import polars as pl
    import pyarrow as pa

    return lonboard, lookout_medallion, mo, pa, pl, timedelta


@app.cell
def _(mo):
    mo.md(r"""
    # Two days of trains

    Every train in the Motis capture on 18 and 19 October, one position a minute, as a dot with a
    ten-minute trail.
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
            mode="interleaved", style=lonboard.basemap.CartoStyle.DarkMatter
        ),
        view_state={"longitude": 11.8, "latitude": 51.0, "zoom": 5.2},
    )
    trains_map
    return (trains_map,)


if __name__ == "__main__":
    app.run()
