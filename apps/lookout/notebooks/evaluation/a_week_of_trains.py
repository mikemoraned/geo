# /// script
# dependencies = [
#     "colorcet==3.1.0",
#     "h3==4.4.2",
#     "lonboard==0.17.0",
#     "lookout-medallion",
#     "marimo>=0.26.1",
#     "networkx==3.6.1",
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

    import colorcet
    import h3
    import lonboard
    import lookout_medallion
    import math
    import marimo as mo
    import networkx as nx
    import polars as pl
    import pyarrow as pa

    return (
        colorcet,
        h3,
        lonboard,
        lookout_medallion,
        math,
        mo,
        nx,
        pa,
        pl,
        timedelta,
    )


@app.cell
def _(mo):
    mo.md(r"""
    # A week of trains

    A sample of the trains one country's captures hold over a range of days, one position a minute, as
    a dot with a ten-minute trail. Each country the store holds train sessions for can be chosen, with
    any method its sessions were captured by. The sample keeps a session where its id's md5 falls below
    the chosen share of all md5 values, so a larger share keeps every session a smaller one kept.
    """)
    return


@app.cell
def _(lookout_medallion, mo):
    _countries = lookout_medallion.countries_of("train_session_v4")
    country = mo.ui.dropdown(
        _countries,
        value="GB" if "GB" in _countries else _countries[0],
        label="Country",
    )
    country
    return (country,)


@app.cell
def _(country, lookout_medallion, mo, pa, pl):
    session_days = pl.DataFrame(
        pa.table(
            lookout_medallion.query_silver(
                """
                SELECT CAST(source_method AS VARCHAR) AS source_method,
                       CAST(started_at AS DATE) AS day,
                       count(*) AS sessions
                FROM train_session_v4
                GROUP BY 1, 2
                """,
                country=country.value,
            )
        )
    ).sort("source_method", "day")
    _methods = session_days["source_method"].unique().sort().to_list()
    source_method = mo.ui.dropdown(
        _methods,
        value="predicted" if "predicted" in _methods else _methods[0],
        label="Captured by",
    )
    mo.vstack(
        [
            source_method,
            session_days.group_by("source_method").agg(
                sessions=pl.col("sessions").sum(),
                first=pl.col("day").min(),
                last=pl.col("day").max(),
            ),
        ]
    )
    return session_days, source_method


@app.cell
def _(mo, pl, session_days, source_method, timedelta):
    _days = session_days.filter(
        pl.col("source_method") == source_method.value
    )["day"]
    movie_days = mo.ui.date_range(
        start=_days.min(),
        stop=_days.max(),
        value=(max(_days.min(), _days.max() - timedelta(days=6)), _days.max()),
        label="Days the trains started on",
    )
    movie_days
    return (movie_days,)


@app.cell
def _(mo):
    sample_share = mo.ui.slider(
        start=0.05, stop=1.0, step=0.05, value=0.25, label="Share of sessions"
    )
    sample_share
    return (sample_share,)


@app.cell
def _(mo):
    colour_by = mo.ui.dropdown(
        ["one colour", "session", "destination"],
        value="one colour",
        label="Colour each train by",
    )
    destination_resolution = mo.ui.dropdown(
        [str(_resolution) for _resolution in range(8)],
        value="4",
        label="Destination H3 resolution",
    )
    show_trains = mo.ui.switch(value=True, label="Show trains")
    show_destination_cells = mo.ui.switch(label="Show destination cells")
    show_all_destinations = mo.ui.switch(label="Show all destinations")
    show_place_names = mo.ui.switch(value=True, label="Show place names")
    show_time_series = mo.ui.switch(value=True, label="Show the time series")
    fill_the_window = mo.ui.switch(label="Fill the window's height")
    lengthen_long_trails = mo.ui.switch(
        label="Lengthen the trails of long trips"
    )
    mo.hstack(
        [
            colour_by,
            destination_resolution,
            show_trains,
            show_destination_cells,
            show_all_destinations,
            show_place_names,
            show_time_series,
            fill_the_window,
            lengthen_long_trails,
        ],
        justify="start",
        gap=2,
    )
    return (
        colour_by,
        destination_resolution,
        fill_the_window,
        lengthen_long_trails,
        show_all_destinations,
        show_destination_cells,
        show_place_names,
        show_time_series,
        show_trains,
    )


@app.cell
def _(
    country,
    lookout_medallion,
    movie_days,
    pa,
    pl,
    sample_share,
    source_method,
):
    _threshold = f"{round(sample_share.value * 256):02x}"
    _first_day, _last_day = movie_days.value
    movie_positions = pl.DataFrame(
        pa.table(
            lookout_medallion.query_silver(
                f"""
                SELECT session_id, t, lon, lat FROM (
                    SELECT s.session_id, s.t, s.lon, s.lat,
                           row_number() OVER (
                               PARTITION BY s.session_id, date_trunc('minute', s.t) ORDER BY s.t
                           ) AS nth
                    FROM train_session_sample_v3 s
                    JOIN train_session_v4 t ON s.session_id = t.session_id
                    WHERE t.source_method = '{source_method.value}'
                      AND CAST(t.started_at AS DATE) BETWEEN DATE '{_first_day}' AND DATE '{_last_day}'
                      AND (md5(CAST(s.session_id AS VARCHAR)) < '{_threshold}' OR '{_threshold}' = '100')
                ) WHERE nth = 1
                """,
                country=country.value,
            )
        )
    )
    movie_bounds = movie_positions.select(
        west=pl.col("lon").min(),
        east=pl.col("lon").max(),
        south=pl.col("lat").min(),
        north=pl.col("lat").max(),
    ).row(0, named=True)
    movie_positions.select(
        trains=pl.col("session_id").n_unique(),
        positions=pl.len(),
        first=pl.col("t").min(),
        last=pl.col("t").max(),
    )
    return movie_bounds, movie_positions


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
def _(destination_resolution, h3, movie_positions, pl, trips):
    destinations = (
        pl.from_arrow(trips["session_id"])
        .to_frame()
        .join(
            movie_positions.sort("t").group_by("session_id").last(),
            on="session_id",
            how="left",
            validate="1:1",
            maintain_order="left",
        )
        .with_columns(
            cell=pl.struct("lat", "lon").map_elements(
                lambda _end: h3.latlng_to_cell(
                    _end["lat"], _end["lon"], int(destination_resolution.value)
                ),
                return_dtype=pl.String,
            )
        )
    )
    destinations.select(
        trains=pl.len(),
        cells=pl.col("cell").n_unique(),
        busiest_cell_trains=pl.col("cell")
        .value_counts(sort=True)
        .first()
        .struct.field("count"),
    )
    return (destinations,)


@app.cell
def _(destinations, h3, nx, pl):
    NEARBY_RINGS = 3
    _cells = destinations["cell"].unique().to_list()
    _nearby = nx.Graph()
    _nearby.add_nodes_from(_cells)
    _nearby.add_edges_from(
        (_cell, _other)
        for _cell in _cells
        for _other in h3.grid_disk(_cell, NEARBY_RINGS)
        if _other != _cell and _other in _nearby
    )
    destination_colours = pl.DataFrame(
        list(nx.greedy_color(_nearby, strategy="largest_first").items()),
        schema={"cell": pl.String, "colour": pl.UInt32},
        orient="row",
    )
    destination_colours.select(
        cells=pl.len(),
        colours=pl.col("colour").n_unique(),
        nearby_pairs=pl.lit(_nearby.number_of_edges()),
    )
    return (destination_colours,)


@app.cell
def _(destination_colours, destinations, pl):
    DESTINATION_BANDS = 5
    destination_dots = (
        destinations.group_by("lat", "lon", "cell")
        .agg(trains=pl.len())
        .join(destination_colours, on="cell", how="left", validate="m:1")
        .with_columns(
            band=pl.col("trains").bin_quantiles(
                DESTINATION_BANDS, labels=False
            )
        )
    )
    destination_dots.group_by("band").agg(
        destinations=pl.len(),
        fewest_trains=pl.col("trains").min(),
        most_trains=pl.col("trains").max(),
    ).sort("band")
    return DESTINATION_BANDS, destination_dots


@app.cell
def _(colorcet, colour_by, destination_colours, destinations, pl, trips):
    PALETTE = [
        tuple(bytes.fromhex(_hex.removeprefix("#")))
        for _hex in colorcet.glasbey_light
    ]
    trip_colours = {
        "session": pl.from_arrow(trips["session_id"]).hash() % len(PALETTE),
        "destination": destinations.join(
            destination_colours, on="cell", how="left", maintain_order="left"
        )["colour"],
    }.get(colour_by.value)
    return PALETTE, trip_colours


@app.cell
def _(
    PALETTE,
    lengthen_long_trails,
    lonboard,
    mo,
    movie_positions,
    pl,
    timedelta,
    trip_colours,
    trips,
):
    TRAIL = timedelta(minutes=10)
    TRAIL_BANDS = 6
    TICK = timedelta(milliseconds=100)
    STEP = timedelta(seconds=288)
    MOVIE_START = movie_positions["t"].min()
    FRAMES = (movie_positions["t"].max() - MOVIE_START) // STEP + 1
    _positions = pl.from_arrow(trips["timestamps"]).list.len()
    trip_bands = (
        (
            (_positions - _positions.min())
            / (_positions.max() - _positions.min())
            * (TRAIL_BANDS - 1)
        )
        .round()
        .cast(pl.UInt32)
        .alias("band")
        if lengthen_long_trails.value
        else pl.zeros(len(_positions), pl.UInt32, eager=True).alias("band")
    )

    def _trips_layer(band):
        _in_band = (trip_bands == band).to_arrow()
        _trips = trips.filter(_in_band)
        return lonboard.TripsLayer(
            table=_trips,
            get_timestamps=_trips["timestamps"],
            trail_length=(
                TRAIL * (1 + band / (TRAIL_BANDS - 1))
            ).total_seconds(),
            get_color=[220, 30, 30]
            if trip_colours is None
            else lonboard.colormap.apply_categorical_cmap(
                trip_colours.filter(trip_bands == band),
                dict(enumerate(PALETTE)),
            ),
            width_min_pixels=2,
        )

    trips_layers = [
        _trips_layer(_band) for _band in trip_bands.unique().sort()
    ]
    mo.vstack(
        [
            mo.md(
                f"{FRAMES} frames, a tick every {TICK.total_seconds()} s stepping {STEP}: "
                f"a day plays in {timedelta(days=1) / STEP * TICK.total_seconds():.0f} s"
            ),
            trip_bands.value_counts(sort=False)
            .sort("band")
            .rename({"count": "trains"}),
        ]
    )
    return FRAMES, MOVIE_START, STEP, TICK, trips_layers


@app.cell
def _(PALETTE, destination_colours, h3, lonboard, mo, pl):
    destination_cells_layer = lonboard.H3HexagonLayer(
        table=destination_colours.to_arrow(),
        get_hexagon=destination_colours["cell"]
        .map_elements(h3.str_to_int, return_dtype=pl.UInt64)
        .to_arrow(),
        get_fill_color=lonboard.colormap.apply_categorical_cmap(
            destination_colours["colour"],
            dict(enumerate(PALETTE)),
            alpha=round(0.1 * 255),
        ),
        stroked=False,
    )
    mo.md(f"{destination_colours.height} destination cells")
    return (destination_cells_layer,)


@app.cell
def _(DESTINATION_BANDS, PALETTE, destination_dots, lonboard, mo, pa, pl):
    DOT_RADIUS_PIXELS = (1, 9)
    _points = (
        destination_dots.select(geometry=pl.struct(x="lon", y="lat"))
        .to_arrow()
        .cast(
            pa.schema(
                [
                    pa.field(
                        "geometry",
                        pa.struct(
                            [
                                pa.field("x", pa.float64(), False),
                                pa.field("y", pa.float64(), False),
                            ]
                        ),
                        metadata={
                            "ARROW:extension:name": "geoarrow.point",
                            "ARROW:extension:metadata": '{"crs": "OGC:CRS84"}',
                        },
                    )
                ]
            )
        )
    )
    _smallest, _largest = DOT_RADIUS_PIXELS
    destination_dots_layer = lonboard.ScatterplotLayer(
        table=_points,
        get_fill_color=lonboard.colormap.apply_categorical_cmap(
            destination_dots["colour"], dict(enumerate(PALETTE))
        ),
        get_radius=(
            _smallest
            + destination_dots["band"]
            / (DESTINATION_BANDS - 1)
            * (_largest - _smallest)
        )
        .cast(pl.Float32)
        .to_numpy(),
        radius_units="pixels",
        opacity=0.01,
    )
    mo.md(f"{destination_dots.height} destination dots")
    return (destination_dots_layer,)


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
def _(
    MOVIE_START,
    TRIP_SCHEMA,
    lonboard,
    mo,
    movie_bounds,
    pl,
    trains_running,
):
    _width = movie_bounds["east"] - movie_bounds["west"]
    _height = movie_bounds["north"] - movie_bounds["south"]
    GRAPH_WEST = movie_bounds["east"] + 0.05 * _width
    GRAPH_SOUTH = movie_bounds["south"] + 0.5 * _height
    GRAPH_WIDTH, GRAPH_HEIGHT = 0.85 * _width, 0.23 * _height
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
    mo.md(f"Graph of {trains_running.height} frames, east of the trains")
    return GRAPH_WEST, GRAPH_WIDTH, graph_backdrop, graph_trace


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
    trains_running,
    trips_layers,
):
    movie_now = MOVIE_START + get_frame() * STEP
    for _layer in trips_layers:
        _layer.current_time = movie_now
    graph_trace.current_time = movie_now
    mo.md(
        f"&emsp;**{movie_now:%A %d %B, %H:%M} UTC**, "
        f"{trains_running['trains'][get_frame()]:,} sampled trains running"
    )
    return


@app.cell
def _(
    GRAPH_WEST,
    GRAPH_WIDTH,
    graph_backdrop,
    graph_trace,
    lonboard,
    math,
    movie_bounds,
):
    trains_map = lonboard.Map(
        [graph_backdrop, graph_trace],
        controls=(),
        basemap=lonboard.basemap.MaplibreBasemap(
            mode="interleaved", style=lonboard.basemap.CartoStyle.DarkMatter
        ),
        view_state={
            "longitude": (movie_bounds["west"] + GRAPH_WEST + GRAPH_WIDTH) / 2,
            "latitude": (movie_bounds["south"] + movie_bounds["north"]) / 2,
            "zoom": math.log2(
                360
                / max(
                    GRAPH_WEST + GRAPH_WIDTH - movie_bounds["west"],
                    1.5 * (movie_bounds["north"] - movie_bounds["south"]),
                )
            ),
        },
    )
    trains_map
    return (trains_map,)


@app.cell
def _(
    destination_cells_layer,
    destination_dots_layer,
    graph_backdrop,
    graph_trace,
    trains_map,
    trips_layers,
):
    trains_map.layers = [
        destination_dots_layer,
        *trips_layers,
        destination_cells_layer,
        graph_backdrop,
        graph_trace,
    ]
    return


@app.cell
def _(
    destination_cells_layer,
    destination_dots_layer,
    graph_backdrop,
    graph_trace,
    show_all_destinations,
    show_destination_cells,
    show_time_series,
    show_trains,
    trips_layers,
):
    destination_cells_layer.visible = show_destination_cells.value
    destination_dots_layer.visible = show_all_destinations.value
    for _layer in trips_layers:
        _layer.visible = show_trains.value
    graph_backdrop.visible = show_time_series.value
    graph_trace.visible = show_time_series.value
    return


@app.cell
def _(lonboard, show_place_names, trains_map):
    trains_map.basemap = lonboard.basemap.MaplibreBasemap(
        mode="interleaved",
        style=lonboard.basemap.CartoStyle.DarkMatter
        if show_place_names.value
        else lonboard.basemap.CartoStyle.DarkMatterNoLabels,
    )
    return


@app.cell
def _(fill_the_window, trains_map):
    trains_map.height = "100vh" if fill_the_window.value else 500
    return


if __name__ == "__main__":
    app.run()
