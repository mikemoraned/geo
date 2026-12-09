# /// script
# dependencies = [
#     "altair==6.3.0",
#     "geopandas==1.1.4",
#     "lonboard==0.16.0",
#     "lookout-medallion",
#     "marimo>=0.26.1",
#     "polars==2.1.0",
#     "polyline==2.0.2",
#     "pyarrow==25.0.0",
#     "shapely==2.1.2",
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
    import marimo as mo
    import altair as alt
    import geopandas as gpd
    import lonboard
    import polars as pl
    import polyline
    import pyarrow as pa
    import shapely

    import lookout_medallion

    return alt, gpd, lonboard, lookout_medallion, mo, pa, pl, polyline, shapely


@app.cell
def _(mo):
    mo.md(r"""
    # Scotland from the local server and Transitous, both on gb-transit

    Two pollers capture every train in Scotland every 10 minutes, one from the local UK server and one
    from [Transitous](https://transitous.org/). Both servers import gb-transit's National Rail
    timetable and compute each leg's shape from OpenStreetMap. Their trip ids and stop ids differ only
    in the dataset prefix, so a leg on one server joins the same leg on the other on its trip, its
    departure stop, and its scheduled departure.

    The notebook reads landing, so it covers the polls landed before the next drain.

    Train data from [Transitous](https://transitous.org/) and the
    [sources it draws on](https://transitous.org/sources/).
    """)
    return


@app.cell
def _(lookout_medallion, pa, pl):
    LABEL = "gb-transit-2026-12-08.route-shapes.side-by-side"
    SERVER_COLOUR = {"local": [27, 175, 122], "transitous": [232, 123, 164]}
    METRIC_CRS = lookout_medallion.projected_crs("GB")
    sources = pl.DataFrame(
        pa.table(
            lookout_medallion.query_bronze(
                """
                WITH local AS (SELECT * FROM motis_source_v5 WHERE label = $label)
                SELECT 'local' AS server, local.* FROM local
                UNION ALL
                SELECT 'transitous' AS server, transitous.*
                FROM motis_source_v5 AS transitous JOIN local
                  ON transitous.feed = 'transitous'
                 AND transitous.overture_region_id = local.overture_region_id
                 AND transitous.motis_version = local.motis_version
                 AND transitous.method = local.method
                """,
                params={"label": LABEL},
            )
        )
    )
    assert sources["server"].to_list() == ["local", "transitous"], sources
    source_ids = dict(sources.select("server", "source_id").iter_rows())
    sources
    return METRIC_CRS, SERVER_COLOUR, source_ids


@app.cell
def _(lookout_medallion, pa, pl, source_ids):
    def landing(sql: str, steps: tuple[str, ...] = ()) -> pl.DataFrame:
        if steps:
            sql = "WITH " + ",\n".join(steps) + "\n" + sql
        return pl.DataFrame(
            pa.table(
                lookout_medallion.query_landing(
                    sql,
                    params={
                        "local": source_ids["local"],
                        "transitous": source_ids["transitous"],
                    },
                )
            )
        )

    return (landing,)


@app.cell
def _(mo):
    mo.md(r"""
    ## The polls

    Each server's legs and trips in each poll, and the time since that server's previous poll. `pair`
    numbers each server's polls in time order, so the two polls of a pair share it.
    """)
    return


@app.cell
def _(alt, landing, mo, pl):
    polls = (
        landing(
            """
        SELECT CASE source_id WHEN $local THEN 'local' ELSE 'transitous' END AS server,
               captured_at, count(*) AS legs, count(DISTINCT trip_id) AS trips
        FROM motis_poll_v3
        WHERE source_id IN ($local, $transitous)
        GROUP BY source_id, captured_at
        """
        )
        .sort("captured_at")
        .with_columns(
            pair=pl.int_range(1, pl.len() + 1).over("server"),
            since_previous=pl.col("captured_at")
            .diff()
            .over("server")
            .dt.total_seconds()
            / 60,
        )
    )
    mo.vstack(
        [
            alt.Chart(polls)
            .mark_line(point=True)
            .encode(
                x=alt.X("captured_at:T", title="poll (UTC)"),
                y=alt.Y("legs:Q", title="legs"),
                color=alt.Color("server:N"),
                tooltip=[
                    "server:N",
                    "pair:Q",
                    "captured_at:T",
                    "legs:Q",
                    "trips:Q",
                ],
            )
            .properties(width=640, height=200),
            polls.pivot(
                on="server",
                index="pair",
                values=["captured_at", "legs", "trips", "since_previous"],
            ),
        ]
    )
    return


@app.cell
def _(mo):
    mo.md(r"""
    ## Joining the two servers' legs

    `sighting` holds every leg each server returned. `trip` is the trip id without its dataset prefix,
    and the stops lose theirs too. `pair` is the poll's number from the table above.
    """)
    return


@app.cell
def _(landing):
    SIGHTING = (
        """
    sighting AS (
        SELECT CASE source_id WHEN $local THEN 'local' ELSE 'transitous' END AS server,
               dense_rank() OVER (PARTITION BY source_id ORDER BY captured_at) AS pair,
               captured_at,
               regexp_replace(trip_id, '^([^_]+_[^_]+)_[^_]+_', '\\1_') AS trip,
               regexp_replace(from_stop_id, '^[^_]+_', '') AS from_stop,
               regexp_replace(to_stop_id, '^[^_]+_', '') AS to_stop,
               mode, agency_name, route_name,
               scheduled_departure, scheduled_arrival, departure, arrival, realtime, polyline
        FROM motis_poll_v3
        WHERE source_id IN ($local, $transitous)
    )""",
    )
    landing(
        """
        SELECT server, count(*) AS sightings, count(DISTINCT pair) AS polls,
               count(DISTINCT trip) AS trips, max(trip) AS a_trip, max(from_stop) AS a_stop
        FROM sighting GROUP BY server ORDER BY server
        """,
        SIGHTING,
    )
    return (SIGHTING,)


@app.cell
def _(mo):
    mo.md(r"""
    `paired_poll` keeps the polls both servers ran. `latest` keeps one sighting of each leg per server,
    from the last paired poll that returned it. `repeated_keys` counts the join keys a server holds
    more than once in `latest`, each of which would join to several legs on the other side.
    """)
    return


@app.cell
def _(SIGHTING, landing):
    LATEST = SIGHTING + (
        """
    paired_poll AS (
        SELECT pair FROM sighting GROUP BY pair HAVING count(DISTINCT server) = 2
    )""",
        """
    latest AS (
        SELECT sighting.* FROM sighting JOIN paired_poll USING (pair)
        QUALIFY row_number() OVER (
            PARTITION BY server, trip, from_stop, scheduled_departure ORDER BY pair DESC
        ) = 1
    )""",
    )
    landing(
        """
        SELECT server, count(*) AS legs, count(DISTINCT pair) AS polls,
               count(*) - count(DISTINCT (trip, from_stop, scheduled_departure)) AS repeated_keys
        FROM latest GROUP BY server ORDER BY server
        """,
        LATEST,
    )
    return (LATEST,)


@app.cell
def _(LATEST, landing):
    JOINED = LATEST + (
        """
    local_leg AS (SELECT * FROM latest WHERE server = 'local')""",
        """
    transitous_leg AS (SELECT * FROM latest WHERE server = 'transitous')""",
        """
    joined AS (
        SELECT
            coalesce(l.trip, t.trip) AS trip,
            coalesce(l.from_stop, t.from_stop) AS from_stop,
            coalesce(l.scheduled_departure, t.scheduled_departure) AS scheduled_departure,
            CASE
                WHEN t.trip IS NULL THEN 'local only'
                WHEN l.trip IS NULL THEN 'transitous only'
                ELSE 'joined'
            END AS outcome,
            coalesce(l.mode, t.mode) AS mode,
            coalesce(l.agency_name, t.agency_name) AS agency_name,
            l.mode AS local_mode, t.mode AS transitous_mode,
            l.route_name AS local_route_name, t.route_name AS transitous_route_name,
            l.to_stop AS local_to_stop, t.to_stop AS transitous_to_stop,
            l.scheduled_arrival AS local_scheduled_arrival,
            t.scheduled_arrival AS transitous_scheduled_arrival,
            l.departure AS local_departure, t.departure AS transitous_departure,
            l.arrival AS local_arrival, t.arrival AS transitous_arrival,
            l.pair AS local_pair, t.pair AS transitous_pair,
            l.polyline AS local_polyline, t.polyline AS transitous_polyline
        FROM local_leg AS l
        FULL JOIN transitous_leg AS t
            ON l.trip = t.trip
           AND l.from_stop = t.from_stop
           AND l.scheduled_departure = t.scheduled_departure
    )""",
    )
    matched = landing("SELECT * FROM joined", JOINED)
    matched.pivot(
        on="outcome",
        index=["mode", "agency_name"],
        values="trip",
        aggregate_function="len",
    ).fill_null(0).sort("mode", "agency_name")
    return (matched,)


@app.cell
def _(mo):
    mo.md(r"""
    ### What the joined legs agree on

    For each column, the joined legs whose two sides hold the same value. `polyline` compares the
    encoded shapes as text.
    """)
    return


@app.cell
def _(matched, pl):
    matched.filter(pl.col("outcome") == "joined").select(
        legs=pl.len(),
        **{
            _column: (
                pl.col(f"local_{_column}") == pl.col(f"transitous_{_column}")
            ).sum()
            for _column in [
                "mode",
                "route_name",
                "to_stop",
                "scheduled_arrival",
                "departure",
                "arrival",
                "pair",
                "polyline",
            ]
        },
    )
    return


@app.cell
def _(SERVER_COLOUR, gpd, lonboard, pl, polyline, shapely):
    def shape_of(encoded: pl.Series) -> gpd.GeoSeries:
        return gpd.GeoSeries(
            [
                shapely.LineString(polyline.decode(line, 5, geojson=True))
                for line in encoded
            ],
            crs="EPSG:4326",
        )

    def server_map(legs: pl.DataFrame) -> lonboard.Map:
        return lonboard.Map(
            [
                lonboard.PathLayer.from_geopandas(
                    gpd.GeoDataFrame(
                        _legs.drop("polyline")
                        .with_columns(pl.col(pl.Datetime).cast(pl.String))
                        .to_pandas(),
                        geometry=shape_of(_legs["polyline"]),
                    ),
                    get_color=SERVER_COLOUR[server],
                    width_units="pixels",
                    get_width=3,
                )
                for server in SERVER_COLOUR
                if not (
                    _legs := legs.filter(pl.col("server") == server)
                ).is_empty()
            ]
        )

    def by_server(legs: pl.DataFrame, columns: list[str]) -> pl.DataFrame:
        return pl.concat(
            [
                legs.select(
                    pl.lit(server).alias("server"),
                    *columns,
                    pl.col(f"{server}_polyline").alias("polyline"),
                )
                for server in SERVER_COLOUR
            ]
        )

    return by_server, server_map, shape_of


@app.cell
def _(mo):
    mo.md(r"""
    ## Each joined leg's shapes, compared

    `shape_distance` is the Hausdorff distance between the two servers' shapes, in metres: the
    furthest any point of one shape lies from the other. `local_points` and `transitous_points` count
    each shape's points.
    """)
    return


@app.cell
def _(METRIC_CRS, matched, pl, shape_of, shapely):
    def shape_distance(local: pl.Series, transitous: pl.Series) -> pl.Series:
        return pl.Series(
            shape_of(local)
            .to_crs(METRIC_CRS)
            .hausdorff_distance(shape_of(transitous).to_crs(METRIC_CRS))
        )

    def points(encoded: pl.Series) -> pl.Series:
        return pl.Series(shapely.get_num_points(shape_of(encoded).values))

    _joined = matched.filter(pl.col("outcome") == "joined")
    compared = _joined.select(
        "mode",
        "agency_name",
        "trip",
        "from_stop",
        "scheduled_departure",
        to_stop="local_to_stop",
        shape_distance=shape_distance(
            _joined["local_polyline"], _joined["transitous_polyline"]
        ),
        local_points=points(_joined["local_polyline"]),
        transitous_points=points(_joined["transitous_polyline"]),
        local_polyline="local_polyline",
        transitous_polyline="transitous_polyline",
    )
    compared.drop("local_polyline", "transitous_polyline")
    return (compared,)


@app.cell
def _(mo):
    mo.md(r"""
    ### By mode

    The spread of the shape distance in each mode, and the legs whose shapes are identical.
    """)
    return


@app.cell
def _(compared, pl):
    compared.group_by("mode").agg(
        legs=pl.len(),
        identical=(pl.col("shape_distance") == 0).sum(),
        shape_distance_median=pl.col("shape_distance").median(),
        shape_distance_p90=pl.col("shape_distance").quantile(0.9),
        shape_distance_max=pl.col("shape_distance").max(),
        over_100_m=(pl.col("shape_distance") > 100).sum(),
    ).sort("mode")
    return


@app.cell
def _(alt, compared):
    (
        alt.Chart(compared.select("mode", "shape_distance"))
        .mark_bar()
        .encode(
            x=alt.X(
                "shape_distance:Q",
                bin=alt.Bin(step=0.5),
                title="shape distance (m)",
            ),
            y=alt.Y("count():Q", title="legs", scale=alt.Scale(type="symlog")),
            color=alt.Color("mode:N"),
        )
        .properties(width=640, height=220)
    )
    return


@app.cell
def _(mo):
    mo.md(r"""
    ### Glasgow Central

    On 19 November, legs from or to Glasgow Central lay 1,765 m apart, with the two servers on
    different timetables. These are the legs from or to it here, whose stop ids start `9100GLGC`.
    """)
    return


@app.cell
def _(compared, pl):
    compared.filter(
        pl.col("from_stop").str.starts_with("9100GLGC")
        | pl.col("to_stop").str.starts_with("9100GLGC")
    ).group_by("mode").agg(
        legs=pl.len(),
        identical=(pl.col("shape_distance") == 0).sum(),
        shape_distance_median=pl.col("shape_distance").median(),
        shape_distance_max=pl.col("shape_distance").max(),
    ).sort("mode")
    return


@app.cell
def _(mo):
    mo.md(r"""
    ### Any joined leg on a map

    Select legs in the table to draw them, local in green and Transitous in pink. The legs with the
    smallest, median, and largest shape distance in each mode start selected, as do the legs from or
    to Glasgow Central with the largest distance.
    """)
    return


@app.cell
def _(compared, mo, pl):
    _ranked = compared.with_row_index().sort("shape_distance")
    _examples = (
        _ranked.group_by("mode", maintain_order=True)
        .agg(
            smallest=pl.col("index").first(),
            median=pl.col("index").get(pl.len() // 2),
            largest=pl.col("index").last(),
        )
        .unpivot(index="mode")["value"]
        .to_list()
    )
    _glasgow = (
        _ranked.filter(
            pl.col("from_stop").str.starts_with("9100GLGC")
            | pl.col("to_stop").str.starts_with("9100GLGC")
        )["index"]
        .tail(1)
        .to_list()
    )
    compared_table = mo.ui.table(
        compared.to_pandas(),
        hidden_columns=["local_polyline", "transitous_polyline"],
        initial_selection=sorted(set(_examples + _glasgow)),
        page_size=10,
    )
    compared_table
    return (compared_table,)


@app.cell
def _(by_server, compared_table, mo, pl, server_map):
    mo.stop(compared_table.value.empty, mo.md("Select a leg."))
    server_map(
        by_server(
            pl.from_pandas(compared_table.value),
            [
                "mode",
                "agency_name",
                "trip",
                "from_stop",
                "to_stop",
                "scheduled_departure",
                "shape_distance",
            ],
        )
    )
    return


if __name__ == "__main__":
    app.run()
